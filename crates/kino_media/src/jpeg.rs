//! Writes a picture as JPEG, row by row from the top, as ITU-T T.81 (1992) says it: eight rows at
//! a time, every color at every point, with the codes of its annex K.

use std::io::Write;

/// Where each of the 64 numbers of a block goes that come in rows.
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Into how large steps each number is divided at a quality of 50: for the light, and for the
/// colors (tables K.1 and K.2).
const STEPS: [[u8; 64]; 2] = [
    [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69,
        56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81,
        104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ],
    [
        17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99,
        99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    ],
];

/// How many codes of each length there are, and what they stand for (tables K.3 to K.6).
type Codes = ([u8; 16], &'static [u8]);

const MEANS: [Codes; 2] = [
    (
        [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    ),
    (
        [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    ),
];

const OTHERS: [Codes; 2] = [
    (
        [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
        &[
            0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51,
            0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1,
            0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18,
            0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
            0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57,
            0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75,
            0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92,
            0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
            0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
            0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8,
            0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2,
            0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
        ],
    ),
    (
        [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
        &[
            0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07,
            0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09,
            0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25,
            0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38,
            0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56,
            0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74,
            0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
            0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
            0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba,
            0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6,
            0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2,
            0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
        ],
    ),
];

/// The code of everything that has one, and how many bits that is.
fn codes((lengths, values): Codes) -> [(u16, u8); 256] {
    let mut all = [(0, 0); 256];
    let (mut code, mut values) = (0_u16, values.iter());
    for (length, count) in (1..).zip(lengths) {
        for value in values.by_ref().take(usize::from(count)) {
            all[usize::from(*value)] = (code, length);
            code += 1;
        }
        code <<= 1;
    }
    all
}

/// The cosines of `n` times a sixteenth of a turn by half, each times what makes it a part of the
/// whole.
const WAVES: [[f32; 4]; 4] = [
    [0.490_392_64, 0.415_734_8, 0.277_785_12, 0.097_545_16],
    [0.415_734_8, -0.097_545_16, -0.490_392_64, -0.277_785_12],
    [0.277_785_12, -0.490_392_64, 0.097_545_16, 0.415_734_8],
    [0.097_545_16, -0.277_785_12, 0.415_734_8, -0.490_392_64],
];
const HALF: f32 = 0.353_553_39;
const WIDE: f32 = 0.461_939_77;
const SLIM: f32 = 0.191_341_72;

/// How much of each of eight waves is in eight numbers.
fn waves(x: [f32; 8]) -> [f32; 8] {
    let sum = [x[0] + x[7], x[1] + x[6], x[2] + x[5], x[3] + x[4]];
    let less = [x[0] - x[7], x[1] - x[6], x[2] - x[5], x[3] - x[4]];
    let (a, b) = (sum[0] + sum[3], sum[1] + sum[2]);
    let (c, d) = (sum[0] - sum[3], sum[1] - sum[2]);
    let odd = WAVES.map(|is| is[0] * less[0] + is[1] * less[1] + is[2] * less[2] + is[3] * less[3]);
    [
        (a + b) * HALF,
        odd[0],
        c * WIDE + d * SLIM,
        odd[1],
        (a - b) * HALF,
        odd[2],
        c * SLIM - d * WIDE,
        odd[3],
    ]
}

/// A JPEG on its way into a file.
pub(crate) struct JpegWriter<W> {
    to: W,
    width: usize,
    /// The rows of which not eight are there yet: brightness, and how blue and how red it is.
    rows: [Vec<f32>; 3],
    /// How many rows that are, and how many are still to come.
    count: usize,
    left: u32,
    /// One over the steps, for the light and for the colors, as they lie in a block.
    steps: [[f32; 64]; 2],
    means: [[(u16, u8); 256]; 2],
    others: [[(u16, u8); 256]; 2],
    /// The mean of the last block of each.
    before: [i32; 3],
    /// Bits that do not fill a byte yet.
    bits: u64,
    many: u32,
    bytes: Vec<u8>,
}

impl<W: Write> JpegWriter<W> {
    /// One of this size. The quality goes from 1 to 100.
    pub(crate) fn new(to: W, width: u32, height: u32, quality: u32) -> Result<Self, String> {
        let side = |side: u32| u16::try_from(side).ok().filter(|side| *side > 0);
        let (Some(wide), Some(high)) = (side(width), side(height)) else {
            return Err(format!(
                "a JPEG has up to 65535 points on a side, and not {width} x {height}"
            ));
        };
        let quality = quality.clamp(1, 100);
        let scale = match quality {
            ..50 => 5000 / quality,
            _ => 200 - 2 * quality,
        };
        let steps =
            STEPS.map(|all| all.map(|x| ((u32::from(x) * scale + 50) / 100).clamp(1, 255) as u8));
        let mut is = Self {
            to,
            width: width as usize,
            rows: Default::default(),
            count: 0,
            left: height,
            steps: steps.map(|all| all.map(|x| 1.0 / f32::from(x))),
            means: MEANS.map(codes),
            others: OTHERS.map(codes),
            before: [0; 3],
            bits: 0,
            many: 0,
            bytes: Vec::new(),
        };
        is.head([high, wide], &steps);
        is.flush()?;
        Ok(is)
    }

    fn part(&mut self, marker: u8, inside: &[u8]) {
        self.bytes.extend([0xff, marker]);
        let length = inside.len() as u16 + 2;
        self.bytes.extend(length.to_be_bytes());
        self.bytes.extend(inside);
    }

    fn head(&mut self, [high, wide]: [u16; 2], steps: &[[u8; 64]; 2]) {
        self.bytes.extend([0xff, 0xd8]);
        // That it is a JFIF, which has the colors that are made below, and points as wide as high.
        self.part(0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        for (n, steps) in (0..).zip(steps) {
            let mut inside = vec![n];
            inside.extend(ZIGZAG.map(|at| steps[usize::from(at)]));
            self.part(0xdb, &inside);
        }
        let mut frame = vec![8];
        frame.extend([high, wide].map(u16::to_be_bytes).as_flattened());
        frame.extend([3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]);
        self.part(0xc0, &frame);
        for (kind, all) in [(0, MEANS), (0x10, OTHERS)] {
            for (n, (lengths, values)) in (0..).zip(all) {
                let inside = [&[kind | n], &lengths[..], values].concat();
                self.part(0xc4, &inside);
            }
        }
        self.part(0xda, &[3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
    }

    fn flush(&mut self) -> Result<(), String> {
        let done = self.to.write_all(&self.bytes);
        self.bytes.clear();
        done.map_err(|e| e.to_string())
    }

    /// The next row: red, green, blue and something that does not matter, for each point.
    pub(crate) fn row(&mut self, rgba: &[u8]) -> Result<(), String> {
        self.left = self.left.checked_sub(1).ok_or("all rows are there")?;
        let (points, _) = rgba.as_chunks::<4>();
        if points.len() != self.width {
            return Err(format!("a row has {} points", self.width));
        }
        let [light, blue, red] = &mut self.rows;
        for [r, g, b, _] in points {
            let [r, g, b] = [r, g, b].map(|x| f32::from(*x));
            light.push(0.299 * r + 0.587 * g + 0.114 * b - 128.0);
            blue.push(-0.168_735_9 * r - 0.331_264_1 * g + 0.5 * b);
            red.push(0.5 * r - 0.418_687_6 * g - 0.081_312_4 * b);
        }
        // Beside the picture it goes on as at its edge.
        for row in &mut self.rows {
            let last = row.last().copied().unwrap_or_default();
            row.resize((self.count + 1) * self.width.next_multiple_of(8), last);
        }
        self.count += 1;
        if self.count == 8 || self.left == 0 {
            self.blocks();
            self.flush()?;
        }
        Ok(())
    }

    fn blocks(&mut self) {
        let wide = self.width.next_multiple_of(8);
        let mut rows = std::mem::take(&mut self.rows);
        for row in &mut rows {
            let last = row[(self.count - 1) * wide..].to_vec();
            (self.count..8).for_each(|_| row.extend(&last));
        }
        for at in (0..wide).step_by(8) {
            for (which, row) in rows.iter().enumerate() {
                let mut block = [[0.0; 8]; 8];
                for (y, line) in block.iter_mut().enumerate() {
                    line.copy_from_slice(&row[y * wide + at..][..8]);
                }
                self.block(which, block);
            }
        }
        rows.iter_mut().for_each(Vec::clear);
        (self.rows, self.count) = (rows, 0);
    }

    fn block(&mut self, which: usize, block: [[f32; 8]; 8]) {
        let kind = usize::from(which > 0);
        let across = block.map(waves);
        let down = [0, 1, 2, 3, 4, 5, 6, 7].map(|x: usize| waves(across.map(|line| line[x])));
        let steps = self.steps[kind];
        let is = ZIGZAG.map(|at| {
            let at = usize::from(at);
            let x = down[at % 8][at / 8] * steps[at];
            (x + 0.5_f32.copysign(x)) as i32
        });
        let change = is[0] - self.before[which];
        self.before[which] = is[0];
        let long = length(change);
        self.put(self.means[kind][usize::from(long)]);
        self.number(change, long);
        let mut none = 0_u8;
        for x in &is[1..] {
            if *x == 0 {
                none += 1;
                continue;
            }
            while none >= 16 {
                // So many of them that one code cannot say it.
                self.put(self.others[kind][0xf0]);
                none -= 16;
            }
            let long = length(*x);
            self.put(self.others[kind][usize::from(none << 4 | long)]);
            self.number(*x, long);
            none = 0;
        }
        if none > 0 {
            self.put(self.others[kind][0]);
        }
    }

    /// A number with so many bits. What is below 0 is one less, so that its first bit is 0.
    fn number(&mut self, x: i32, long: u8) {
        let bits = if x < 0 { x - 1 } else { x };
        self.put(((bits & ((1 << long) - 1)) as u16, long));
    }

    fn put(&mut self, (bits, many): (u16, u8)) {
        self.bits = self.bits << many | u64::from(bits);
        self.many += u32::from(many);
        while self.many >= 8 {
            self.many -= 8;
            let byte = (self.bits >> self.many) as u8;
            self.bytes.push(byte);
            if byte == 0xff {
                // Otherwise it would be taken for the begin of a marker.
                self.bytes.push(0);
            }
        }
    }

    /// Writes the end and gives back what it was written to.
    pub(crate) fn finish(mut self) -> Result<W, String> {
        if self.left > 0 {
            return Err(format!("{} rows are missing", self.left));
        }
        if self.many > 0 {
            let long = 8 - self.many as u8;
            self.put(((1 << long) - 1, long));
        }
        self.bytes.extend([0xff, 0xd9]);
        self.flush()?;
        Ok(self.to)
    }
}

/// How many bits a number has.
fn length(x: i32) -> u8 {
    (u32::BITS - x.unsigned_abs().leading_zeros()) as u8
}
