use std::cell::RefCell;
use std::io::{self, BufRead, ErrorKind, Seek, Write};
use std::rc::Rc;

pub(crate) use ::png::{BitDepth, ColorType};
use ::png::{
    Compression, Decoder, Encoder, Filter, ScaledFloat, SourceChromaticities, SrgbRenderingIntent,
    StreamWriter,
};

/// Writes a picture as PNG, row by row from the top. The same picture always becomes the same
/// bytes: there is no date and no name of a program in it.
pub struct PngWriter<W: Write + 'static> {
    png: StreamWriter<'static, Shared<W>>,
    to: Shared<W>,
    /// How many bytes a row has.
    row: usize,
    /// How many rows are still to come.
    left: u32,
}

impl<W: Write + 'static> PngWriter<W> {
    /// A picture of this size, with red, green, blue and opacity in one byte each, as a screen
    /// gets them.
    ///
    /// # Errors
    /// When it has no size, or `to` cannot be written to.
    pub fn new(to: W, width: u32, height: u32) -> Result<Self, String> {
        Self::with(to, [width, height], (ColorType::Rgba, BitDepth::Eight))
    }

    /// The same with other numbers for each point.
    pub(crate) fn with(
        to: W,
        [width, height]: [u32; 2],
        (color, depth): (ColorType, BitDepth),
    ) -> Result<Self, String> {
        let to = Shared(Rc::new(RefCell::new((to, None))));
        let mut png = Encoder::new(Shared(Rc::clone(&to.0)), width, height);
        png.set_color(color);
        png.set_depth(depth);
        png.set_compression(Compression::Fast);
        png.set_filter(Filter::Up);
        // Says that the colours are sRGB. The other two say nearly the same to programs that do
        // not know the first one, and are only written when they are exactly these numbers.
        png.set_source_srgb(SrgbRenderingIntent::Perceptual);
        png.set_source_gamma(ScaledFloat::from_scaled(45_455));
        let point = |x, y| (ScaledFloat::from_scaled(x), ScaledFloat::from_scaled(y));
        png.set_source_chromaticities(SourceChromaticities {
            white: point(31_270, 32_900),
            red: point(64_000, 33_000),
            green: point(30_000, 60_000),
            blue: point(15_000, 6_000),
        });
        let png = png.write_header().map_err(|e| e.to_string())?;
        Ok(Self {
            png: png.into_stream_writer().map_err(|e| e.to_string())?,
            to,
            row: width as usize * color.samples() * depth as usize / 8,
            left: height,
        })
    }

    /// The next row.
    ///
    /// # Errors
    /// When it is not as long as the picture is wide, when there are enough already, or when it
    /// cannot be written.
    pub fn row(&mut self, rgba: &[u8]) -> Result<(), String> {
        if rgba.len() != self.row {
            let (is, wanted) = (rgba.len(), self.row);
            return Err(format!("a row has {wanted} bytes, not {is}"));
        }
        self.left = self.left.checked_sub(1).ok_or("all rows are there")?;
        self.png.write_all(rgba).map_err(|e| e.to_string())
    }

    /// Writes the end and gives back what it was written to.
    ///
    /// # Errors
    /// When rows are missing, or it cannot be written.
    pub fn finish(self) -> Result<W, String> {
        if self.left > 0 {
            return Err(format!("{} rows are missing", self.left));
        }
        self.png.finish().map_err(|e| e.to_string())?;
        // `png` is gone, so nobody else has it.
        let (to, failed) = Rc::into_inner(self.to.0)
            .ok_or("it is still being written")?
            .into_inner();
        failed.map_or(Ok(to), Err)
    }
}

/// What is written to, and why that failed: `png` does not say so of the last few bytes.
struct Shared<W>(Rc<RefCell<(W, Option<String>)>>);

impl<W: Write> Write for Shared<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let (to, failed) = &mut *self.0.borrow_mut();
        let written = match to.write(bytes) {
            Ok(0) if !bytes.is_empty() => Err(ErrorKind::WriteZero.into()),
            written => written,
        };
        if let Err(e) = &written
            && e.kind() != ErrorKind::Interrupted
        {
            *failed = Some(e.to_string());
        }
        written
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.borrow_mut().0.flush()
    }
}

