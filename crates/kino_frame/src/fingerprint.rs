use std::fmt::{Result, Write};

use crate::Moment;

/// FNV-1a over 64 bits.
struct Sum(u64);

impl Write for Sum {
    fn write_str(&mut self, text: &str) -> Result {
        for byte in text.bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        Ok(())
    }
}

impl Moment {
    /// One number for all of it and the size of the picture. As long as it is the same, the
    /// picture is too, whatever happened to the project.
    #[must_use]
    pub fn fingerprint(&self, size: [u32; 2]) -> u64 {
        let mut sum = Sum(0xcbf2_9ce4_8422_2325);
        // Written out, no field can be forgotten, and two numbers never look the same.
        _ = write!(sum, "{size:?} {self:?}");
        sum.0
    }
}
