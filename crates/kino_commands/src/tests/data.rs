//! Data in pieces: what is refused, what can be taken back alone, and what the steps still need.

use kino_document::{Data, DataId, Field, Files, Hash, Piece, Project};

use crate::tests::World;
use crate::*;

const DATA: &str = "da_01kdvdna01e008000000000001";

/// A piece that is called by a number, and its file has as many hundred bytes.
fn piece(n: u8) -> Piece {
    Piece {
        hash: Hash([n; 32]),
        bytes: u32::from(n) * 100,
        full: 24,
        ..Piece::default()
    }
}

fn line(field: &dyn Field) -> String {
    let mut line = String::new();
    field.write().write_line(&mut line);
    line.trim_end().into()
}

/// `(index, from, to)`, where 0 is nothing.
fn swaps(all: &[(i64, u8, u8)]) -> String {
    let side = |name: &str, n: u8| match n {
        0 => String::new(),
        n => format!(r#","{name}":{}"#, line(&piece(n))),
    };
    let one = |(at, from, to): &(i64, u8, u8)| {
        format!(
            r#"{{"index":{at}{}{}}}"#,
            side("from", *from),
            side("to", *to)
        )
    };
    let all: Vec<String> = all.iter().map(one).collect();
    format!(r#"{{"data":"{DATA}","swaps":[{}]}}"#, all.join(","))
}

fn world() -> World {
    let mut world = World::new();
    let parts = line(&vec![piece(1), piece(2), piece(3)]);
    let args = format!(r#"{{"id":"{DATA}","name":"Points","item":12,"parts":{parts}}}"#);
    world.run("data.create", &args).unwrap();
    world
}

impl World {
    fn data(&self) -> &Data {
        &self.project.data[&DataId::parse(DATA).unwrap()]
    }

    fn pieces(&self) -> Vec<u8> {
        self.data().parts.iter().map(|one| one.hash.0[0]).collect()
    }

    /// The bytes that only the steps need.
    fn kept(&self) -> u64 {
        let said = self.asked(r#"{"name":"history.size"}"#);
        let (_, parts) = said.trim_end().rsplit_once(r#""parts":"#).unwrap();
        parts.trim_end_matches('}').parse().unwrap()
    }
}

#[test]
fn pieces_are_swapped_added_and_taken_out() {
    let mut world = world();
    let before = world.project.clone();
    world
        .run("data.swap", &swaps(&[(1, 2, 4), (3, 0, 5), (4, 0, 6)]))
        .unwrap();
    assert_eq!(world.pieces(), [1, 4, 3, 5, 6]);
    world
        .run("data.swap", &swaps(&[(4, 6, 0), (3, 5, 0), (0, 1, 7)]))
        .unwrap();
    assert_eq!((world.pieces(), world.steps()), (vec![7, 4, 3], (3, 0)));
    // What ends as it began is no step.
    for same in [
        &[(0, 7, 7)][..],
        &[(0, 7, 8), (0, 8, 7)],
        &[(3, 0, 9), (3, 9, 0)],
    ] {
        assert_eq!(world.run("data.swap", &swaps(same)), Ok(Vec::new()));
        assert_eq!((world.pieces(), world.steps()), (vec![7, 4, 3], (3, 0)));
    }
    world
        .run("data.delete", &format!(r#"{{"data":"{DATA}"}}"#))
        .unwrap();
    assert!(world.project.data.is_empty());
    for _ in 0..3 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project == before);
}

/// Like every other record that a file of commands makes, it can have a name there.
#[test]
fn a_file_of_commands_can_name_data_and_swap_and_delete_it() {
    let [from, to] = [1, 4].map(|n| line(&piece(n)));
    let make = format!(r#"points = data.create {{"name":"A","item":12,"parts":[{from}]}}"#);
    let swap = r#"data.swap {"data":"$points","swaps":[{"index":0,"from":FROM,"to":TO}]}"#;
    let swap = swap.replace("FROM", &from).replace("TO", &to);
    let written = |text: &str| {
        let made = run_file(&Files::new(), text).unwrap();
        let project = Project::open(&made.files).unwrap().0;
        let all = project.data.values().cloned();
        all.map(|data| (data.name, data.parts)).collect::<Vec<_>>()
    };
    let text = format!("{make}\n{swap}\n");
    assert_eq!(written(&text), [("A".to_string(), vec![piece(4)])]);
    assert_eq!(
        written(&format!("{text}data.delete {{\"data\":\"$points\"}}\n")),
        []
    );
}

#[test]
fn what_would_not_fit_is_refused_and_leaves_no_trace() {
    let mut world = world();
    let before = world.project.clone();
    let hash = piece(4).hash.to_string();
    let to = |hash: &str, full: u32| {
        format!(
            r#"{{"data":"{DATA}","swaps":[{{"index":3,"to":{{"hash":"{hash}","bytes":9,"full":{full}}}}}]}}"#
        )
    };
    let new = |more: &str| {
        let id = DATA.replace("0001", "0002");
        format!(
            r#"{{"id":"{id}","name":"More","parts":[{}]{more}}}"#,
            line(&piece(1))
        )
    };
    let other = format!("something else is at 1 now: the piece {}", piece(2).hash);
    for (name, args, say) in [
        ("data.create", new(r#","item":0"#), "item"),
        ("data.create", new(r#","word":0"#), "word"),
        ("data.create", new(r#","word":256"#), "from 1 to 255"),
        ("data.create", new(r#","item":7"#), "tear apart"),
        ("data.swap", to(&hash, 0), "full"),
        ("data.swap", to(&hash, 13), "tear apart"),
        ("data.swap", to(&hash[1..], 12), "SHA-256"),
        (
            "data.swap",
            to(&hash.to_uppercase().replace('0', "G"), 12),
            "SHA-256",
        ),
        ("data.swap", swaps(&[]), "empty"),
        ("data.swap", swaps(&[(0, 1, 4), (1, 3, 4)]), &other),
        ("data.swap", swaps(&[(1, 0, 4)]), &other),
        ("data.swap", swaps(&[(4, 0, 4)]), "there are 3"),
        ("data.swap", swaps(&[(0, 1, 0)]), "there are 3"),
        ("data.swap", swaps(&[(3, 0, 0)]), "there are 3"),
        ("data.swap", swaps(&[(-1, 0, 4)]), "there are 3"),
        (
            "data.swap",
            swaps(&[(2, 3, 4)]).replace(r#""to""#, r#""too""#),
            "\"too\" is not known",
        ),
    ] {
        let refusal = world.run(name, &args).unwrap_err();
        assert_eq!(refusal.code, Code::BadValue, "{args}");
        assert!(refusal.say.contains(say), "{args}: {}", refusal.say);
        assert!(world.project == before && world.steps() == (1, 0));
    }
    let refusal = world.run("data.swap", &swaps(&[(0, 1, 2)]).replace("0001", "0002"));
    assert_eq!(refusal.unwrap_err().code, Code::UnknownId);
}

#[test]
fn a_stroke_is_taken_back_past_those_that_touched_other_pieces() {
    let mut world = world();
    world.run("data.swap", &swaps(&[(0, 1, 4)])).unwrap();
    world
        .run(
            "value.set",
            &format!(r#"{{"of":"{DATA}","path":["name"],"to":"New"}}"#),
        )
        .unwrap();
    world.run("data.swap", &swaps(&[(2, 3, 5)])).unwrap();
    // The last one about it, then the name, then the first one.
    for (pieces, name) in [
        ([4, 2, 3], "New"),
        ([4, 2, 3], "Points"),
        ([1, 2, 3], "Points"),
    ] {
        world.undo_this(DATA).unwrap();
        assert_eq!(
            (world.pieces(), world.data().name.as_str()),
            (pieces.to_vec(), name)
        );
    }

    // A step about something else that also swapped a piece, and then came another stroke.
    let mut world = self::world();
    let entity = *world.project.entities.keys().next().unwrap();
    world.run("data.swap", &swaps(&[(0, 1, 4)])).unwrap();
    let batch = |second: (i64, u8, u8)| {
        let other =
            format!(r#"{{"name":"entity.rename","args":{{"entity":"{entity}","name":"X"}}}}"#);
        let swap = format!(r#"{{"name":"data.swap","args":{}}}"#, swaps(&[second]));
        format!(r#"{{"name":"Two","commands":[{other},{swap}]}}"#)
    };
    for (second, later, fine) in [((1, 2, 5), (2, 3, 6), true), ((1, 5, 7), (1, 7, 8), false)] {
        world.run("batch", &batch(second)).unwrap();
        world.run("data.swap", &swaps(&[later])).unwrap();
        let undone = world.undo_this(entity);
        assert_eq!(undone.is_ok(), fine, "{undone:?}");
        if let Err(refusal) = undone {
            assert_eq!(refusal.code, Code::LaterChange);
            assert!(
                refusal.say.contains("changed the same thing"),
                "{}",
                refusal.say
            );
        } else {
            assert_eq!(world.pieces(), [4, 2, 6]);
            world.run("data.swap", &swaps(&[(1, 2, 5)])).unwrap();
        }
    }
}

#[test]
fn the_size_of_the_history_has_the_files_that_only_it_needs() {
    let mut world = world();
    assert_eq!(world.kept(), 0);
    world
        .run("data.swap", &swaps(&[(0, 1, 4), (1, 2, 5), (2, 3, 6)]))
        .unwrap();
    assert_eq!(world.kept(), 100 + 200 + 300);
    // Another one in the same place, and one that is there twice by now.
    world.run("data.swap", &swaps(&[(0, 4, 7)])).unwrap();
    assert_eq!(world.kept(), 100 + 200 + 300 + 400);
    world.run("data.swap", &swaps(&[(1, 5, 7)])).unwrap();
    assert_eq!(world.kept(), 100 + 200 + 300 + 400 + 500);
    world.run("data.swap", &swaps(&[(2, 6, 1)])).unwrap();
    assert_eq!(world.kept(), 200 + 300 + 400 + 500 + 600);
    world
        .run("data.delete", &format!(r#"{{"data":"{DATA}"}}"#))
        .unwrap();
    assert_eq!(world.kept(), 100 + 200 + 300 + 400 + 500 + 600 + 700);
    // What was undone can still be done again.
    for (steps, bytes) in [
        (4, 100 + 200 + 300 + 700),
        (1, 400 + 500 + 600 + 700),
        (1, 2800),
    ] {
        for _ in 0..steps {
            world.run("history.undo", "{}").unwrap();
        }
        assert_eq!(world.kept(), bytes);
    }
    // Until something else is done.
    world.run("project.rename", r#"{"name":"A"}"#).unwrap();
    assert_eq!(world.kept(), 0);
}
