//! Writes `packages/api/src` into a folder: the types of everything that can be done, and the
//! table of it. `cargo xtask api` runs this.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;

use kino_commands::{About, Cost, Kind, Part, Shape, about};

const HEAD: &str =
    "// Made by cargo xtask api from what kino_commands says. Do not change it here.\n";

const CALL: &str = "
/** A name together with its arguments, which can be left out when none is needed. */
export type Call<N extends Name> = {
  [One in N]: { name: One } & ({} extends Args[One] ? { args?: Args[One] } : { args: Args[One] });
}[N];
";

const TABLE: &str = r#"
/** All there is to know about one name. `title` is what a button would say. */
export type About = {
  name: Name;
  kind: "command" | "history" | "drag" | "question" | "app";
  permission: "see" | "edit" | "delete" | "calculate" | "export" | "person";
  cost: "quick" | "long";
  /** Whether it can be stopped on its way. */
  cancel: boolean;
  title: { ko: string; en: string };
  help: string;
  args: readonly { name: string; is: string; needed: boolean; help: string }[];
  /** Arguments to begin with, as JSON. An id in it is only its first letters, like `sh_…`. */
  example: string;
};

export const TABLE = [
"#;

/// In which direction something goes. What is sent may say `null` for nothing. What is
/// answered leaves it out.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Sent,
    Inside,
    Answered,
}

fn main() {
    let folder = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let mut all: Vec<&About> = about().collect();
    all.sort_by_key(|one| one.name);
    std::fs::write(folder.join("types.ts"), types(&all)).unwrap();
    std::fs::write(folder.join("table.ts"), table(&all)).unwrap();
}

fn types(all: &[&About]) -> String {
    let mut out = HEAD.to_string();
    let kinds = [
        ("CommandName", Kind::Command),
        ("HistoryName", Kind::History),
        ("DragName", Kind::Drag),
        ("QuestionName", Kind::Question),
        ("AppName", Kind::App),
    ];
    for (name, kind) in kinds {
        let these = all.iter().filter(|one| one.kind == kind);
        let these: Vec<String> = these.map(|one| format!("\n  | {:?}", one.name)).collect();
        write!(out, "\nexport type {name} ={};\n", these.concat()).unwrap();
    }
    let names = kinds.map(|(name, _)| name).join(" | ");
    write!(out, "\nexport type Name = {names};\n{CALL}").unwrap();

    let mut named = BTreeMap::new();
    out += "\n/** What each of them needs to know. */\nexport type Args = {\n";
    for one in all {
        let args = group(one.args, Way::Sent, 1, &mut named);
        writeln!(out, "{}  {:?}: {args};", note(one.help, 1), one.name).unwrap();
    }
    out += "};\n\n/** What each of them answers. */\nexport type Answers = {\n";
    for one in all {
        let answer = written(&one.returns, Way::Answered, 1, &mut named);
        writeln!(out, "  {:?}: {answer};", one.name).unwrap();
    }
    out += "};\n";
    for (name, text) in named {
        write!(out, "\nexport type {name} = {text};\n").unwrap();
    }
    out
}

type NamedTypes = BTreeMap<&'static str, String>;

fn written(shape: &Shape, way: Way, deep: usize, named: &mut NamedTypes) -> String {
    let mut inside = |shape: &Shape| written(shape, way, deep, named);
    let some = |one: String, is: &Shape| match is {
        Shape::OrNull(_) | Shape::Either(_) | Shape::Word(_) => format!("({one})[]"),
        _ => format!("{one}[]"),
    };
    match shape {
        Shape::Text | Shape::Id(_) => "string".into(),
        Shape::Yes => "boolean".into(),
        Shape::Number | Shape::Whole | Shape::Count | Shape::Time => "number".into(),
        Shape::Row(count, of) => format!("[{}]", vec![inside(of); *count].join(", ")),
        Shape::List(of) => some(inside(of), of),
        Shape::OrNull(of) => format!("{} | null", inside(of)),
        Shape::Either(all) => all.iter().map(inside).collect::<Vec<_>>().join(" | "),
        Shape::Word(all) => {
            let all: Vec<String> = all.iter().map(|word| format!("{word:?}")).collect();
            all.join(" | ")
        }
        Shape::Group(parts) => group(
            parts,
            if way == Way::Sent { Way::Inside } else { way },
            deep,
            named,
        ),
        Shape::Named(name, of) => {
            if !named.contains_key(name) {
                let text = written(of, way, 0, named);
                named.insert(name, text);
            }
            (*name).into()
        }
        Shape::Commands => "Call<CommandName>[]".into(),
        Shape::Any => "unknown".into(),
    }
}

fn group(parts: &[Part], way: Way, deep: usize, named: &mut NamedTypes) -> String {
    if parts.is_empty() {
        return "Record<string, never>".into();
    }
    let mut out = String::from("{\n");
    for part in parts {
        let text = written(&part.is, way, deep + 1, named);
        let null = matches!(part.is, Shape::OrNull(_));
        let (mark, more) = match way {
            _ if part.needed => ("", ""),
            Way::Answered => ("?", ""),
            _ if matches!(part.is, Shape::Any) => ("?", ""),
            Way::Sent if !null => ("?", " | null | undefined"),
            _ => ("?", " | undefined"),
        };
        out += &note(part.help, deep + 1);
        writeln!(
            out,
            "{}{}{mark}: {text}{more};",
            "  ".repeat(deep + 1),
            part.name
        )
        .unwrap();
    }
    out + &"  ".repeat(deep) + "}"
}

fn note(help: &str, deep: usize) -> String {
    match help.trim() {
        "" => String::new(),
        help => format!("{}/** {help} */\n", "  ".repeat(deep)),
    }
}

fn table(all: &[&About]) -> String {
    let mut out = format!("{HEAD}\nimport type {{ Name }} from \"./types.ts\";\n{TABLE}");
    for one in all {
        let word = |what: &dyn std::fmt::Debug| format!("{what:?}").to_lowercase();
        let cost = if one.cost == Cost::Quick {
            "quick"
        } else {
            "long"
        };
        write!(
            out,
            "  {{\n    name: {:?}, kind: \"{}\", permission: \"{}\", cost: \"{cost}\", cancel: {},\n    \
             title: {{ ko: {:?}, en: {:?} }},\n    help: {:?},\n    args: [",
            one.name,
            word(&one.kind),
            word(&one.permission),
            one.cost == Cost::Stoppable,
            one.title[0],
            one.title[1],
            one.help.trim(),
        )
        .unwrap();
        for arg in one.args {
            write!(
                out,
                "\n      {{ name: {:?}, is: {:?}, needed: {}, help: {:?} }},",
                arg.name,
                arg.looks(),
                arg.needed,
                arg.help.trim(),
            )
            .unwrap();
        }
        let end = if one.args.is_empty() { "" } else { "\n    " };
        write!(out, "{end}],\n    example: {:?},\n  }},\n", one.example()).unwrap();
    }
    out + "] as const satisfies readonly About[];\n"
}
