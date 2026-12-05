//! The FIFO buffer of the model.

use std::collections::VecDeque;

/// Capacity of the FIFO, in bytes.
pub(crate) const FIFO_SIZE: usize = 1024;

/// The FIFO: a byte queue that drops its oldest bytes when it is full.
#[derive(Debug, Default, Clone)]
pub(crate) struct Fifo {
    /// The queued bytes, oldest first. Never longer than [`FIFO_SIZE`].
    bytes: VecDeque<u8>,
    /// The byte count that the last read of `FIFO_COUNT_H` latched for `FIFO_COUNT_L`.
    count_latch: u16,
    /// The last byte that left the FIFO. A read from an empty FIFO returns it again.
    last: u8,
}

impl Fifo {
    /// Appends bytes. Drops the oldest bytes beyond [`FIFO_SIZE`] and returns `true` if it
    /// had to.
    pub(crate) fn push(&mut self, bytes: impl IntoIterator<Item = u8>) -> bool {
        let mut overflowed = false;
        for byte in bytes {
            if self.bytes.len() == FIFO_SIZE {
                self.bytes.pop_front();
                overflowed = true;
            }

            self.bytes.push_back(byte);
        }

        overflowed
    }

    /// Removes and returns the oldest byte, or the last byte again if the FIFO is empty.
    pub(crate) fn pop(&mut self) -> u8 {
        if let Some(byte) = self.bytes.pop_front() {
            self.last = byte;
        }

        self.last
    }

    /// Returns the number of queued bytes.
    pub(crate) fn len(&self) -> u16 {
        // The queue never holds more than 1024 bytes.
        u16::try_from(self.bytes.len()).unwrap_or(u16::MAX)
    }

    /// Reads `FIFO_COUNT_H`: latches the count and returns its high byte.
    pub(crate) fn read_count_high(&mut self) -> u8 {
        self.count_latch = self.len();
        let [high, _] = self.count_latch.to_be_bytes();

        high
    }

    /// Reads `FIFO_COUNT_L`: the low byte of the count that `FIFO_COUNT_H` latched.
    pub(crate) fn read_count_low(&self) -> u8 {
        let [_, low] = self.count_latch.to_be_bytes();

        low
    }

    /// Empties the FIFO.
    pub(crate) fn clear(&mut self) {
        self.bytes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that a full FIFO drops its oldest bytes and reports the overflow.
    #[test]
    fn overflow_drops_the_oldest_bytes() {
        let mut fifo = Fifo::default();
        assert!(!fifo.push((0..=u8::MAX).cycle().take(FIFO_SIZE)));

        assert!(fifo.push([0xAA, 0xBB]));
        assert_eq!(fifo.len(), 1024);
        assert_eq!((fifo.pop(), fifo.pop()), (2, 3));
    }

    /// Checks that the low count byte is the one that the high byte read latched.
    #[test]
    fn count_low_byte_is_latched_by_the_high_byte() {
        let mut fifo = Fifo::default();
        fifo.push([0; 300]);

        assert_eq!(fifo.read_count_low(), 0, "stale before the high byte read");
        assert_eq!(
            (fifo.read_count_high(), fifo.read_count_low()),
            (0x01, 0x2C)
        );
    }

    /// Checks that an empty FIFO repeats its last byte.
    #[test]
    fn empty_fifo_repeats_the_last_byte() {
        let mut fifo = Fifo::default();
        fifo.push([7]);

        assert_eq!((fifo.pop(), fifo.pop()), (7, 7));
    }
}
