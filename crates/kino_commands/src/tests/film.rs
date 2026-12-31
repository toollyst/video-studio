//! Several films in one project, and a second shot like one in which every field is written.

use std::collections::BTreeSet;

use kino_document::{Files, Place, Project, Shot, ShotId, is_id};

use crate::tests::World;
use crate::tests::value::{every, every_field, line, world};

const FILM: &str = "fi_01kdvdna01e008000000000001";
const FIRST: &str = "sh_01kdvdna0pe00800000000000p";
const FULL: &str = "sh_01kdvdna0qe00800000000000q";
const NEW: &str = "sh_01kdvdna0ze00800000000000z";

/// The files, with the first film three times: each has its own ids for all that is in it, and
/// shows the same scenes.
fn three_films() -> Files {
    let mut files = every_field();
    let folder = format!("films/{FILM}/");
    let own = "fi_ sh_ gr_ se_ lr_ bu_ tr_ al_ so_ sl_ ch_ pk_ tn_ cp_ mk_ au_";
    let film = files.clone().into_iter();
    for (path, bytes) in film.filter(|(path, _)| path.starts_with(&folder)) {
        for n in ["b", "c"] {
            let text = str::from_utf8(&bytes).unwrap().split('"').map(|word| {
                if is_id(word) && own.contains(&word[..3]) {
                    word[..5].to_string() + n + &word[6..]
                } else {
                    word.into()
                }
            });
            let to = path.replace(FILM, &format!("{}{n}{}", &FILM[..5], &FILM[6..]));
            files.insert(to, text.collect::<Vec<_>>().join("\"").into_bytes());
        }
    }
    files
}

#[test]
fn what_is_done_in_one_film_leaves_the_others_alone() {
    let mut world = world(&three_films());
    let (one, both) = (format!("films/{FILM}/"), ["films/", "scenes/"]);
    let theirs = |path: &String| {
        !path.starts_with(&one) && both.iter().any(|folder| path.starts_with(folder))
    };
    let all = |world: &World| world.project.to_files().into_keys().filter(theirs);
    let paths: BTreeSet<String> = all(&world).collect();
    let others = |world: &World| world.project.files_at(&paths);
    let before = others(&world);
    let shots = paths.iter().filter(|path| path.ends_with("shots.jsonl"));
    assert_eq!((world.project.films.len(), shots.count()), (4, 3));

    // Every field that can be written, of everything in the film.
    let mut set = 0;
    let places = world.project.pointing().into_iter();
    let mine: Vec<Place> = places.filter(|at| at.file().contains(FILM)).collect();
    for at in mine.into_iter().chain(world.project.place(FILM)) {
        let mut fields = Vec::new();
        every(&world.project, at, &mut Vec::new(), &mut fields);
        for (path, _) in fields {
            let path: Vec<String> = path.iter().map(line).collect();
            let args = format!(r#"{{"of":"{}","path":[{}]}}"#, at.id(), path.join(","));
            set += usize::from(world.run("value.set", &args).is_ok());
            assert!(others(&world) == before, "{args}");
        }
    }
    assert!(set > 100, "{set}");
    for (name, args) in [
        ("shot.rename", r#""shot":"FIRST","name":"Hall""#),
        ("shot.reorder", r#""shot":"FULL","after":null"#),
        (
            "value.set",
            r#""of":"FIRST","path":["length"],"to":705600000"#,
        ),
        ("film.setFormat", r#""film":"FILM","fps":[25,1]"#),
        ("shot.delete", r#""shot":"FIRST""#),
        ("value.set", r#""of":"FILM","path":["name"],"to":"Trailer""#),
    ] {
        let args = args.replace("FIRST", FIRST).replace("FULL", FULL);
        let args = format!("{{{}}}", args.replace("FILM", FILM));
        let files = world.project.to_files();
        world.run(name, &args).unwrap();
        assert!(world.project.to_files() != files, "{name}");
        assert!(others(&world) == before, "{name}");
    }
    assert_eq!(all(&world).count(), paths.len());
}

#[test]
fn a_second_shot_like_one_has_ids_of_its_own() {
    let every = every_field();
    let (id, new) = (ShotId::parse(FULL).unwrap(), ShotId::parse(NEW).unwrap());
    let old = Project::open(&every).unwrap().0.shots[&id].1.clone();
    let duplicate = format!(r#"{{"id":"{NEW}","shot":"{FULL}"}}"#);
    // Ten frames into the second shot.
    let split = format!(r#"{{"id":"{NEW}","film":"{FILM}","t":{}}}"#, 2_000_000_000);
    for (name, args) in [("shot.duplicate", duplicate), ("shot.split", split)] {
        let mut world = world(&every);
        let films = world.project.films.values_mut();
        films.for_each(|film| film.lock = None);
        let before = world.project.to_files();
        world.run(name, &args).unwrap();

        let mut all = Vec::new();
        for bytes in world.project.to_files().into_values() {
            let text = String::from_utf8(bytes).unwrap().replace("\": ", "\":");
            let own = text.split(r#""id":""#).skip(1);
            all.extend(own.map(|rest| rest.split('"').next().unwrap().to_string()));
        }
        let once: BTreeSet<&String> = all.iter().collect();
        assert!(all.len() > 90 && once.len() == all.len(), "{name}");

        let shot: &Shot = &world.project.shots[&new].1;
        assert!(shot.parked.is_none() && shot.fingerprint.is_none());
        assert_eq!(shot.origin.as_ref().unwrap().shot, id);
        assert_eq!(shot.source, Some(shot.sources[0].id));
        let [below, above] = &shot.layers[..] else {
            panic!()
        };
        assert_eq!(above.inside, Some(below.id));
        assert_eq!(above.mask.as_ref().unwrap().layer, Some(below.id));
        assert_ne!(below.id, old.layers[0].id);
        assert_eq!((&shot.lines, &shot.pins), (&old.lines, &old.pins));
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == before, "{name}");
    }
}
