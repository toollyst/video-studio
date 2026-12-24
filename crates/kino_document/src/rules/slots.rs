//! V-14: the edits of an entity stand in the order in which they are made.

use super::{Broken, Rule, field};
use crate::change::{Place, Step};
use crate::files::Project;

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    let Place::Entity(id) = at else { return };
    let Some(entity) = project.entities.get(&id) else {
        return;
    };
    let Some([edit, later]) = entity.wrong_order() else {
        return;
    };
    let mut all = entity.edits.iter();
    let i = all.position(|one| std::ptr::eq(one, edit)).unwrap_or(0);
    let name = |edit: &crate::entity_records::Edit| format!("\"{}\" {}", edit.slot, edit.id);
    let (first, second) = (name(edit), name(later));
    let say = format!(
        "in the edits of {}, {first} has to come before {second}",
        project.call(at)
    );
    let fix = format!("move {first} up, before {second}");
    let path = vec![field("edits"), Step::At(i)];
    out.push(Broken::new(Rule::Slots, at, path, say, fix));
}
