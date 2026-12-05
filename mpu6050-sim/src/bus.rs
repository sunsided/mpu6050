//! [`fake_bus`] adapters for the [`Mpu6050Model`].

use crate::Mpu6050Model;
use core::cell::RefCell;
use fake_bus::{Clock, I2cTarget, SpiTarget};

/// A fake I²C bus with one MPU-6050 model on it. Blocking and async.
pub type FakeI2c<'a> = fake_bus::FakeI2c<&'a RefCell<Mpu6050Model>>;

/// A fake SPI bus device with one MPU-6000 model behind its chip select. Blocking and async.
pub type FakeSpi<'a> = fake_bus::FakeSpi<'a, Mpu6050Model>;

/// A delay provider that advances the time of an [`Mpu6050Model`] instead of waiting.
/// Blocking and async.
pub type FakeDelay<'a> = fake_bus::FakeDelay<'a, Mpu6050Model>;

impl I2cTarget for Mpu6050Model {
    fn address(&self) -> u8 {
        Mpu6050Model::address(self)
    }

    fn start(&mut self, is_read: bool) -> bool {
        self.i2c_start(is_read)
    }

    fn write(&mut self, byte: u8) -> bool {
        self.i2c_write(byte)
    }

    fn read(&mut self) -> u8 {
        self.i2c_read()
    }
}

impl SpiTarget for Mpu6050Model {
    fn select(&mut self) {
        self.spi_select();
    }

    fn transfer(&mut self, mosi: u8) -> u8 {
        self.spi_transfer(mosi)
    }
}

impl Clock for Mpu6050Model {
    fn advance_ns(&mut self, ns: u64) {
        Mpu6050Model::advance_ns(self, ns);
    }
}
