//! A picture that is too large to have all of it at once, on its way into a file.

use std::io::Write;

use crate::PngWriter;
use crate::jpeg::JpegWriter;
use crate::png::{BitDepth, ColorType};

/// What kind of file a photo becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoFormat {
    /// Nothing is lost.
    Png {
        /// Whether every color has 16 bits and not 8.
        is_deep: bool,
        /// Whether its points have an opacity. The colors are not multiplied with that.
        is_open: bool,
    },
    /// Much smaller. What gets lost is hardly seen.
    Jpeg {
        /// From 1 to 100.
        quality: u32,
    },
}

impl PhotoFormat {
    /// How many bytes a point has in [`PhotoWriter::row`]: always red, green, blue and opacity.
    #[must_use]
    pub fn bytes_per_point(self) -> usize {
        match self {
            Self::Png { is_deep: true, .. } => 8,
            _ => 4,
        }
    }
}

enum File<W: Write + 'static> {
    Png(Box<PngWriter<W>>),
    Jpeg(Box<JpegWriter<W>>),
}

/// Writes a picture row by row from the top. The same picture always becomes the same bytes.
pub struct PhotoWriter<W: Write + 'static> {
    file: File<W>,
    format: PhotoFormat,
    width: usize,
    /// What a row becomes.
    row: Vec<u8>,
}

