//! Whether anything that is written about something can make it another one at another moment.
//!
//! Every record is taken apart here with all of its fields, so that nobody can add one without
//! saying what it does: what is wrongly taken for standing still stays as it was. A test looks
//! for what is passed over and is about time. What is not calculated yet counts as moving
//! wherever it could be about that.

use kino_document::{
    Along, At, Axes, BallSize, Body, BoxSize, Channel, Entity, Facing, Layer, LookAt, Map,
    Material, Motion, Parent, Path, Placement, PlaneSize, Point, Position, ShapeBody, Show,
    SunBody, Take, Target, Tile, TurnAxes, Variants,
};

use crate::stack::that_count;
use crate::stand::Found;
use crate::surface::changes;

/// Whether it moves by itself. Whether what it needs does is for the order to say.
pub(crate) fn moves_itself(found: &Found) -> bool {
    // What cannot be calculated cannot be at any time.
    let is = found.is.as_ref();
    is.is_ok_and(|(is, entity)| placement_moves(is) || entity_moves(entity))
        || found.motion.is_some_and(motion_moves)
        || found.on_top().any(layer_moves)
}

fn placement_moves(is: &Placement) -> bool {
    let Placement {
        id: _,
        entity: _,
        order: _,
        label: _,
        parent:
            None
            | Some(Parent {
                placement: _,
                part: _,
                inherit_scale: _,
                unknown: _,
            }),
        at:
            At {
                p,
                q,
                s,
                k: _,
                unknown: _,
            },
        pinned: _,
        release: _,
        was: _,
        states,
        show:
            Show {
                picture: _,
                shadow: _,
                mirror: _,
                holdout: _,
                catcher: _,
                unknown: _,
            },
        // Whatever moment it is for it, it is the same then.
        clock: _,
        overrides,
        unknown: _,
    } = is;
    let stands = p.fixed().is_some() && q.fixed().is_some() && s.fixed().is_some();
    !stands || !states.is_empty() || !overrides.is_empty()
}

fn motion_moves(motion: &Motion) -> bool {
    let Motion {
        placement: _,
        active: _,
        takes,
        unknown: _,
    } = motion;
    let performed = takes.iter().any(|take| {
        let Take {
            id: _,
            name: _,
            range: _,
            layers: _,
            performance,
            stars: _,
            status: _,
            locked: _,
            unknown: _,
        } = take;
        performance.is_some()
    });
    performed || that_count(motion).any(layer_moves)
}

fn layer_moves(layer: &Layer) -> bool {
    let Layer {
        id: _,
        from: _,
        mode: _,
        add_by: _,
        position,
        facing,
        name: _,
        weight,
        mask: _,
        fields: _,
        on: _,
        solo: _,
        locked: _,
        acts,
        clips,
        body,
        face,
        channels,
        rig,
        focus,
        unknown: _,
    } = layer;
    let acts = !(acts.is_empty() && clips.is_empty() && body.is_empty() && face.is_empty());
    weight.fixed().is_none()
        || position.as_ref().is_some_and(position_moves)
        || facing.as_ref().is_some_and(facing_moves)
        || channels.iter().any(channel_moves)
        || acts
        || rig.is_some()
        || !focus.is_empty()
}

fn position_moves(position: &Position) -> bool {
    let Position {
        path,
        axes,
        raw,
        follow,
        spans,
        unknown: _,
    } = position;
    let path = path.as_ref().is_some_and(|path| {
        let Path {
            points,
            early: _,
            unknown: _,
        } = path;
        points.iter().any(point_moves)
    });
    path || axes.as_ref().is_some_and(axis_moves)
        || raw.is_some()
        || follow.is_some()
        || !spans.is_empty()
}

/// Without a moment it only bends the path, however fast it says something passes.
fn point_moves(point: &Point) -> bool {
    let Point {
        id: _,
        name: _,
        p: _,
        t,
        stay: _,
        arrive: _,
        leave: _,
        shape: _,
        r#in: _,
        out: _,
        anchor,
        unknown: _,
    } = point;
    t.is_some() || anchor.is_some()
}

fn facing_moves(facing: &Facing) -> bool {
    let Facing {
        // It needs a path with moments.
        along:
            None
            | Some(Along {
                reach: _,
                backwards: _,
                tilt: _,
                unknown: _,
            }),
        at:
            None
            | Some(LookAt {
                target:
                    Target {
                        entity: _,
                        placement: _,
                        inside: _,
                        part: _,
                        surface: _,
                        p: _,
                        unknown: _,
                    },
                screen: _,
                when: _,
                soft: _,
                room: _,
                unknown: _,
            }),
        keys,
        axes,
        raw,
        spans,
        unknown: _,
    } = facing;
    axes.as_ref().is_some_and(axes_move) || !keys.is_empty() || raw.is_some() || !spans.is_empty()
}

