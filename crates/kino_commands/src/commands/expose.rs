use kino_document::range;
use kino_document::{Field, Is, LayerId, Place, PlacementId, SceneId, Step, TakeId, way_to_body};
use kino_evaluate::exposed_at;
use kino_math::Time;

use super::aim::its_camera;
use super::entity::{SetBody, set_body};
use super::keys::{Ids, has_keys, say_value};
use super::motion::When;
use super::spin::Now;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Changes what a camera is set to, as on a real one. Only what is given changes. As long as
    /// it is to `keep` how bright its scene says it is, none of the first three makes the picture
    /// brighter or darker: a filter in front takes as much light as it has to.
    Command "camera.setExposure" => set_exposure, Edit, Quick,
        ["카메라 노출 바꾸기", "Change the exposure of a camera"] when ["aimed"],
    SetExposure {
        /// The camera in the scene.
        camera: PlacementId,
        /// The f-number: how long the lens is, divided by how wide it is open.
        aperture: Option<f64> => ["4"],
        /// How long light comes in, in degrees of a turn that takes as long as a frame: 180 is
        /// half of it.
        shutter: Option<f64> => ["180"],
        /// How little light the sensor needs. Twice of it is twice as bright.
        iso: Option<f64> => ["800"],
        /// How many times the filter halves the light. Whoever says it decides how bright the
        /// picture is, so nothing is kept any more.
        filter: Option<f64> => ["3"],
        /// So many stops brighter than all of that says. Below 0 it is darker.
        brighter: Option<f64> => ["0.5"],
        /// Over how much of its way what moves is spread while the shutter is open: 1 is all of it,
        /// as on a real camera, and 0 nothing. On screen that is the thing itself, along a straight
        /// way. Its shadow, what is behind it, a shape that becomes another one and a quick turn are
        /// right in a file of which every frame is made of many pictures (`export.how`).
        motion_blur as "motionBlur": Option<f64> => ["1"],
        /// When the shutter opens, in parts of the time that it is open: with -0.5 half of it is
        /// before the moment of the picture, with 0 all of it after that and with -1 before.
        opens: Option<f64> => ["-0.5"],
        /// Whether it is always as bright as its scene says. Without that it keeps the filter that
        /// it has at this moment.
        keep: Option<bool>,
        /// The moment of the scene. Needed when a value has keys.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }

    /// Says how bright a scene is for all cameras that keep to it: with which exposure value, at
    /// ISO 100, its pictures are as they should be. A sunny day has 15, a room about 6 and a night
    /// in a street about 2.
    Command "scene.setExposure" => set_scene_exposure, Edit, Quick,
        ["씬의 노출 바꾸기", "Change the exposure of a scene"],
    SetSceneExposure {
        /// The scene.
        scene: SceneId,
        /// The exposure value. One less is twice as bright. Without it it is that of a sunny day.
        ev: Option<f64> => ["12"],
        /// Whether it follows the light of the sky from now on: the hour and the clouds, or how
        /// bright the photo is. A night is a little darker than a day then. Not together with
        /// `ev`, which is only for as long as it does not follow anything.
        auto: Option<bool> => ["true"],
    }

    /// Says how much of the light of the day comes into a scene. As long as no sun stands there it
    /// has one of its own, and in a room without windows that is too much for any lamp to be seen.
    /// What stands in the scene itself shines as before.
    Command "scene.setDaylight" => set_daylight, Edit, Quick,
        ["씬에 드는 낮의 빛 바꾸기", "Change the daylight of a scene"],
    SetDaylight {
        /// The scene.
        scene: SceneId,
        /// 1 is all of it, 0.5 half of it and 0 none. Without it it is all.
        daylight: Option<f64> => ["0"],
        /// Whether things throw shadows in the sun that the scene has as long as none stands
        /// there. Without it that stays as it is.
        shadows: Option<bool>,
    }
}

