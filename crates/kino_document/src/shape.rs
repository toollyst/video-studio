//! What every sort of file looks like, as a text to compare with that of the last release. When
//! it is another one, the format needs a new number.

use std::collections::BTreeMap;
use std::path::Path;

use crate::calc::Calc;
use crate::data::Data;
use crate::field::{Column, Field, Record};
use crate::files::{KINDS, version_of};
use crate::records::{Entity, Film, Location, Motion, Placement, Scene, Settings, Shot};
use crate::scene_records::{Row, Sky};

/// Records by name, each with a line for every field.
#[derive(Default)]
pub struct Shapes(BTreeMap<String, String>);

impl Shapes {
    /// Adds a record, unless it is there. `types` are those of its fields.
    pub fn record(
        &mut self,
        name: String,
        usual: &dyn Record,
        types: impl FnOnce(&mut Self) -> Vec<String>,
    ) -> String {
        if self.0.contains_key(&name) {
            return name;
        }
        // It can be inside itself.
        self.0.insert(name.clone(), String::new());
        let mut lines = String::new();
        let both = usual.columns().iter().zip(usual.all().0);
        for ((Column { name, needed, .. }, usual), is) in both.zip(types(self)) {
            lines += &if *needed {
                format!("  {name} *{is}")
            } else {
                format!("  {name} {is} ")
            };
            if !*needed {
                usual.write().write_line(&mut lines);
            }
            lines = lines.trim_end().to_string() + "\n";
        }
        self.0.insert(name.clone(), lines);
        name
    }

    /// Adds one that is not made of fields.
    pub fn by_hand(&mut self, name: &str, line: &str) -> String {
        self.0.insert(name.into(), format!("  {line}\n"));
        name.into()
    }

    pub fn text(&self) -> String {
        let all = self.0.iter();
        all.map(|(name, lines)| format!("{name}\n{lines}"))
            .collect()
    }
}

fn of(kind: &str) -> String {
    let mut to = Shapes::default();
    let to = &mut to;
    match kind {
        "project" => Settings::shape(to),
        "entity" => Entity::shape(to),
        "location" => Location::shape(to),
        "scene" => Scene::shape(to),
        "motion" => Motion::shape(to),
        "film" => Film::shape(to),
        "placements" => Placement::shape(to),
        "shots" => Shot::shape(to),
        "data" => Data::shape(to),
        "set" => {
            let inside = [Entity::shape, Placement::shape, Motion::shape, Sky::shape];
            for one in inside {
                one(to);
            }
            Calc::shape(to);
            to.by_hand(
                "Set",
                "name calc sky camera entities placements motions codes",
            )
        }
        _ => Row::shape(kind, to),
    };
    to.text()
}

/// Every line of one that is not in the other.
fn different(is: &str, was: &str) -> String {
    let not_in = |a: &str, b: &str, sign: &str| {
        let there: Vec<&str> = b.lines().collect();
        let new = a.lines().filter(|line| !there.contains(line));
        new.map(|line| format!("{sign}{line}\n"))
            .collect::<String>()
    };
    not_in(was, is, "- ") + &not_in(is, was, "+ ")
}

/// The files are those of releases, so one that is there is never written again.
#[test]
fn a_file_that_looks_different_has_a_new_number() {
    let mut wrong = String::new();
    for kind in KINDS {
        let (is, now) = (of(kind), version_of(kind));
        let path = format!("src/shapes/{kind}.{now}.txt");
        if !Path::new(&path).exists() {
            if std::env::var_os("KINO_ACCEPT").is_some() {
                std::fs::write(&path, is).unwrap();
            } else {
                wrong += &format!("{path} is missing. Run: cargo xtask test --accept\n");
            }
            continue;
        }
        let was = std::fs::read_to_string(&path).unwrap().replace('\r', "");
        if was != is {
            wrong += &format!(
                "the shape of {kind} changed. Raise it to {} in version_of, add old/{kind}_{now}.rs, \
                 then run: cargo xtask test --accept\n{}\n",
                now + 1,
                different(&is, &was)
            );
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}
