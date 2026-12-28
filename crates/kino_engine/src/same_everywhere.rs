use kino_assets::prepare;
use kino_audio::{Depth, Quality, Rate, Reading, Sound, wav_head, write_samples};
use kino_commands::{Wrong, run_file};
use kino_document::{Body, Files, Project};
use kino_evaluate::evaluate_scene;
use kino_frame::{Camera, Moment, Place};
use kino_math::{
    FLICKS_PER_SECOND, FrameRate, Quat, Time, atan, atan2, cos, pow, sin, sqrt, tan, tanh,
};
use kino_mesh::Model;

use crate::sounds::{FilmSound, Packing, SoundFile};

/// A number made from many small calculations. Every system has to give the same one;
/// `tests/same-everywhere.txt` holds it. If a browser and a desktop disagree here, the same
/// project would look different on the two. `files` is a project to open and write again, and to
/// look at through each of its cameras for 240 moments, as it is and with paths that climb.
/// `commands` is a text that makes a new one, which is looked at in the same way and listened to,
/// `pictures` are made ready for every use, and `sounds` are read from beginning to end.
///
/// # Errors
/// When `files` is not a project, or a command is refused.
pub fn same_everywhere(
    files: &Files,
    commands: &str,
    pictures: &Files,
    sounds: &Files,
) -> Result<String, Wrong> {
    let mut sum = Sum::default();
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
            tanh(angle),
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
    let project = Project::open(files)?.0;
    sum.cameras(&project);
    let mut climbs = project.clone();
    let takes = climbs.motions.values_mut().flat_map(|it| &mut it.takes);
    let layers = takes.flat_map(|take| &mut take.layers);
    let paths = layers.filter_map(|layer| layer.position.as_mut()?.path.as_mut());
    for path in paths {
        for (i, point) in path.points.iter_mut().enumerate() {
            point.p[1] += (i * i * i) as f64;
        }
    }
    sum.cameras(&climbs);
    let again = project.to_files();
    let made = run_file(&Files::new(), commands)?.files;
    let new = Project::open(&made)?.0;
    sum.cameras(&new);
    sum.sounds(&new);
    for (path, bytes) in again.into_iter().chain(made) {
        sum.add(path.as_bytes());
        sum.add(&bytes);
    }
    for file in pictures.values() {
        for wanted in ["file", "data", "normal-curved"] {
            // A picture that cannot be read is another number too.
            if let Ok((found, levels)) = prepare(file, wanted) {
                sum.add(found.line().as_bytes());
                levels.for_each(|level| sum.add(&level));
            }
        }
    }
    for file in sounds.values() {
        let Ok(sound) = Sound::of(file) else {
            continue;
        };
        let rate = Rate::new(sound.rate, 48_000);
        for rate in [None, Some(&rate)] {
            let mut reading = Reading::new(&sound, file, rate);
            let mut all = vec![0.0; reading.frames() as usize * sound.channels];
            reading.read(0, &mut all);
            all.iter().for_each(|x| sum.add(&x.to_le_bytes()));
        }
    }
    sum.shape();
    Ok(sum.to_string())
}

/// FNV-1a: short, and good enough to notice a single different bit.
pub(crate) struct Sum(u64);

impl Default for Sum {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl std::fmt::Display for Sum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl Sum {
    pub(crate) fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    pub(crate) fn numbers(&mut self, all: impl IntoIterator<Item = f64>) {
        for x in all {
            self.add(&x.to_bits().to_le_bytes());
        }
    }

    /// What is heard in its films. All of the sounds are the same file.
    fn sounds(&mut self, project: &Project) {
        let tone = |i| {
            [
                sin(f64::from(i) / 9.0),
                sin(f64::from(i) * f64::from(i) / 1e6),
            ]
        };
        let tone: Vec<_> = (0..72_000).flat_map(tone).map(|x| x as f32 / 2.0).collect();
        for (film, depth) in project
            .films
            .keys()
            .flat_map(|id| [(*id, Depth::Float), (*id, Depth::Sixteen)])
        {
            let mut file = wav_head(72_000, 48_000, depth);
            write_samples(&tone, depth, &mut file);
            let Ok(mut all) = SoundFile::new(project, film, None, 48_000, depth) else {
                continue;
            };
            let mut bytes = all.head();
            while all.left() > 0 {
                for hash in all.needed() {
                    all.give(&hash, Some(file.clone()));
                }
                all.next(&mut bytes);
            }
            self.add(&bytes);
            // And as it goes into a film.
            for packing in [Packing::Aac(Quality::Normal), Packing::Flac] {
                let all = SoundFile::new(project, film, None, 48_000, depth).ok();
                let Some(mut all) = all.and_then(|all| FilmSound::new(all, packing)) else {
                    continue;
                };
                while all.file.left() > 0 {
                    for hash in all.file.needed() {
                        all.file.give(&hash, Some(file.clone()));
                    }
                    let packets = all.packets().unwrap_or_default();
                    packets.iter().for_each(|packet| self.add(packet));
                }
            }
        }
    }

    /// The file of a shape, and what is drawn of it when nobody said how the light falls on it.
    /// One of its faces has many corners and dents.
    fn shape(&mut self) {
        let mut ball = Model::ball(0.7, 9, 7);
        ball.normals.clear();
        ball.sizes.push(18);
        ball.corners.extend((1..10).flat_map(|at| [at, at + 9]));
        ball.uvs[0].at.extend([[0.5; 2]; 18]);
        // One that is refused is another number too.
        self.add(&ball.write().unwrap_or_default());
        for model in [
            ball,
            Model::rounded([0.7, 1.1, 1.3], 0.1, 3),
            Model::cylinder(0.7, 1.1, 9),
            Model::cone(0.7, 1.1, 9),
            Model::capsule(0.7, 1.1, 9, 3),
            Model::stairs([0.7, 1.1, 1.3], 7),
            Model::ramp([0.7, 1.1, 1.3]),
        ] {
            let mesh = model.on_floor().draw(0).mesh;
            let numbers = [&mesh.points, &mesh.normals].map(|all| all.as_flattened());
            for x in numbers
                .into_iter()
                .chain([mesh.uvs.as_flattened()])
                .flatten()
            {
                self.add(&x.to_le_bytes());
            }
            for point in mesh.triangles.as_flattened() {
                self.add(&point.to_le_bytes());
            }
        }
    }

    /// What each camera sees.
    fn cameras(&mut self, project: &Project) {
        for (id, (scene, placement)) in &project.placements {
            let entity = project.entities.get(&placement.entity);
            if entity.is_some_and(|entity| matches!(entity.body, Body::Camera(_))) {
                for i in 0..240 {
                    let time = Time::from_flicks(i * FLICKS_PER_SECOND / 60);
                    self.moment(&evaluate_scene(project, *scene, Some(*id), time).moment);
                }
            }
        }
    }

    /// All that was calculated for it.
    fn moment(&mut self, moment: &Moment) {
        let Camera {
            place,
            focal_mm: lens,
            sensor_mm: [width, height],
            focus_m,
            ..
        } = moment.camera;
        self.numbers([lens, width, height].into_iter().chain(focus_m));
        for thing in moment.all() {
            self.add(&thing.number.to_le_bytes());
            self.add(&thing.mesh.0.to_le_bytes());
            self.add(&[u8::from(thing.seen)]);
            self.numbers(thing.surface.base_color.map(f64::from));
        }
        for Place { at, turn } in moment.all().map(|thing| thing.place).chain([place]) {
            self.numbers(at);
            self.numbers(turn.columns().into_iter().flatten());
        }
    }
}
