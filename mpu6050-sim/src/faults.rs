//! Faults that the model injects on request: NACKs and corrupted read bytes.

/// The faults that are armed in a model.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub(crate) struct Faults {
    /// Start conditions that the model still acknowledges before it NACKs every start.
    /// `None` disarms the fault.
    nack_after: Option<u32>,
    /// Read bytes that pass unchanged before one byte changes: XOR with the mask. `None`
    /// disarms the fault.
    corrupt_read: Option<(u32, u8)>,
}

impl Faults {
    /// Arms a NACK of every start condition after `starts` acknowledged ones.
    pub(crate) fn nack_after(&mut self, starts: u32) {
        self.nack_after = Some(starts);
    }

    /// Arms the corruption of one read byte: `after` bytes pass, the next one changes:
    /// XOR with `mask`.
    pub(crate) fn corrupt_read(&mut self, after: u32, mask: u8) {
        self.corrupt_read = Some((after, mask));
    }

    /// Counts a start condition and tells whether the model must NACK it.
    pub(crate) fn nacks_start(&mut self) -> bool {
        match self.nack_after {
            Some(0) => true,
            Some(remaining) => {
                self.nack_after = Some(remaining.saturating_sub(1));
                false
            }
            None => false,
        }
    }

    /// Counts a read byte and returns it, corrupted if it is the armed one.
    pub(crate) fn pass_read(&mut self, value: u8) -> u8 {
        match self.corrupt_read {
            Some((0, mask)) => {
                self.corrupt_read = None;
                value ^ mask
            }
            Some((remaining, mask)) => {
                self.corrupt_read = Some((remaining.saturating_sub(1), mask));
                value
            }
            None => value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that the NACK fault passes the given number of starts, then holds.
    #[test]
    fn nack_after_counts_starts() {
        let mut faults = Faults::default();
        faults.nack_after(2);

        let starts: Vec<bool> = (0_u8..4).map(|_| faults.nacks_start()).collect();

        assert_eq!(starts, [false, false, true, true]);
    }

    /// Checks that the corruption hits exactly one byte.
    #[test]
    fn corrupt_read_hits_one_byte() {
        let mut faults = Faults::default();
        faults.corrupt_read(1, 0xFF);

        let bytes: Vec<u8> = (0_u8..3).map(|_| faults.pass_read(0x0F)).collect();

        assert_eq!(bytes, [0x0F, 0xF0, 0x0F]);
    }
}
