//! What needs itself, made in every way there is and in turns that nobody chose: it is found and
//! named, and can be cut with a command. What only looks like it is left alone.

use kino_document::{Files, Place, Project, Rule};

use crate::random::Dice;
use crate::tests::World;
use crate::value_tests::world;

/// How a thing needs another one.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Needs {
    Parent,
    /// From when until when, and whether only its hand does.
    Follow([i64; 2], bool),
    Look([i64; 2]),
    /// A group that has the other one in it.
    Inside,
    /// A film that is made of the other one, or shows it in a shot, in a layer or in a title.
    Shows(usize),
}

#[derive(Clone, Copy, Debug)]
struct Arrow {
    from: usize,
    to: usize,
    needs: Needs,
    /// Whether it is about the hand of the other one.
    hand: bool,
}

/// All the time, and not only for a while.
const LONG: [i64; 2] = [i64::MIN, i64::MAX];

fn id(kind: &str, n: usize) -> String {
    format!("{kind}_{:026}", n + 1)
}

/// How a box moves: the layers of its only take.
fn layers(n: usize, arrows: &[Arrow]) -> String {
    let own = arrows.iter().filter(|one| one.from == n).enumerate();
    let layers = own.filter_map(|(i, one)| {
        let (range, mask, field, how) = match one.needs {
            Needs::Follow(range, hand) => (range, hand, "position", "follow"),
            Needs::Look(range) => (range, false, "facing", "at"),
            _ => return None,
        };
        let part = if one.hand { r#","part":"hand""# } else { "" };
        let target = format!(
            r#""{how}":{{"target":{{"placement":"{}"{part}}}}}"#,
            id("pl", one.to)
        );
        let when = match range {
            LONG => target,
            _ => format!(r#""spans":[{{"range":{range:?},{target}}}]"#),
        };
        let mask = if mask { r#","mask":["hand"]"# } else { "" };
        Some(format!(
            r#"{{"id":"{}","{field}":{{{when}}}{mask}}}"#,
            id("ly", n * 10 + i)
        ))
    });
    format!("[{}]", layers.collect::<Vec<_>>().join(","))
}

/// A project with so many boxes, groups or films, called `B0` and so on, and nothing else.
fn files(count: usize, arrows: &[Arrow]) -> Files {
    let mut files = Files::new();
    // A file with one record, or a line of one.
    let mut put = |path: String, format: &str, fields: String| {
        let file: &mut Vec<u8> = files.entry(path.clone()).or_default();
        if !path.ends_with('l') {
            *file = format!(r#"{{"format":"{format}/1",{fields}}}"#).into();
            return;
        }
        if file.is_empty() {
            file.extend(format!("{{\"format\":\"{format}/1\"}}\n").bytes());
        }
        file.extend(format!("{{{fields}}}\n").bytes());
    };
    let named = |id: &str, name: &str| format!(r#""id":"{id}","name":"{name}","order":"a0""#);
    let (scene, place, simple) = (id("sc", 0), id("lo", 0), id("en", 99));
    put("project.json".into(), "project", r#""name":"n""#.into());
    put(
        format!("locations/{place}/location.json"),
        "location",
        named(&place, "L"),
    );
    let is = format!(
        r#"{},"number":"1","location":"{place}""#,
        named(&scene, "S")
    );
    put(format!("scenes/{scene}/scene.json"), "scene", is);
    let entity = |id: &str, name: &str, kind: &str, body: &str| {
        let more = format!(r#""kind":"{kind}","category":"prop","body":{body}"#);
        format!("{},{more}", named(id, name))
    };
    let shape = r#"{"shape":"box","params":{"size":[1,1,1]}}"#;
    put(
        format!("entities/{simple}.json"),
        "entity",
        entity(&simple, "Box", "shape", shape),
    );
    for n in 0..count {
        let own = |needs: fn(&Needs) -> bool| {
            let mut all = arrows.iter().enumerate();
            all.find(|(_, one)| one.from == n && needs(&one.needs))
                .map(|(_, one)| one)
        };
        let (name, box_, group, film) = (format!("B{n}"), id("pl", n), id("en", n), id("fi", n));
        match arrows.first().map(|one| one.needs) {
            Some(Needs::Inside) => {
                let path = format!("entities/{group}.json");
                put(path, "entity", entity(&group, &name, "group", "{}"));
            }
            Some(Needs::Shows(_)) => {
                let of = own(|needs| *needs == Needs::Shows(0));
                let of = of.map(|one| format!(r#","basedOn":{{"film":"{}"}}"#, id("fi", one.to)));
                let layer = format!(r#""layers":[{{"id":"{}","order":"a1"}}]"#, id("lr", n));
                let is = format!("{},{layer}{}", named(&film, &name), of.unwrap_or_default());
                put(format!("films/{film}/film.json"), "film", is);
            }
            _ => {
                let parent = own(|needs| *needs == Needs::Parent).map(|one| {
                    let part = if one.hand { r#","part":"hand""# } else { "" };
                    format!(r#","parent":{{"placement":"{}"{part}}}"#, id("pl", one.to))
                });
                let parent = parent.unwrap_or_default();
                let is =
                    format!(r#""id":"{box_}","label":"{name}","order":"a0","entity":"{simple}""#);
                put(
                    format!("scenes/{scene}/placements.jsonl"),
                    "placements",
                    is + &parent,
                );
                let take = format!(r#""id":"{}","range":[0,9]"#, id("tk", n));
                let layers = layers(n, arrows);
                let is = format!(r#""placement":"{box_}","takes":[{{{take},"layers":{layers}}}]"#);
                put(format!("scenes/{scene}/motion/{box_}.json"), "motion", is);
            }
        }
    }
    for (i, one) in arrows.iter().enumerate() {
        let (group, film) = (id("en", one.from), id("fi", one.from));
        let shot = format!(
            r#""id":"{}","order":"a0","number":"{i}","kind":"blank","length":9"#,
            id("sh", i)
        );
        let shown = format!(r#"{{"film":"{}"}}"#, id("fi", one.to));
        let (path, format, is) = match one.needs {
            Needs::Inside => {
                let is = format!(
                    r#""id":"{}","order":"a0","entity":"{}""#,
                    id("pl", i),
                    id("en", one.to)
                );
                (
                    format!("entities/{group}/placements.jsonl"),
                    "placements",
                    is,
                )
            }
            Needs::Shows(1) => {
                let is = format!(r#"{shot},"content":{shown}"#);
                (format!("films/{film}/shots.jsonl"), "shots", is)
            }
            Needs::Shows(2) => {
                let is = format!(
                    r#"{shot},"layers":[{{"id":"{}","order":"a0","what":{shown}}}]"#,
                    id("sl", i)
                );
                (format!("films/{film}/shots.jsonl"), "shots", is)
            }
            Needs::Shows(3) => {
                let layer = id("lr", one.from);
                let is = format!(
                    r#""id":"{}","layer":"{layer}","what":{shown},"anchor":{{"to":"film"}},"len":9"#,
                    id("cp", i)
                );
                (format!("films/{film}/layers.jsonl"), "layers", is)
            }
            _ => continue,
        };
        put(path, format, is);
    }
    files
}

/// The command that takes an arrow away.
fn cut(world: &mut World, i: usize, one: &Arrow) {
    let (of, path, to) = match one.needs {
        Needs::Parent => (id("pl", one.from), r#"["parent"]"#, String::new()),
        Needs::Follow(..) | Needs::Look(_) => {
            let of = id("pl", one.from) + "/motion";
            (of, r#"["takes",0,"layers"]"#, r#","to":[]"#.into())
        }
        Needs::Inside => {
            let to = format!(r#","to":"{}""#, id("en", 99));
            (id("pl", i), r#"["entity"]"#, to)
        }
        Needs::Shows(0) => (id("fi", one.from), r#"["basedOn"]"#, String::new()),
        Needs::Shows(1) => (id("sh", i), r#"["content","film"]"#, String::new()),
        Needs::Shows(2) => (id("sh", i), r#"["layers",0,"what","film"]"#, String::new()),
        Needs::Shows(_) => (id("cp", i), r#"["what","film"]"#, String::new()),
    };
    let args = format!(r#"{{"of":"{of}","path":{path}{to}}}"#);
    world
        .run("value.set", &args)
        .unwrap_or_else(|why| panic!("{args}: {why:?}"));
}

fn arrow(from: usize, to: usize, needs: Needs, hand: bool) -> Arrow {
    Arrow {
        from,
        to,
        needs,
        hand,
    }
}

fn opened(files: &Files) -> World {
    let world = world(files);
    let held = world.project.held.iter().map(|one| &one.say);
    assert_eq!(held.collect::<Vec<_>>(), Vec::<&String>::new());
    world
}

fn number(at: &Place) -> usize {
    at.id()[3..].parse::<usize>().unwrap() - 1
}

/// Those on a way around from one to the next, and since when all of it is there.
#[derive(Clone, Debug)]
struct Ring(Vec<usize>, i64);

/// What is found is all of these rings, and the one that is named is the first there is. When
/// both are there at once, it is the shortest one from the first that is on any.
fn is_found(project: &Project, rings: &[Ring], why: &str) {
    let [one] = &project.broken()[..] else {
        panic!("{why}: {:?}", project.broken())
    };
    let (say, fix) = (&one.say, !one.fix.is_empty());
    assert!(
        one.rule == Rule::Cycle && one.stops && fix,
        "{why}: {one:?}"
    );
    let begin = rings.iter().map(|ring| ring.1).min().unwrap();
    let now = || rings.iter().filter(|ring| ring.1 == begin);
    let least = now().flat_map(|ring| &ring.0).min().unwrap();
    let named = now().filter(|ring| ring.0.contains(least));
    let mut named = named.min_by_key(|ring| ring.0.len()).unwrap().0.clone();
    let from = named.iter().position(|n| n == least).unwrap();
    named.rotate_left(from);
    let with: Vec<usize> = one.with.iter().map(number).collect();
    assert_eq!(with, named, "{why}: {say}");
    // `"B1" hand → "B4" → "B1" hand wait for each other: "B1" hand follows "B4", which …`
    let names = say.split('"').skip(1).step_by(2);
    let names: Vec<usize> = names.map(|name| name[1..].parse().unwrap()).collect();
    named.push(*least);
    // Once from one to the next, and then what each of them does.
    assert_eq!(names, [&named[..], &named[..]].concat(), "{why}: {say}");
    let mut all: Vec<usize> = rings.iter().flat_map(|ring| ring.0.clone()).collect();
    all.sort_unstable();
    all.dedup();
    let knot: Vec<usize> = one.knot.iter().map(number).collect();
    assert_eq!(knot, all, "{why}: {say}");
    let mut knot = one.knot.iter();
    assert!(knot.all(|at| project.stops(*at).is_some()), "{why}");
}

/// A way around so many, in an order that has nothing to do with their ids. With `two` there is a
/// second and shorter one: the last arrow leaves from where the first one leaves too. `None` when
/// that cannot be so.
fn some_ring(dice: &mut Dice, round: usize, two: bool) -> Option<(Vec<Arrow>, Vec<Ring>)> {
    let count = 1 + round % 12;
    let mut turn: Vec<usize> = (0..count).collect();
    for i in (1..count).rev() {
        turn.swap(i, dice.below(i + 1));
    }
    let (mut kinds, mut first) = (Vec::<Needs>::new(), true);
    for i in 0..count {
        let mut some = [dice.below(91) as i64, 91 + dice.below(99) as i64];
        if round.is_multiple_of(3) {
            // Only one flick at which all of them are there.
            some[usize::from(first)] = 90 + i64::from(first);
        }
        kinds.push(match (round % 10, dice.below(5)) {
            (7 | 8, _) => Needs::Inside,
            (9 | 5, kind) if round % 20 != 5 => Needs::Shows(kind % 4),
            // Only what goes along with another one needs how that is turned.
            (_, 0) if i > 0 && kinds[i - 1] == Needs::Parent => Needs::Look(some),
            (_, 1) => Needs::Follow(some, i > 0),
            (_, 2) => Needs::Follow(some, false),
            (_, 3) => Needs::Follow(LONG, i > 0),
            _ => Needs::Parent,
        });
        first &= !matches!(kinds[i], Needs::Follow(is, _) | Needs::Look(is) if is == some);
    }
    let hand = |i: usize| matches!(kinds[i], Needs::Follow(_, true));
    let begin = |i: usize| match kinds[i] {
        Needs::Follow(range, _) | Needs::Look(range) => range[0],
        _ => i64::MIN,
    };
    let arrow = |i: usize, to: usize, needs| arrow(turn[i], turn[to], needs, hand(to));
    let ring = (0..count).map(|i| arrow(i, (i + 1) % count, kinds[i]));
    let mut arrows: Vec<Arrow> = ring.collect();
    let mut rings = vec![Ring(turn.clone(), (0..count).map(begin).max()?)];
    if two {
        let (i, to) = (dice.below(count), dice.below(count));
        let other = match kinds[i] {
            Needs::Follow(_, false) => Needs::Parent,
            Needs::Inside => Needs::Inside,
            Needs::Shows(kind) if kind != 1 => Needs::Shows(1),
            _ => return None,
        };
        if to == (i + 1) % count {
            return None;
        }
        // It goes from `to` on until it is back at `i`.
        let way = (0..count).map(|n| (to + n) % count);
        let short: Vec<usize> = way.take((i + count - to) % count + 1).collect();
        let begin = short.iter().filter(|n| **n != i).map(|n| begin(*n)).max();
        arrows.push(arrow(i, to, other));
        arrows.swap(0, i);
        let short = short.into_iter().map(|n| turn[n]).collect();
        rings.push(Ring(short, begin.unwrap_or(i64::MIN)));
    }
    Some((arrows, rings))
}

#[test]
fn whatever_needs_itself_is_named_and_can_be_cut() {
    let (mut dice, mut twice, mut tight) = (Dice(3), 0, 0);
    let mut kinds = [0; 5];
    for round in 0..100 {
        let two = round % 10 == 5;
        let (arrows, rings) = (0..1_000)
            .find_map(|_| some_ring(&mut dice, round, two))
            .unwrap();
        let why = format!("{round}: {arrows:?}");
        let mut world = opened(&files(1 + round % 12, &arrows));
        is_found(&world.project, &rings, &why);
        for one in &arrows {
            kinds[match one.needs {
                Needs::Parent => 0,
                Needs::Follow(..) => 1,
                Needs::Look(_) => 2,
                Needs::Inside => 3,
                Needs::Shows(_) => 4,
            }] += 1;
        }
        let ends = |end: fn([i64; 2]) -> i64| {
            arrows.iter().filter_map(move |one| match one.needs {
                Needs::Follow(LONG, _) => None,
                Needs::Follow(range, _) | Needs::Look(range) => Some(end(range)),
                _ => None,
            })
        };
        let together = ends(|range| range[1])
            .min()
            .zip(ends(|range| range[0]).max());
        tight += usize::from(together.is_some_and(|(end, begin)| end - begin == 1));
        let last = arrows.len() - 1;
        if two {
            // Without the one the other is still there, and is what is said now.
            twice += 1;
            cut(&mut world, 0, &arrows[0]);
            is_found(&world.project, &rings[1..], &why);
            world.run("history.undo", "{}").unwrap();
            is_found(&world.project, &rings, &why);
            cut(&mut world, last, &arrows[last]);
            is_found(&world.project, &rings[..1], &why);
        }
        cut(&mut world, 0, &arrows[0]);
        assert!(world.project.broken().is_empty(), "{why}");
    }
    assert_eq!(twice, 10);
    assert!(
        tight >= 10 && kinds.iter().all(|count| *count >= 20),
        "{tight} {kinds:?}"
    );
}

#[test]
fn looking_at_each_other_and_taking_turns_is_fine() {
    let mut all = Vec::new();
    for count in [2, 4] {
        for range in [LONG, [0, 50]] {
            let each = (0..count).flat_map(|from| (0..count).map(move |to| (from, to)));
            let each = each.filter(|(from, to)| from != to);
            let each = each.map(|(from, to)| arrow(from, to, Needs::Look(range), true));
            all.push((count, each.collect::<Vec<_>>()));
        }
    }
    let turns = |a, b, hand| [arrow(0, 1, a, hand), arrow(1, 0, b, hand)];
    for n in 1..=20 {
        let (first, then) = (Needs::Follow([0, n], false), [n, 2 * n]);
        let half = n % 2 == 0;
        all.push((2, turns(first, Needs::Follow(then, half), half).to_vec()));
        // Only one flick more, and they need each other.
        let first = Needs::Follow([0, n + 1], false);
        let too_long = turns(first, Needs::Follow(then, false), false);
        assert_eq!(
            opened(&files(2, &too_long)).project.broken().len(),
            1,
            "{n}"
        );
    }
    for (count, arrows) in all {
        let mut world = opened(&files(count, &arrows));
        let broken = &world.project.broken();
        assert!(broken.is_empty(), "{broken:?}");
        // Also when it is made with commands, one after another.
        for go_away in [true, false] {
            for n in 0..count {
                let (of, layers) = (id("pl", n), layers(n, &arrows));
                let to = if go_away { "[]" } else { &layers };
                let args =
                    format!(r#"{{"of":"{of}/motion","path":["takes",0,"layers"],"to":{to}}}"#);
                world.run("value.set", &args).unwrap();
            }
        }
        assert!(world.project.broken().is_empty());
    }
}

/// Whether where something is, or how it is turned, has to be known before itself. `along` and
/// `looks` say with what each box goes along, and at which one it looks.
fn is_around(along: &[Option<usize>], looks: &[Option<usize>]) -> bool {
    let needs = |(n, turn): (usize, bool)| {
        let mut all = vec![];
        all.extend(along[n].map(|to| (to, true)));
        all.extend(along[n].map(|to| (to, false)));
        all.extend(looks[n].filter(|_| turn).map(|to| (to, false)));
        all
    };
    let all = (0..along.len()).flat_map(|n| [(n, false), (n, true)]);
    all.into_iter().any(|from| {
        let (mut seen, mut open) = (Vec::new(), needs(from));
        while let Some(one) = open.pop() {
            if !seen.contains(&one) {
                seen.push(one);
                open.extend(needs(one));
            }
        }
        seen.contains(&from)
    })
}

#[test]
fn a_ring_is_refused_with_the_names_on_the_way_around() {
    let mut dice = Dice(4);
    let (mut rings, mut fine, mut longest) = (0, 0, 0);
    while rings < 100 || fine < 100 || longest < 8 {
        let count = 1 + dice.below(8);
        let mut world = opened(&files(count, &[]));
        let (mut along, mut looks) = (vec![None; count], vec![None; count]);
        // Rather far away from each other, or a long way around would never come up.
        for step in 0..count * 2 {
            let (one, attach) = (step % count, dice.below(3) > 0);
            let to = if dice.below(3) == 0 {
                dice.below(count)
            } else {
                (one + 1) % count
            };
            let (name, args) = if attach {
                along[one] = Some(to);
                let args = format!(
                    r#"{{"placement":"{}","parent":"{}"}}"#,
                    id("pl", one),
                    id("pl", to)
                );
                ("placement.setParent", args)
            } else if to == one {
                continue;
            } else {
                looks[one] = Some(to);
                let args = format!(
                    r#"{{"placement":"{}","kind":"at","target":"{}","layer":{}}}"#,
                    id("pl", one),
                    id("pl", to),
                    dice.id("ly"),
                );
                ("motion.setFacing", args)
            };
            let bytes = world.project.to_files();
            let done = world.run(name, &args);
            if !is_around(&along, &looks) {
                done.unwrap_or_else(|why| panic!("{args}: {why:?}"));
                fine += 1;
                continue;
            }
            let why = done.expect_err(&args);
            assert_eq!(why.code, crate::Code::Cycle, "{args}");
            assert!(world.project.to_files() == bytes, "{args}");
            let (names, _) = why.say.split_once(" wait for each other: ").unwrap();
            let names = names.split(" \u{2192} ").map(|name| name.trim_matches('"'));
            let names: Vec<usize> = names.map(|name| name[1..].parse().unwrap()).collect();
            // From each to one that it needs, and back to the first, over the new one.
            for (from, to) in names.iter().zip(&names[1..]) {
                assert!(
                    along[*from] == Some(*to) || looks[*from] == Some(*to),
                    "{}",
                    why.say
                );
            }
            assert!(
                names.len() > 1 && names[0] == names[names.len() - 1],
                "{}",
                why.say
            );
            assert!(names.contains(&one), "{}", why.say);
            longest = longest.max(names.len() - 1);
            rings += 1;
            break;
        }
    }
}
