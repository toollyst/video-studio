//! All times on screen are those of the film, however often it shows a moment.

use kino_document::{Field, Is, Json, Order, ShotId, Span};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::answer::line;
use crate::here_tests::{BOX, Dice, World};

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
    let work = include_str!("../../../defaults/work.json");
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
    // The third mark is behind the end of the shot, and counts all the same.
    assert_eq!(usual, [2]);
    assert_eq!(said(40, 2), (vec![0], 0));
    assert_eq!(said(0, 200), (vec![], 1));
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
