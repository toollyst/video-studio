//! Reads single bits out of bytes.

use crate::codes::Codes;

/// Reads bits, the highest one of each byte first.
pub struct Bits<'a> {
    bytes: &'a [u8],
    /// The next byte that is not in `held` yet.
    at: usize,
    /// The next bits, from the highest one on.
    held: u64,
    count: u32,
}

impl<'a> Bits<'a> {
    /// Reads these bytes from the first one on.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            held: 0,
            count: 0,
        }
    }

    fn fill(&mut self) {
        while self.count <= 56 {
            let Some(byte) = self.bytes.get(self.at) else {
                return;
            };
            self.held |= u64::from(*byte) << (56 - self.count);
            self.count += 8;
            self.at += 1;
        }
    }

    /// Up to 56 of them.
    pub fn take(&mut self, bits: u32) -> Option<u64> {
        if bits == 0 {
            return Some(0);
        }
        if self.count < bits {
            self.fill();
        }
        if self.count < bits {
            return None;
        }
        let is = self.held >> (64 - bits);
        self.held = self.held.checked_shl(bits).unwrap_or(0);
        self.count -= bits;
        Some(is)
    }

    /// The same for a number that can be below 0.
    pub fn signed(&mut self, bits: u32) -> Option<i64> {
        let away = 64 - bits;
        Some((self.take(bits)? << away) as i64 >> away)
    }

    /// How many are 0 before the next one that is not, which is taken too.
    pub fn zeros(&mut self) -> Option<u32> {
        let mut all = 0;
        loop {
            if self.count == 0 {
                self.fill();
            }
            if self.count == 0 {
                return None;
            }
            let many = self.held.leading_zeros().min(self.count);
            all += many;
            let is_there = many < self.count;
            self.take(if is_there { many + 1 } else { many })?;
            if is_there {
                return Some(all);
            }
        }
    }

    /// Leaves out so many of them.
    pub fn skip(&mut self, bits: u64) -> Option<()> {
        for _ in 0..bits / 32 {
            self.take(32)?;
        }
        self.take((bits % 32) as u32).map(drop)
    }

    /// Leaves out what is left of a byte.
    pub fn align(&mut self) {
        self.take(self.count % 8);
    }

    /// The number whose code comes next.
    pub fn code(&mut self, codes: &Codes) -> Option<usize> {
        self.fill();
        let (mut first, mut index) = (0, 0);
        for (bits, many) in (1..).zip(codes.many) {
            // Codes of one length follow each other, and none is the beginning of a longer one.
            let after = (self.held >> (64 - bits)) - first;
            if after < u64::from(*many) {
                self.take(bits)?;
                let is = codes.order.get(index + after as usize);
                return is.map(|is| usize::from(*is));
            }
            index += usize::from(*many);
            first = (first + u64::from(*many)) << 1;
        }
        None
    }

    /// How many bytes were begun.
    pub fn whole_bytes(&self) -> usize {
        self.at - (self.count / 8) as usize
    }
}

/// Puts bits together, the highest one of each byte first.
#[derive(Default)]
pub struct ToBits {
    pub bytes: Vec<u8>,
    held: u64,
    count: u32,
}

impl ToBits {
    /// Adds up to 32 bits.
    pub fn put(&mut self, is: u32, bits: u32) {
        self.held = self.held << bits | u64::from(is);
        self.count += bits;
        while self.count >= 8 {
            self.count -= 8;
            self.bytes.push((self.held >> self.count) as u8);
        }
    }

    /// The last byte ends with zeros.
    pub fn finish(mut self) -> Vec<u8> {
        self.put(0, (8 - self.count % 8) % 8);
        self.bytes
    }
}
