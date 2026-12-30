use kino_document::{Json, Map, Place, SceneId, SkyPhoto, Step, range};
use kino_evaluate::ev_said;
use kino_math::{log2, pow};

use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Puts a photo of everything that is around a place behind a scene, and lights the scene with
    /// it. Only what is given changes. The scene gets the photo that it had if it has another sky.
    Command "scene.setSkyPhoto" => set_sky_photo, Edit, Quick,
        ["하늘 사진 바꾸기", "Change the photo of a sky"],
    SetSkyPhoto {
        /// The scene.
        scene: SceneId,
        /// The file, as `picture.add` answers. All around is from its left edge to its right one,
        /// and from straight up to straight down.
        asset: Option<String> =>
            ["\"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\""],
        /// What the file was called. It changes nothing.
        name: Option<String> => ["\"field.hdr\""],
        /// By how many degrees it is turned to the right.
        turn: Option<f64> => ["90"],
        /// How much light a level floor gets from all of it, in lux. Files do not agree on how
        /// bright they are. Said for the first time, it is as much as the scene is exposed for.
        lux: Option<f64> => ["20000"],
        /// Whether it is seen behind everything. Otherwise `color` is there.
        shown: Option<bool> => ["false"],
        /// Whether the sun in it, when there is one, is a light of its own with shadows. Without
        /// that it is only a bright point of the sky.
        sun: Option<bool> => ["false"],
        /// How many degrees around the brightest place are taken for the sun.
        glare: Option<f64> => ["2"],
        /// Up to how many degrees the sky just beside it is, which it is compared with.
        beside: Option<f64> => ["6"],
        /// How many times as bright as that it has to be, or there is no sun in it.
        brighter: Option<f64> => ["30"],
        /// How strong it has to be, or there is no sun in it: its light on what faces it, as a
        /// part of all light on a level floor. So a low sun counts as much as a high one.
        part: Option<f64> => ["0.02"],
        /// How many degrees that sun is wide. The wider, the softer its shadows are at their edges.
        size: Option<f64> => ["2"],
        /// What is behind everything when the photo is not shown.
        color: Option<Json> => [r#"{"space":"srgb","v":[0,0,0.2]}"#],
    }
}

fn set_sky_photo(work: &mut Work, args: SetSkyPhoto) -> Done {
    let id = args.scene;
    let scene = work.scene(id)?;
    let mut sky = scene.sky.clone();
    let mut photo = match (sky.photo.take(), &args.asset) {
        (Some(old), _) => old,
        (None, Some(_)) => {
            // An exposure of 15 is for a sunny day with 82 000 lux.
            let fits = 2.5 * pow(2.0, ev_said(scene));
            let two = pow(10.0, (log2(fits) * std::f64::consts::LOG10_2).floor() - 1.0);
            let lux = ((fits / two).round() * two).clamp(0.01, 1e6);
            SkyPhoto {
                lux,
                ..SkyPhoto::default()
            }
        }
        (None, None) => {
            let why = "this scene has no photo of a sky yet";
            return Err(Refusal::bad(why).fix("say which one: \"asset\", as picture.add answers"));
        }
    };
    if let Some(asset) = args.asset {
        if !Map::is_asset(&asset) {
            let why = "\"asset\" should be the SHA-256 of a picture, 64 digits from 0 to f";
            return Err(Refusal::bad(why).fix("picture.add answers with it"));
        }
        if photo.asset != asset {
            (photo.asset, photo.name) = (asset, String::new());
        }
    }
    if let Some(turn) = args.turn {
        within(range::sky_turn(turn))?;
        photo.turn = turn;
    }
    if let Some(lux) = args.lux {
        within(range::sky_lux(lux))?;
        photo.lux = lux;
    }
    if let Some(color) = args.color {
        within(range::sky(Some(&color)))?;
        sky.color = Some(color);
    } else if sky.kind.as_deref() != Some("photo") {
        sky.color = None;
    }
    photo.name = args.name.unwrap_or(photo.name);
    photo.shown = args.shown.unwrap_or(photo.shown);
    photo.sun = args.sun.unwrap_or(photo.sun);
    let finds = &mut photo.finds;
    for (is, to) in [
        (&mut finds.glare, args.glare),
        (&mut finds.beside, args.beside),
        (&mut finds.brighter, args.brighter),
        (&mut finds.part, args.part),
        (&mut finds.size, args.size),
    ] {
        *is = to.unwrap_or(*is);
    }
    let wrong = photo.finds.wrong().into_iter().map(|(_, wrong)| wrong);
    within(wrong.collect())?;
    sky.kind = Some("photo".into());
    sky.photo = Some(photo);
    work.set(Place::Scene(id), &[Step::Field("sky")], &sky)
}
