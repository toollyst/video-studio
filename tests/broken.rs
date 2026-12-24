// How `broken.txt` is read, for the tests of every crate that looks at what is broken. A line has
// the rule, the record, what is changed in it while nothing is wrong, and where that is found when
// it is another place.

use kino_document::{Change, Json, Place, Project, Step};

pub const TABLE: &str = include_str!("broken.txt");

/// `pl_… at.s [1,0,1]`, where `-` takes the field away: the record, the way to the field, and
/// what comes there. With `&` between them there can be more.
pub fn sets(text: &str) -> Vec<(&str, Vec<Step>, Option<&str>)> {
    let sets = text.split(" & ").map(|one| {
        let [of, path, to] = one.trim().splitn(3, ' ').collect::<Vec<_>>()[..] else {
            panic!("{text}")
        };
        (of, path_of(path), Some(to).filter(|to| *to != "-"))
    });
    sets.collect()
}

pub fn path_of(text: &str) -> Vec<Step> {
    let mut before = "";
    let steps = text.split('.').map(|name| {
        // Below these there are names that people chose.
        let named = ["parts", "materials", "says"].contains(&std::mem::replace(&mut before, name));
        match name.parse() {
            Ok(at) => Step::At(at),
            _ if named => Step::Name(name.into()),
            _ => Step::Field(name.to_string().leak()),
        }
    });
    steps.collect()
}

pub fn place(project: &Project, of: &str) -> Place {
    project.place(of).unwrap_or_else(|| panic!("{of}"))
}

pub fn changes(project: &Project, text: &str) -> Vec<Change> {
    let sets = sets(text).into_iter().map(|(of, path, to)| {
        let to = to.map(|to| Json::read(to, 1).unwrap());
        let at = place(project, of);
        Change::Set { at, path, to }
    });
    sets.collect()
}

/// What is changed in a line of the table.
pub fn changed(line: &str) -> String {
    let row: Vec<&str> = line.split(" | ").collect();
    format!("{} {}", row[1], row[2])
}
