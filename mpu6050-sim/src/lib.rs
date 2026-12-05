//! # InvenSense MPU-6050 behavioral model
//!
//! A register-level model of the MPU-6050 and MPU-6000 for host tests of drivers. It sits
//! behind a [`fake_bus`] I²C bus ([`FakeI2c`]) or SPI bus ([`FakeSpi`], MPU-6000 only) and a
//! delay provider ([`FakeDelay`]), all of which implement the blocking and the async
//! `embedded-hal` traits.
//!
//! The model implements:
//!
//! - the register protocol: an I²C write starts with the register address, an SPI
//!   transaction with the address and the read bit (bit 7), and later bytes of the
//!   transaction write or read the following registers;
//! - `USER_CTRL.I2C_IF_DIS`: the device then NACKs every I²C start condition;
//! - the reset values of `PWR_MGMT_1` and `WHO_AM_I`, and the reset through `DEVICE_RESET`,
//!   which keeps the factory self-test codes;
//! - `INT_STATUS`, which a read clears;
//! - new samples ([`Mpu6050Model::set_sample`]), which set `DATA_RDY_INT` while the device
//!   is awake;
//! - self-test: while the self-test bit of an axis is set, reads of its data registers add
//!   the response of [`Mpu6050Model::set_self_test_response`] (0 by default, a failing
//!   device);
//! - the hardware offset registers: reads of the data registers add the offsets, scaled to
//!   the configured range. A reset restores the factory accelerometer offsets of
//!   [`Mpu6050Model::set_factory_accel_offsets`] and clears the gyroscope offsets;
//! - the FIFO: with `USER_CTRL.FIFO_EN`, each sample appends the sources of `FIFO_EN` in
//!   register order. A full FIFO drops its oldest bytes and sets `FIFO_OFLOW_INT`. A read of
//!   `FIFO_COUNT_H` latches the count for `FIFO_COUNT_L`, `FIFO_R_W` does not move the
//!   register pointer, and `FIFO_RESET` works only while `USER_CTRL.FIFO_EN` is clear.
//! - the DMP memory: 32 banks of 256 bytes behind `BANK_SEL`, `MEM_START_ADDR` and `MEM_R_W`.
//!   Each byte through `MEM_R_W` moves `MEM_START_ADDR` on, wrapping within the bank, and
//!   `MEM_R_W` does not move the register pointer. A reset keeps the memory. The DMP does
//!   not run: `DMP_EN` changes nothing, and the memory is readable without the device
//!   awake, unlike on the chip.
//!
//! Every register write is logged with the model time ([`Mpu6050Model::writes`]), so tests
//! can check the order of a bring-up and the delays in between.
//!
//! ## Faults
//!
//! The model fails on request, so tests can cover the error paths of a driver:
//!
//! - [`Mpu6050Model::nack_after`] NACKs every start condition after a number of good ones,
//!   as a device does that loses power or drops off the bus;
//! - [`Mpu6050Model::corrupt_read`] flips bits in one read byte, as noise on the bus does;
//! - [`Mpu6050Model::set_register`] on `WHO_AM_I` gives a clone or another device.
//!
//! ## Not modelled
//!
//! Sampling, filters and the sample rate, the auxiliary I²C master and its FIFO data,
//! the self-test response and the offsets in the FIFO, motion detection, the `INT` pin, and read-only
//! registers: every register accepts writes.

mod bus;
mod faults;
mod fifo;

pub use bus::{FakeDelay, FakeI2c, FakeSpi};

use faults::Faults;
use fifo::Fifo;
use mpu6050_registers::{
    AccelConfig, AccelXoutH, BankSel, DEFAULT_DEVICE_ADDRESS, DMP_BANK_SIZE, FifoCountH,
    FifoCountL, FifoEn, FifoRW, GyroConfig, IntStatus, MPU6050_WHO_AM_I, MemRW, MemStartAddr,
    PrgmStartH, PrgmStartL, PwrMgmt1, Register, UserCtrl, WhoAmI,
};

/// A register write that the model received.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Write {
    /// The register address.
    pub register: u8,
    /// The written value.
    pub value: u8,
    /// Model time of the write, in nanoseconds since the model was created.
    pub at_ns: u64,
}

