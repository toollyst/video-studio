//! Reads bits the lowest one of each byte first, and the codes of Vorbis out of them.

/// Reads bits, the lowest one of each byte first.
pub struct LowBits<'a> {
    bytes: &'a [u8],
    /// The next byte that is not in `held` yet.
    at: usize,
    held: u64,
    count: u32,
}

impl<'a> LowBits<'a> {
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
            self.held |= u64::from(*byte) << self.count;
            self.count += 8;
            self.at += 1;
        }
    }

    /// Up to 56 of them.
    pub fn take(&mut self, bits: u32) -> Option<u64> {
        if self.count < bits {
            self.fill();
        }
        if self.count < bits {
            return None;
        }
        let is = self.held & ((1 << bits) - 1);
        self.held >>= bits;
        self.count -= bits;
        Some(is)
    }
}

/// So many bits are looked at first.
const FIRST: u32 = 9;

/// Codes for the numbers from 0 on, and what each of these stands for.
pub struct Book {
    /// How many values belong to one of them.
    pub many: usize,
    /// For the first bits that come, the last one first: the number and how long its code is, or
    /// 0 when it is longer than that.
    short: Vec<(u32, u8)>,
    /// All codes from the lowest one on, each from the highest bit of 32 on.
    codes: Vec<(u32, u8, u32)>,
    values: Vec<f32>,
}

/// 21 bits, how often that is doubled or halved, and on which side of 0 it is.
fn float(is: u64) -> f64 {
    let far = (is & 0x1f_ffff) as f64;
    let times = kino_math::pow(2.0, (is >> 21 & 0x3ff) as f64 - 788.0);
    if is >> 31 == 1 {
        -far * times
    } else {
        far * times
    }
}

impl Book {
    /// Reads one. `None` when it is damaged, or when it has more than are `left`.
    pub fn read(from: &mut LowBits, left: &mut usize) -> Option<Self> {
        from.take(24).filter(|is| *is == 0x56_4342)?;
        let many = from.take(16)? as usize;
        let entries = from.take(24)? as usize;
        *left = left.checked_sub(entries * many.max(1))?;
        let mut lens = Vec::new();
        if from.take(1)? == 1 {
            // As many codes with one length as it says, then those that are one longer.
            let mut len = from.take(5)? as u8 + 1;
            while lens.len() < entries {
                let left = entries - lens.len();
                let next = from.take(usize::BITS - left.leading_zeros())? as usize;
                if next > left || len > 32 {
                    return None;
                }
                lens.resize(lens.len() + next, len);
                len += 1;
            }
        } else {
            let is_seldom = from.take(1)? == 1;
            for _ in 0..entries {
                let is_there = !is_seldom || from.take(1)? == 1;
                lens.push(if is_there { from.take(5)? as u8 + 1 } else { 0 });
            }
        }
        let values = Self::values_of(from, many, entries)?;
        let codes = codes(&lens)?;
        let mut short = vec![(0, 0); 1 << FIRST];
        for (code, len, is) in &codes {
            let len32 = u32::from(*len);
            if len32 > FIRST {
                continue;
            }
            let first = code.reverse_bits() as usize;
            for to in short[first..].iter_mut().step_by(1 << len32) {
                *to = (*is, *len);
            }
        }
        Some(Self {
            many,
            short,
            codes,
            values,
        })
    }

    fn values_of(from: &mut LowBits, many: usize, entries: usize) -> Option<Vec<f32>> {
        let kind = from.take(4)?;
        if kind == 0 {
            return Some(Vec::new());
        }
        let [least, step] = [float(from.take(32)?), float(from.take(32)?)];
        let bits = from.take(4)? as u32 + 1;
        let adds = from.take(1)? == 1;
        let all = entries * many;
        let count = match kind {
            1 => roots(entries, many),
            2 => all,
            _ => return None,
        };
        let mut said = Vec::new();
        for _ in 0..count {
            said.push(from.take(bits)? as f64);
        }
        if count == 0 {
            return Some(Vec::new());
        }
        let mut values = Vec::with_capacity(all);
        for entry in 0..entries {
            let (mut last, mut left) = (0.0, entry);
            for i in 0..many {
                let which = if kind == 1 {
                    let is = left % count;
                    left /= count;
                    is
                } else {
                    entry * many + i
                };
                let is = said[which] * step + least + last;
                if adds {
                    last = is;
                }
                values.push(is as f32);
            }
        }
        Some(values)
    }

    /// Whether its numbers stand for something.
    pub fn has_values(&self) -> bool {
        !self.values.is_empty()
    }

    /// The number whose code comes next.
    pub fn next(&self, from: &mut LowBits) -> Option<usize> {
        if from.count < 32 {
            from.fill();
        }
        let first = from.held as u32 & ((1 << FIRST) - 1);
        let (is, len) = self.short[first as usize];
        let (is, len) = if len > 0 {
            (is, len)
        } else {
            let next = (from.held as u32).reverse_bits();
            let after = self.codes.partition_point(|(code, ..)| *code <= next);
            let (code, len, is) = self.codes[after.checked_sub(1)?];
            // Some codes can belong to nothing.
            let own =
                next.checked_shr(32 - u32::from(len)) == code.checked_shr(32 - u32::from(len));
            own.then_some((is, len))?
        };
        from.take(u32::from(len))?;
        Some(is as usize)
    }

    /// The values whose code comes next.
    pub fn values(&self, from: &mut LowBits) -> Option<&[f32]> {
        let is = self.next(from)?;
        self.values.get(is * self.many..(is + 1) * self.many)
    }
}

/// The largest number that is not more than `all` when it is multiplied by itself so many times.
fn roots(all: usize, many: usize) -> usize {
    let fits = |is: usize| {
        let power = u32::try_from(many)
            .ok()
            .and_then(|many| is.checked_pow(many));
        power.is_some_and(|power| power <= all)
    };
    if many == 0 {
        return 0;
    }
    (1..).take_while(|is| fits(*is)).last().unwrap_or(0)
}

/// Gives every number that has a length the lowest code that is still free. `None` when there are
/// more than there can be.
fn codes(lens: &[u8]) -> Option<Vec<(u32, u8, u32)>> {
    // The next free code of each length, from the highest bit of 32 on, once there is one.
    let mut free = [None; 33];
    let mut all = Vec::new();
    for (is, len) in (0..).zip(lens) {
        let len = usize::from(*len);
        if len == 0 {
            continue;
        }
        if all.is_empty() {
            all.push((0, len as u8, is));
            for (n, free) in free.iter_mut().enumerate().take(len + 1).skip(1) {
                *free = Some(1_u32 << (32 - n));
            }
            continue;
        }
        // The longest free one that is short enough. What is left of it is free too.
        let from = (1..=len).rev().find(|n| free[*n].is_some())?;
        let code = free[from].take()?;
        for (n, free) in free.iter_mut().enumerate().take(len + 1).skip(from + 1) {
            *free = Some(code + (1 << (32 - n)));
        }
        all.push((code, len as u8, is));
    }
    kino_math::sort_by(&mut all, |a, b| a.0.cmp(&b.0));
    Some(all)
}