/// Reads a PNG as [`PngWriter`] writes it: its width, its height, and four bytes a point. What
/// has no opacity covers everything.
///
/// # Errors
/// When it is damaged, not whole, or another sort of PNG.
pub fn read_png(from: impl BufRead + Seek) -> Result<(u32, u32, Vec<u8>), String> {
    let mut png = Decoder::new(from).read_info().map_err(|e| e.to_string())?;
    let info = png.info();
    let (width, height) = (info.width, info.height);
    let (color, depth) = (info.color_type, info.bit_depth);
    let is_known = matches!(color, ColorType::Rgba | ColorType::Rgb);
    if !is_known || depth != BitDepth::Eight || info.interlaced {
        let woven = if info.interlaced { ", interlaced" } else { "" };
        return Err(format!(
            "only PNG with 8 bits of red, green and blue, with opacity or not, can be read, this one is {color:?} with {} bits{woven}",
            depth as u8
        ));
    }
    // Row by row, so that a damaged size does not ask for all the memory there is.
    let mut rgba = Vec::new();
    while let Some(row) = png.next_row().map_err(|e| e.to_string())? {
        match color {
            ColorType::Rgb => {
                let (points, _) = row.data().as_chunks();
                rgba.extend(points.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]));
            }
            _ => rgba.extend_from_slice(row.data()),
        }
    }
    png.finish().map_err(|e| e.to_string())?;
    Ok((width, height, rgba))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use proptest::prelude::*;

    use super::*;

    const BYTES_PER_POINT: usize = 4;

    fn write<W: Write + 'static>(to: W, size: [u32; 2], rgba: &[u8]) -> Result<W, String> {
        let [width, height] = size;
        let mut png = PngWriter::new(to, width, height)?;
        for row in rgba.chunks_exact(width as usize * BYTES_PER_POINT) {
            png.row(row)?;
        }
        png.finish()
    }

    fn read(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
        read_png(Cursor::new(bytes))
    }

    /// The name and the inside of every part of the file.
    fn parts(mut bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut parts = Vec::new();
        bytes = &bytes[8..];
        while let Some((length, rest)) = bytes.split_first_chunk() {
            let (part, rest) = rest.split_at(4 + u32::from_be_bytes(*length) as usize);
            let name = String::from_utf8(part[..4].to_vec()).unwrap();
            parts.push((name, part[4..].to_vec()));
            bytes = &rest[4..];
        }
        parts
    }

    fn picture() -> impl Strategy<Value = (u32, u32, Vec<u8>)> {
        (1_u32..=300, 1_u32..=200).prop_flat_map(|(width, height)| {
            let bytes = (width * height) as usize * BYTES_PER_POINT;
            let rgba = prop::collection::vec(any::<u8>(), bytes);
            (Just(width), Just(height), rgba)
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig { max_shrink_iters: 50, ..ProptestConfig::with_cases(100) })]
        #[test]
        fn a_picture_comes_back_as_it_was((width, height, rgba) in picture()) {
            let bytes = write(Vec::new(), [width, height], &rgba).unwrap();
            prop_assert!(read(&bytes) == Ok((width, height, rgba)));
        }
    }

    #[test]
    fn it_says_that_its_colours_are_srgb_and_nothing_that_changes() {
        let bytes = write(Vec::new(), [1, 2], &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        let parts = parts(&bytes);
        let names: Vec<_> = parts.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["IHDR", "sRGB", "gAMA", "cHRM", "IDAT", "IEND"]);
        assert_eq!(parts[1].1, [0]);
        assert_eq!(parts[2].1, 45_455_u32.to_be_bytes());
        let points = [
            31_270, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000_u32,
        ];
        assert_eq!(parts[3].1, points.map(u32::to_be_bytes).concat());
    }

    #[test]
    fn rows_that_do_not_fit_are_errors() {
        let start = || PngWriter::new(Vec::new(), 2, 2).unwrap();
        let row = [0; 8];
        let mut png = start();
        for wrong in [&[][..], &[0; 7], &[0; 9], &[0; 16]] {
            assert!(png.row(wrong).is_err());
        }
        png.row(&row).unwrap();
        assert_eq!(png.finish(), Err("1 rows are missing".into()));
        let mut png = start();
        png.row(&row).unwrap();
        png.row(&row).unwrap();
        assert_eq!(png.row(&row), Err("all rows are there".into()));
        assert!(png.finish().is_ok());
        for (width, height) in [(0, 1), (1, 0)] {
            assert!(PngWriter::new(Vec::new(), width, height).is_err());
        }
    }

    /// Has room for so many bytes.
    struct Disk(usize);

    impl Write for Disk {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let written = bytes.len().min(self.0);
            self.0 -= written;
            Ok(written)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_full_disk_is_never_taken_for_a_finished_picture() {
        let whole = write(Vec::new(), [3, 2], &[7; 24]).unwrap().len();
        for room in 0..whole {
            let written = write(Disk(room), [3, 2], &[7; 24]);
            assert!(written.is_err(), "{room} of {whole}");
        }
        assert!(write(Disk(whole), [3, 2], &[7; 24]).is_ok());
    }

    #[test]
    fn damaged_and_other_files_are_errors() {
        let whole = write(Vec::new(), [30, 20], &[9; 2400]).unwrap();
        for end in 0..whole.len() {
            assert!(read(&whole[..end]).is_err(), "{end}");
        }
        // The largest size there is, with nothing behind it.
        let mut huge = whole.clone();
        huge[16..24].copy_from_slice(&[0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
        assert!(read(&huge).is_err());

        let mut grey = Vec::new();
        let mut png = Encoder::new(&mut grey, 1, 1);
        png.set_color(ColorType::Grayscale);
        png.write_header().unwrap().write_image_data(&[5]).unwrap();
        let why = read(&grey).unwrap_err();
        assert!(why.contains("Grayscale with 8 bits"), "{why}");
    }
}
