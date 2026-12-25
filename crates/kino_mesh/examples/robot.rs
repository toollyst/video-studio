//! How long a very large shape takes: ten thousand parts with 1.8 million faces.
//!
//! `cargo run --release -p kino_mesh --example robot` prints a table, and with
//! `-- --shapes <folder>` it writes a box, a ball and a plane as files instead.

#![allow(clippy::disallowed_methods, clippy::unwrap_used)]

use std::path::Path;
use std::time::Instant;

use kino_mesh::{Model, Uv, pieces};

const PARTS: u32 = 10_108;
const FACES: usize = 1_830_898;
/// One face alone has as many corners.
const LARGE: u32 = 10_000;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match &args[..] {
        [] => table(),
        [shapes, folder] if shapes == "--shapes" => {
            let shapes = [
                ("box", Model::block([1.0, 1.0, 1.0])),
                ("ball", Model::ball(0.5, 64, 32)),
                ("plane", Model::plane([4.0, 4.0])),
            ];
            for (name, shape) in shapes {
                let path = Path::new(folder).join(format!("{name}.kinomesh"));
                std::fs::write(&path, shape.write().unwrap()).unwrap();
                println!("{}", path.display());
            }
        }
        _ => eprintln!("robot [--shapes <folder>]"),
    }
}

/// Balls beside each other, each a part and somewhat different, and one large face like a star.
fn robot() -> Model {
    let mut all = Model::default();
    let mut left = FACES - 1;
    for part in 0..PARTS {
        let count = left / (PARTS - part) as usize;
        let around = count.div_ceil(9) as u32;
        let ball = Model::ball(0.4 + part as f32 / 1e5, around, 9);
        add(&mut all, ball, count, part);
        left -= count;
    }
    let first = all.points.len() as u32;
    for at in 0..LARGE {
        let turn = std::f64::consts::TAU * f64::from(at) / f64::from(LARGE);
        let far = if at % 2 == 0 { 30.0 } else { 29.0 };
        let (x, y) = (far * kino_math::cos(turn), far * kino_math::sin(turn));
        all.points.push([x as f32, y as f32, -5.0]);
        all.corners.push(first + at);
        all.uvs[0]
            .at
            .push([x as f32 / 60.0 + 0.5, 0.5 - y as f32 / 60.0]);
    }
    all.sizes.push(LARGE);
    all.part.push(PARTS);
    all
}

fn add(all: &mut Model, ball: Model, faces: usize, part: u32) {
    let first = all.points.len() as u32;
    let at = [part % 100, part / 100].map(|at| at as f32);
    let place = |p: &[f32; 3]| [p[0] + at[0], p[1] + at[1], p[2]];
    all.points.extend(ball.points.iter().map(place));
    let corners = ball.sizes[..faces].iter().sum::<u32>() as usize;
    all.sizes.extend(&ball.sizes[..faces]);
    let points = ball.corners[..corners].iter().map(|at| at + first);
    all.corners.extend(points);
    if all.uvs.is_empty() {
        all.uvs.push(Uv::default());
    }
    all.uvs[0].at.extend(&ball.uvs[0].at[..corners]);
    all.parts.push(format!("part_{part}"));
    all.part.extend(vec![part + 1; faces]);
}

fn table() {
    let robot = robot();
    assert_eq!(
        (robot.sizes.len(), robot.parts.len()),
        (FACES, PARTS as usize)
    );
    let (points, corners) = (robot.points.len(), robot.corners.len());
    println!("points {points}, faces {FACES}, corners {corners}, parts {PARTS}\n");
    println!("| what | seconds | most memory so far, MB |\n|---|--:|--:|");
    println!("| made | | {} |", most());
    let file = timed("check and write", || robot.write().unwrap());
    let all = timed("cut into pieces", || pieces(&file).unwrap());
    let again = timed("read and check", || Model::read(&file).unwrap());
    assert!(again == robot);
    drop(again);
    timed("normals", || robot.corner_normals().len());
    let drawn = timed("draw, with normals", || robot.draw(0));
    timed("bounds of all parts", || robot.part_bounds());
    let star = &robot.corners[corners - LARGE as usize..];
    let triangles = timed("split the large face", || {
        kino_mesh::split(&robot.points, star)
    });
    assert_eq!(triangles.len(), LARGE as usize - 2);
    println!("\nfile {} MB in {} pieces", file.len() >> 20, all.len());
    let (points, triangles) = (drawn.mesh.points.len(), drawn.mesh.triangles.len());
    println!("drawn: points {points}, triangles {triangles}");
}

fn timed<T>(what: &str, does: impl FnOnce() -> T) -> T {
    let begin = Instant::now();
    let done = does();
    println!(
        "| {what} | {:.3} | {} |",
        begin.elapsed().as_secs_f64(),
        most()
    );
    done
}

/// The most memory this program had at once. Only Linux says it in this way.
fn most() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let kb = line.and_then(|line| line.split_whitespace().next()?.parse::<u64>().ok());
    kb.map_or_else(|| "?".into(), |kb| (kb >> 10).to_string())
}