fn set_exposure(work: &mut Work, args: SetExposure) -> Done {
    let id = args.camera;
    let ids = Ids {
        into: args.into,
        take: args.take,
        layer: args.layer,
        point: None,
        start: None,
    };
    let now = Now::of(work, id, args.t, args.film_t)?;
    let entity = work.placement(id)?.1.entity;
    let (part, is) = its_camera(work, id)?;
    let (part, is) = (part.to_string(), is.exposure.clone());
    let way = way_to_body(&part);
    if args.keep == Some(true) && args.filter.is_some() {
        let why = "a filter that is said cannot be the one that keeps the picture as bright";
        return Err(Refusal::bad(why).fix("leave out \"filter\" or \"keep\""));
    }
    let keep = args.keep.or(args.filter.map(|_| false));
    let mut all = [
        ("aperture", args.aperture, &is.aperture),
        ("shutter", args.shutter, &is.shutter),
        ("iso", args.iso, &is.iso),
        ("filter", args.filter, &is.filter),
        ("brighter", args.brighter, &is.brighter),
        ("motionBlur", args.motion_blur, &is.motion_blur),
        ("opens", args.opens, &is.opens),
    ];
    if keep == Some(false) && is.keep {
        // Nobody sees that it is not kept any more. A filter cannot make light, so what is
        // missing comes out of what is said on top.
        let why = |why| Refusal::bad(format!("nobody knows what {id} is set to then: {why}"));
        let then = exposed_at(work.project, (now.scene, work.seen), id, now.t);
        let then = then.map_err(why)?.exposure;
        all[3].1 = all[3].1.or(Some(then.filter.max(0.0)));
        if args.filter.is_none() && then.filter < 0.0 {
            all[4].1 = all[4].1.or(Some(then.brighter - then.filter));
        }
    }
    let mut body = Vec::new();
    for (name, to, is) in all {
        let Some(to) = to else { continue };
        let field = format!("{way}.exposure.{name}");
        if has_keys(work, id, &field, ids.into)? {
            let when = When::own(work, id, Some(now.t), None)?;
            say_value(work, id, &field, &when, &to.write(), ids)?;
        } else if is.fixed().is_some() {
            body.push((name.into(), to.write()));
        } else {
            let why = format!("something else says what \"{name}\" is");
            return Err(Refusal::bad(why));
        }
    }
    body.extend(keep.map(|keep| ("keep".into(), keep.write())));
    if body.is_empty() {
        return Ok(());
    }
    let body = Is::Object(vec![("exposure".into(), Is::Object(body).into())]).into();
    let part = Some(part);
    set_body(work, SetBody { entity, part, body })
}

/// A filter that changes with time is not the one that keeps the picture as bright. So a camera
/// that does that stops it, with the filter that it has at this moment.
pub fn keeps_no_more(
    work: &mut Work,
    camera: PlacementId,
    field: &str,
    [t, film_t]: [Option<Time>; 2],
) -> Done<bool> {
    let keeps = its_camera(work, camera).is_ok_and(|(part, is)| {
        is.exposure.keep && field == format!("{}.exposure.filter", way_to_body(part))
    });
    if keeps {
        let args = SetExposure {
            camera,
            aperture: None,
            shutter: None,
            iso: None,
            filter: None,
            brighter: None,
            motion_blur: None,
            opens: None,
            keep: Some(false),
            t,
            film_t,
            into: None,
            take: None,
            layer: None,
        };
        set_exposure(work, args)?;
    }
    Ok(keeps)
}

fn set_scene_exposure(work: &mut Work, args: SetSceneExposure) -> Done {
    work.scene(args.scene)?;
    args.ev.map_or(Ok(()), |is| within(range::ev(is)))?;
    let auto = args.auto.unwrap_or(false);
    let at = Place::Scene(args.scene);
    work.set(at, &[Step::Field("exposureAuto")], &auto)?;
    match (auto, args.ev) {
        (true, None) => Ok(()),
        (true, Some(_)) => {
            let why = "an exposure that follows the sky has no value of its own";
            Err(Refusal::bad(why).fix("leave out \"ev\", or \"auto\""))
        }
        (false, ev) => work.set(at, &[Step::Field("exposure")], &ev),
    }
}

fn set_daylight(work: &mut Work, args: SetDaylight) -> Done {
    work.scene(args.scene)?;
    args.daylight
        .map_or(Ok(()), |is| within(range::daylight(is)))?;
    work.set(
        Place::Scene(args.scene),
        &[Step::Field("daylight")],
        &args.daylight,
    )?;
    match args.shadows {
        Some(is) => work.set(Place::Scene(args.scene), &[Step::Field("sunShadows")], &is),
        None => Ok(()),
    }
}
