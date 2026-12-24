/// Brightness for every point, and the two colour differences for every two by two points.
#[derive(Default)]
pub struct Yuv {
    /// The brightness.
    pub y: Vec<u8>,
    /// How much bluer it is than its brightness.
    pub cb: Vec<u8>,
    /// How much redder.
    pub cr: Vec<u8>,
}

/// All rows of a picture, see [`Yuv::add`].
pub fn from_rgba(width: usize, rgba: &[u8]) -> Yuv {
    let mut yuv = Yuv {
        y: Vec::with_capacity(rgba.len() / 4),
        cb: Vec::with_capacity(rgba.len() / 16),
        cr: Vec::with_capacity(rgba.len() / 16),
    };
    yuv.add(width, rgba);
    yuv
}

impl Yuv {
    /// The next rows of a picture, always an even number of them, and the width is even too.
    /// BT.709 with 16 for black and 235 for white, in whole numbers, so that it is the same on
    /// every computer: what [`crate::Color::SRGB`] says.
    pub fn add(&mut self, width: usize, rows: &[u8]) {
        for point in rows.as_chunks::<4>().0 {
            let [r, g, b, _] = point.map(i32::from);
            let y = 11_966 * r + 40_254 * g + 4_064 * b + (16 << 16) + (1 << 15);
            self.y.push((y >> 16) as u8);
        }
        for two_rows in rows.chunks_exact(width * 8) {
            let (upper, lower) = two_rows.split_at(width * 4);
            for (upper, lower) in upper
                .as_chunks::<8>()
                .0
                .iter()
                .zip(lower.as_chunks::<8>().0)
            {
                let sum =
                    |c: usize| [upper[c], upper[c + 4], lower[c], lower[c + 4]].map(i32::from);
                let [r, g, b] = [0, 1, 2].map(|c| sum(c).iter().sum::<i32>());
                let cb = -6_596 * r - 22_188 * g + 28_784 * b + (128 << 18) + (1 << 17);
                let cr = 28_784 * r - 26_145 * g - 2_639 * b + (128 << 18) + (1 << 17);
                self.cb.push((cb >> 18) as u8);
                self.cr.push((cr >> 18) as u8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two by two points of one colour.
    fn one([r, g, b]: [u8; 3]) -> [u8; 3] {
        let yuv = from_rgba(2, &[r, g, b, 255].repeat(4));
        assert_eq!((yuv.y.len(), yuv.cb.len(), yuv.cr.len()), (4, 1, 1));
        [yuv.y[0], yuv.cb[0], yuv.cr[0]]
    }

    #[test]
    fn some_rows_after_another_are_the_same_as_all_at_once() {
        let rgba: Vec<_> = (0..64 * 36 * 4_u32).map(|n| (n * n / 7) as u8).collect();
        let all = from_rgba(64, &rgba);
        let mut parts = Yuv::default();
        for rows in rgba.chunks(64 * 4 * 8) {
            parts.add(64, rows);
        }
        assert!((all.y, all.cb, all.cr) == (parts.y, parts.cb, parts.cr));
    }

    #[test]
    fn colours_are_what_the_standard_says() {
        assert_eq!(one([255; 3]), [235, 128, 128]);
        assert_eq!(one([0; 3]), [16, 128, 128]);
        for grey in 0..=255 {
            assert_eq!(one([grey; 3])[1..], [128, 128], "{grey}");
        }
        let mut dice = 1_u64;
        for _ in 0..10_000 {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let color = [dice >> 56, dice >> 48, dice >> 40].map(|c| c as u8);
            let [r, g, b] = color.map(|c| f64::from(c) / 255.0);
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let exact = [
                16.0 + 219.0 * y,
                128.0 + 224.0 * (b - y) / 1.8556,
                128.0 + 224.0 * (r - y) / 1.5748,
            ];
            for (is, exact) in one(color).into_iter().zip(exact) {
                assert!((f64::from(is) - exact).abs() <= 1.0, "{color:?} {exact}");
            }
        }
    }
}
