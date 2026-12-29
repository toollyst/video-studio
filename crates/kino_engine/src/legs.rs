//! How something moves from point to point, in numbers that somebody can say.

use std::collections::BTreeMap;

use kino_commands::Envelope;
use kino_document::{Field, Is, Json, LayerId, Pace, PlacementId, PointId, Project};
use kino_evaluate::{Leg, Legs, Way, legs_of, way_of};

use crate::clock::{clock_of, seen};
use crate::outline::{object, or_nothing, text};

type Both = (Way, Legs);

fn both(project: &Project, id: PlacementId, into: Option<LayerId>) -> Result<Both, String> {
    let way = way_of(project, id, into)?;
    let legs = legs_of(&project.settings.calc, &way.points);
    Ok((way, legs))
}

/// The answer to `motion.legs`.
pub fn legs(project: &Project, id: PlacementId, into: Option<LayerId>) -> Result<Json, String> {
    let clock = clock_of(project, id).map_err(|refusal| refusal.say)?;
    let (Way { points, .. }, Legs { points: is, legs }) = both(project, id, into)?;
    let ids: Vec<_> = points.iter().map(|point| text(point.id)).collect();
    let points = points.iter().zip(&is).map(|(point, is)| {
        object([
            ("id", text(point.id)),
            ("name", or_nothing(point.name.as_ref())),
            ("t", point.t.map(|t| seen(clock, t)).write()),
            ("own", point.t.write()),
            (
                "passes",
                is.at
                    .filter(|_| point.t.is_none())
                    .map(|t| seen(clock, t))
                    .write(),
            ),
            ("stay", point.stay.write()),
            ("arrive", point.arrive.write()),
            ("leave", point.leave.write()),
            ("in", is.speeds[0].write()),
            ("out", is.speeds[1].write()),
        ])
    });
    let legs = legs.iter().map(|leg| {
        object([
            ("from", ids[leg.from].clone()),
            ("to", ids[leg.to].clone()),
            ("meters", leg.meters.write()),
            ("time", leg.time.write()),
            ("speed", leg.speed().write()),
            ("kmh", (leg.speed() * 3.6).write()),
        ])
    });
    Ok(object([
        ("points", Is::List(points.collect()).into()),
        ("legs", Is::List(legs.collect()).into()),
    ]))
}

/// At which point something is slower than somebody said: what was said, and what it is.
type Slower = BTreeMap<(PointId, &'static str), [f64; 2]>;

fn slower(project: &Project, id: PlacementId, into: Option<LayerId>) -> Slower {
    let Ok((Way { points, .. }, Legs { points: is, legs })) = both(project, id, into) else {
        return Slower::new();
    };
    let ends = legs.iter().flat_map(|Leg { from, to, .. }| {
        let (leaves, comes) = ((*from, 1, "leave"), (*to, 0, "arrive"));
        let said = [&points[*from].leave, &points[*to].arrive];
        [leaves, comes].into_iter().zip(said)
    });
    let ends = ends.filter_map(|((at, side, what), said)| match said {
        Pace::Speed(said) if *said > is[at].speeds[side] => {
            Some(((points[at].id, what), [*said, is[at].speeds[side]]))
        }
        _ => None,
    });
    ends.collect()
}

/// A command about when something is where on its path, before it is done.
pub struct Paced {
    placement: PlacementId,
    into: Option<LayerId>,
    before: Slower,
}

impl Paced {
    pub fn of(project: &Project, command: &Envelope) -> Option<Self> {
        let paces = [
            "motion.setSpeed",
            "motion.setArrive",
            "motion.setLeave",
            "motion.setPointTime",
            "motion.clearPointTime",
            "motion.evenSpeed",
            "motion.setStay",
        ];
        if !paces.contains(&command.name.as_str()) {
            return None;
        }
        let id = |name| command.args.get(name)?.is.text();
        let placement = PlacementId::parse(id("placement")?)?;
        let into = id("into").and_then(LayerId::parse);
        Some(Self {
            placement,
            into,
            before: slower(project, placement, into),
        })
    }

    /// What came out slower than it was said, unless it was so before.
    pub fn less(self, project: &Project) -> Option<Json> {
        let mut now = slower(project, self.placement, self.into);
        now.retain(|at, is| self.before.get(at) != Some(is));
        let rows = now.into_iter().map(|((point, what), [asked, is])| {
            object([
                ("point", text(point)),
                ("what", text(what)),
                ("asked", asked.write()),
                ("is", is.write()),
            ])
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| Is::List(rows).into())
    }
}
