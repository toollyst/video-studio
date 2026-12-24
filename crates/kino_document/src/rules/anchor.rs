//! V-12: what is attached to something does not come back to itself.

use std::collections::{BTreeMap, BTreeSet};

use super::cycle::{ALWAYS, Arrow, Grain, Round, Since};
use super::{Broken, Rule, layers, motion, way};
use crate::change::{Place, Step};
use crate::files::Project;
use crate::scene_records::{Act, Anchor, Row, RowId};

pub fn look(project: &Project, since: Since, out: &mut Vec<Broken>) {
    let mut whose = None;
    let name = |grain: &Grain| {
        let name = project.name(grain.at);
        let act = Some(&grain.part).filter(|act| !act.is_empty());
        act.map_or_else(|| name.clone(), |act| format!("{act} of {name}"))
    };
    let round = Round {
        rule: Rule::Anchor,
        fix: "attach one of these to something else, or give it a moment of its own",
        // The moment that was found last is still there.
        stops: false,
        grains: &|at, _, to| grains(project, at, to),
        arrows: &mut |grain| arrows(project, grain, &mut whose),
        name: &name,
    };
    round.look(project, since, out);
}

fn anchor(row: &Row) -> Option<&Anchor> {
    match row {
        Row::Title(row) => Some(&row.anchor),
        Row::Marker(row) => Some(&row.anchor),
        Row::Sound(row) => Some(&row.anchor),
        Row::Score(row) => Some(&row.anchor),
        Row::Note(row) => Some(&row.anchor),
        _ => None,
    }
}

/// Everything that is done in a motion, and the way to when it begins.
fn acts(project: &Project, at: Place) -> impl Iterator<Item = (Vec<Step>, &Act)> {
    let layers = motion(project, at).into_iter().flat_map(layers);
    layers.flat_map(|(_, to, layer)| {
        let acts = layer.acts.iter().enumerate();
        acts.map(move |(i, act)| (way(&to, "acts.#.start", &[i]), act))
    })
}

fn grains(project: &Project, at: Place, to: &mut BTreeSet<Grain>) {
    if let Place::Row(_, id) = at
        && let Some((_, row)) = project.rows.get(&id)
        && anchor(row).is_some()
    {
        to.insert(Grain::of(at));
    }
    to.extend(acts(project, at).map(|(_, act)| Grain {
        part: act.id.to_string(),
        ..Grain::of(at)
    }));
}

/// `whose` says in which motion something is done.
fn arrows(
    project: &Project,
    from: &Grain,
    whose: &mut Option<BTreeMap<String, Place>>,
) -> Vec<Arrow> {
    let during = ALWAYS;
    let attached = |path: Vec<Step>, anchor: &Anchor| {
        let id = RowId::parse(anchor.of.as_ref()?)?;
        let to = Grain::of(Place::Row(project.rows.get(&id)?.0, id));
        let says = Some((from.at, path, "is attached to"));
        Some(Arrow { to, during, says })
    };
    if let Place::Row(_, id) = from.at {
        let anchor = project.rows.get(&id).and_then(|(_, row)| anchor(row));
        let to = anchor.and_then(|is| attached(way(&[], "anchor.of", &[]), is));
        return to.into_iter().collect();
    }
    let mut own = acts(project, from.at);
    let Some((path, act)) = own.find(|(_, act)| act.id.to_string() == from.part) else {
        return Vec::new();
    };
    let anchor = act.start.anchor.as_ref();
    let to = anchor.and_then(|is| attached(way(&path, "anchor.of", &[]), is));
    let mut to: Vec<Arrow> = to.into_iter().collect();
    if let Some(after) = act.start.after {
        let at = if acts(project, from.at).any(|(_, act)| act.id == after) {
            Some(from.at)
        } else {
            let whose = whose.get_or_insert_with(|| {
                let mut whose = BTreeMap::new();
                for at in project.pointing() {
                    for (_, act) in acts(project, at) {
                        whose.entry(act.id.to_string()).or_insert(at);
                    }
                }
                whose
            });
            whose.get(&after.to_string()).copied()
        };
        to.extend(at.map(|at| Arrow {
            to: Grain {
                part: after.to_string(),
                ..Grain::of(at)
            },
            during,
            says: Some((from.at, way(&path, "after", &[]), "comes after")),
        }));
    }
    to
}