/// The state of an SPI transaction.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
enum SpiPhase {
    /// The next byte is the register address with the read bit.
    #[default]
    Command,
    /// Later bytes read registers.
    Read,
    /// Later bytes write registers.
    Write,
}

/// Bit 7 of the first SPI byte: set for a read, clear for a write.
const SPI_READ: u8 = 0x80;

/// Size of the modelled DMP memory: all 32 banks that `BANK_SEL.MEM_SEL` selects.
pub const DMP_MEMORY_SIZE: usize = 32 * 256;

/// `XA_OFFS_H`: the first of the six accelerometer offset registers.
const ACCEL_OFFSET_REGISTER: u8 = 0x06;

/// `SELF_TEST_X` to `SELF_TEST_A`: the factory trim codes, which a reset keeps.
const FACTORY_REGISTERS: [u8; 4] = [0x0D, 0x0E, 0x0F, 0x10];

/// A behavioral model of the MPU-6050 and MPU-6000.
#[derive(Debug, Clone)]
pub struct Mpu6050Model {
    /// Register values, by address. The map ends at `0x75`; the rest pads the 8-bit pointer.
    registers: [u8; 256],
    /// The 7-bit bus address.
    address: u8,
    /// The register that the next data byte reads or writes.
    pointer: u8,
    /// `true` after a write start, until the register address byte arrived.
    awaiting_pointer: bool,
    /// The state of the current SPI transaction.
    spi_phase: SpiPhase,
    /// Model time, in nanoseconds. Only the delay provider advances it.
    now_ns: u64,
    /// All register writes, oldest first.
    writes: Vec<Write>,
    /// The armed faults.
    faults: Faults,
    /// The FIFO buffer.
    fifo: Fifo,
    /// The self-test response in LSB, accelerometer X, Y, Z, then gyroscope X, Y, Z.
    self_test_response: ([i16; 3], [i16; 3]),
    /// The factory accelerometer offsets, which a reset restores.
    factory_accel_offsets: [i16; 3],
    /// The DMP memory, [`DMP_MEMORY_SIZE`] bytes, bank after bank.
    dmp_memory: Vec<u8>,
}

impl Default for Mpu6050Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Mpu6050Model {
    /// Creates a device at [`DEFAULT_DEVICE_ADDRESS`] with the reset values.
    #[must_use]
    pub fn new() -> Self {
        let mut model = Self {
            registers: [0; 256],
            address: DEFAULT_DEVICE_ADDRESS,
            pointer: 0,
            awaiting_pointer: false,
            spi_phase: SpiPhase::Command,
            now_ns: 0,
            writes: Vec::new(),
            faults: Faults::default(),
            fifo: Fifo::default(),
            self_test_response: ([0; 3], [0; 3]),
            factory_accel_offsets: [0; 3],
            dmp_memory: vec![0; DMP_MEMORY_SIZE],
        };
        model.reset_registers();

        model
    }

    /// Moves the device to another bus address, as the `AD0` pin does.
    #[must_use]
    pub fn with_address(mut self, address: u8) -> Self {
        self.address = address;
        self
    }

    /// Returns the 7-bit bus address.
    #[must_use]
    pub fn address(&self) -> u8 {
        self.address
    }

