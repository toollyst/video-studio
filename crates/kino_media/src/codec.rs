//! What a file has to say about pieces that somebody else made, as a browser does.

use crate::Color;
use crate::mp4::DESCRIPTION;

/// How the pieces of a film are encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// Its description has to come from the encoder, as the inside of `avcC`.
    H264,
    /// It says nothing about itself.
    Vp9 {
        /// Ten times the one in its name: 31 is level 3.1.
        level: u8,
    },
    /// Its description is made of what the first piece begins with.
    Av1,
}

impl Codec {
    /// The names of its boxes, for [`crate::Track::codec`].
    #[must_use]
    pub const fn boxes(self) -> [[u8; 4]; 2] {
        match self {
            Self::H264 => [*b"avc1", *b"avcC"],
            Self::Vp9 { .. } => [*b"vp09", *b"vpcC"],
            Self::Av1 => [*b"av01", *b"av1C"],
        }
    }

    /// The piece as it is stored: in a file they are apart, so the mark between them is left out.
    #[must_use]
    pub fn stored(self, piece: &[u8]) -> &[u8] {
        match self {
            Self::Av1 => piece.strip_prefix(&[0x12, 0]).unwrap_or(piece),
            Self::H264 | Self::Vp9 { .. } => piece,
        }
    }

    /// The description of a film that begins with the piece `first`. `theirs` is what the
    /// encoder says. The numbers in the pictures have to mean [`Color::SRGB`].
    ///
    /// # Errors
    /// When something is missing, damaged, or says that the numbers mean something else.
    pub fn description(self, first: &[u8], theirs: &[u8]) -> Result<Vec<u8>, String> {
        match self {
            Self::H264 if theirs.is_empty() => Err("the encoder did not describe the film".into()),
            Self::H264 if theirs.len() > DESCRIPTION => {
                let is = theirs.len();
                Err(format!("{is} bytes of description are too many"))
            }
            Self::H264 => Ok(theirs.to_vec()),
            Self::Vp9 { level } => {
                let color = Color::SRGB;
                let [primaries, transfer, matrix] =
                    [color.primaries, color.transfer, color.matrix].map(|number| number as u8);
                // 8 bits, and a colour for two by two points, which belongs to the upper left one.
                let points = 8 << 4 | 1 << 1 | u8::from(color.full_range);
                // It is version 1 with profile 0, and nothing follows.
                Ok(vec![
                    1, 0, 0, 0, 0, level, points, primaries, transfer, matrix, 0, 0,
                ])
            }
            Self::Av1 => {
                let header = sequence_header(self.stored(first));
                let inside = header.get(2..).filter(|inside| !inside.is_empty());
                let inside = inside.ok_or("the film does not begin with its sequence header")?;
                Ok([&av1_in_short(inside)?, header].concat())
            }
        }
    }
}

/// The first unit of a film that begins with a key frame: a head, how long it is, and the rest.
pub fn sequence_header(data: &[u8]) -> &[u8] {
    match data {
        // It is always a few bytes long, so its length is one byte.
        [0x0a, length @ 0..=0x7f, ..] => data.get(..2 + usize::from(*length)).unwrap_or(&[]),
        _ => &[],
    }
}

/// The four bytes that `av1C` begins with, from the inside of a sequence header: section 5.5 of
/// the AV1 specification.
fn av1_in_short(header: &[u8]) -> Result<[u8; 4], String> {
    let mut bits = Bits { of: header, at: 0 };
    let profile = bits.take(3)?;
    // Whether it is a picture that stands still, and whether its header is a short one.
    if profile != 0 || bits.take(2)? & 1 == 1 {
        return Err("it is not a film with a colour for two by two points".into());
    }
    // How long a picture is seen, and how a decoder keeps up with that.
    let mut delay = None;
    if bits.is_set()? {
        bits.take(64)?;
        if bits.is_set()? {
            let mut zeros = 0;
            while !bits.is_set()? {
                zeros += 1;
            }
            bits.take(zeros)?;
        }
        if bits.is_set()? {
            delay = Some(bits.take(5)? as u32 + 1);
            bits.take(32 + 5 + 5)?;
        }
    }
    let waits = bits.is_set()?;
    let mut first = None;
    for _ in 0..=bits.take(5)? {
        bits.take(12)?;
        let level = bits.take(5)?;
        let tier = if level > 7 { bits.take(1)? } else { 0 };
        first.get_or_insert([level, tier]);
        if let Some(delay) = delay
            && bits.is_set()?
        {
            bits.take(2 * delay + 1)?;
        }
        if waits && bits.is_set()? {
            bits.take(4)?;
        }
    }
    let [level, tier] = first.unwrap_or_default();
    let sides = bits.take(4)? + bits.take(4)? + 2;
    bits.take(sides as u32)?;
    if bits.is_set()? {
        bits.take(4 + 3)?;
    }
    // How pictures are calculated. Only how long that part is matters here.
    bits.take(3 + 4)?;
    let in_order = bits.is_set()?;
    if in_order {
        bits.take(2)?;
    }
    let chosen = bits.is_set()?;
    if (chosen || bits.is_set()?) && !bits.is_set()? {
        bits.take(1)?;
    }
    if in_order {
        bits.take(3)?;
    }
    bits.take(3)?;

    let (deep, grey) = (bits.is_set()?, bits.is_set()?);
    if deep || grey {
        return Err("it does not have 8 bits and colours".into());
    }
    // 2 stands for what nobody knows.
    let said = match bits.is_set()? {
        true => [bits.take(8)?, bits.take(8)?, bits.take(8)?],
        false => [2; 3],
    };
    let full_range = bits.is_set()?;
    let color = Color::SRGB;
    let wanted = [color.primaries, color.transfer, color.matrix].map(u64::from);
    let same = said.iter().zip(wanted).all(|(is, of)| [2, of].contains(is));
    if !same || full_range != color.full_range {
        let range = if full_range { "full" } else { "limited" };
        return Err(format!(
            "its colours are {said:?} with the {range} range, not {wanted:?} with the limited one"
        ));
    }
    let points = tier << 7 | 0b11 << 2 | bits.take(2)?;
    Ok([0x81, level as u8, points as u8, 0])
}

