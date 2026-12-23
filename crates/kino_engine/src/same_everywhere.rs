use kino_commands::{Wrong, run_file};
use kino_document::{Files, Project};
use kino_math::{FrameRate, Quat, Time, atan, atan2, cos, pow, sin, sqrt, tan};

/// A number made from many small calculations. Every system has to give the same one;
/// `tests/same-everywhere.txt` holds it. If a browser and a desktop disagree here, the same
/// project would look different on the two. `files` is a project to open and write again, and
/// `commands` a text that makes a new one.
///
/// # Errors
/// When `files` is not a project, or a command is refused.
pub fn same_everywhere(files: &Files, commands: &str) -> Result<String, Wrong> {
    let mut sum = Sum(0xcbf2_9ce4_8422_2325);
    let film = FrameRate::new(24000, 1001);
    let mut angle = 0.1;
    for frame in -500..500 {
        let start = film.map_or(Time::default(), |rate| rate.start_of(frame));
        angle += sin(start.seconds() * 1.7) * cos(angle) / 3.0;
        sum.add(&start.flicks().to_le_bytes());
        sum.add(&angle.to_bits().to_le_bytes());
        sum.add(&(angle as f32).to_bits().to_le_bytes());
        for x in [
            tan(angle),
            atan(angle),
            atan2(angle, 0.3),
            pow(sqrt(angle.abs()), 1.0 / 2.4),
        ] {
            sum.add(&x.to_bits().to_le_bytes());
        }
        let turn = Quat::about([angle, 1.0, 0.5], angle * 9.0).and_then(Quat::to_mat3);
        for x in turn.unwrap_or_default().0.as_flattened() {
            sum.add(&x.to_bits().to_le_bytes());
        }
    }
    let again = Project::open(files)?.0.to_files();
    let made = run_file(&Files::new(), commands)?.files;
    for (path, bytes) in again.into_iter().chain(made) {
        sum.add(path.as_bytes());
        sum.add(&bytes);
    }
    Ok(format!("{:016x}", sum.0))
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
