//! The shapes that are only numbers.

use kino_document::{Body, Length};
use kino_frame::MeshKey;
use kino_math::Time;
use kino_mesh::{Drawn, Mesh, Model};

use crate::layers::drawn::from_0;
use crate::scene::now;

/// How long a cell of a wide ground is, in metres, and how many there are to a side at most.
const CELL: f64 = 100.0;
const MOST_CELLS: f64 = 64.0;

/// Which one it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Form {
    Box = 1,
    Ball,
    Plane,
    Cylinder,
    Cone,
    Capsule,
    Stairs,
    Ramp,
}

/// A shape by its measures, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Which one.
    pub form: Form,
    /// How large the box around it is: width, height and depth.
    pub size: [f64; 3],
    /// The radius of the edges of a box, and how long the straight part of a capsule is.
    pub part: f64,
    /// Of how many pieces it is made, as [`Body::counts`] says it.
    pub pieces: [u32; 2],
    /// Whether it stands on its origin, and does not have it in its middle.
    pub on_floor: bool,
}

impl Shape {
    /// A box around the origin.
    #[must_use]
    pub fn block(size: [f64; 3]) -> Self {
        Self {
            form: Form::Box,
            size,
            part: 0.0,
            pieces: [0; 2],
            on_floor: false,
        }
    }

    /// The shape of a body as it is written down. `None` when that is no shape, or a measure of
    /// it changes.
    #[must_use]
    pub fn written(body: &Body) -> Option<Self> {
        let mut all = body.lengths().into_iter().flatten();
        let fixed = all.all(|(_, is)| is.fixed().is_some());
        Self::of(body, Time::default())?.ok().filter(|_| fixed)
    }

    /// The shape of a body at `time`. `None` when that is no shape.
    pub(crate) fn of(body: &Body, time: Time) -> Option<Result<Self, String>> {
        let form = match body {
            Body::Box(_) => Form::Box,
            Body::Ball(_) => Form::Ball,
            Body::Cylinder(_) => Form::Cylinder,
            Body::Cone(_) => Form::Cone,
            Body::Plane(_) => Form::Plane,
            Body::Capsule(_) => Form::Capsule,
            Body::Stairs(_) => Form::Stairs,
            Body::Ramp(_) => Form::Ramp,
            _ => return None,
        };
        let on_floor = body.origin() == Some("floor") && form != Form::Plane;
        let measures = || {
            let mut all = [[0.0; 3]; 2];
            for (all, (_, is)) in all.iter_mut().zip(body.lengths().into_iter().flatten()) {
                *all = read(is, time)?.map(from_0);
            }
            Ok(all)
        };
        let shape = measures().map(|[one, [part, ..]]| {
            let ([radius, z, _], wide) = (one, 2.0 * one[0]);
            let (size, part) = match form {
                Form::Box => (one, part),
                Form::Stairs | Form::Ramp => (one, 0.0),
                Form::Plane => ([radius, 0.0, z], 0.0),
                Form::Ball => ([wide; 3], 0.0),
                Form::Cylinder | Form::Cone => ([wide, part, wide], 0.0),
                Form::Capsule => ([wide, part + wide, wide], part),
            };
            let pieces = body.counts().map(|is| {
                let (_, is, [least, most]) = is.unwrap_or_default();
                is.clamp(least, most) as u32
            });
            // Without round edges it is the same box, whatever those would be made of.
            let has_pieces = form != Form::Box || part > 0.0;
            Self {
                form,
                size,
                part,
                pieces: if has_pieces { pieces } else { [0; 2] },
                on_floor,
            }
        });
        Some(shape)
    }

    /// Its points and faces.
    #[must_use]
    pub fn model(self) -> Model {
        let Self {
            form,
            size,
            part,
            pieces: [n, m],
            on_floor,
        } = self;
        let ([wide, high, deep], radius) = (size, size[0] / 2.0);
        let model = match form {
            Form::Box => Model::rounded(size, part, n),
            Form::Ball => Model::ball(radius as f32, n, m),
            Form::Plane => Model::plane([wide, deep].map(|x| x as f32)),
            Form::Cylinder => Model::cylinder(radius, high, n),
            Form::Cone => Model::cone(radius, high, n),
            Form::Capsule => Model::capsule(radius, part, n, m),
            Form::Stairs => Model::stairs(size, n),
            Form::Ramp => Model::ramp(size),
        };
        if on_floor { model.on_floor() } else { model }
    }

    /// What is drawn of it. What is flat in one direction is still seen, like a photo.
    #[must_use]
    pub fn drawn(self) -> Drawn {
        let size = self.size.map(|x| x.max(1e-9));
        Self { size, ..self }.model().draw(0)
    }

    /// The same as a graphics card gets it. A wide ground is cut into cells: in a triangle of
    /// several kilometres a place right in front of the camera is told too far beside where it is,
    /// and lies in its own shadow.
    #[must_use]
    pub fn mesh(self) -> Mesh {
        let [wide, _, deep] = self.size;
        let cells = [wide, deep].map(|x| (x / CELL).ceil().clamp(1.0, MOST_CELLS) as u32);
        if self.form == Form::Plane && cells != [1; 2] {
            return kino_mesh::plane_of([wide, deep].map(|x| x as f32), cells);
        }
        self.drawn().mesh
    }

    /// Where the middle of the box around it is, seen from its origin.
    #[must_use]
    pub fn middle(self) -> [f64; 3] {
        let up = if self.on_floor {
            self.size[1] / 2.0
        } else {
            0.0
        };
        [0.0, up, 0.0]
    }

    /// The same for the same shape, and another one as soon as a measure changes.
    pub(crate) fn key(self) -> MeshKey {
        let [a, b, c] = self.size.map(f64::to_bits);
        let [n, m] = self.pieces.map(u64::from);
        let kind = self.form as u64 | u64::from(self.on_floor) << 8;
        // FNV-1a.
        let bytes = [kind, a, b, c, self.part.to_bits(), n | m << 32];
        let bytes = bytes.into_iter().flat_map(u64::to_le_bytes);
        MeshKey(bytes.fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        }))
    }
}

fn read(is: Length, time: Time) -> Result<[f64; 3], String> {
    Ok(match is {
        Length::One(is) => [now(is, "shape", time)?, 0.0, 0.0],
        Length::Two(is) => {
            let [a, b] = now(is, "shape", time)?;
            [a, b, 0.0]
        }
        Length::Three(is) => now(is, "shape", time)?,
    })
}
