//! Where the film shows what somebody gave a name to.

use kino_document::{Is, Json};
use kino_math::FLICKS_PER_SECOND;

use crate::answer::line;
use crate::tests::here::{BOX, World};

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;
const MARKER: &str = "mk_00000000000000000000000001";

fn get(json: &Json, name: &str) -> String {
    let there = json.get(name);
    let there = line(there.unwrap_or_else(|| panic!("no {name} in {}", line(json))));
    there.trim_end().to_string()
}

/// The only marker that the film has.
fn only(world: &mut World) -> Json {
    let film = world.project.films.keys().next().unwrap().to_string();
    let said = world.ask("film.markers", &format!(r#"{{"film":"{film}"}}"#));
    match said.get("markers").map(|all| &all.is) {
        Some(Is::List(all)) if all.len() == 1 => all[0].clone(),
        _ => panic!("{}", line(&said)),
    }
}

#[test]
fn a_moment_of_a_scene_is_where_the_film_shows_it() {
    let mut world = World::new();
    world.path(
        BOX,
        &[(Some(0), [0.0; 3]), (Some(3 * SECOND), [4.0, 0.0, 0.0])],
    );
    let film = world.project.films.keys().next().unwrap().to_string();
    let scene = world.project.scenes.keys().next().unwrap().to_string();
    let args = format!(
        r#"{{"id":"{MARKER}","film":"{film}","name":"Boom","to":"scene","of":"{scene}","at":{}}}"#,
        3 * SECOND
    );
    world.run("marker.add", &args);
    let point = world.points(BOX)[1].id;
    let of = world.id(BOX);
    let args = format!(r#"{{"of":"{of}","points":["{point}"],"marker":"{MARKER}"}}"#);
    world.run("motion.goWith", &args);

    // The second shot goes on where the first one ends, after 2.5 seconds.
    let is = only(&mut world);
    assert_eq!(get(&is, "at"), format!("[{}]", 3 * SECOND));
    assert_eq!(get(&is, "moves"), "1");
    assert_eq!(get(&is, "t"), (3 * SECOND).to_string());

    // Whatever that shot does with its time, the film shows this moment then.
    let shot = world.project.shots.keys().nth(1).unwrap().to_string();
    for rate in ["[1,2]", "[-1,1]", "[-1,3]", "[7,3]"] {
        let args = format!(r#"{{"shot":"{shot}","rate":{rate}}}"#);
        world.run("shot.setTimeMap", &args);
        let is = only(&mut world);
        let at: i64 = get(&is, "at")[1..].trim_end_matches(']').parse().unwrap();
        let args = format!(r#"{{"film":"{film}","T":{at}}}"#);
        let t: i64 = get(&world.ask("film.at", &args), "t").parse().unwrap();
        assert!((t - 3 * SECOND).abs() <= 3, "{rate} {at} {t}");
        world.run("history.undo", "{}");
    }

    // After its last picture nobody sees it, and it says why.
    let args = format!(r#"{{"marker":"{MARKER}","at":{}}}"#, 99 * SECOND);
    world.run("marker.set", &args);
    let is = only(&mut world);
    assert_eq!(get(&is, "at"), "[]");
    assert_eq!(get(&is, "lost"), "false");
    assert_ne!(get(&is, "say"), "null");
}

#[test]
fn it_is_lost_with_its_shot_and_comes_back_with_it() {
    let mut world = World::new();
    let film = world.project.films.keys().next().unwrap().to_string();
    let args = format!(
        r#"{{"id":"{MARKER}","film":"{film}","to":"shot","t":{}}}"#,
        3 * SECOND
    );
    world.run("marker.add", &args);
    let before = line(&only(&mut world));
    let shots: Vec<_> = world
        .project
        .shots
        .keys()
        .map(|id| id.to_string())
        .collect();
    let args = format!(r#"{{"shot":"{}","edge":"end","by":{}}}"#, shots[0], -FRAME);
    world.run("shot.trim", &args);
    let at = get(&only(&mut world), "at");
    assert_eq!(at, format!("[{}]", 3 * SECOND - FRAME));
    world.run("history.undo", "{}");
    world.run("shot.delete", &format!(r#"{{"shot":"{}"}}"#, shots[1]));
    let is = only(&mut world);
    assert_eq!(
        (get(&is, "lost"), get(&is, "at")),
        ("true".into(), "[]".into())
    );
    world.run("history.undo", "{}");
    assert_eq!(line(&only(&mut world)), before);
}
