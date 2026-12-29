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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{MeshKey, Moment, PaintKey, Place, Surface, Thing};

    #[test]
    fn it_does_not_matter_what_of_it_stands_still() {
        let thing = |number| Thing {
            number,
            mesh: MeshKey(7),
            place: Place::default(),
            surface: Surface::default(),
            maps: None,
            paint: PaintKey::default(),
            seen: true,
            shadow: true,
        };
        let split = |still: &[u32], things: &[u32]| Moment {
            things: things.iter().copied().map(thing).collect(),
            still: Arc::new(still.iter().copied().map(thing).collect()),
            ..Moment::default()
        };
        let one = split(&[], &[0, 1, 2, 5]);
        let text = format!("{one:?}");
        assert!(text.starts_with("Moment { things: [Thing { number: 0, mesh: MeshKey(7), "));
        assert!(text.contains("], lights: [], camera: Camera {"), "{text}");
        for (still, things) in [
            (&[0, 1, 2, 5][..], &[][..]),
            (&[1, 5], &[0, 2]),
            (&[0, 2], &[1, 5]),
        ] {
            let other = split(still, things);
            assert!(other == one && format!("{other:#?}") == format!("{one:#?}"));
            assert_eq!(other.fingerprint([2, 1]), one.fingerprint([2, 1]));
        }
        for other in [split(&[1], &[0, 2]), split(&[1, 5], &[0, 3])] {
            assert!(other != one && other.fingerprint([2, 1]) != one.fingerprint([2, 1]));
        }
        // Whoever has only one list may have it in any order.
        assert!(
            split(&[], &[5, 1])
                .all()
                .map(|thing| thing.number)
                .eq([5, 1])
        );
    }
}
