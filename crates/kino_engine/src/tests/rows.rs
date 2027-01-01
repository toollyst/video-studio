//! All times on screen are those of the film, however often it shows a moment.

use kino_document::{Field, Is, Json, Order, ShotId, Span, Speed};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::answer::line;
use crate::tests::here::{BOX, Dice, World};

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;

fn whole(json: &Json) -> i64 {
    let mut number = 0;
    number.read(json.clone(), &mut Vec::new()).unwrap();
    number
}

fn list(json: &Json) -> &[Json] {
    match &json.is {
        Is::List(all) => all,
        _ => panic!("{}", line(json)),
    }
}

fn get<'a>(json: &'a Json, name: &str) -> &'a Json {
    let there = json.get(name);
    there.unwrap_or_else(|| panic!("no {name} in {}", line(json)))
}

/// Puts these shots in the place of those of the film, each from a moment of the scene on.
fn shots(world: &mut World, all: &[(i64, i64)]) -> Vec<ShotId> {
    let (film, usual) = world.project.shots.values().next().unwrap().clone();
    world.project.shots.clear();
    let mut order = None;
    let all = all.iter().enumerate().map(|(at, (from, length))| {
        order = Order::between(order.as_ref(), None);
        let id = ShotId::new(at as u64 + 1, [0; 10]);
        let mut shot = usual.clone();
        shot.id = id;
        shot.order = order.clone().unwrap();
        shot.time = vec![Span {
            t: Some(Time::default()),
            ..Span::default()
        }];
        shot.skip = Time::from_flicks(*from);
        shot.length = Time::from_flicks(*length);
        world.project.shots.insert(id, (film, shot));
        id
    });
    all.collect()
}

/// A box that is somewhere at 0, 2 and 5 seconds.
fn with_path() -> World {
    let mut world = World::new();
    let points = [(0, 0.0), (2, 4.0), (5, 9.0)];
    let points = points.map(|(t, x)| (Some(t * SECOND), [x, 0.0, 0.0]));
    world.path(BOX, &points);
    world
}

