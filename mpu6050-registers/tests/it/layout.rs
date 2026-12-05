//! Checks register fields against the bit positions in the MPU-6000/MPU-6050 register map.

use mpu6050_registers::*;

/// Checks the bring-up values of the common configuration.
#[test]
fn configuration_values() {
    assert_eq!(
        u8::from(Config::new().with_dlpf_cfg(DlpfConfig::Hz44)),
        0x03
    );
    assert_eq!(
        u8::from(Config::new().with_ext_sync_set(ExtSync::AccelZoutL)),
        0x38
    );
    assert_eq!(
        u8::from(GyroConfig::new().with_fs_sel(GyroFullScale::Dps2000)),
        0x18
    );
    assert_eq!(
        u8::from(AccelConfig::new().with_afs_sel(AccelFullScale::G16)),
        0x18
    );
    assert_eq!(u8::from(GyroConfig::new().with_xg_st(true)), 0x80);
    assert_eq!(u8::from(AccelConfig::new().with_za_st(true)), 0x20);
}

/// Checks the power management bits and the reset values.
#[test]
fn power_management() {
    assert_eq!(u8::from(PwrMgmt1::new()), 0x40);
    assert_eq!(u8::from(PwrMgmt1::new().with_device_reset(true)), 0xC0);
    let wake = PwrMgmt1::new()
        .with_sleep(false)
        .with_clksel(ClockSource::PllGyroX);
    assert_eq!(u8::from(wake), 0x01);
    assert_eq!(
        u8::from(PwrMgmt1::new().with_sleep(false).with_temp_dis(true)),
        0x08
    );
    assert_eq!(
        u8::from(PwrMgmt2::new().with_lp_wake_ctrl(WakeFrequency::Hz40)),
        0xC0
    );
    assert_eq!(u8::from(PwrMgmt2::new().with_stby_xa(true)), 0x20);
}

/// Checks the interrupt pin, enable and status bits.
#[test]
fn interrupts() {
    let pin = IntPinCfg::new().with_int_rd_clear(true);
    assert_eq!(u8::from(pin), 0x10);
    assert_eq!(u8::from(pin.with_i2c_bypass_en(true)), 0x12);
    assert_eq!(
        u8::from(
            IntPinCfg::new()
                .with_int_level(true)
                .with_latch_int_en(true)
        ),
        0xA0
    );
    assert_eq!(u8::from(IntEnable::new().with_data_rdy_en(true)), 0x01);
    assert_eq!(u8::from(IntEnable::new().with_mot_en(true)), 0x40);
    assert!(IntStatus::from(0x01).data_rdy_int());
    assert!(IntStatus::from(0x10).fifo_oflow_int());
}

/// Checks the auxiliary I²C master and FIFO bits.
#[test]
fn i2c_master_and_fifo() {
    assert_eq!(
        u8::from(I2cSlv0Addr::new().with_address(0x1E).with_read(true)),
        0x9E
    );
    assert_eq!(
        u8::from(I2cSlv2Ctrl::new().with_en(true).with_length(6)),
        0x86
    );
    assert_eq!(
        u8::from(I2cSlv4Ctrl::new().with_int_en(true).with_i2c_mst_dly(31)),
        0x5F
    );
    assert_eq!(
        u8::from(I2cMstCtrl::new().with_i2c_mst_clk(I2cMasterClock::KHz400)),
        0x0D
    );
    assert_eq!(u8::from(FifoEn::new().with_temp_fifo_en(true)), 0x80);
    assert_eq!(
        u8::from(UserCtrl::new().with_fifo_en(true).with_i2c_mst_en(true)),
        0x60
    );
    assert!(I2cMstStatus::from(0x80).pass_through());
}

/// Checks register addresses at the ends and edges of the map.
#[test]
fn addresses() {
    assert_eq!(XaOffsH::ADDRESS, 0x06);
    assert_eq!(ZaOffsLTc::ADDRESS, 0x0B);
    assert_eq!(XgOffsUsrH::ADDRESS, 0x13);
    assert_eq!(ZgOffsUsrL::ADDRESS, 0x18);
    assert_eq!(SelfTestX::ADDRESS, 0x0D);
    assert_eq!(SmplrtDiv::ADDRESS, 0x19);
    assert_eq!(AccelXoutH::ADDRESS, 0x3B);
    assert_eq!(GyroZoutL::ADDRESS, 0x48);
    assert_eq!(ExtSensData23::ADDRESS, 0x60);
    assert_eq!(I2cSlv3Ctrl::ADDRESS, 0x30);
    assert_eq!(I2cSlv3Do::ADDRESS, 0x66);
    assert_eq!(PwrMgmt2::ADDRESS, 0x6C);
    assert_eq!(FifoRW::ADDRESS, 0x74);
    assert_eq!(WhoAmI::ADDRESS, 0x75);
}

/// Checks that the `hardware-registers` address matches the crate's own address.
#[test]
fn hardware_register_addresses() {
    assert_eq!(
        *<WhoAmI as hardware_registers::Register<_, _>>::REGISTER_ADDRESS,
        WhoAmI::ADDRESS
    );
    assert_eq!(
        *<PwrMgmt1 as hardware_registers::Register<_, _>>::REGISTER_ADDRESS,
        PwrMgmt1::ADDRESS
    );
    assert_eq!(
        *<FifoRW as hardware_registers::Register<_, _>>::REGISTER_ADDRESS,
        FifoRW::ADDRESS
    );
}

/// Checks that reserved codes survive a round trip.
#[test]
fn reserved_codes_round_trip() {
    assert_eq!(DlpfConfig::from_bits(7), DlpfConfig::Reserved(7));
    assert_eq!(u8::from(Config::from(0x07)), 0x07);
    assert_eq!(ClockSource::from_bits(6).into_bits(), 6);
    assert_eq!(DlpfConfig::Hz260.gyro_rate_hz(), 8_000);
    assert_eq!(DlpfConfig::Hz44.gyro_rate_hz(), 1_000);
}

/// Checks the DMP registers and bits, which the register map leaves out, against the
/// InvenSense Motion Driver.
#[test]
fn dmp_registers() {
    assert_eq!(BankSel::ADDRESS, 0x6D);
    assert_eq!(MemStartAddr::ADDRESS, 0x6E);
    assert_eq!(MemRW::ADDRESS, 0x6F);
    assert_eq!(PrgmStartH::ADDRESS, 0x70);
    assert_eq!(PrgmStartL::ADDRESS, 0x71);
    let bank = BankSel::new().with_mem_sel(11).with_prftch_en(true);
    assert_eq!(u8::from(bank), 0x4B);
    assert_eq!(u8::from(UserCtrl::new().with_dmp_en(true)), 0x80);
    assert_eq!(u8::from(UserCtrl::new().with_dmp_reset(true)), 0x08);
    assert_eq!(u8::from(IntEnable::new().with_dmp_int_en(true)), 0x02);
    assert_eq!(u8::from(IntStatus::new().with_dmp_int(true)), 0x02);
}
