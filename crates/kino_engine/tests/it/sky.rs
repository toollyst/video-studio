//! The sky at an hour: the sun is drawn where it is said to be, behind everything, and a morning,
//! a noon, an evening and a night look as they did.

use kino_engine::{Engine, Files, Picture, Project, Quat, SceneId, Through, Time, View, run_file};
use kino_math::{cos, sin};

use crate::pictures::{compare_filtered, engine};

/// A white ball and a box on a wide floor. North is where nothing is turned.
const STAGE: &str = r#"
set = scene.create {"name":"Scene 1"}
floor = entity.create {"name":"Floor","kind":"shape","body":{"shape":"box","params":{"size":[60,0.2,60]}}}
ball = entity.create {"name":"Ball","kind":"shape","body":{"shape":"ball","params":{"radius":1}}}
box = entity.create {"name":"Box","kind":"shape","body":{"shape":"box","params":{"size":[2,3,2]}}}
placement.drop {"scene":"$set","entity":"$floor","p":[0,-0.1,0]}
placement.drop {"scene":"$set","entity":"$ball","p":[-2,1,0]}
placement.drop {"scene":"$set","entity":"$box","p":[2,1.5,-1]}
scene.setHour {"scene":"$set","time":43200,"date":"2026-06-21"}
"#;

struct Stage {
    engine: Engine,
    files: Files,
    scene: SceneId,
}

impl Stage {
    fn new() -> Option<Self> {
        let engine = engine()?;
        let files = run_file(&Files::new(), STAGE).unwrap().files;
        let project = Project::open(&files).unwrap().0;
        let scene = *project.scenes.keys().next().unwrap();
        Some(Self {
            engine,
            files,
            scene,
        })
    }

    fn set(&mut self, ev: f64, args: &str) {
        let scene = self.scene;
        let lines = format!(
            "scene.setHour {{\"scene\":\"{scene}\",{args}}}\n\
             scene.setExposure {{\"scene\":\"{scene}\",\"ev\":{ev}}}\n"
        );
        self.files = run_file(&self.files, &lines).unwrap().files;
        self.engine.open(&self.files).unwrap();
    }

