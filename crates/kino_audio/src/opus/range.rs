//! Reads numbers that take less room the more likely they are (RFC 6716, section 4.1).

/// The highest number of the range, and the lowest one it may have before more bytes come.
const TOP: u32 = 1 << 31;
const LOW: u32 = 1 << 23;

/// Reads a frame from its beginning, and single bits from its end.
pub struct Range<'a> {
    bytes: &'a [u8],
    at: usize,
    /// How large the range is that is left, and how far the frame is from its top.
    pub size: u32,
    is: u32,
    /// The byte that was read last. One of its bits is not used yet.
    last: u32,
    /// How many bytes were read from the end, and the bits of these that nobody took yet.
    back: usize,
    held: u32,
    count: u32,
    /// How many bits were taken altogether.
    total: u32,
}

impl<'a> Range<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        let mut is = Self {
            bytes,
            at: 0,
            size: 128,
            is: 0,
            last: 0,
            back: 0,
            held: 0,
            count: 0,
            total: 9,
        };
        is.last = is.byte();
        is.is = 127 - (is.last >> 1);
        is.fill();
        is
    }

    fn byte(&mut self) -> u32 {
        let byte = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        u32::from(byte)
    }

    fn fill(&mut self) {
        while self.size <= LOW {
            self.total += 8;
            self.size <<= 8;
            let before = self.last;
            self.last = self.byte();
            let next = ((before << 8 | self.last) >> 1) & 0xff;
            self.is = ((self.is << 8) + (0xff - next)) & (TOP - 1);
        }
    }

    /// How many bits the frame has.
    pub fn bits(&self) -> i32 {
        self.bytes.len() as i32 * 8
    }

    /// How many of them are used, rounded up.
    pub fn used(&self) -> i32 {
        (self.total - self.size.ilog2() - 1) as i32
    }

    /// The same eight times as exactly.
    pub fn used_finely(&self) -> i32 {
        let bits = self.size.ilog2() + 1;
        let mut lead = self.size >> (bits - 16);
        let mut log = bits;
        for _ in 0..3 {
            lead = (lead * lead) >> 15;
            let more = lead >> 16;
            log = log << 1 | more;
            lead >>= more;
        }
        (self.total * 8 - log) as i32
    }

    /// Says that all is used.
    pub fn use_all(&mut self) {
        self.total = self.total.wrapping_add_signed(self.bits() - self.used());
    }

    /// Leaves out so many bytes at the end, and returns them.
    pub fn cut(&mut self, bytes: usize) -> &'a [u8] {
        let (first, rest) = self.bytes.split_at(self.bytes.len().saturating_sub(bytes));
        self.bytes = first;
        rest
    }

    /// A number below `of`. Afterwards [`Self::take`] has to say how likely it was.
    pub fn look(&self, of: u32) -> u32 {
        of - (self.is / (self.size / of) + 1).min(of)
    }

    /// Goes on after a number that has the places from `from` to `to` among `of`.
    pub fn take(&mut self, from: u32, to: u32, of: u32) {
        let each = self.size / of;
        let above = each * (of - to);
        self.is = self.is.wrapping_sub(above);
        self.size = if from > 0 {
            each * (to - from)
        } else {
            self.size - above
        };
        self.fill();
    }

    /// Whether something happens that does once in 2 to the power of `rare`.
    pub fn is(&mut self, rare: u32) -> bool {
        let part = self.size >> rare;
        let is = self.is < part;
        if is {
            self.size = part;
        } else {
            self.is -= part;
            self.size -= part;
        }
        self.fill();
        is
    }

    /// One of several things, by how likely it is out of 2 to the power of `bits` that a later one
    /// comes. The last one has a 0.
    pub fn one(&mut self, later: &[u8], bits: u32) -> usize {
        let each = self.size >> bits;
        let mut before = self.size;
        for (i, later) in later.iter().enumerate() {
            let part = each * u32::from(*later);
            if self.is >= part {
                self.is -= part;
                self.size = before - part;
                self.fill();
                return i;
            }
            before = part;
        }
        0
    }

    /// The same out of 256, as all voices are written.
    pub fn of(&mut self, later: &[u8]) -> i32 {
        self.one(later, 8) as i32
    }

    /// A number below `of` when all are as likely.
    pub fn even(&mut self, of: u32) -> u32 {
        let most = of - 1;
        let bits = u32::BITS - most.leading_zeros();
        let Some(low) = bits.checked_sub(8).filter(|low| *low > 0) else {
            let is = self.look(of);
            self.take(is, is + 1, of);
            return is;
        };
        let high = (most >> low) + 1;
        let is = self.look(high);
        self.take(is, is + 1, high);
        (is << low | self.plain(low)).min(most)
    }

    /// So many bits from the end, at most 25.
    pub fn plain(&mut self, bits: u32) -> u32 {
        while self.count < bits {
            self.back += 1;
            let at = self.bytes.len().checked_sub(self.back);
            let byte = at.map_or(0, |at| self.bytes[at]);
            self.held |= u32::from(byte) << self.count;
            self.count += 8;
        }
        let is = self.held & ((1 << bits) - 1);
        self.held >>= bits;
        self.count -= bits;
        self.total += bits;
        is
    }
}