    /// Returns the value of a register, without the side effects of a bus read.
    #[must_use]
    #[expect(
        clippy::indexing_slicing,
        reason = "a u8 index is below 256, the length of the register array"
    )]
    pub fn register(&self, register: u8) -> u8 {
        self.registers[usize::from(register)]
    }

    /// Sets a register, without the side effects or the log entry of a bus write.
    #[expect(
        clippy::indexing_slicing,
        reason = "a u8 index is below 256, the length of the register array"
    )]
    pub fn set_register(&mut self, register: u8, value: u8) {
        self.registers[usize::from(register)] = value;
    }

    /// Returns all register writes over the bus, oldest first.
    #[must_use]
    pub fn writes(&self) -> &[Write] {
        &self.writes
    }

    /// Returns the model time, in nanoseconds.
    #[must_use]
    pub fn now_ns(&self) -> u64 {
        self.now_ns
    }

    /// Advances the model time. Stops at `u64::MAX` (about 584 years).
    pub fn advance_ns(&mut self, ns: u64) {
        self.now_ns = self.now_ns.saturating_add(ns);
    }

    /// NACKs every I²C start condition after `starts` acknowledged ones, until
    /// [`clear_faults`](Self::clear_faults). A write-read has two start conditions.
    pub fn nack_after(&mut self, starts: u32) {
        self.faults.nack_after(starts);
    }

    /// Corrupts one read byte with an XOR of `mask`: `after` read bytes pass unchanged, the next one is
    /// corrupted. The fault then disarms itself.
    pub fn corrupt_read(&mut self, after: u32, mask: u8) {
        self.faults.corrupt_read(after, mask);
    }

    /// Disarms all faults.
    pub fn clear_faults(&mut self) {
        self.faults = Faults::default();
    }

    /// Sets the self-test response, in LSB: the change of each output while its self-test
    /// bit is set. The device of the model has no response until this call, so its
    /// self-test fails.
    pub fn set_self_test_response(&mut self, accel: [i16; 3], gyro: [i16; 3]) {
        self.self_test_response = (accel, gyro);
    }

    /// Sets the factory accelerometer offsets, at 2048 LSB per g, and writes them to the
    /// offset registers. A reset restores them.
    pub fn set_factory_accel_offsets(&mut self, offsets: [i16; 3]) {
        self.factory_accel_offsets = offsets;
        self.write_factory_accel_offsets();
    }

    /// Writes the factory accelerometer offsets to `XA_OFFS_H` to `ZA_OFFS_L_TC`.
    fn write_factory_accel_offsets(&mut self) {
        let [x, y, z] = self.factory_accel_offsets;
        let bytes = [x, y, z].into_iter().flat_map(i16::to_be_bytes);
        for (register, byte) in (ACCEL_OFFSET_REGISTER..).zip(bytes) {
            self.set_register(register, byte);
        }
    }

    /// Returns the DMP memory, [`DMP_MEMORY_SIZE`] bytes, bank after bank.
    #[must_use]
    pub fn dmp_memory(&self) -> &[u8] {
        &self.dmp_memory
    }

    /// Returns the DMP program start address, from `PRGM_START_H` and `PRGM_START_L`.
    #[must_use]
    pub fn dmp_program_start(&self) -> u16 {
        u16::from_be_bytes([
            self.register(PrgmStartH::ADDRESS),
            self.register(PrgmStartL::ADDRESS),
        ])
    }

    /// Returns the DMP memory index of `BANK_SEL` and `MEM_START_ADDR`, and moves
    /// `MEM_START_ADDR` on within the bank.
    fn next_dmp_index(&mut self) -> usize {
        let bank = BankSel::from(self.register(BankSel::ADDRESS)).mem_sel();
        let address = self.register(MemStartAddr::ADDRESS);
        self.set_register(MemStartAddr::ADDRESS, address.wrapping_add(1));

        usize::from(bank)
            .saturating_mul(usize::from(DMP_BANK_SIZE))
            .saturating_add(usize::from(address))
    }

    /// Returns the number of bytes in the FIFO, without the side effects of a bus read.
    #[must_use]
    pub fn fifo_len(&self) -> u16 {
        self.fifo.len()
    }

    /// Returns `true` while `PWR_MGMT_1.SLEEP` is set.
    #[must_use]
    pub fn is_sleeping(&self) -> bool {
        PwrMgmt1::from(self.register(PwrMgmt1::ADDRESS)).sleep()
    }

    /// Stores a new sample in the data registers and sets `DATA_RDY_INT`.
    ///
    /// Values are in LSB, axes in X, Y, Z order. Ignored while the device sleeps, because
    /// the device does not sample then.
    pub fn set_sample(&mut self, accel: [i16; 3], temperature: i16, gyro: [i16; 3]) {
        if self.is_sleeping() {
            return;
        }

        let [ax, ay, az] = accel;
        let [gx, gy, gz] = gyro;
        let bytes = [ax, ay, az, temperature, gx, gy, gz]
            .into_iter()
            .flat_map(i16::to_be_bytes);

        // 14 bytes from 0x3B end at 0x48, far below the end of the u8 range.
        for (register, byte) in (AccelXoutH::ADDRESS..).zip(bytes) {
            self.set_register(register, byte);
        }

        let overflowed = self.push_sample_to_fifo();
        let status = IntStatus::from(self.register(IntStatus::ADDRESS)).with_data_rdy_int(true);
        let status = if overflowed {
            status.with_fifo_oflow_int(true)
        } else {
            status
        };
        self.set_register(IntStatus::ADDRESS, status.into());
    }

    /// Appends the `FIFO_EN` sources of the data registers to the FIFO, in register order,
    /// if `USER_CTRL.FIFO_EN` is set. Returns `true` if the FIFO overflowed.
    fn push_sample_to_fifo(&mut self) -> bool {
        if !UserCtrl::from(self.register(UserCtrl::ADDRESS)).fifo_en() {
            return false;
        }

        let sources = FifoEn::from(self.register(FifoEn::ADDRESS));
        // Data register ranges from 0x3B: accelerometer, temperature, gyroscope X, Y, Z.
        let ranges = [
            (sources.accel_fifo_en(), 0x3B..=0x40),
            (sources.temp_fifo_en(), 0x41..=0x42),
            (sources.xg_fifo_en(), 0x43..=0x44),
            (sources.yg_fifo_en(), 0x45..=0x46),
            (sources.zg_fifo_en(), 0x47..=0x48),
        ];
        let bytes: Vec<u8> = ranges
            .into_iter()
            .filter(|(enabled, _)| *enabled)
            .flat_map(|(_, registers)| registers)
            .map(|register| self.register(register))
            .collect();

        self.fifo.push(bytes)
    }

    /// Handles a start condition. A write starts with the register address.
    fn i2c_start(&mut self, is_read: bool) -> bool {
        if self.faults.nacks_start()
            || UserCtrl::from(self.register(UserCtrl::ADDRESS)).i2c_if_dis()
        {
            return false;
        }

        self.awaiting_pointer = !is_read;
        true
    }

    /// Handles a byte from the controller: the register address, or a register value.
    fn i2c_write(&mut self, byte: u8) -> bool {
        if self.awaiting_pointer {
            self.pointer = byte;
            self.awaiting_pointer = false;
        } else {
            self.write_next(byte);
        }

        true
    }

    /// Sends the register at the pointer over I²C.
    fn i2c_read(&mut self) -> u8 {
        self.read_next()
    }

    /// Handles a chip select: the next byte is a command.
    fn spi_select(&mut self) {
        self.spi_phase = SpiPhase::Command;
    }

    /// Handles one SPI byte. Returns the byte that the device sends at the same time.
    fn spi_transfer(&mut self, mosi: u8) -> u8 {
        match self.spi_phase {
            SpiPhase::Command => {
                self.pointer = mosi & !SPI_READ;
                self.spi_phase = if mosi & SPI_READ == 0 {
                    SpiPhase::Write
                } else {
                    SpiPhase::Read
                };
                0
            }
            SpiPhase::Read => self.read_next(),
            SpiPhase::Write => {
                self.write_next(mosi);
                0
            }
        }
    }

    /// Writes the register at the pointer and moves the pointer on.
    fn write_next(&mut self, value: u8) {
        self.write_register(self.pointer, value);
        self.advance_pointer();
    }

    /// Moves the pointer to the next register. `FIFO_R_W` and `MEM_R_W` keep it, so that a
    /// burst transfers consecutive FIFO or memory bytes.
    fn advance_pointer(&mut self) {
        if self.pointer != FifoRW::ADDRESS && self.pointer != MemRW::ADDRESS {
            self.pointer = self.pointer.wrapping_add(1);
        }
    }

    /// Reads the register at the pointer and moves the pointer on.
    fn read_next(&mut self) -> u8 {
        let register = self.pointer;
        let value = match register {
            FifoCountH::ADDRESS => self.fifo.read_count_high(),
            FifoCountL::ADDRESS => self.fifo.read_count_low(),
            FifoRW::ADDRESS => self.fifo.pop(),
            MemRW::ADDRESS => {
                let index = self.next_dmp_index();
                self.dmp_memory.get(index).copied().unwrap_or(0)
            }
            _ => self.data_register(register),
        };
        self.advance_pointer();

        if register == IntStatus::ADDRESS {
            self.set_register(register, 0);
        }

        self.faults.pass_read(value)
    }

    /// Returns a register as the device sends it: a data register includes the offset of its
    /// axis and, in self-test, the self-test response.
    fn data_register(&self, register: u8) -> u8 {
        let response = self.output_adjustment(register);
        if response == 0 {
            return self.register(register);
        }

        // The data words start at the odd address 0x3B: the high byte is at the odd address.
        let high = if register & 1 == 1 {
            register
        } else {
            register.wrapping_sub(1)
        };
        let word = i16::from_be_bytes([self.register(high), self.register(high.wrapping_add(1))]);
        let [high_byte, low_byte] = word.saturating_add(response).to_be_bytes();

        if register == high {
            high_byte
        } else {
            low_byte
        }
    }

    /// Returns what the device adds to the output of a data register, in LSB of the
    /// configured range: the offset of its axis, plus the self-test response while the
    /// self-test of the axis is on. 0 for other registers.
    fn output_adjustment(&self, register: u8) -> i16 {
        let gyro = GyroConfig::from(self.register(GyroConfig::ADDRESS));
        let accel = AccelConfig::from(self.register(AccelConfig::ADDRESS));
        let ([ax, ay, az], [gx, gy, gz]) = self.self_test_response;
        let (self_test, response, offset_register) = match register {
            0x3B | 0x3C => (accel.xa_st(), ax, 0x06),
            0x3D | 0x3E => (accel.ya_st(), ay, 0x08),
            0x3F | 0x40 => (accel.za_st(), az, 0x0A),
            0x43 | 0x44 => (gyro.xg_st(), gx, 0x13),
            0x45 | 0x46 => (gyro.yg_st(), gy, 0x15),
            0x47 | 0x48 => (gyro.zg_st(), gz, 0x17),
            _ => return 0,
        };
        let offset = i32::from(i16::from_be_bytes([
            self.register(offset_register),
            self.register(offset_register.wrapping_add(1)),
        ]));
        let offset = if offset_register < 0x13 {
            // 2048 LSB/g in the register, 16384 LSB/g at ±2 g, halved per range step.
            (offset & !1)
                .saturating_mul(8)
                .checked_shr(u32::from(accel.afs_sel().into_bits()))
        } else {
            // 32.8 LSB/(°/s) in the register, 131 LSB/(°/s) at ±250 °/s, halved per step.
            offset
                .saturating_mul(1310)
                .checked_div(328)
                .and_then(|value| value.checked_shr(u32::from(gyro.fs_sel().into_bits())))
        };
        let response = if self_test {
            i32::from(response)
        } else {
            0_i32
        };
        let total = offset.unwrap_or(0_i32).saturating_add(response);

        i16::try_from(total.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).unwrap_or(0)
    }

    /// Writes a register over the bus: logs it, and resets the device on `DEVICE_RESET`.
    fn write_register(&mut self, register: u8, value: u8) {
        self.writes.push(Write {
            register,
            value,
            at_ns: self.now_ns,
        });

        if register == PwrMgmt1::ADDRESS && PwrMgmt1::from(value).device_reset() {
            self.reset_registers();
        } else if register == UserCtrl::ADDRESS {
            self.write_user_ctrl(UserCtrl::from(value));
        } else if register == MemRW::ADDRESS {
            let index = self.next_dmp_index();
            if let Some(byte) = self.dmp_memory.get_mut(index) {
                *byte = value;
            }
        } else {
            self.set_register(register, value);
        }
    }

    /// Writes `USER_CTRL`: `FIFO_RESET` empties the FIFO only while `FIFO_EN` is clear. The
    /// reset bits clear themselves.
    fn write_user_ctrl(&mut self, value: UserCtrl) {
        if value.fifo_reset() && !value.fifo_en() {
            self.fifo.clear();
        }

        let stored = value
            .with_fifo_reset(false)
            .with_i2c_mst_reset(false)
            .with_sig_cond_reset(false);
        self.set_register(UserCtrl::ADDRESS, stored.into());
    }

    /// Sets all registers to their reset values.
    fn reset_registers(&mut self) {
        // The factory self-test codes are programmed at the factory and survive the reset.
        let self_test_codes = FACTORY_REGISTERS.map(|register| self.register(register));
        self.registers = [0; 256];
        for (register, value) in FACTORY_REGISTERS.into_iter().zip(self_test_codes) {
            self.set_register(register, value);
        }

        self.fifo.clear();
        self.write_factory_accel_offsets();
        self.set_register(PwrMgmt1::ADDRESS, PwrMgmt1::new().into());
        self.set_register(WhoAmI::ADDRESS, MPU6050_WHO_AM_I);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that a burst write logs consecutive registers and a reset restores the defaults.
    #[test]
    fn burst_write_and_reset() {
        let mut model = Mpu6050Model::new();
        model.i2c_start(false);
        for byte in [0x19, 9, 0x03] {
            model.i2c_write(byte);
        }

        assert_eq!((model.register(0x19), model.register(0x1A)), (9, 0x03));

        model.i2c_start(false);
        model.i2c_write(PwrMgmt1::ADDRESS);
        model.i2c_write(0x80);

        assert_eq!(model.register(0x19), 0);
        assert!(model.is_sleeping());
        assert_eq!(model.writes().len(), 3);
    }

    /// Checks that `FIFO_RESET` empties the FIFO only while `FIFO_EN` is clear, and that the
    /// reset bit clears itself.
    #[test]
    fn fifo_reset_needs_a_stopped_fifo() {
        let mut model = Mpu6050Model::new();
        model.set_register(PwrMgmt1::ADDRESS, 0);
        model.set_register(FifoEn::ADDRESS, 0x08);
        model.write_register(UserCtrl::ADDRESS, 0x40);
        model.set_sample([1, 2, 3], 0, [0; 3]);

        model.write_register(UserCtrl::ADDRESS, 0x44);
        assert_eq!(model.fifo_len(), 6, "ignored while running");
        assert_eq!(model.register(UserCtrl::ADDRESS), 0x40);

        model.write_register(UserCtrl::ADDRESS, 0x04);
        assert_eq!(model.fifo_len(), 0);
    }

    /// Checks that a burst through `MEM_R_W` fills the selected bank, wraps within it, keeps
    /// the register pointer, and reads back.
    #[test]
    fn dmp_memory_bursts_stay_in_the_bank() {
        let mut model = Mpu6050Model::new();
        model.write_register(BankSel::ADDRESS, 2);
        model.write_register(MemStartAddr::ADDRESS, 0xFF);
        model.pointer = MemRW::ADDRESS;
        for value in [0xA1, 0xA2] {
            model.write_next(value);
        }

        assert_eq!(model.pointer, MemRW::ADDRESS);
        assert_eq!(model.dmp_memory().get(0x2FF), Some(&0xA1));
        assert_eq!(
            model.dmp_memory().get(0x200),
            Some(&0xA2),
            "wraps within the bank"
        );

        model.write_register(MemStartAddr::ADDRESS, 0xFF);
        model.pointer = MemRW::ADDRESS;
        assert_eq!([model.read_next(), model.read_next()], [0xA1, 0xA2]);
    }

    /// Checks that samples need an awake device and that reading `INT_STATUS` clears it.
    #[test]
    fn samples_set_data_ready_until_read() {
        let mut model = Mpu6050Model::new();
        model.set_sample([1, 2, 3], 4, [5, 6, 7]);
        assert_eq!(model.register(IntStatus::ADDRESS), 0);

        model.set_register(PwrMgmt1::ADDRESS, 0);
        model.set_sample([1, 2, 3], 4, [5, 6, -1]);
        model.i2c_start(false);
        model.i2c_write(IntStatus::ADDRESS);
        model.i2c_start(true);

        assert_eq!(model.i2c_read(), 0x01);
        assert_eq!(model.i2c_read(), 0x00);
        assert_eq!(model.register(0x48), 0xFF);
        assert_eq!(model.register(IntStatus::ADDRESS), 0);
    }
}