fn axis_moves(axes: &Axes) -> bool {
    let Axes {
        x,
        y,
        z,
        unknown: _,
    } = axes;
    [x, y, z].into_iter().any(|axis| !axis.keys.is_empty())
}

/// Its angles as they are written and their order turn nothing, only their keys do.
fn axes_move(axes: &TurnAxes) -> bool {
    let TurnAxes {
        x,
        y,
        z,
        order: _,
        unknown: _,
    } = axes;
    [x, y, z].into_iter().any(|axis| !axis.keys.is_empty())
}

fn channel_moves(channel: &Channel) -> bool {
    let Channel {
        on: _,
        field: _,
        keys,
        unknown: _,
    } = channel;
    !keys.is_empty()
}

fn entity_moves(entity: &Entity) -> bool {
    let Entity {
        id: _,
        name: _,
        order: _,
        kind: _,
        category: _,
        body,
        forward: _,
        pivot: _,
        scale: _,
        cruise: _,
        materials,
        parts: _,
        edits,
        releases: _,
        variants:
            Variants {
                axes: _,
                sets,
                unknown: _,
            },
        wearing: _,
        rig_map: _,
        standin: _,
        physics,
        locked: _,
        source: _,
        code,
        unknown: _,
    } = entity;
    let later = !edits.is_empty() || !sets.is_empty() || physics.is_some() || !code.is_empty();
    later || body_moves(body) || changes(materials)
}

fn body_moves(body: &Body) -> bool {
    match body {
        Body::Box(is) => {
            let BoxSize { size, unknown: _ } = params(is);
            size.fixed().is_none()
        }
        Body::Ball(is) => {
            let BallSize { radius, unknown: _ } = params(is);
            radius.fixed().is_none()
        }
        Body::Plane(is) => {
            let PlaneSize { size, unknown: _ } = params(is);
            size.fixed().is_none()
        }
        Body::Sun(is) => {
            let SunBody { power, unknown: _ } = params(is);
            power.fixed().is_none()
        }
        // There are only a few of them, and a shot can say something else about the one it is
        // seen through.
        Body::Camera(_) | Body::Drawing(_) => true,
        Body::Other(_) => false,
    }
}

fn params<P>(body: &ShapeBody<P>) -> &P {
    let ShapeBody {
        shape: _,
        params,
        unknown: _,
    } = body;
    params
}

/// Whoever asks about all materials of an entity takes [`changes`], which remembers it.
pub(crate) fn material_moves(material: &Material) -> bool {
    let Material {
        base,
        layers,
        maps,
        look,
        unknown: _,
    } = material;
    base.values().any(|value| value.fixed().is_none())
        || maps.values().any(map_moves)
        || !layers.is_empty()
        || look.is_some()
}

