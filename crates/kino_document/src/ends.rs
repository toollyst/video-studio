//! Where the long rows of a project end, so that adding to one does not go through all of it.

use std::collections::BTreeMap;

use crate::change::Place;
use crate::files::Project;
use crate::id::SceneId;
use crate::order::Order;

/// A row that can be very long: what stands in a scene, or all entities.
type Row = Option<SceneId>;

/// The last order in every row that somebody asked for. What is no part of the project itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ends(BTreeMap<Row, Option<Order>>);

/// Two projects are the same whatever was asked about them.
impl PartialEq for Ends {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Ends {
    /// The row of this record is another one now. The next who asks has to look again.
    pub(crate) fn forget(&mut self, at: &Place) {
        if let Some(row) = row_of(at) {
            self.0.remove(&row);
        }
    }
}

fn row_of(at: &Place) -> Option<Row> {
    match at {
        Place::Entity(_) => Some(None),
        Place::Placement(scene, _) => Some(Some(*scene)),
        _ => None,
    }
}

impl Project {
    /// The last order among everything in this scene, and without one among all entities. `None`
    /// when nothing is there.
    pub fn end(&mut self, row: Option<SceneId>) -> Option<&Order> {
        let last = self.ends.0.entry(row);
        let last = last.or_insert_with(|| {
            let last = match row {
                None => self.entities.values().map(|entity| &entity.order).max(),
                Some(scene) => {
                    let all = self.placements.values();
                    let here = all.filter(|(stands_in, _)| *stands_in == scene);
                    here.map(|(_, placement)| &placement.order).max()
                }
            };
            last.cloned()
        });
        last.as_ref()
    }

    /// This record is new.
    pub(crate) fn came(&mut self, at: &Place) {
        let order = match at {
            Place::Entity(id) => self.entities.get(id).map(|entity| &entity.order),
            Place::Placement(_, id) => self.placements.get(id).map(|(_, is)| &is.order),
            _ => None,
        };
        let last = row_of(at).and_then(|row| self.ends.0.get_mut(&row));
        if let Some(last) = last
            && last.as_ref() < order
        {
            *last = order.cloned();
        }
    }
}
