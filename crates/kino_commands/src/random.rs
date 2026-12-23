//! Commands that anybody might give, in any order. `kino_session` uses this file too.

use kino_document::{EntityId, Project, ShotId};
use kino_math::FLICKS_PER_SECOND;

use super::names;

const SECOND: i64 = FLICKS_PER_SECOND;

/// Random numbers that are the same in every run (SplitMix64).
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }
    pub fn pick<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        (!all.is_empty()).then(|| all[self.below(all.len())])
    }
    pub fn number(&mut self) -> f64 {
        self.below(40_000) as f64 / 1000.0 - 20.0
    }
    pub fn point(&mut self) -> String {
        format!("[{},{},{}]", self.number(), self.number(), self.number())
    }
    pub fn id(&mut self, kind: &str) -> String {
        let id = EntityId::new(self.next(), [7; 10]).to_string();
        format!("\"{kind}{}\"", &id[2..])
    }
}

/// A command that is possible most of the time, and its arguments.
pub fn some_command(project: &Project, dice: &mut Dice) -> Option<(&'static str, String)> {
    let entities: Vec<_> = project.entities.keys().collect();
    let scenes: Vec<_> = project.scenes.keys().collect();
    let films: Vec<_> = project.films.keys().collect();
    let shots: Vec<_> = project.shots.iter().collect();
    let placements: Vec<_> = project.placements.iter().collect();
    let entity = dice.pick(&entities)?;
    let (scene, film) = (dice.pick(&scenes)?, dice.pick(&films)?);
    let (placement, (stands_in, _)) = dice.pick(&placements)?;
    let is_camera = |entity| {
        let entity = project.entities.get(entity);
        entity.is_some_and(|entity| entity.kind == "camera")
    };
    let (n, p) = (dice.below(1000), dice.point());
    let q = format!("[{},{},0,{}]", dice.number(), dice.number(), dice.number());
    let name = dice.pick(&names().collect::<Vec<_>>())?;
    // A set comes once, and then what is in it is moved.
    let (name, n) = match name {
        "scene.applySet" if n % 2 == 0 => ("placement.move", n),
        "scene.applySet" => (name, n / 2),
        "shot.join" if cut_in_two(project).next().is_none() => ("shot.split", n),
        _ => (name, n),
    };
    let args = match name {
        "project.rename" => format!(r#""name":"Film {n}""#),
        "project.setShotNumbers" => {
            format!(r#""style":"{}""#, ["tens", "letters"][n % 2])
        }
        "film.create" => format!(r#""id":{},"name":"Film {n}""#, dice.id("fi")),
        "film.setFormat" => {
            format!(
                r#""film":"{film}","size":[{},1080],"startTimecode":"01:00:00:{:02}""#,
                n + 1,
                n % 24
            )
        }
        "entity.create" if n % 3 == 0 => {
            format!(r#""id":{},"name":"C","kind":"camera""#, dice.id("en"))
        }
        "entity.create" if n % 7 == 0 => {
            format!(r#""id":{},"name":"Sun","kind":"light""#, dice.id("en"))
        }
        "entity.create" => format!(
            r#""id":{},"name":"Ball","kind":"shape","body":{{"shape":"ball","params":{{"radius":{n}.5}}}}"#,
            dice.id("en")
        ),
        "entity.rename" => format!(r#""entity":"{entity}","name":"Thing {n}""#),
        "entity.setBody" => match project.entities[entity].kind.as_str() {
            "camera" => format!(r#""entity":"{entity}","body":{{"lens":{}}}"#, n + 10),
            "light" => format!(r#""entity":"{entity}","body":{{"params":{{"power":{n}}}}}"#),
            _ => format!(
                r#""entity":"{entity}","body":{{"shape":"box","params":{{"size":[{n}.5,1,2]}}}}"#
            ),
        },
        "entity.setMaterial" => format!(
            r#""entity":"{entity}","values":{{"base_color":{{"space":"srgb","v":[0.{n},0,1]}}}}"#
        ),
        "camera.createFromView" => format!(
            r#""id":{},"newEntity":{},"scene":"{scene}","name":"View","view":{{"p":{p},"q":{q}}}"#,
            dice.id("pl"),
            dice.id("en")
        ),
        "scene.setSky" => format!(
            r#""scene":"{scene}","sky":{{"kind":"color","color":{{"space":"srgb","v":[0,0.{n},1]}}}}"#
        ),
        "scene.create" => format!(
            r#""id":{},"name":"Scene {n}","newLocation":{}"#,
            dice.id("sc"),
            dice.id("lo")
        ),
        "scene.setNumber" => format!(r#""scene":"{scene}","number":"{n}""#),
        "scene.applySet" => {
            let camera = placements.iter().find(|(_, (stands_in, placement))| {
                stands_in == scene && is_camera(&placement.entity)
            });
            let camera = camera.filter(|_| n % 2 == 0);
            let camera = camera.map(|(id, _)| format!(r#","camera":"{id}""#));
            format!(
                r#""scene":"{scene}","set":{},"seed":{}{}"#,
                some_set(n, &p),
                dice.id("sd"),
                camera.unwrap_or_default()
            )
        }
        "placement.drop" => format!(
            r#""id":{},"scene":"{scene}","entity":"{entity}","p":{p},"q":{q}"#,
            dice.id("pl")
        ),
        "placement.move" => format!(r#""placement":"{placement}","p":{p}"#),
        "placement.rotate" => format!(r#""placement":"{placement}","q":{q}"#),
        "placement.scale" => format!(r#""placement":"{placement}","s":{p}"#),
        "placement.delete" => format!(r#""placement":"{placement}""#),
        "motion.setPointAt" => format!(
            r#""placement":"{placement}","t":{},"p":{p},"take":{},"layer":{},"point":{},"start":{}"#,
            (dice.below(200) as i64 - 20) * SECOND / 24,
            dice.id("tk"),
            dice.id("ly"),
            dice.id("pt"),
            dice.id("pt")
        ),
        "motion.clear" => format!(r#""placement":"{placement}""#),
        "shot.add" => {
            let after = dice
                .pick(&shots)
                .filter(|(_, (of, _))| of == film && n % 2 == 0);
            let after = after.map(|(id, _)| format!(r#","after":"{id}""#));
            format!(
                r#""id":{},"film":"{film}","scene":"{stands_in}","length":{}{}"#,
                dice.id("sh"),
                (n as i64 + 1) * 10_000_000,
                after.unwrap_or_default()
            )
        }
        "shot.split" | "shot.cutTo" => {
            let mut row: Vec<_> = shots.iter().map(|(_, one)| one).collect();
            row.retain(|(_, shot)| !shot.off);
            row.sort_by_key(|(_, shot)| (&shot.order, shot.id));
            let (film, shot) = dice.pick(&row)?;
            let before = row.iter().filter(|(of, _)| of == film);
            let before = before.take_while(|(_, one)| one.id != shot.id);
            let start: i64 = before.map(|(_, one)| one.length.flicks()).sum();
            let t = start + shot.length.flicks() / 1000 * n as i64;
            let cameras = placements.iter().filter(|(_, (scene, placement))| {
                Some(*scene) == shot.scene && is_camera(&placement.entity)
            });
            let camera = dice.pick(&cameras.collect::<Vec<_>>());
            let camera = camera.filter(|_| name == "shot.cutTo");
            let camera = camera.map(|(id, _)| format!(r#","camera":"{id}""#));
            let (id, camera) = (dice.id("sh"), camera.unwrap_or_default());
            format!(r#""id":{id},"film":"{film}","t":{t}{camera}"#)
        }
        "shot.join" => {
            let (front, back) = dice.pick(&cut_in_two(project).collect::<Vec<_>>())?;
            format!(r#""front":"{front}","back":"{back}""#)
        }
        "shot.setCamera" => {
            let (shot, (_, record)) = dice.pick(&shots)?;
            let cameras = placements.iter().filter(|(_, (scene, placement))| {
                Some(*scene) == record.scene && is_camera(&placement.entity)
            });
            let camera = dice.pick(&cameras.collect::<Vec<_>>());
            let camera = camera.filter(|_| n % 4 > 0);
            let camera = camera.map_or("null".into(), |(id, _)| format!("\"{id}\""));
            format!(r#""shot":"{shot}","camera":{camera}"#)
        }
        name if name.starts_with("shot.") => {
            let (shot, (film, _)) = dice.pick(&shots)?;
            let row = shots.iter().filter(|(_, (of, _))| of == film);
            let after = dice.pick(&row.collect::<Vec<_>>())?.0;
            let after = [format!("\"{after}\""), "null".into()][n % 4 / 3].clone();
            let more = match name {
                "shot.duplicate" => format!(r#","id":{},"after":{after}"#, dice.id("sh")),
                "shot.reorder" => format!(r#","after":{after}"#),
                "shot.rename" => format!(r#","name":"Shot {n}""#),
                "shot.setNote" => format!(r#","note":"Line\n{n}""#),
                "shot.setEnabled" => format!(r#","enabled":{}"#, n % 2 == 0),
                "shot.setNumber" => format!(r#","number":"{n} b""#),
                _ => String::new(),
            };
            format!(r#""shot":"{shot}"{more}"#)
        }
        _ => {
            let some = (0..1 + dice.below(4)).filter_map(|_| some_command(project, dice));
            let some: Vec<_> = some
                .map(|(name, args)| format!(r#"{{"name":"{name}","args":{args}}}"#))
                .collect();
            format!(r#""name":"Several","commands":[{}]"#, some.join(","))
        }
    };
    Some((name, format!("{{{args}}}")))
}

/// Neighbors in a film that can be put together again.
fn cut_in_two(project: &Project) -> impl Iterator<Item = (ShotId, ShotId)> {
    let mut row: Vec<_> = project.shots.values().collect();
    row.sort_by_key(|(film, shot)| (*film, &shot.order, shot.id));
    let pairs: Vec<_> = row.windows(2).map(|two| (two[0], two[1])).collect();
    let pairs = pairs.into_iter().filter(|((film, a), (other, b))| {
        let end = a.skip.flicks() + a.length.flicks();
        (film, a.scene, &a.time, a.off, end) == (other, b.scene, &b.time, b.off, b.skip.flicks())
    });
    pairs.map(|((_, a), (_, b))| (a.id, b.id))
}

/// Nothing but a sky, a camera, or a camera that has a motion.
fn some_set(n: usize, p: &str) -> String {
    let id = |kind: &str| format!(r#""{kind}_{n:026}""#);
    let (entity, camera, take) = (id("en"), id("pl"), id("tk"));
    let sky = ["{}", r#"{"kind":"day"}"#, r#"{"kind":"dusk"}"#][n / 3 % 3];
    if n.is_multiple_of(3) {
        return format!(r#"{{"format":"set/1","sky":{sky},"entities":[],"placements":[]}}"#);
    }
    let motion = format!(r#"{{"placement":{camera},"takes":[{{"id":{take},"range":[0,9]}}]}}"#);
    let motion = if n % 3 == 1 { motion.as_str() } else { "" };
    format!(
        r#"{{"format":"set/1","sky":{sky},"camera":{camera},"entities":[{{"id":{entity},"name":"C","order":"a0","kind":"camera","category":"camera","body":{{}}}}],"placements":[{{"id":{camera},"entity":{entity},"order":"a0","at":{{"p":{p}}}}}],"motions":[{motion}]}}"#
    )
}