fn map_moves(map: &Map) -> bool {
    let Map {
        asset: _,
        name: _,
        tiles,
        uv: _,
        channel: _,
        space: _,
        r#move,
        size,
        turn,
        repeat: _,
        lay: _,
        green: _,
        way: _,
        unknown: _,
    } = map;
    for Tile {
        tile: _,
        asset: _,
        unknown: _,
    } in tiles
    {}
    r#move.fixed().is_none() || size.fixed().is_none() || turn.fixed().is_none()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use kino_document::{Json, Names};

    use super::*;

    /// What the files look like, by the names of the records: the fields of each and their types.
    fn records() -> BTreeMap<String, Vec<(String, String)>> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../kino_document/src/shapes");
        let mut all: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for name in ["placements", "motion", "entity"] {
            let file = |n| std::fs::read_to_string(format!("{folder}/{name}.{n}.txt")).ok();
            let newest = (1..).map_while(file).last().unwrap();
            let mut own = String::new();
            for line in newest.lines() {
                match line.strip_prefix("  ").map(|line| line.split_once(' ')) {
                    None => own = line.split('<').next().unwrap().into(),
                    Some(Some((field, is))) => {
                        let fields = all.entry(own.clone()).or_default();
                        fields.push((field.to_string(), is.to_string()));
                    }
                    Some(None) => {}
                }
            }
        }
        all
    }

    /// The fields that are passed over in this text, and about time somewhere inside.
    fn passed_over(text: &str) -> BTreeSet<String> {
        let records = records();
        let is_code = |line: &&str| !line.trim_start().starts_with("//");
        let text: String = text.lines().filter(is_code).collect();
        let mut all = BTreeSet::new();
        for (record, fields) in &records {
            // Behind a space, or else it is the end of another name.
            for (at, _) in text.match_indices(&format!(" {record} {{")) {
                // Without what is taken apart inside it.
                let (mut depth, mut own) = (0, String::new());
                for x in text[at..].chars() {
                    depth -= i32::from(x == '}');
                    own.extend((depth == 1).then_some(x));
                    depth += i32::from(x == '{');
                    if x == '}' && depth == 0 {
                        break;
                    }
                }
                for one in own.split(',') {
                    let Some((name, "_")) = one.split_once(':').map(|(a, b)| (a, b.trim())) else {
                        continue;
                    };
                    let name = name.trim().trim_start_matches("r#").replace('_', "");
                    let field = fields.iter().find(|(is, _)| is.to_lowercase() == name);
                    let mut open: Vec<&str> = field.iter().map(|(_, is)| is.as_str()).collect();
                    let mut seen = BTreeSet::new();
                    while let Some(is) = open.pop() {
                        for word in is.split(|x: char| !x.is_alphanumeric()) {
                            if ["Time", "Key", "Keys", "Value"].contains(&word) {
                                all.insert(format!("{record}.{name}"));
                            } else if let Some((name, fields)) = records.get_key_value(word)
                                && seen.insert(name)
                            {
                                open.extend(fields.iter().map(|(_, is)| is.as_str()));
                            }
                        }
                    }
                }
            }
        }
        all
    }

    /// With two dots, or an underscore for something that is about time, a new field could be
    /// taken for standing still without anybody noticing.
    #[test]
    fn nothing_that_is_about_time_is_passed_over() {
        let own = include_str!("moves.rs");
        let own = &own[..own.find("#[cfg(test)]").unwrap()];
        assert!(!own.contains(".."));
        // Which moment it is for something is nothing to what is the same at all of them. How long
        // it stays is nothing without a moment, the length of a take does nothing, and
        // of its layers only those of the one that counts are looked at.
        let fine = ["Placement.clock", "Point.stay", "Take.layers", "Take.range"].map(String::from);
        assert_eq!(passed_over(own), BTreeSet::from(fine));
        let some = "Position.path Point.t Layer.facing Entity.edits ShapeBody.params BoxSize.size";
        for one in some.split(' ').chain(["Material.maps", "Placement.at"]) {
            let (record, field) = one.split_once('.').unwrap();
            let from = own.find(&format!("let {record} {{")).unwrap();
            let at = from + own[from..].find(&format!(" {field}")).unwrap() + 1 + field.len();
            let worse = format!("{}: _, x{}", &own[..at], &own[at..]);
            let found = passed_over(&worse);
            assert!(found.contains(one), "{one}: {found:?}");
        }
    }

    #[test]
    fn what_is_not_calculated_yet_counts_as_moving() {
        let read = |text: &str| Json::read(text, 1).unwrap();
        let entity = |change: &dyn Fn(&mut Entity)| {
            let mut entity = Entity::default();
            change(&mut entity);
            entity_moves(&entity)
        };
        assert!(!entity(&|_| ()));
        assert!(entity(&|is| is.edits.push(Default::default())));
        assert!(entity(&|is| is.variants.sets.push(Default::default())));
        assert!(entity(&|is| is.physics = Some(Default::default())));
        let camera = Body::of("camera", read("{}")).unwrap();
        assert!(body_moves(&camera) && !body_moves(&Body::default()));

        let point = |rest: &str| {
            let point = r#"{"id":"pt_00000000000000000000000001","p":[1,2,3]"#;
            point_moves(&read(&format!("{point}{rest}}}")).to().unwrap())
        };
        assert!(!point(r#","stay":3"#));
        assert!(point(r#","t":0"#) && point(r#","anchor":{"to":"bar"}"#));

        let mut motion = Motion::default();
        motion.takes.push(Take::default());
        assert!(!motion_moves(&motion));
        motion.takes[0].performance = Some("walk".into());
        assert!(motion_moves(&motion));

        let turned = |rest: &str| {
            let facing = format!(r#"{{"axes":{{"order":"XYZ"{rest}}}}}"#);
            facing_moves(&read(&facing).to().unwrap())
        };
        assert!(!turned("") && turned(r#","z":{"keys":[{"t":0,"v":1}]}"#));

        // It is remembered with the materials, and only as long as they stay the same.
        let mut materials: Names<Material> = read(r#"{"main":{},"other":{}}"#).to().unwrap();
        assert!(!changes(&materials));
        let turns = r#"{"maps":{"base_color":{"turn":{"keys":[{"t":0,"v":1}]}}}}"#;
        materials.insert("other".into(), read(turns).to().unwrap());
        assert!(changes(&materials));
    }
}