impl<W: Write + 'static> PhotoWriter<W> {
    /// One of this size.
    ///
    /// # Errors
    /// When a file of this kind cannot be so large, or `to` cannot be written to.
    pub fn new(to: W, [width, height]: [u32; 2], format: PhotoFormat) -> Result<Self, String> {
        let file = match format {
            PhotoFormat::Png { is_deep, is_open } => {
                let color = match is_open {
                    true => ColorType::Rgba,
                    false => ColorType::Rgb,
                };
                let depth = match is_deep {
                    true => BitDepth::Sixteen,
                    false => BitDepth::Eight,
                };
                let png = PngWriter::with(to, [width, height], (color, depth))?;
                File::Png(Box::new(png))
            }
            PhotoFormat::Jpeg { quality } => {
                File::Jpeg(Box::new(JpegWriter::new(to, width, height, quality)?))
            }
        };
        Ok(Self {
            file,
            format,
            width: width as usize,
            row: Vec::new(),
        })
    }

    /// The next row. Of two bytes the lower one comes first.
    ///
    /// # Errors
    /// When it is not as long as the picture is wide, when there are enough already, or when it
    /// cannot be written.
    pub fn row(&mut self, rgba: &[u8]) -> Result<(), String> {
        let each = self.format.bytes_per_point();
        if rgba.len() != self.width * each {
            let (is, wanted) = (rgba.len(), self.width * each);
            return Err(format!("a row has {wanted} bytes, not {is}"));
        }
        let png = match &mut self.file {
            File::Jpeg(jpeg) => return jpeg.row(rgba),
            File::Png(png) => png,
        };
        self.row.clear();
        let is_open = matches!(self.format, PhotoFormat::Png { is_open: true, .. });
        let kept = if is_open { each } else { each / 4 * 3 };
        let points = rgba.chunks_exact(each).map(|point| &point[..kept]);
        if each == 8 {
            // A PNG has them the other way round.
            self.row.extend(
                points
                    .flat_map(|point| point.as_chunks().0)
                    .flat_map(|[a, b]| [*b, *a]),
            );
        } else {
            self.row.extend(points.flatten());
        }
        png.row(&self.row)
    }

    /// The next rows, out of pieces that lie side by side from left to right and are equally high.
    ///
    /// # Errors
    /// As [`PhotoWriter::row`].
    pub fn beside(&mut self, pieces: &[(u32, Vec<u8>)]) -> Result<(), String> {
        let each = self.format.bytes_per_point();
        let long = |wide: &u32| *wide as usize * each;
        let rows = pieces
            .iter()
            .map(|(wide, all)| all.len() / long(wide).max(1));
        let mut row = Vec::with_capacity(self.width * each);
        for n in 0..rows.min().unwrap_or(0) {
            row.clear();
            for (wide, all) in pieces {
                row.extend(&all[n * long(wide)..][..long(wide)]);
            }
            self.row(&row)?;
        }
        Ok(())
    }

    /// Writes the end and gives back what it was written to.
    ///
    /// # Errors
    /// When rows are missing, or it cannot be written.
    pub fn finish(self) -> Result<W, String> {
        match self.file {
            File::Png(png) => png.finish(),
            File::Jpeg(jpeg) => jpeg.finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Points, read_picture};

    fn write(size: [u32; 2], format: PhotoFormat, rgba: &[u8]) -> Result<Vec<u8>, String> {
        let mut file = PhotoWriter::new(Vec::new(), size, format)?;
        for row in rgba.chunks_exact(size[0] as usize * format.bytes_per_point()) {
            file.row(row)?;
        }
        file.finish()
    }

    /// Waves of every color, which a JPEG can keep nearly as they are.
    fn smooth([wide, high]: [u32; 2]) -> Vec<u8> {
        let point = |n: u32| {
            let (x, y) = (f64::from(n % wide) / 37.0, f64::from(n / wide) / 23.0);
            let wave = |x: f64| (127.5 + 127.5 * wave_at(x)) as u8;
            [wave(x + y), wave(x - 2.0 * y), wave(3.0 + x * y / 9.0), 255]
        };
        (0..wide * high).flat_map(point).collect()
    }

    /// Something like a sine, out of two parabolas.
    fn wave_at(x: f64) -> f64 {
        let part = x - (x / 2.0).floor() * 2.0;
        match part < 1.0 {
            true => 4.0 * part * (1.0 - part),
            false => -4.0 * (part - 1.0) * (2.0 - part),
        }
    }

    fn points(file: &[u8]) -> Points {
        read_picture(file).unwrap_or_else(|why| panic!("{}", why.why()))
    }

    #[test]
    fn a_png_gives_back_what_it_was_given() {
        for [wide, high] in [[1, 1], [7, 3], [64, 65]] {
            let count = (wide * high * 8) as usize;
            let all: Vec<u8> = (0..count)
                .map(|n| ((n * 2_654_435_761) >> 7) as u8)
                .collect();
            for (is_deep, is_open) in [(false, false), (false, true), (true, false), (true, true)] {
                let format = PhotoFormat::Png { is_deep, is_open };
                let rgba = &all[..(wide * high) as usize * format.bytes_per_point()];
                let file = write([wide, high], format, rgba).unwrap();
                let closed = |n: usize| n % 4 == 3 && !is_open;
                match points(&file) {
                    Points::Eight(is) if !is_deep => {
                        let wanted = rgba.iter().enumerate();
                        let wanted = wanted.map(|(n, x)| if closed(n) { 255 } else { *x });
                        assert!(is == wanted.collect::<Vec<_>>());
                    }
                    Points::Sixteen(is) if is_deep => {
                        let wanted = rgba.as_chunks().0.iter().enumerate();
                        let wanted = wanted.map(|(n, x)| {
                            if closed(n) {
                                65535
                            } else {
                                u16::from_le_bytes(*x)
                            }
                        });
                        assert!(is == wanted.collect::<Vec<_>>());
                    }
                    _ => panic!("{format:?} was read with other numbers"),
                }
            }
        }
    }

    #[test]
    fn a_jpeg_is_nearly_what_it_was_given() {
        for size in [[1, 1], [8, 8], [9, 17], [200, 133]] {
            let rgba = smooth(size);
            let mut before = usize::MAX;
            for (quality, far) in [(100, 1.0), (90, 2.5), (50, 7.0), (1, 60.0)] {
                let file = write(size, PhotoFormat::Jpeg { quality }, &rgba).unwrap();
                let Points::Eight(is) = points(&file) else {
                    panic!("a JPEG has 8 bits");
                };
                let all = is.iter().zip(&rgba).map(|(a, b)| f64::from(a.abs_diff(*b)));
                let mean = all.sum::<f64>() / (rgba.len() as f64 * 0.75);
                assert!(mean <= far, "{size:?} with {quality}: {mean}");
                assert!(file.len() <= before, "{size:?} with {quality}");
                before = file.len();
            }
        }
    }

    /// Nothing of a JPEG has more numbers than noise has, and its longest codes.
    #[test]
    fn a_jpeg_of_noise_can_be_read() {
        let mut x = 1_u32;
        let noise = (0..64 * 64 * 4).map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if x >> 31 == 0 { 0 } else { 255 }
        });
        let rgba: Vec<u8> = noise.collect();
        let file = write([64, 64], PhotoFormat::Jpeg { quality: 100 }, &rgba).unwrap();
        let Points::Eight(is) = points(&file) else {
            panic!("a JPEG has 8 bits");
        };
        let all = is.iter().zip(&rgba).enumerate().filter(|(n, _)| n % 4 < 3);
        let far = all.map(|(_, (a, b))| a.abs_diff(*b)).max();
        assert!(far <= Some(6), "{far:?}");
    }

    #[test]
    fn pieces_beside_each_other_are_one_picture() {
        let rgba = smooth([50, 20]);
        let format = PhotoFormat::Jpeg { quality: 80 };
        let whole = write([50, 20], format, &rgba).unwrap();
        let mut file = PhotoWriter::new(Vec::new(), [50, 20], format).unwrap();
        for rows in [0..7, 7..20] {
            let piece = |from: usize, wide: usize| {
                let row = |y: usize| &rgba[(y * 50 + from) * 4..][..wide * 4];
                (wide as u32, rows.clone().flat_map(row).copied().collect())
            };
            file.beside(&[piece(0, 32), piece(32, 18)]).unwrap();
        }
        assert!(file.finish().unwrap() == whole);
    }

    #[test]
    fn what_cannot_be_is_refused() {
        let jpeg = PhotoFormat::Jpeg { quality: 90 };
        for size in [[0, 4], [4, 0], [65536, 4]] {
            assert!(PhotoWriter::new(Vec::new(), size, jpeg).is_err());
        }
        let mut file = PhotoWriter::new(Vec::new(), [2, 1], jpeg).unwrap();
        assert!(file.row(&[0; 4]).is_err());
        file.row(&[0; 8]).unwrap();
        assert!(file.row(&[0; 8]).is_err());
        let file = PhotoWriter::new(Vec::new(), [2, 1], jpeg).unwrap();
        assert!(file.finish().is_err());
    }
}
