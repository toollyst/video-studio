//! Something that follows something else, in every film and in every order of its pictures.

use kino_commands::run_file;
use kino_document::{Files, Project};
use kino_evaluate::{FilmFrames, Kept, evaluate_film};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::answer::line;
use crate::tests::here::{Dice, World};

/// Who follows a car that looks where it goes, then something else, and then nothing. Two more
/// follow each other, and one of them goes along with something that moves.
const ALL: [&str; 4] = [
    include_str!("../../../../tests/commands/two-shots.txt"),
    include_str!("../../../../tests/commands/keys.txt"),
    include_str!("../../../../tests/commands/rig.txt"),
    include_str!("../../../../tests/commands/follow.txt"),
];
const FILMS: &str = r#"
slow = film.create {"name":"24"}
fast = film.create {"name":"30"}
film.setFormat {"film":"$fast","fps":[30,1]}
shot.add {"film":"$slow","scene":"$set","camera":"$third","length":7056000000}
shot.add {"film":"$fast","scene":"$set","camera":"$third","length":7056000000}
"#;

fn made() -> Project {
    let text = ALL.concat() + FILMS;
    let files = run_file(&Files::new(), &text).unwrap_or_else(|why| panic!("{why}"));
    Project::open(&files.files).unwrap().0
}

#[test]
fn how_many_pictures_a_film_has_changes_nothing() {
    let project = made();
    let film = |name: &str| {
        let mut films = project.films.values();
        let film = films.find(|film| film.name == name).unwrap();
        FilmFrames::of(&project, film.id).unwrap()
    };
    let (slow, fast) = (film("24"), film("30"));
    let camera = |frames: &FilmFrames, n: i64| {
        let mut is = evaluate_film(&project, frames, n, 0.0).unwrap();
        assert!(is.at.left_out.is_empty(), "{:?}", is.at.left_out);
        // This makes up for how long the shutter is open.
        is.at.moment.camera.exposure.filter = 0.0;
        format!("{:?}", is.at.moment.camera)
    };
    // Every fourth and every fifth picture is the same moment.
    let seen = (0..60).map(|n| (camera(&slow, n * 4), camera(&fast, n * 5)));
    let seen: Vec<_> = seen.collect();
    assert!(seen.iter().all(|(slow, fast)| slow == fast));
    assert!(seen.windows(2).take(20).all(|two| two[0] != two[1]));
}

#[test]
fn going_to_a_moment_shows_what_playing_up_to_it_shows() {
    let mut project = made();
    let scene = *project.scenes.keys().next().unwrap();
    let camera = project.placements.keys().last().copied();
    let at = |n: i64| Time::from_flicks(n * FLICKS_PER_SECOND / 60);
    let one = |kept: &mut Kept, project: &Project, n| {
        format!("{:?}", kept.evaluate_scene(project, scene, camera, at(n)))
    };
    let mut kept = Kept::default();
    let row: Vec<_> = (0..240).map(|n| one(&mut kept, &project, n)).collect();
    let (mut dice, mut any) = (Dice(5), Kept::default());
    for _ in 0..240 {
        let n = dice.below(240) as i64;
        assert!(one(&mut any, &project, n) == row[n as usize], "{n}");
        assert!(
            one(&mut Kept::default(), &project, n) == row[n as usize],
            "{n}"
        );
        // Once more after all that was found on the way is gone.
        if dice.below(4) == 0 {
            any = Kept::default();
        }
    }
    // It is another one as soon as it follows something else.
    let id = camera.unwrap();
    let motion = project.motions.get_mut(&(scene, id)).unwrap();
    let position = motion.takes[0].layers[0].position.as_mut().unwrap();
    position.follow.as_mut().unwrap().soft = 1.0;
    project = Project::open(&project.to_files()).unwrap().0;
    assert!(one(&mut Kept::default(), &project, 60) != row[60]);
}

#[test]
fn what_a_newer_version_says_about_following_stays_and_is_named() {
    let mut world = World::new();
    let [car, camera] = [1, 3].map(|n| world.id(n));
    let args = |more: &str| format!(r#"{{"placement":"{camera}",{more}}}"#);
    let ids = r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;
    let target = format!(r#""target":"{car}","side":"back","distance":6,"soft":1,{ids}"#);
    let said = world.run("camera.follow", &args(&target));
    assert!(said.get("refused").is_none(), "{}", line(&said));
    let now = |world: &mut World| world.ask("motion.follow", &args(r#""t":2116800000"#));
    let is = line(&now(&mut world));
    assert!(
        is.contains(r#""now":-1"#) && is.contains(r#""why":null"#),
        "{is}"
    );

    let files = world.project.to_files();
    // Something that far away has no length any more. The answer can still be read.
    let is = world.run("camera.follow", &args(r#""distance":1e300"#));
    assert!(is.get("refused").is_some());
    let motions = world.project.motions.values_mut();
    for layer in
        motions.flat_map(|motion| motion.takes.iter_mut().flat_map(|take| &mut take.layers))
    {
        for follow in layer
            .position
            .iter_mut()
            .filter_map(|is| is.follow.as_mut())
        {
            follow.distance = Some(1e300);
        }
    }
    let is = line(&now(&mut world));
    assert!(is.contains(r#""limitIs":null"#), "{is}");
    assert!(!is.contains("inf") && !is.contains("NaN"), "{is}");
    world.project = Project::open(&files).unwrap().0;

    for (from, to, why) in [
        (
            r#""side":"back""#,
            r#""side":"above""#,
            "nobody knows the side",
        ),
        (
            r#""distance":6"#,
            r#""distance":6,"when":"soon""#,
            "nobody knows the when",
        ),
    ] {
        let mut newer = files.clone();
        let mut count = 0;
        for bytes in newer.values_mut() {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let text = text.replace(&from.replace(':', ": "), to).replace(from, to);
            count += usize::from(text.contains(to));
            *bytes = text.into();
        }
        assert_eq!(count, 1, "{from}");
        world.project = Project::open(&newer).unwrap().0;
        assert!(world.project.broken().is_empty());
        // It is written again as it was.
        let again = world.project.to_files();
        assert!(Project::open(&again).unwrap().0 == world.project);
        let text = |files: &Files| {
            let all = files
                .values()
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
            all.collect::<String>()
        };
        assert!(
            text(&again).contains(to.rsplit(',').next().unwrap()),
            "{to}"
        );
        let is = line(&now(&mut world));
        assert!(is.contains(why), "{is}");
    }
}
