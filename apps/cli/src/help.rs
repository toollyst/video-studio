//! `kino help`: what can be done, by name.

use kino_engine::{About, Cost, about};

use crate::Stop;

/// Every name, those of one kind together.
pub fn all() -> String {
    let (mut text, mut last) = (String::new(), String::new());
    for one in about() {
        let kind = word(&one.kind);
        if kind != last {
            text += &format!("{}{kind}\n", if last.is_empty() { "" } else { "\n" });
            last = kind;
        }
        text += &format!("  {:<24}{}\n", one.name, one.title[1]);
    }
    text
}

/// All about one of them.
pub fn one(name: &str) -> Result<String, Stop> {
    let is = about().find(|one| one.name == name);
    let is = is.ok_or_else(|| Stop::Unable(format!("there is no \"{name}\". See: kino help")))?;
    let About {
        args,
        title,
        help,
        returns,
        permission,
        cost,
        ..
    } = is;
    let mut text = format!("{name}: {}\n  {}\n\n", title[1], help.trim());
    for arg in *args {
        let needed = if arg.needed {
            "needed"
        } else {
            "can be left out"
        };
        text += &format!("  {:<16}{}, {needed}\n", arg.name, arg.looks());
        text += &format!("  {:<16}  {}\n", "", arg.help.trim());
    }
    let cost = match cost {
        Cost::Quick => "quick",
        Cost::Long => "takes long",
        Cost::Stoppable => "takes long, can be stopped on its way",
    };
    text += &format!(
        "  gives: {returns}\n  permission: {}\n  {cost}\n",
        word(permission)
    );
    Ok(text + &format!("  example: {name} {}\n", is.example()))
}

fn word(what: &dyn std::fmt::Debug) -> String {
    format!("{what:?}").to_lowercase()
}
