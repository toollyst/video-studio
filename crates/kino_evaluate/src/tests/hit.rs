use std::time::{Duration, Instant};

use kino_document::{Turn, Value};
use kino_math::{dot, length, subtract, unit};

use crate::Kept;
use crate::tests::still::crowd;
use crate::tests::{Dice, at};

/// From somewhere near one of them, and not quite at its middle.
fn ray(dice: &mut Dice, to: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let from = [0, 1, 2].map(|i| to[i] + dice.place(8.0)[i]);
    let to = [0, 1, 2].map(|i| to[i] + dice.place(0.4)[i]);
    (from, unit(subtract(to, from)).unwrap())
}

#[test]
fn a_surface_looks_away_from_itself_however_it_is_stretched() {
    let mut dice = Dice(8);
    let (mut project, scene, ids) = crowd(60, 0);
    for id in &ids {
        let is = &mut project.placements.get_mut(id).unwrap().1.at;
        let size = dice.place(2.0).map(|x| if x.abs() < 0.2 { 1.0 } else { x });
        let [x, y, z] = dice.place(1.0);
        is.q = Value::Fixed(Turn::Quat([x, y, z, dice.part()]));
        is.s = Value::Fixed(size);
    }
    let mut kept = Kept::default();
    let is = kept.evaluate_scene(&project, scene, None, at(1.0));
    let (mut many, mut inside) = (0, 0);
    for thing in is.moment.all() {
        for _ in 0..200 {
            let (from, way) = ray(&mut dice, thing.place.at);
            let hits = kept.hits(&is, (from, way), 0.0);
            assert!(hits.is_sorted_by(|a, b| a.far <= b.far));
            for (n, hit) in hits.iter().enumerate() {
                assert!(hits[..n].iter().all(|one| one.placement != hit.placement));
                assert!((length(hit.normal) - 1.0).abs() < 1e-9 && dot(hit.normal, way) <= 0.0);
                // Right beside it, on the same face, it goes on at a right angle to that.
                let side = dice.place(1e-3);
                let beside = unit([0, 1, 2].map(|i| way[i] + side[i])).unwrap();
                let beside = kept.hits(&is, (from, beside), 0.0);
                let same = beside
                    .iter()
                    .find(|one| one.placement == hit.placement && one.face == hit.face);
                let Some(other) = same.filter(|one| length(subtract(one.at, hit.at)) > 1e-6) else {
                    continue;
                };
                let along = unit(subtract(other.at, hit.at)).unwrap();
                assert!(dot(along, hit.normal).abs() < 1e-3, "{hit:?} {other:?}");
                many += 1;
                // What begins behind the near side sees the far one.
                let next = kept.hits(&is, (from, way), hit.far + 1e-6);
                let next = next.iter().find(|one| one.placement == hit.placement);
                inside += usize::from(next.is_some_and(|one| one.far > hit.far));
            }
        }
    }
    assert!(many > 5000 && inside > 2000, "{many} {inside}");
}

/// `nice -n -20 cargo nextest run -p kino_evaluate --release --run-ignored only --no-capture hit`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn one_of_a_hundred_thousand_is_found_soon() {
    let (mut project, scene, ids) = crowd(100_000, 0);
    // They are all in one row. This way they fill a town, and there are so many kinds of them.
    let entities: Vec<_> = project.entities.keys().copied().take(300).collect();
    for (n, id) in ids.iter().enumerate() {
        let p = [n % 317, 0, n / 317].map(|x| x as f64 * 3.0);
        let is = &mut project.placements.get_mut(id).unwrap().1;
        (is.at.p, is.entity) = (Value::Fixed(p), entities[n % entities.len()]);
    }
    let (mut kept, mut dice) = (Kept::default(), Dice(3));
    let is = kept.evaluate_scene(&project, scene, None, at(1.0));
    let mut found = 0;
    let took = (0..200).map(|_| {
        let ([x, _, z], from) = (dice.place(400.0), [400.0, 20.0, 400.0]);
        let ray = (
            from,
            unit(subtract([400.0 + x, 0.5, 400.0 + z], from)).unwrap(),
        );
        let start = Instant::now();
        found += kept.hits(&is, ray, 0.1).len();
        start.elapsed()
    });
    let mut took: Vec<Duration> = took.collect();
    took.sort();
    println!(
        "half {:?}, the slowest {:?}, {found} found",
        took[100], took[199]
    );
    assert!(took[100] < Duration::from_millis(5) && found > 100);
}
