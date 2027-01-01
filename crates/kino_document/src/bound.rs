//! What goes along with a marker, and to what a marker is attached in the end.

use kino_math::Time;

use crate::change::Step;
use crate::files::Project;
use crate::id::{MarkerId, SceneId};
use crate::records::{Layer, Motion};
use crate::scene_records::{Anchor, Home, Row, RowId};
use crate::value::Key;

/// A point or a key that goes along with something.
#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    /// Where it is written in the motion.
    pub path: Vec<Step>,
    /// What it goes along with.
    pub anchor: Anchor,
    /// Its own time.
    pub t: Time,
}

/// That to which something is attached in the end, however many markers are in between.
#[derive(Clone, Debug, PartialEq)]
pub struct Root {
    /// What that is, as in [`Anchor`].
    pub to: String,
    /// Which one.
    pub of: Option<String>,
    /// How much later than that it is.
    pub offset: Time,
    /// Where the last marker on the way is written, if there is any.
    pub home: Option<Home>,
}

/// Why something is attached to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost(pub String);

fn keys<T>(all: &[Key<T>], to: &[Step], bound: &mut Vec<Bound>) {
    for (n, key) in all.iter().enumerate() {
        let path = [to, &[Step::Field("keys"), Step::At(n)]].concat();
        bound.extend(key.anchor.clone().map(|anchor| Bound {
            path,
            anchor,
            t: key.t,
        }));
    }
}

fn bound_in(layer: &Layer, to: &[Step], bound: &mut Vec<Bound>) {
    let way = |names: &[&'static str]| -> Vec<Step> {
        let names = names.iter().map(|name| Step::Field(name));
        to.iter().cloned().chain(names).collect()
    };
    const XYZ: [&str; 3] = ["x", "y", "z"];
    if let Some(position) = &layer.position {
        for (n, point) in position.path.iter().flat_map(|is| &is.points).enumerate() {
            if let Some((anchor, t)) = point.anchor.clone().zip(point.t) {
                let mut path = way(&["position", "path", "points"]);
                path.push(Step::At(n));
                bound.push(Bound { path, anchor, t });
            }
        }
        let axes = position.axes.iter().flat_map(|axes| axes.all());
        for (axis, name) in axes.zip(XYZ) {
            keys(&axis.keys, &way(&["position", "axes", name]), bound);
        }
    }
    let axes = layer.facing.as_ref().and_then(|is| is.axes.as_ref());
    for (axis, name) in axes.iter().flat_map(|axes| axes.all()).zip(XYZ) {
        keys(&axis.keys, &way(&["facing", "axes", name]), bound);
    }
    for (n, channel) in layer.channels.iter().enumerate() {
        let mut path = way(&["channels"]);
        path.push(Step::At(n));
        keys(&channel.keys, &path, bound);
    }
}

impl Layer {
    /// All points and keys in it that go along with something.
    #[must_use]
    pub fn bound(&self) -> Vec<Bound> {
        let mut bound = Vec::new();
        bound_in(self, &[], &mut bound);
        bound
    }
}

impl Motion {
    /// All points and keys that go along with something.
    #[must_use]
    pub fn bound(&self) -> Vec<Bound> {
        let mut bound = Vec::new();
        for (take, is) in self.takes.iter().enumerate() {
            for (layer, is) in is.layers.iter().enumerate() {
                let to = [
                    Step::Field("takes"),
                    Step::At(take),
                    Step::Field("layers"),
                    Step::At(layer),
                ];
                bound_in(is, &to, &mut bound);
            }
        }
        bound
    }
}

impl Project {
    /// Goes from one marker to the next until something is no marker.
    ///
    /// # Errors
    /// When one of them is not there, or they only lead to each other.
    pub fn root(&self, anchor: &Anchor) -> Result<Root, Lost> {
        let mut root = Root {
            to: anchor.to.clone(),
            of: anchor.of.clone(),
            offset: anchor.offset,
            home: None,
        };
        let mut lost = anchor.lost;
        // No way without a circle is longer.
        for _ in 0..=self.rows.len() {
            if lost {
                break;
            }
            if root.to != "marker" {
                return Ok(root);
            }
            let id = root.of.as_deref().and_then(MarkerId::parse);
            let is = id.and_then(|id| self.rows.get(&RowId::Marker(id)));
            let Some((home, Row::Marker(marker))) = is else {
                break;
            };
            let Anchor { to, of, offset, .. } = marker.anchor.clone();
            let offset = offset.flicks().saturating_add(root.offset.flicks());
            root = Root {
                to,
                of,
                offset: Time::from_flicks(offset),
                home: Some(*home),
            };
            lost = marker.anchor.lost;
        }
        let what = if root.to.is_empty() {
            "thing"
        } else {
            &root.to
        };
        let why = format!("the {what} that it was attached to is not there any more");
        Err(Lost(why))
    }

    /// The moment of a scene at which a marker is, when it goes along with one.
    #[must_use]
    pub fn marker_in_scene(&self, id: MarkerId) -> Option<(SceneId, Time)> {
        let Some((_, Row::Marker(marker))) = self.rows.get(&RowId::Marker(id)) else {
            return None;
        };
        let root = self.root(&marker.anchor).ok()?;
        let scene = SceneId::parse(root.of.as_deref()?)?;
        let there = root.to == "scene" && self.scenes.contains_key(&scene);
        there.then_some((scene, root.offset))
    }
}
