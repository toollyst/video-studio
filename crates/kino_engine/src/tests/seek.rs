//! What is in a project is found by a few letters, wherever it is.

use std::time::Instant;

use kino_document::{Is, Json, Project, Row, RowId};

use crate::answer::line;
use crate::tests::here::{BALL, BOX, Dice, World};

/// What was found, as `kind name field text[at]`, and how many there are.
fn find(world: &mut World, args: &str) -> (usize, Vec<String>) {
    let said = world.ask("project.find", args);
    let word = |json: &Json, name: &str| match &json.get(name).unwrap().is {
        Is::Text(text) => text.clone(),
        _ => String::new(),
    };
    let Some(Is::List(all)) = said.get("found").map(|found| &found.is) else {
        panic!("{}", line(&said));
    };
    let all = all.iter().map(|is| {
        let at = line(is.get("at").unwrap()).trim().to_string();
        let [kind, name, field] = ["kind", "name", "field"].map(|name| word(is, name));
        format!("{kind} {name} {field} {at}")
    });
    let count = line(said.get("count").unwrap());
    let count = count.trim().parse().unwrap_or_else(|_| panic!("{count:?}"));
    (count, all.collect())
}

#[test]
fn everything_with_a_name_is_found_with_where_it_is() {
    let world = &mut World::new();
    let [film, scene, shot, ball] = [
        world.project.films.keys().next().unwrap().to_string(),
        world.project.scenes.keys().next().unwrap().to_string(),
        world.project.shots.keys().next().unwrap().to_string(),
        world.id(BALL).to_string(),
    ];
    let run = |world: &mut World, name, args: &str| {
        let args = args.replace("FILM", &film).replace("SCENE", &scene);
        let args = args.replace("SHOT", &shot).replace("BALL", &ball);
        let said = world.run(name, &args);
        assert!(said.get("refused").is_none(), "{}", line(&said));
    };
    run(
        world,
        "placement.setLabel",
        r#"{"placement":"BALL","label":"빨간 자동차"}"#,
    );
    run(
        world,
        "shot.rename",
        r#"{"shot":"SHOT","name":"차가 온다"}"#,
    );
    run(
        world,
        "marker.add",
        r#"{"id":"mk_01kdvdna0ge00800000000000g","film":"FILM","name":"자동차 문","to":"scene","of":"SCENE","at":705600000}"#,
    );
    let all = |world: &mut World, text: &str| find(world, &format!(r#"{{"text":"{text}"}}"#)).1;
    assert_eq!(
        all(world, "ㅈㄷㅊ"),
        [
            "marker 자동차 문 name [[0,3]]",
            "placement 빨간 자동차 name [[3,6]]"
        ]
    );
    assert_eq!(all(world, "빨간ㅈ"), ["placement 빨간 자동차 name [[0,4]]"]);
    // The words in any order, and some of what is chosen by another name.
    assert_eq!(
        all(world, "자동 빨"),
        ["placement 빨간 자동차 name [[0,1],[3,5]]"]
    );
    assert_eq!(
        all(world, "빨간 ball"),
        ["placement 빨간 자동차 name [[0,2]]"]
    );
    assert_eq!(
        all(world, "ball"),
        [
            "entity Ball name [[0,4]]",
            "placement 빨간 자동차 entity [[0,4]]"
        ]
    );
    assert_eq!(
        all(world, "camera b"),
        [
            "entity Camera B name [[0,8]]",
            "camera Camera B name [[0,8]]"
        ]
    );
    assert_eq!(all(world, "stage"), ["location Stage name [[0,5]]"]);
    assert_eq!(all(world, "film"), ["film Film name [[0,4]]"]);
    assert_eq!(all(world, "001-0010"), ["shot 차가 온다 number [[0,8]]"]);
    // A note comes after all names.
    let shots = world.project.shots.values_mut();
    for (_, shot) in shots {
        shot.note = "Stage left".into();
    }
    assert_eq!(all(world, "stage")[0], "location Stage name [[0,5]]");
    assert_eq!(all(world, "stage").len(), 3);
    assert_eq!(all(world, ""), Vec::<String>::new());
    assert_eq!(all(world, "없는 것"), Vec::<String>::new());

    // Only what is in that scene, of some kinds, and not more than that.
    let scope = |more: &str| format!(r#"{{"text":"a","scene":"{scene}"{more}}}"#);
    let (count, its) = find(world, &scope(""));
    assert!(its.iter().all(|is| !is.starts_with("entity")), "{its:?}");
    assert_eq!(count, its.len());
    let (_, its) = find(world, &scope(r#","kinds":["camera"]"#));
    assert_eq!(
        its,
        [
            "camera Camera A name [[7,8]]",
            "camera Camera B name [[1,2]]"
        ]
    );
    assert_eq!(
        find(world, &scope(r#","most":1"#)),
        (count, find(world, &scope("")).1[..1].to_vec())
    );
    let none = world.ask(
        "project.find",
        r#"{"text":"a","scene":"sc_01kdvdna02e008000000000009"}"#,
    );
    assert!(line(&none).contains("there is no scene"));
}

/// A film as large as one of two hours.
fn large() -> World {
    let mut world = World::new();
    let Project {
        entities,
        placements,
        shots,
        rows,
        films,
        ..
    } = &mut world.project;
    let words: Vec<&str> = include_str!("../../../../tests/values/words.txt")
        .split_whitespace()
        .collect();
    let dice = &mut Dice(3);
    let mut name = |n: u64| {
        let mut word = || words[dice.below(200)];
        format!("{} {} {n}", word(), word())
    };
    let (_, (_, place)) = placements.iter().nth(BOX).unwrap();
    let (scene, place) = (placements.values().next().unwrap().0, place.clone());
    let entity = entities[&place.entity].clone();
    let (film, shot) = shots.values().next().unwrap().clone();
    assert!(films.contains_key(&film));
    for n in 1..=5000 {
        let mut entity = entity.clone();
        entity.id = kino_document::EntityId::new(n, [1; 10]);
        entity.name = name(n);
        let mut place = place.clone();
        place.id = kino_document::PlacementId::new(n, [1; 10]);
        place.entity = entity.id;
        entities.insert(entity.id, entity);
        placements.insert(place.id, (scene, place));
    }
    for n in 1..=1842 {
        let mut shot = shot.clone();
        shot.id = kino_document::ShotId::new(n, [1; 10]);
        shot.name = name(n);
        shots.insert(shot.id, (film, shot));
    }
    for n in 1..=6000 {
        let id = kino_document::LineId::new(n, [1; 10]);
        let says = [name(n), name(n), name(n), name(n)].join(" ");
        let mut line = kino_document::Line {
            id,
            ..kino_document::Line::default()
        };
        line.draft = says;
        rows.insert(
            RowId::Line(id),
            (kino_document::Home::Project, Row::Line(Box::new(line))),
        );
    }
    world
}

#[test]
#[allow(clippy::disallowed_methods)]
fn among_twenty_thousand_things_it_is_found_at_once() {
    let mut world = large();
    let mut longest = 0.0_f64;
    for typed in [
        "ㅈ",
        "ㅈㄷ",
        "ㅈㄷㅊ",
        "자",
        "자ㄷ",
        "자도",
        "자동",
        "자동차",
        "자동차 1",
        "e",
        "ㅂㄱ ㅈㄷㅊ",
    ] {
        let begin = Instant::now();
        let (count, its) = find(&mut world, &format!(r#"{{"text":"{typed}","most":50}}"#));
        longest = longest.max(begin.elapsed().as_secs_f64() * 1000.0);
        println!(
            "{typed}: {count} in {:.1} ms",
            begin.elapsed().as_secs_f64() * 1000.0
        );
        assert!(
            its.len() == 50.min(count) && (count > 0 || typed == "e"),
            "{typed}"
        );
    }
    // Somebody types on meanwhile. Without optimizing it takes many times as long.
    let most = if cfg!(debug_assertions) {
        2000.0
    } else {
        100.0
    };
    assert!(longest < most, "{longest} ms");
}
