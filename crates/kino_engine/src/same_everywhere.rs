use kino_document::Project;
use kino_math::{FrameRate, Time, cos, sin};

/// A number made from many small calculations. Every system has to give the same one;
/// `tests/same-everywhere.txt` holds it. If a browser and a desktop disagree here, the same
/// project would look different on the two.
#[must_use]
pub fn same_everywhere() -> String {
    let mut sum = Sum(0xcbf2_9ce4_8422_2325);
    let film = FrameRate::new(24000, 1001);
    let mut angle = 0.1;
    for frame in -500..500 {
        let start = film.map_or(Time::default(), |rate| rate.start_of(frame));
        angle += sin(start.seconds() * 1.7) * cos(angle) / 3.0;
        sum.add(&start.flicks().to_le_bytes());
        sum.add(&angle.to_bits().to_le_bytes());
        sum.add(&(angle as f32).to_bits().to_le_bytes());
    }
    sum.add(Project::new("머릿속의 영화").to_text().as_bytes());
    format!("{:016x}", sum.0)
}

/// FNV-1a: short, and good enough to notice a single different bit.
struct Sum(u64);

impl Sum {
    fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}
