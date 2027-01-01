use kino_document::{Calc, Place, Project, Step, WAYS, Way};

use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Calculates in another way from now on, and so moves things. `project.tryCalc` says how
    /// far before it is done.
    Command "project.setCalc" => set_calc, Person, Quick,
        ["계산법 바꾸기", "Change a way of calculating"],
    SetCalc {
        /// What is calculated.
        name: String where ["path", "progress", "facing", "layers", "evalOrder", "expr", "lens", "color", "light", "shadow", "sky"],
        /// The number of the way. `project.calc` says which ones there are.
        to: i64 => ["1"],
    }
}

fn set_calc(work: &mut Work, SetCalc { name, to }: SetCalc) -> Done {
    let calc = other_calc(work.project, &name, to)?;
    if calc == work.project.settings.calc {
        return Ok(());
    }
    // All of it, because a journal has only names for the fields of records.
    work.set(Place::Project, &[Step::Field("calc")], &calc)
}

/// The way with this name, when it has this number here.
pub(crate) fn known_way(name: &str, to: i64) -> Result<&'static Way, Refusal> {
    let Some(way) = Way::named(name) else {
        let names = WAYS.map(|way| way.name).join(", ");
        let why = format!("nothing that is calculated is called \"{name}\"");
        return Err(Refusal::bad(why).fix(format!("they are {names}")));
    };
    if !way.knows.contains(&to) {
        let known: Vec<_> = way.knows.iter().map(ToString::to_string).collect();
        let why = format!("\"{name}\" {to} is not known here");
        return Err(Refusal::bad(why).fix(format!("known is {}", known.join(", "))));
    }
    Ok(way)
}

/// What the project would calculate with after `project.setCalc`.
///
/// # Errors
/// When there is no such way here.
pub fn other_calc(project: &Project, name: &str, to: i64) -> Result<Calc, Refusal> {
    known_way(name, to)?;
    Ok(project.settings.calc.with(name, to))
}