/// From when on it looks along its path is a moment of the scene, and pulling the bar leaves it.
#[test]
fn the_bar_does_not_promise_from_when_on_something_looks_along_its_path() {
    let mut world = World::new();
    let points = [(1, 0.0), (3, 4.0)].map(|(t, x)| (Some(t * SECOND), [x, 0.0, 0.0]));
    world.path(BOX, &points);
    let id = world.id(BOX);
    let looks = format!(r#"{{"placement":"{id}","kind":"along","early":"here","t":0}}"#);
    world.run("motion.setFacing", &looks);
    let args = format!(r#"{{"film":"{}"}}"#, film(&world));
    let seen = |world: &mut World| {
        let said = world.ask("timeline.rows", &args);
        let row = list(get(&said, "rows"))[0].clone();
        let bars: Vec<i64> = list(&list(get(&row, "bars"))[0])
            .iter()
            .map(whole)
            .collect();
        let marks = list(get(&row, "marks"))
            .iter()
            .map(|is| whole(get(is, "at")));
        (bars, marks.collect::<Vec<_>>())
    };
    let (bar, marks) = seen(&mut world);
    assert_eq!(bar, [SECOND, 3 * SECOND]);
    assert_eq!(marks, [0, SECOND, 3 * SECOND]);
    world.run(
        "motion.shift",
        &format!(r#"{{"placement":"{id}","by":{}}}"#, SECOND / 2),
    );
    let (bar, marks) = seen(&mut world);
    assert_eq!(bar, [3 * SECOND / 2, 7 * SECOND / 2]);
    assert_eq!(marks, [0, 3 * SECOND / 2, 7 * SECOND / 2]);
}

fn set_time(world: &World, when: &str) -> String {
    let point = format!("pt_{:026}", 1);
    let id = world.id(BOX);
    format!(r#"{{"placement":"{id}","point":"{point}",{when},"keepRest":true}}"#)
}

fn film(world: &World) -> String {
    world.project.films.keys().next().unwrap().to_string()
}

/// The slider of a scene goes as far as the longest shot of it, and as far as anything happens.
#[test]
fn a_scene_goes_on_as_long_as_it_is_shown_or_anything_happens() {
    let mut world = with_path();
    let scene = *world.project.scenes.keys().next().unwrap();
    let end = |world: &mut World| {
        let said = world.ask("scene.end", &format!(r#"{{"scene":"{scene}"}}"#));
        whole(get(&said, "t")) / SECOND
    };
    shots(&mut world, &[(0, 4 * SECOND)]);
    assert_eq!(end(&mut world), 5);
    shots(&mut world, &[(0, 4 * SECOND), (10 * SECOND, 30 * SECOND)]);
    assert_eq!(end(&mut world), 39);
}

#[test]
fn what_three_shots_show_is_changed_in_all_three() {
    let mut world = with_path();
    // The third one is seen without it, because it is somewhere else in the scene.
    let all = [(0, 3), (1, 2), (3, 2), (1, 4)];
    let ids = shots(&mut world, &all.map(|(a, b)| (a * SECOND, b * SECOND)));
    // Shot 2 is on screen, which begins after three seconds with the first one of the scene.
    let args = set_time(&world, &format!(r#""T":{}"#, 4 * SECOND + FRAME));
    let said = world.run("motion.setPointTime", &args);
    let shown: Vec<_> = list(get(&said, "shownIn"))
        .iter()
        .map(|id| id.is.text().unwrap())
        .collect();
    let should = [0, 1, 3].map(|at| ids[at].to_string());
    assert_eq!(shown, should, "{}", line(&said));
    assert_eq!(world.points(BOX)[1].t.unwrap().flicks(), 2 * SECOND + FRAME);

    // Nothing is said about one that only this shot shows.
    let args = set_time(&world, &format!(r#""T":{}"#, 3 * SECOND));
    shots(&mut world, &[(0, 3 * SECOND), (SECOND * 4, SECOND)]);
    let said = world.run("motion.setPointTime", &args);
    assert!(said.get("shownIn").is_none(), "{}", line(&said));
}

#[test]
fn a_moment_that_is_not_in_the_film_is_so_long_after_some_shot() {
    let mut world = World::new();
    let mut dice = Dice(67);
    let ids = shots(&mut world, &[(SECOND, SECOND), (5 * SECOND, 2 * SECOND)]);
    let scene = world.project.scenes.keys().next().unwrap().to_string();
    for _ in 0..1000 {
        // The film shows 1 to 2 and 5 to 7 seconds.
        let (from, until) = [(-9, 1), (2, 5), (7, 20)][dice.below(3)];
        let far = ((until - from) * SECOND) as usize - 4;
        let t = from * SECOND + 2 + dice.below(far) as i64;
        let args = format!(
            r#"{{"film":"{}","scene":"{scene}","moments":[{t}]}}"#,
            film(&world)
        );
        let said = world.ask("film.where", &args);
        let [is] = list(get(&said, "moments")) else {
            panic!("{}", line(&said));
        };
        assert!(list(get(is, "seen")).is_empty(), "{t}: {}", line(is));
        let beside = get(is, "beside");
        // Its last moment is a flick before the next one begins.
        let last = 1 - 2 * SECOND;
        let all = [
            (0, t - SECOND),
            (0, t + last),
            (1, t - 5 * SECOND),
            (1, t - 7 * SECOND + 1),
        ];
        let (at, by) = all.into_iter().min_by_key(|(_, by)| by.abs()).unwrap();
        assert_eq!(whole(get(beside, "by")), by, "{t}");
        assert_eq!(get(beside, "shot").is.text(), Some(&*ids[at].to_string()));
    }
}

#[test]
fn while_a_hand_goes_over_other_shots_no_moment_jumps() {
    let mut world = with_path();
    let all = [(4, 1), (0, 2), (9, 3), (1, 1)];
    shots(&mut world, &all.map(|(a, b)| (a * SECOND, b * SECOND)));
    world.path(
        BOX,
        &[(Some(-99 * SECOND), [0.0; 3]), (Some(SECOND), [1.0; 3])],
    );
    let mut before = None;
    for n in 0..1000 {
        // Shot 2 begins after one second, and the hand goes far beyond both of its ends.
        let n = n % 168;
        let args = set_time(&world, &format!(r#""T":{}"#, n * FRAME));
        world.run("motion.setPointTime", &args);
        let is = world.points(BOX)[1].t.unwrap().flicks();
        assert_eq!(is, (n - 24) * FRAME);
        let by = before.map_or(FRAME, |before| is - before);
        assert!(by == FRAME || n == 0, "{by} at {n}");
        before = Some(is);
    }
}

#[test]
fn it_is_the_same_change_in_the_film_and_in_the_scene_alone() {
    let mut dice = Dice(68);
    for _ in 0..100 {
        let mut film = with_path();
        let from = dice.below(48) as i64 * FRAME;
        shots(&mut film, &[(0, SECOND), (from, 3 * SECOND)]);
        let mut scene = with_path();
        shots(&mut scene, &[(0, SECOND), (from, 3 * SECOND)]);
        let n = dice.below(72) as i64 * FRAME;
        let args = set_time(&film, &format!(r#""T":{}"#, SECOND + n));
        film.run("motion.setPointTime", &args);
        let args = set_time(&scene, &format!(r#""t":{}"#, from + n));
        scene.run("motion.setPointTime", &args);
        assert!(film.project.to_files() == scene.project.to_files());
    }
}

#[test]
fn the_rows_go_along_when_shots_change_places() {
    let mut world = with_path();
    let ids = shots(&mut world, &[(0, 3 * SECOND), (4 * SECOND, 2 * SECOND)]);
    let args = format!(r#"{{"film":"{}"}}"#, film(&world));
    let its = |world: &mut World| {
        let said = world.ask("timeline.rows", &args);
        assert_eq!(whole(get(&said, "more")), 0);
        let id = world.id(BOX).to_string();
        let row = list(get(&said, "rows")).iter();
        let mut row = row.filter(|row| get(row, "placement").is.text() == Some(&id));
        let row = row.next().unwrap();
        let bars = list(get(row, "bars")).iter();
        let bars: Vec<_> = bars
            .map(|bar| list(bar).iter().map(whole).collect::<Vec<_>>())
            .collect();
        let marks = list(get(row, "marks")).iter();
        let marks = marks.map(|mark| (whole(get(mark, "at")), whole(get(mark, "t")) / SECOND));
        (bars, marks.collect::<Vec<_>>())
    };
    let (bars, marks) = its(&mut world);
    // It moves up to five seconds, which is a second after the second shot begins.
    assert_eq!(bars, [[0, 4 * SECOND]]);
    assert_eq!(marks, [(0, 0), (2 * SECOND, 2), (4 * SECOND, 5)]);
    let said = world.run(
        "shot.reorder",
        &format!(r#"{{"shot":"{}","after":null}}"#, ids[1]),
    );
    assert!(said.get("refused").is_none(), "{}", line(&said));
    let (bars, marks) = its(&mut world);
    assert_eq!(bars, [[0, SECOND], [2 * SECOND, 5 * SECOND - 1]]);
    assert_eq!(marks, [(2 * SECOND, 0), (4 * SECOND, 2), (SECOND, 5)]);

    let scene = world.project.scenes.keys().next().unwrap();
    let args = format!(r#"{{"film":"{}","scene":"{scene}"}}"#, film(&world));
    let said = world.ask("timeline.rows", &args);
    let used = list(get(&said, "used")).iter();
    let used: Vec<_> = used
        .map(|one| (whole(get(one, "from")), whole(get(one, "to"))))
        .collect();
    assert_eq!(used, [(4 * SECOND, 6 * SECOND - 1), (0, 3 * SECOND - 1)]);
}

#[test]
fn there_are_as_many_rows_and_marks_as_is_said() {
    let work = include_str!("../../../../defaults/work.json");
    let mut world = with_path();
    let args = format!(r#"{{"film":"{}"}}"#, film(&world));
    let mut said = |rows: i64, marks: i64| {
        let own = format!(r#""rows": {rows}, "marks": {marks}"#);
        let work = work.replace(r#""rows": 40, "marks": 200"#, &own);
        world.project.usual = world.project.usual.with_work(&work).unwrap();
        let said = world.ask("timeline.rows", &args);
        let rows = list(get(&said, "rows")).iter();
        let marks: Vec<_> = rows.map(|row| list(get(row, "marks")).len()).collect();
        (marks, whole(get(&said, "more")))
    };
    let (usual, left) = said(40, 200);
    assert_eq!(left, 0);
    // The third mark is behind the end of the shot, and nobody has to draw it.
    assert_eq!(usual, [2]);
    assert_eq!(said(40, 2), (vec![2], 0));
    assert_eq!(said(40, 1), (vec![0], 0));
    assert_eq!(said(0, 200), (vec![], 1));
}

/// The rows of a film, with what else is asked for.
fn rows_of(world: &mut World, more: &str) -> Json {
    let args = format!(r#"{{"film":"{}"{more}}}"#, film(world));
    world.ask("timeline.rows", &args)
}

fn at_of(row: &Json) -> Vec<i64> {
    let marks = list(get(row, "marks")).iter();
    marks.map(|mark| whole(get(mark, "at"))).collect()
}

/// Puts so many more there that move like the box, and says which they are.
fn more_boxes(world: &mut World, many: u64) -> Vec<String> {
    let id = world.id(BOX);
    let is = world.project.placements[&id].clone();
    let motion = world.project.motions[&(is.0, id)].clone();
    let all = (0..many).map(|at| {
        let id = kino_document::PlacementId::new(at + 1, [9; 10]);
        let mut is = is.clone();
        is.1.id = id;
        world.project.placements.insert(id, is.clone());
        let mut motion = motion.clone();
        motion.placement = id;
        world.project.motions.insert((is.0, id), motion);
        id.to_string()
    });
    all.collect()
}

#[test]
fn only_the_rows_and_marks_that_are_asked_for_come() {
    let mut world = with_path();
    shots(&mut world, &[(0, 6 * SECOND)]);
    more_boxes(&mut world, 500);
    let all = rows_of(&mut world, r#","rows":10000"#);
    let names = |said: &Json| -> Vec<String> {
        let rows = list(get(said, "rows")).iter();
        let id = |row| get(row, "placement").is.text().unwrap().to_string();
        rows.map(id).collect()
    };
    let every = names(&all);
    assert_eq!(every.len(), 501);
    for first in [0, 7, 490, 501, 900] {
        let said = rows_of(&mut world, &format!(r#","first":{first},"rows":16"#));
        let there = every.iter().skip(first).take(16).cloned();
        assert_eq!(names(&said), there.collect::<Vec<_>>());
        assert_eq!(whole(get(&said, "all")), 501);
    }
    let part = format!(r#","from":{},"to":{}"#, SECOND, 4 * SECOND);
    let said = rows_of(&mut world, &part);
    let row = &list(get(&said, "rows"))[0];
    assert_eq!(at_of(row), [2 * SECOND]);
    assert_eq!(whole(get(row, "of")), 3);
    // What begins before it and goes on after it is there too.
    assert_eq!(list(get(row, "bars")).len(), 1);
    let after = format!(r#","from":{}"#, 5 * SECOND + 1);
    let said = rows_of(&mut world, &after);
    let row = &list(get(&said, "rows"))[0];
    assert!(at_of(row).is_empty() && list(get(row, "bars")).is_empty());
}

#[test]
fn many_marks_are_there_as_soon_as_only_a_part_is_seen() {
    let mut world = World::new();
    let points = (0..1000).map(|at| (Some(at * FRAME), [at as f64, 0.0, 0.0]));
    world.path(BOX, &points.collect::<Vec<_>>());
    shots(&mut world, &[(0, 60 * SECOND)]);
    let all = rows_of(&mut world, "");
    assert!(at_of(&list(get(&all, "rows"))[0]).is_empty());
    let part = format!(r#","from":{},"to":{}"#, 10 * SECOND, 12 * SECOND);
    let said = rows_of(&mut world, &part);
    let row = &list(get(&said, "rows"))[0];
    let there: Vec<_> = (240..=288).map(|at| at * FRAME).collect();
    assert_eq!(at_of(row), there);
    let n = whole(get(&list(get(row, "marks"))[0], "n"));
    assert_eq!(n, 241);
}

#[test]
fn the_cameras_have_one_row_of_what_they_do_in_their_shots() {
    let mut world = World::new();
    let points = [(0, 0.0), (2, 4.0), (5, 9.0)];
    let points = points.map(|(t, x)| (Some(t * SECOND), [x, 0.0, 0.0]));
    let ids = shots(&mut world, &[(0, 3 * SECOND), (0, 3 * SECOND)]);
    world.path(BOX, &points);
    let id = world.id(BOX);
    let first = world.project.shots[&ids[0]].1.camera.unwrap();
    let mut other = world.project.placements[&first].clone();
    let second = kino_document::PlacementId::new(7, [9; 10]);
    other.1.id = second;
    let scene = other.0;
    world.project.placements.insert(second, other);
    world.project.shots.get_mut(&ids[1]).unwrap().1.camera = Some(second);
    // As long as none of them moves there is nothing to say.
    let said = rows_of(&mut world, "");
    assert!(matches!(get(&said, "cameras").is, Is::Nothing));
    // Only the second one moves, and the first shot does not look through it.
    let mut motion = world.project.motions.remove(&(scene, id)).unwrap();
    motion.placement = second;
    world.project.motions.insert((scene, second), motion);
    let its = |said: &Json| {
        let cameras = get(said, "cameras").clone();
        let bars = list(get(&cameras, "bars")).iter();
        let bars: Vec<Vec<i64>> = bars
            .map(|bar| list(bar).iter().map(whole).collect())
            .collect();
        (bars, at_of(&cameras))
    };
    let said = rows_of(&mut world, "");
    assert!(list(get(&said, "rows")).is_empty(), "{}", line(&said));
    let (bars, marks) = its(&said);
    assert_eq!(bars, [[3 * SECOND, 6 * SECOND - 1]]);
    assert_eq!(marks, [3 * SECOND, 5 * SECOND]);
    // One that is chosen has a row of its own, and there all that it does is seen.
    let said = rows_of(&mut world, &format!(r#","chosen":["{second}"]"#));
    let row = &list(get(&said, "rows"))[0];
    assert_eq!(at_of(row), [0, 3 * SECOND, 2 * SECOND, 5 * SECOND]);
    let order = format!(r#"{{"shot":"{}","after":null}}"#, ids[1]);
    world.run("shot.reorder", &order);
    let said = rows_of(&mut world, "");
    assert_eq!(its(&said).1, [0, 2 * SECOND]);
    let alone = rows_of(&mut world, &format!(r#","scene":"{scene}""#));
    assert!(matches!(get(&alone, "cameras").is, Is::Nothing));
    assert_eq!(list(get(&alone, "rows")).len(), 1);
}

#[test]
fn a_point_without_a_moment_is_where_the_way_passes_it() {
    let mut world = World::new();
    let points = [(Some(0), 0.0), (None, 5.0), (Some(4 * SECOND), 10.0)];
    let points = points.map(|(t, x)| (t, [x, 0.0, 0.0]));
    world.path(BOX, &points);
    shots(&mut world, &[(0, 6 * SECOND)]);
    let said = rows_of(&mut world, "");
    let marks = list(get(&list(get(&said, "rows"))[0], "marks"));
    let is: Vec<_> = marks
        .iter()
        .map(|mark| {
            (
                whole(get(mark, "n")),
                matches!(get(mark, "passes").is, Is::Bool(true)),
            )
        })
        .collect();
    assert_eq!(is, [(1, false), (2, true), (3, false)]);
    let at = whole(get(&marks[1], "at"));
    assert!(SECOND < at && at < 3 * SECOND, "{at}");
}

/// What a hand does in the time of the film is as far there, however fast the shot shows it, and
/// however fast the own time of what moves goes.
#[test]
fn a_hand_takes_all_of_it_along_in_the_time_of_the_film() {
    let mut world = with_path();
    let ids = shots(&mut world, &[(0, 3 * SECOND), (0, 6 * SECOND)]);
    let shot = &mut world.project.shots.get_mut(&ids[1]).unwrap().1;
    shot.time[0].rate = Speed(2, 1);
    let id = world.id(BOX);
    let its = |world: &mut World, name: &str| {
        let said = rows_of(world, "");
        let row = &list(get(&said, "rows"))[0];
        let marks = list(get(row, "marks")).iter();
        let marks = marks.filter(|mark| get(mark, "shot").is.text() == Some(&*ids[1].to_string()));
        let marks: Vec<_> = marks.map(|mark| get(mark, name).clone()).collect();
        (marks, line(get(row, "ends")).trim_end().to_owned())
    };
    let at = |world: &mut World| its(world, "at").0.iter().map(whole).collect::<Vec<_>>();
    assert_eq!(
        at(&mut world),
        [3 * SECOND, 4 * SECOND, 5 * SECOND + SECOND / 2]
    );
    assert_eq!(its(&mut world, "at").1, format!("[0,{}]", 5 * SECOND));
    let hand = |world: &mut World, name: &str, more: String| {
        let args = format!(r#"{{"placement":"{id}",{more}}}"#);
        let said = world.run(name, &args);
        assert!(said.get("refused").is_none(), "{}", line(&said));
        at(world)
    };
    // A slow clock has no moment of its own for every one of the film.
    let same = |is: &[i64], wanted: &[i64]| {
        let near = |(is, wanted): (&i64, &i64)| (is - wanted).abs() <= 2;
        let all = is.len() == wanted.len() && is.iter().zip(wanted).all(near);
        assert!(all, "{is:?} {wanted:?}");
    };
    for rate in [Speed(1, 1), Speed(1, 2)] {
        let clock = &mut world.project.placements.get_mut(&id).unwrap().1.clock;
        clock.rate = rate;
        world.project.check();
        let was = at(&mut world);
        // The second one is grabbed, and comes a second later on screen.
        let marks = its(&mut world, "t").0;
        let (from, to) = (whole(&marks[1]), was[1] + SECOND);
        let is = hand(
            &mut world,
            "motion.shift",
            format!(r#""from":{from},"T":{to}"#),
        );
        let later: Vec<_> = was.iter().map(|at| at + SECOND).collect();
        same(&is[..2], &later[..2]);
        hand(
            &mut world,
            "motion.shift",
            format!(r#""from":{},"T":{}"#, from + 2 * SECOND, was[1]),
        );
        same(&at(&mut world), &was);
        // The first one stays, and the second one comes when it is let go.
        let first = whole(&marks[0]);
        let more = format!(r#""from":{from},"T":{to},"fixed":{first}"#);
        same(
            &hand(&mut world, "motion.stretch", more)[..2],
            &[was[0], to],
        );
        let from = whole(&its(&mut world, "t").0[1]);
        let more = format!(r#""from":{from},"T":{},"fixed":{first}"#, was[1]);
        same(&hand(&mut world, "motion.stretch", more), &was);
        // It stays for half a second of the film, and what comes later goes along.
        let point = world.points(BOX)[1].id;
        let until = was[1] + SECOND / 2;
        let is = hand(
            &mut world,
            "motion.setStay",
            format!(r#""point":"{point}","T":{until}"#),
        );
        same(&[whole(&its(&mut world, "until").0[1])], &[until]);
        assert!(matches!(its(&mut world, "until").0[0].is, Is::Nothing));
        same(&is[..2], &was[..2]);
        hand(
            &mut world,
            "motion.setStay",
            format!(r#""point":"{point}","stay":0"#),
        );
        same(&at(&mut world), &was);
    }
}

/// One that stays longer than a shot goes on is seen to stay until its end.
#[test]
fn it_is_seen_to_stay_as_long_as_the_shot_shows_that() {
    let mut world = with_path();
    shots(&mut world, &[(0, 3 * SECOND), (SECOND, 9 * SECOND)]);
    let (id, point) = (world.id(BOX), world.points(BOX)[1].id);
    let more = 3 * SECOND;
    let args = format!(r#"{{"placement":"{id}","point":"{point}","stay":{more}}}"#);
    world.run("motion.setStay", &args);
    let said = rows_of(&mut world, "");
    let marks = list(get(&list(get(&said, "rows"))[0], "marks")).iter();
    let stays: Vec<_> = marks
        .filter(|mark| whole(get(mark, "n")) == 2)
        .map(|mark| [get(mark, "at"), get(mark, "until")].map(whole))
        .collect();
    assert_eq!(
        stays,
        [[2 * SECOND, 3 * SECOND - 1], [4 * SECOND, 7 * SECOND]]
    );
    // It is there as long as any of that is seen.
    let said = rows_of(
        &mut world,
        &format!(r#","from":{},"to":{}"#, 5 * SECOND, 6 * SECOND),
    );
    let marks = get(&list(get(&said, "rows"))[0], "marks");
    assert_eq!(list(marks).len(), 1);
}

/// The longest film that we know of, with as many rows as there can be. Only for looking.
#[test]
#[ignore = "it only says how long it takes"]
fn how_long_it_takes_in_a_long_film() {
    let mut world = with_path();
    let mut dice = Dice(69);
    let all = (0..1842).map(|_| (dice.below(9000) as i64 * SECOND, 4 * SECOND));
    let all: Vec<_> = all.collect();
    shots(&mut world, &all);
    let points = (0..200).map(|at| (Some(at * 40 * SECOND), [at as f64, 0.0, 0.0]));
    world.path(BOX, &points.collect::<Vec<_>>());
    let ((scene, id), motion) = world.project.motions.iter().next().unwrap();
    let (scene, id, motion) = (*scene, *id, motion.clone());
    let is = world.project.placements[&id].clone();
    for at in 0..50 {
        let id = kino_document::PlacementId::new(at + 1, [9; 10]);
        let mut is = is.clone();
        is.1.id = id;
        world.project.placements.insert(id, is);
        let mut motion = motion.clone();
        motion.placement = id;
        world.project.motions.insert((scene, id), motion);
    }
    let args = format!(r#"{{"film":"{}"}}"#, film(&world));
    #[allow(clippy::disallowed_methods)]
    let begins = std::time::Instant::now();
    let said = world.ask("timeline.rows", &args);
    println!("{:?} for {} letters", begins.elapsed(), line(&said).len());
}