    /// Where the sun stands: around from north to the east, and up, in degrees.
    fn sun(&mut self) -> [f64; 2] {
        let scene = self.scene;
        let ask = format!(r#"{{"name":"scene.sky","args":{{"scene":"{scene}","t":0}}}}"#);
        let said = self.engine.ask(&ask);
        let (_, sun) = said.split_once(r#""sun":["#).unwrap();
        let (sun, _) = sun.split_once(']').unwrap();
        let (around, high) = sun.split_once(',').unwrap();
        [around.parse().unwrap(), high.parse().unwrap()]
    }

    /// What is seen from there when looking around by so many degrees to the east, and up.
    fn look(&mut self, p: [f64; 3], around: f64, up: f64, size: [u32; 2]) -> Picture {
        let (around, up) = (-around.to_radians() / 2.0, up.to_radians() / 2.0);
        let q = Quat([0.0, sin(around), 0.0, cos(around)]) * Quat([sin(up), 0.0, 0.0, cos(up)]);
        let through = Through::View(View {
            p,
            q: q.0,
            ..View::default()
        });
        let [width, height] = size;
        let drawn =
            self.engine
                .picture_of_scene(self.scene, through, Time::default(), width, height);
        pollster::block_on(drawn).unwrap().0
    }
}

/// The middle of all points that are as bright as nothing but the sun.
fn brightest(picture: &Picture) -> Option<[f64; 2]> {
    let (points, _) = picture.rgba.as_chunks::<4>();
    let (mut sum, mut count) = ([0.0; 2], 0.0);
    for (at, _) in points.iter().enumerate().filter(|(_, is)| is[0] > 200) {
        sum[0] += f64::from(at as u32 % picture.width) + 0.5;
        sum[1] += f64::from(at as u32 / picture.width) + 0.5;
        count += 1.0;
    }
    (count > 0.0).then(|| sum.map(|x| x / count))
}

#[test]
fn the_sun_is_seen_where_it_is_said_to_be() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    for time in [6.0, 9.5, 12.0, 17.25, 18.5] {
        // Only the sun itself is bright enough then.
        stage.set(24.0, &format!(r#""time":{}"#, time * 3600.0));
        let [around, high] = stage.sun();
        assert!(high > 3.0, "{time}: {high}");
        let above = [0.0, 6.0, 0.0];
        let picture = stage.look(above, around, high, [320, 180]);
        let [x, y] = brightest(&picture).unwrap();
        assert!((x - 160.0).abs() < 1.0 && (y - 90.0).abs() < 1.0, "{x} {y}");
        // It is not behind the camera as well, and not in front of what stands before it.
        let behind = stage.look(above, around + 180.0, high, [320, 180]);
        assert_eq!(brightest(&behind), None);
        let below = stage.look([0.0, -0.7, 0.0], around, high, [320, 180]);
        assert_eq!(brightest(&below), None);
    }
}

#[test]
fn a_day_looks_as_it_did() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let card = stage.engine.card_name().to_owned();
    let from = [0.0, 2.0, 12.0];
    for (name, ev, args, around, up) in [
        ("morning", 12.0, r#""time":21600"#, 0.0, 5.0),
        ("noon", 15.0, r#""time":43200"#, 0.0, 5.0),
        ("clouds", 13.0, r#""time":43200,"clouds":0.8"#, 0.0, 5.0),
        (
            "evening",
            11.0,
            r#""time":68400,"clouds":0,"haze":3"#,
            -62.0,
            5.0,
        ),
        ("night", -2.0, r#""time":82800,"haze":1"#, 0.0, 20.0),
    ] {
        stage.set(ev, args);
        let picture = stage.look(from, around, up, [160, 90]);
        compare_filtered(&format!("sky-{name}"), &picture, 0, &card);
    }
}

/// The light of a sky is made again for each hour, and never later than the picture.
#[test]
fn nothing_is_left_of_the_hour_before() {
    let [Some(mut stage), Some(mut fresh)] = [(); 2].map(|()| Stage::new()) else {
        return;
    };
    let from = [0.0, 2.0, 12.0];
    let look = |stage: &mut Stage, hour: f64| {
        stage.set(13.0, &format!(r#""time":{}"#, hour * 3600.0));
        stage.look(from, 0.0, 5.0, [160, 90]).rgba
    };
    let wanted = look(&mut fresh, 18.0);
    // More of them than are kept.
    let before = [6.0, 8.0, 18.0, 10.0, 12.0, 14.0].map(|hour| look(&mut stage, hour));
    assert!(before[2] == wanted && before[1] != wanted);
    assert!(look(&mut stage, 18.0) == wanted);
    assert!(look(&mut stage, 14.0) == before[5]);
}

/// What it says about the exposure is what the picture has, and it is the same when it is said.
#[test]
fn a_scene_says_which_exposure_it_has() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let scene = stage.scene;
    let run = |stage: &mut Stage, name: &str, args: &str| {
        let line = format!("{name} {{\"scene\":\"{scene}\"{args}}}\n");
        stage.files = run_file(&stage.files, &line).unwrap().files;
        stage.engine.open(&stage.files).unwrap();
    };
    for (look, hours) in [
        (None, [12.0, 19.75, 23.0]),
        // By day the sun, by night the lamp that stands for the moon.
        (Some(NIGHT), [12.0, 19.75, 23.0]),
    ] {
        if let Some(look) = look {
            let line = format!("scene.applyLook {{\"scene\":\"{scene}\",{look}}}\n");
            stage.files = run_file(&stage.files, &line).unwrap().files;
        }
        for hour in hours {
            run(&mut stage, "scene.setExposure", r#","auto":true"#);
            let time = format!(r#","time":{}"#, hour * 3600.0);
            run(&mut stage, "scene.setHour", &time);
            let ask = format!(r#"{{"name":"scene.sky","args":{{"scene":"{scene}","t":0}}}}"#);
            let said = stage.engine.ask(&ask);
            let (_, ev) = said.split_once(r#""ev":"#).unwrap();
            let ev = ev.split([',', '}']).next().unwrap().to_owned();
            let mut look = || stage.look([0.0, 2.0, 12.0], 0.0, 5.0, [160, 90]);
            let by_itself = look();
            // The floor is neither black nor white: it is in the lowest row.
            let (points, _) = by_itself.rgba.as_chunks::<4>();
            let green = points[160 * 88 + 5][1];
            assert!((20..225).contains(&green), "{hour}: {green}");
            run(&mut stage, "scene.setExposure", &format!(r#","ev":{ev}"#));
            let as_said = stage.look([0.0, 2.0, 12.0], 0.0, 5.0, [160, 90]);
            assert!(by_itself.rgba == as_said.rgba, "{hour}: {ev}");
        }
    }
}

/// A fog in the morning and one that lies low in the evening. How thick it is at a moment is what
/// is said about it.
#[test]
fn a_fog_looks_as_it_did() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let card = stage.engine.card_name().to_owned();
    let scene = stage.scene;
    let from = [0.0, 2.0, 12.0];
    for (name, ev, time, around, args) in [
        (
            "morning",
            13.0,
            25_200,
            0.0,
            r#""density":0.04,"falloff":6"#,
        ),
        (
            "evening",
            11.0,
            68_400,
            0.0,
            r#""density":0.4,"height":0.2,"falloff":0.4"#,
        ),
    ] {
        stage.set(ev, &format!(r#""time":{time}"#));
        let clear = stage.look(from, around, 5.0, [160, 90]);
        let line = format!("scene.setFog {{\"scene\":\"{scene}\",{args}}}\n");
        stage.files = run_file(&stage.files, &line).unwrap().files;
        stage.engine.open(&stage.files).unwrap();
        let picture = stage.look(from, around, 5.0, [160, 90]);
        assert!(picture.rgba != clear.rgba);
        compare_filtered(&format!("fog-{name}"), &picture, 0, &card);
    }
    let line = format!(
        "scene.setFog {{\"scene\":\"{scene}\",\"density\":0,\"t\":0}}\n\
         scene.setFog {{\"scene\":\"{scene}\",\"density\":0.1,\"t\":705600000}}\n"
    );
    stage.files = run_file(&stage.files, &line).unwrap().files;
    stage.engine.open(&stage.files).unwrap();
    let ask = format!(r#"{{"name":"scene.fog","args":{{"scene":"{scene}","t":352800000}}}}"#);
    let said = stage.engine.ask(&ask);
    assert!(
        said.contains(r#""is":true,"density":0.05,"sight":78.2"#),
        "{said}"
    );
}

/// A day without an hour is as somebody says it is.
#[test]
fn a_plain_day_is_what_its_scene_says() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let scene = stage.scene;
    let mut look = |line: &str| {
        let lines = line.replacen("{", &format!("{{\"scene\":\"{scene}\","), 1);
        stage.files = run_file(&stage.files, &lines).unwrap().files;
        stage.engine.open(&stage.files).unwrap();
        let picture = stage.look([0.0, 2.0, 12.0], 0.0, 5.0, [160, 90]);
        let points = picture.rgba.as_chunks::<4>().0;
        // Behind everything, and the floor in front.
        [points[160 * 2 + 80], points[160 * 85 + 80]]
    };
    let usual = look("scene.setSky {\"sky\":{\"kind\":\"day\"}}\n");
    let [sky, floor] = usual;
    assert!(sky[2] > sky[0] && floor[0] > 100, "{usual:?}");
    // The sky of another day is red and its light too, and it is a little darker.
    let red = look(
        "scene.setPlainDay {\"behind\":[0.6,0.1,0.05],\"color\":[1,0.3,0.1],\"lux\":60000,\"around\":4000}\n",
    );
    assert!(red[0][0] > red[0][2] + 60, "{red:?}");
    assert!(
        red[1][0] > red[1][2] + 40 && red[1][1] < floor[1],
        "{red:?}"
    );
    // With its sun below the floor only what comes from all around is left.
    let under = look("scene.setPlainDay {\"toward\":[0,-1,0]}\n");
    assert!(under[1][0] < red[1][0] / 2 && under[1][0] > 0, "{under:?}");
}

/// The light of a sun goes straight on in a fog, or everywhere, or comes back.
#[test]
fn how_straight_light_goes_on_in_a_fog_is_said() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let scene = stage.scene;
    stage.set(13.0, r#""time":25200"#);
    let [around, _] = stage.sun();
    let mut look = |ahead: f64, turned: f64| {
        let line = format!(
            "scene.setFog {{\"scene\":\"{scene}\",\"density\":0.03,\"sunGlow\":1,\"ahead\":{ahead}}}\n"
        );
        stage.files = run_file(&stage.files, &line).unwrap().files;
        stage.engine.open(&stage.files).unwrap();
        let picture = stage.look([0.0, 2.0, 12.0], around + turned, 5.0, [160, 90]);
        let all = picture.rgba.iter().map(|x| u64::from(*x)).sum::<u64>();
        all as f64 / picture.rgba.len() as f64
    };
    let [on, even, back] = [0.7, 0.0, -0.7].map(|ahead| look(ahead, 0.0));
    assert!(on > even + 2.0 && even > back + 2.0, "{on} {even} {back}");
    let [on, even, back] = [0.7, 0.0, -0.7].map(|ahead| look(ahead, 180.0));
    assert!(on < even - 2.0 && even < back - 2.0, "{on} {even} {back}");
}

/// The night of a film as the app has it.
const NIGHT: &str = r#""name":"Moonlight","up":40,"aside":-70,"power":1,"color":[0.62,0.8,1],"moon":true,"hour":23,"haze":1"#;
