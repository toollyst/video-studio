use kino_document::{Files, Json, Project, SeedId};

use crate::args::Args;
use crate::commands;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

/// The files of a project in which a camera and a shot of 10 seconds are there already.
///
/// ```json
/// {"kind":"3d", "name":"Untitled 3", "seed":"sd_…"}
/// {"kind":"flat", "name":"Untitled 4", "seed":"sd_…", "color":[0.1,0.1,0.12]}
/// ```
///
/// `3d` has a floor, a sun and a sky. `flat` is for pictures and texts, which keep their colors:
/// nothing but one color, black when none is given. The ids come from the seed, so the same text
/// gives the same files.
///
/// # Errors
/// When something in it is wrong.
pub fn new_project(text: &str) -> Result<Files, Refusal> {
    let mut args = Args::new(Json::read(text, 1)?)?;
    let (kind, name): (String, String) = (args.take("kind")?, args.take("name")?);
    let seed: SeedId = args.take("seed")?;
    let color: Option<[f64; 3]> = args.maybe("color")?;
    args.end()?;
    let flat = match kind.as_str() {
        "3d" if color.is_some() => {
            return Err(Refusal::bad("only a flat project has a \"color\""));
        }
        "3d" => false,
        "flat" => true,
        _ => {
            let why = format!("there is no project of the kind \"{kind}\"");
            return Err(Refusal::bad(why).fix("the kinds are 3d and flat"));
        }
    };

    let mut project = Project::default();
    project.settings.name = name;
    let mut work = Work::new(&mut project, None);
    let commands = Json::read(&commands_for(flat, color.unwrap_or_default(), seed), 1)?;
    let done: Done = commands::run(&mut work, "batch", commands);
    done?;
    Ok(project.to_files())
}

fn commands_for(flat: bool, [r, g, b]: [f64; 3], seed: SeedId) -> String {
    let id = |n: u64, kind: &str| seed.nth(n, kind);
    let (film, scene, location) = (id(1, "fi"), id(2, "sc"), id(3, "lo"));
    let sky = match flat {
        true => format!(r#"{{"kind":"color","color":{{"space":"srgb","v":[{r},{g},{b}]}}}}"#),
        false => r#"{"kind":"day"}"#.into(),
    };
    let mut all = vec![
        format!(r#"{{"name":"film.create","args":{{"id":"{film}","name":"Film"}}}}"#),
        format!(
            r#"{{"name":"scene.create","args":{{"id":"{scene}","name":"Scene 1","newLocation":"{location}","locationName":"Location 1","sky":{sky}}}}}"#
        ),
    ];
    all.push(format!(
        r#"{{"name":"film.setLastShotAuto","args":{{"film":"{film}","on":true}}}}"#
    ));
    if flat {
        all.push(format!(
            r#"{{"name":"film.setGrade","args":{{"film":"{film}","transform":"plain"}}}}"#
        ));
    }
    let mut put = |n: u64, entity: &str, at: &str| {
        let (en, pl) = (id(n, "en"), id(n + 1, "pl"));
        all.push(format!(
            r#"{{"name":"entity.create","args":{{"id":"{en}",{entity}}}}}"#
        ));
        all.push(format!(
            r#"{{"name":"placement.drop","args":{{"id":"{pl}","scene":"{scene}","entity":"{en}",{at}}}}}"#
        ));
        pl
    };
    if !flat {
        let floor = r#""name":"Floor","kind":"shape","category":"background","body":{"shape":"plane","params":{"size":[200,200]}}"#;
        put(4, floor, r#""p":[0,0,0]"#);
        // It comes from the direction [0.5,0.8,0.6].
        let from = r#""p":[0,10,0],"q":[-0.36503253181549006,0.3137245502290162,0.1321600044828753,0.8665228736248463]"#;
        put(6, r#""name":"Sun","kind":"light""#, from);
    }
    let at = if flat { "[0,0,10]" } else { "[0,1.6,8]" };
    let camera = r#""name":"Camera A","kind":"camera""#;
    let camera = put(8, camera, &format!(r#""p":{at}"#));
    all.push(format!(
        r#"{{"name":"shot.add","args":{{"id":"{}","film":"{film}","scene":"{scene}","camera":"{camera}","length":{}}}}}"#,
        id(10, "sh"),
        10 * kino_math::FLICKS_PER_SECOND
    ));
    format!(r#"{{"name":"New project","commands":[{}]}}"#, all.join(","))
}