/// Bits that are read from the highest one of the first byte on.
struct Bits<'a> {
    of: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    /// The next ones as a number, of which the last 64 count.
    fn take(&mut self, count: u32) -> Result<u64, String> {
        (0..count).try_fold(0, |all, _| {
            let byte = self.of.get(self.at / 8);
            let byte = byte.ok_or("the sequence header ends too early")?;
            let bit = byte >> (7 - self.at % 8) & 1;
            self.at += 1;
            Ok(all << 1 | u64::from(bit))
        })
    }

    fn is_set(&mut self) -> Result<bool, String> {
        self.take(1).map(|bit| bit == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How a film of 1280 by 720 points begins that a browser made, behind the mark.
    const AV1: &[u8] = &[
        0x12, 0x00, 0x0a, 0x0e, 0x00, 0x00, 0x00, 0x2d, 0x4c, 0xff, 0xb3, 0xc0, 0x1a, 0x20, 0x21,
        0xa0, 0x20, 0x80, 0x32, 0xb3,
    ];

    #[test]
    fn descriptions_are_what_the_standards_say() {
        let vp9 = Codec::Vp9 { level: 31 }.description(&[], &[]).unwrap();
        assert_eq!(vp9, [1, 0, 0, 0, 0, 31, 0x82, 1, 13, 1, 0, 0]);

        let av1 = Codec::Av1.description(AV1, &[]).unwrap();
        assert_eq!(av1[..4], [0x81, 5, 0x0c, 0]);
        assert_eq!(av1[4..], AV1[2..18]);
        assert_eq!(Codec::Av1.stored(AV1), &AV1[2..]);
        assert_eq!(Codec::Av1.stored(&AV1[2..]), &AV1[2..]);

        let avc = [1, 0x64, 0x0c, 0x1f, 0xff];
        assert_eq!(Codec::H264.description(AV1, &avc).unwrap(), avc);
        assert_eq!(Codec::H264.stored(AV1), AV1);
        assert!(Codec::H264.description(AV1, &[]).is_err());
        assert!(Codec::H264.description(AV1, &[1; 257]).is_err());
    }

    #[test]
    fn a_damaged_beginning_is_an_error_and_other_colours_too() {
        let of = |piece: &[u8]| Codec::Av1.description(piece, &[]);
        for cut in 0..18 {
            assert!(of(&AV1[..cut]).is_err(), "{cut}");
        }
        // Shorter than it has to be, but with the length that it then has.
        for cut in 0..10 {
            let mut short = AV1[..4 + cut].to_vec();
            short[3] = cut as u8;
            assert!(of(&short).is_err(), "{cut}");
        }
        for at in 0..18 {
            for wrong in 0..=255 {
                let mut damaged = AV1.to_vec();
                damaged[at] = wrong;
                let _ = of(&damaged);
            }
        }
        // The three numbers stand one after another somewhere in it.
        let as_bits = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:08b}")).collect::<String>();
        let bits = as_bits(AV1);
        let at = bits.find(&as_bits(&[1, 13, 1])).unwrap();
        let with = |numbers: &[u8; 3], range: &str| {
            let bits = [&bits[..at], &as_bits(numbers), range, &bits[at + 25..]].concat();
            let bytes = bits.as_bytes().chunks(8);
            let byte = |bits| u8::from_str_radix(std::str::from_utf8(bits).unwrap(), 2).unwrap();
            of(&bytes.map(byte).collect::<Vec<_>>())
        };
        assert!(with(&[1, 13, 1], "0").is_ok());
        assert!(with(&[2, 2, 2], "0").is_ok());
        assert!(with(&[1, 1, 1], "0").unwrap_err().contains("[1, 1, 1]"));
        assert!(with(&[1, 13, 1], "1").unwrap_err().contains("full"));
    }
}
