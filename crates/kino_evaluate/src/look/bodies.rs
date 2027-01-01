//! Where the parts of an entity are in it, and what each of them is.

use kino_document::{Body, Entity, Own, Part, PartAt};
use kino_frame::Place;
use kino_math::color::light;
use kino_math::{Mat3, Quat, Time, add};

use crate::few::Few;
use crate::frame::times;
use crate::look::shape::Shape;
use crate::scene::{What, what};
use crate::way::facing::{Axes, apply};

const STILL: Axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Where something in an entity is, seen from that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Within {
    at: [f64; 3],
    /// With how large it is.
    axes: Axes,
    turn: Quat,
}

impl Within {
    const SAME: Self = Self {
        at: [0.0; 3],
        axes: STILL,
        turn: Quat([0.0, 0.0, 0.0, 1.0]),
    };

    fn of(at: &PartAt) -> Option<Self> {
        let turn = Quat(at.q.q());
        let turned = turn.to_axes()?;
        let axes = [0, 1, 2].map(|i| turned[i].map(|x| x * at.s[i]));
        let at = at.p;
        Some(Self { at, axes, turn })
    }

    /// What `self` is in goes on in something else.
    fn in_that(&self, that: &Self) -> Self {
        Self {
            at: add(that.at, apply(&that.axes, self.at)),
            axes: times(&that.axes, &self.axes),
            turn: that.turn * self.turn,
        }
    }
}

/// One thing that an entity shows, and where in it that is. `within` is `None` for all that is
/// just where the entity is, as most are.
pub(crate) struct Shown {
    pub what: What,
    /// Whether it is somewhere else than the entity, or turned another way.
    pub is_moved: bool,
    within: Option<Box<Within>>,
}

/// An entity where it stands.
pub(crate) struct Stood {
    pub at: [f64; 3],
    /// With how large it is, and without that.
    pub axes: Axes,
    pub turn: Axes,
    pub q: [f64; 4],
}

impl Stood {
    /// Around the origin, so many times as large.
    pub fn at_the_origin(scale: f64) -> Self {
        Self {
            at: [0.0; 3],
            axes: STILL.map(|axis| axis.map(|x| x * scale)),
            turn: STILL,
            q: Within::SAME.turn.0,
        }
    }
}

impl Shown {
    /// Where it is when the entity stands like this, and how it is turned alone.
    pub fn place(&self, on: &Stood) -> (Place, Axes, [f64; 4]) {
        // Nobody sees how large a camera, a light or a point is.
        let is_shape = matches!(self.what, What::Shape(..));
        let own = if is_shape { &on.axes } else { &on.turn };
        let (at, axes, q) = match &self.within {
            None => (on.at, *own, on.q),
            Some(is) => {
                let turned = || STILL.map(|axis| apply(&on.turn, is.turn.turn(axis)));
                let axes = if is_shape {
                    times(own, &is.axes)
                } else {
                    turned()
                };
                let at = add(on.at, apply(&on.axes, is.at));
                (at, axes, (Quat(on.q) * is.turn).0)
            }
        };
        let turn = Mat3(axes.map(|axis| axis.map(|x| x as f32)));
        (Place { at, turn }, axes, q)
    }
}

/// Where a part is in its entity, whether all that it goes along with is on, and what is not as
/// it says.
fn within(entity: &Entity, own: Option<&Own>, name: &str) -> (Option<Within>, bool, Vec<String>) {
    let part = |name: &str| match own {
        Some(own) => own.part(name),
        None => entity.parts.get(name),
    };
    let (mut all, mut is_on, mut say) = (None::<Within>, true, Vec::new());
    let mut next = part(name);
    // Whoever writes a circle is told so by a rule, and it ends here.
    for _ in 0..=entity.parts.len() {
        let Some(is) = next else { break };
        is_on &= is.on;
        if is.at != PartAt::default() {
            let own = Within::of(&is.at);
            if own.is_none() {
                say.push("one of its parts is turned in a way that nobody can calculate".into());
            }
            let own = own.unwrap_or(Within::SAME);
            all = Some(all.map_or(own, |below| below.in_that(&own)));
        }
        next = is.parent.as_deref().and_then(|parent| {
            let found = part(parent);
            if found.is_none() {
                say.push(format!("its part \"{parent}\" is not there"));
            }
            found
        });
    }
    (all, is_on, say)
}

impl Shown {
    /// The cross where an empty entity stands, so that somebody can see and take it. It is over
    /// the picture, as every point is, and in no film.
    pub fn nothing(color: [f64; 3]) -> Self {
        Self {
            what: What::Point("cross", color.map(|x| light(x) as f32), None),
            is_moved: false,
            within: None,
        }
    }
}

/// All that an entity shows at `time`, and what is not as it should be. When nothing of it can be
/// shown, that is why.
pub(crate) fn all_of(
    entity: &Entity,
    own: Option<&Own>,
    time: Time,
) -> Result<(Few<Shown>, Vec<String>), String> {
    let materials = own.map_or(&entity.materials, |own| &*own.materials);
    let (mut all, mut say) = (Few::default(), Vec::new());
    let mut whys = Vec::new();
    // What is in a group stands by itself.
    let all_parts = entity.bodies();
    for (name, part) in all_parts.filter(|(_, part)| !matches!(part.body, Body::Group(_))) {
        let part = own.and_then(|own| own.part(name)).unwrap_or(part);
        let (within, is_on, why) = within(entity, own, name);
        if !is_on {
            continue;
        }
        say.extend(why);
        match what(part, materials, time) {
            Ok(what) => all.push(Shown {
                what,
                is_moved: within.is_some(),
                within: within.map(Box::new),
            }),
            Err(why) => whys.push(why),
        }
    }
    if all.is_empty() && !whys.is_empty() {
        return Err(whys.remove(0));
    }
    say.extend(whys);
    Ok((all, say))
}

/// The parts of an entity that are shapes as they are written, each with where it is in that.
pub(crate) fn shapes_of(entity: &Entity) -> Vec<(Shape, Place)> {
    let on = Stood::at_the_origin(1.0);
    let all = all_of(entity, None, Time::default()).map_or(Few::default(), |(all, _)| all);
    let shapes = all.into_iter().filter_map(|one| match one.what {
        What::Shape(shape, ..) => Some((shape, one.place(&on).0)),
        _ => None,
    });
    shapes.collect()
}

/// Whether the middle of what is seen of an entity can be beside the place where it stands.
pub(crate) fn is_beside(entity: &Entity) -> bool {
    let mut all = entity.bodies();
    let first = all.next();
    let is_plain = |part: &Part| part.at == PartAt::default() && part.parent.is_none();
    let is_one = all.next().is_none() && first.is_none_or(|(_, part)| is_plain(part));
    let on_floor = |body: &Body| {
        let shape = Shape::of(body, Time::default()).and_then(Result::ok);
        shape.map(|shape| shape.on_floor)
    };
    let shape = first.and_then(|(_, part)| on_floor(&part.body));
    match is_one {
        true => shape.is_some_and(|on_floor| on_floor || entity.pivot != [0.0; 3]),
        false => true,
    }
}
