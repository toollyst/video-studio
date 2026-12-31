//! Tracks, and the sounds on them. A sound is a part of a file that never changes itself.

use kino_document::range;
use kino_document::{
    Anchor, Bus, BusId, Change, Field, FilmId, Home, Json, Map, Place, Row, RowId, ShotId, Sound,
    SoundId, Step, Track, TrackId, Value,
};
use kino_evaluate::{FilmFrames, begins};
use kino_math::Time;

use crate::about::define;
use crate::args::within;
use crate::commands::cut::add;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, at_the_end, there};

define! {
    /// Adds a track for sounds under the others. The bus that it goes into is made when there is
    /// none yet, and so is the one into which all of them go.
    Command "audio.addTrack" => add_track, Edit, Quick,
        ["소리 줄 더하기", "Add a track for sounds"],
    AddTrack {
        /// The new track.
        id: TrackId = new,
        /// The film.
        film: FilmId,
        /// What it is called.
        name: Called,
        /// Which sounds it is for. All of one kind can be made louder together.
        bus: String where ["dialogue", "effects", "ambience", "music"],
        /// The bus, if it has to be made.
        new_bus as "newBus": BusId = new,
        /// And the one of the whole film.
        new_master as "newMaster": BusId = new,
    }

    /// Changes a track. Only what is given changes.
    Command "audio.setTrack" => set_track, Edit, Quick, ["소리 줄 바꾸기", "Change a track"],
    SetTrack {
        /// The film.
        film: FilmId,
        /// The track.
        track: TrackId,
        /// What it is called from now on.
        name: Option<Called>,
        /// Whether it is heard.
        on: Option<bool>,
        /// Whether only this one is heard while somebody works, and others like it. A file always
        /// gets all of them.
        solo: Option<bool>,
        /// Whether its sounds stay as they are.
        locked: Option<bool>,
        /// Which sounds it is for.
        bus: Option<String> where ["dialogue", "effects", "ambience", "music"],
        /// The bus, if it has to be made.
        new_bus as "newBus": BusId = new,
        /// And the one of the whole film.
        new_master as "newMaster": BusId = new,
    }

    /// Lets a sound begin at a moment of the film, or so long after a shot begins. Then it goes
    /// along with that.
    Command "audio.addClip" => add_clip, Edit, Quick, ["소리 넣기", "Add a sound"],
    AddClip {
        /// The new sound.
        id: SoundId = new,
        /// The film.
        film: FilmId,
        /// The track that it is on.
        track: TrackId,
        /// The hash of its file.
        asset: String =>
            ["\"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\""],
        /// What it is called.
        name: Option<Called>,
        /// What kind of sound it is.
        kind: Option<String> where
            ["speech", "voice", "crowd", "effect", "foley", "ambience", "music"],
        /// The shot that it goes along with. Without one it stays where it is in the film.
        shot: Option<ShotId>,
        /// The moment of the film, or how long after the first picture of the shot.
        at: Time,
        /// Where in the file it begins.
        from: Option<Time>,
        /// How long it is. Without this up to the end of the file.
        len: Option<Time>,
        /// How much louder it is than in the file, in dB. -6 is about half.
        gain: Option<f64> => ["-6"],
    }

    /// Changes a sound. Only what is given changes.
    Command "audio.setClip" => set_clip, Edit, Quick, ["소리 바꾸기", "Change a sound"],
    SetClip {
        /// The sound.
        clip: SoundId,
        /// The track that it is on from now on.
        track: Option<TrackId>,
        /// What it is called from now on.
        name: Option<Called>,
        /// What it goes along with from now on: the shot that is seen when it begins, or only
        /// the film. That alone changes nothing that is heard.
        to: Option<String> where ["shot", "film"],
        /// The moment of the film, or how long after the first picture of its shot.
        at: Option<Time>,
        /// How much louder it is than in the file, in dB. -6 is about half.
        gain: Option<f64> => ["-6"],
        /// How long it takes until all of it is there.
        fade_in as "fadeIn": Option<Time>,
        /// How long it takes to go away before its end.
        fade_out as "fadeOut": Option<Time>,
        /// What happens at the end of the shot that it goes along with: it goes on, or it ends
        /// there too.
        on_shot_end as "onShotEnd": Option<String> where ["goOn", "cut"],
    }

    /// Lets a sound begin or end elsewhere in its file. What is heard of it stays where it is, and
    /// at least a millisecond has to be left.
    Command "audio.trimClip" => trim_clip, Edit, Quick,
        ["소리의 앞뒤 다듬기", "Trim a sound"],
    TrimClip {
        /// The sound.
        clip: SoundId,
        /// How much goes away at its beginning. Below 0 that comes back, as far as there is any.
        start: Option<Time>,
        /// How long it is then.
        len: Option<Time>,
    }

    /// Takes a sound out of the film. Its file stays in the project.
    Command "audio.deleteClip" => delete_clip, Delete, Quick, ["소리 지우기", "Delete a sound"],
    DeleteClip {
        /// The sound.
        clip: SoundId,
    }

    /// Deletes a track with all of its sounds.
    Command "audio.deleteTrack" => delete_track, Delete, Quick,
        ["소리 줄 지우기", "Delete a track"],
    DeleteTrack {
        /// The film.
        film: FilmId,
        /// The track.
        track: TrackId,
    }
}

const AUDIO: Step = Step::Field("audio");
const TRACKS: Step = Step::Field("tracks");
const NO_TIME: Time = Time::from_flicks(0);
/// A millisecond.
const MOMENT: Time = Time::from_flicks(705_600);

/// How far the moment `a` is after `b`.
fn apart(a: Time, b: Time) -> Time {
    Time::from_flicks(a.flicks().saturating_sub(b.flicks()))
}

/// Puts something at the end of a list of the film, which has so many already.
fn push(work: &mut Work, film: FilmId, list: &'static str, index: usize, is: Json) -> Done {
    work.change(Change::Insert {
        at: Place::Film(film),
        path: vec![AUDIO, Step::Field(list)],
        index,
        is,
    })
}

/// The bus of the film for this kind of sounds. When there is none it is made, and the one of the
/// whole film before it.
fn bus_for(work: &mut Work, film: FilmId, kind: &str, new: [BusId; 2]) -> Done<BusId> {
    let mut to = None;
    for (kind, id) in ["master", kind].into_iter().zip([new[1], new[0]]) {
        let buses = &work.film(film)?.audio.buses;
        let there = buses.iter().find(|bus| bus.kind == kind).map(|bus| bus.id);
        if there.is_none() {
            let (index, kind) = (buses.len(), kind.to_string());
            let bus = Bus {
                id,
                kind,
                to,
                ..Bus::default()
            };
            push(work, film, "buses", index, bus.write())?;
        }
        to = there.or(Some(id));
    }
    Ok(to.unwrap_or_default())
}

/// Where a track is in the list of its film.
fn place(work: &Work, film: FilmId, id: TrackId) -> Done<usize> {
    let tracks = &work.film(film)?.audio.tracks;
    there(tracks.iter().position(|track| track.id == id), "track", id)
}

fn add_track(work: &mut Work, args: AddTrack) -> Done {
    let (id, film) = (args.id, args.film);
    if place(work, film, id).is_ok() {
        return Err(Refusal::bad(format!("track {id} is already there")));
    }
    let bus = bus_for(work, film, &args.bus, [args.new_bus, args.new_master])?;
    let tracks = &work.film(film)?.audio.tracks;
    let track = Track {
        id,
        name: args.name.some()?,
        bus: Some(bus),
        order: at_the_end(tracks.iter().map(|track| &track.order))?,
        ..Track::default()
    };
    push(work, film, "tracks", tracks.len(), track.write())
}

/// What a field is from now on, if anybody said so.
type Given<'a> = (&'static str, Option<&'a dyn Field>);

/// Writes what is given into these fields, which all stand in the same place.
fn set_given(work: &mut Work, at: Place, inside: &[Step], all: &[Given]) -> Done {
    for (name, is) in all {
        if let Some(is) = is {
            let mut path = inside.to_vec();
            path.push(Step::Field(name));
            work.set(at, &path, *is)?;
        }
    }
    Ok(())
}

fn set_track(work: &mut Work, args: SetTrack) -> Done {
    let film = args.film;
    let track = Step::At(place(work, film, args.track)?);
    let bus = args.bus.map(|kind| {
        let new = [args.new_bus, args.new_master];
        bus_for(work, film, &kind, new)
    });
    let name = args.name.map(Called::some).transpose()?;
    let bus = bus.transpose()?;
    let all: [Given; 5] = [
        ("name", name.as_ref().map(|is| is as _)),
        ("on", args.on.as_ref().map(|is| is as _)),
        ("solo", args.solo.as_ref().map(|is| is as _)),
        ("locked", args.locked.as_ref().map(|is| is as _)),
        ("bus", bus.as_ref().map(|is| is as _)),
    ];
    set_given(work, Place::Film(film), &[AUDIO, TRACKS, track], &all)
}

fn delete_track(work: &mut Work, DeleteTrack { film, track }: DeleteTrack) -> Done {
    let index = place(work, film, track)?;
    let rows = work.project.rows.iter().filter_map(|(id, (home, row))| {
        let is_on = matches!(row, Row::Sound(sound) if sound.track == track);
        (is_on && *home == Home::Film(film)).then_some(Place::Row(*home, *id))
    });
    for at in rows.collect::<Vec<_>>() {
        work.delete(at)?;
    }
    work.change(Change::Remove {
        at: Place::Film(film),
        path: vec![AUDIO, TRACKS],
        index,
    })
}

/// A sound, and where it is written.
fn sound(work: &Work, id: SoundId) -> Done<(FilmId, Place, Sound)> {
    let found = match work.project.rows.get(&RowId::Sound(id)) {
        Some((Home::Film(film), Row::Sound(sound))) => {
            let at = Place::Row(Home::Film(*film), RowId::Sound(id));
            Some((*film, at, (**sound).clone()))
        }
        _ => None,
    };
    there(found, "sound", id)
}

/// Without any length there would be nothing to hear and nothing to take hold of.
fn long(len: Time) -> Done<Time> {
    match len < MOMENT {
        true => Err(Refusal::range("a sound is at least a millisecond long")),
        false => Ok(len),
    }
}

fn add_clip(work: &mut Work, args: AddClip) -> Done {
    let film = args.film;
    place(work, film, args.track)?;
    if !Map::is_asset(&args.asset) {
        let why = "\"asset\" should be the SHA-256 of a file, 64 digits from 0 to f";
        return Err(Refusal::bad(why).fix("sound.add answers with it"));
    }
    let of = args.shot.map(|shot| {
        let (stands_in, _) = work.shot(shot)?;
        let other = || Refusal::bad(format!("shot {shot} is in another film"));
        (*stands_in == film)
            .then_some(shot.to_string())
            .ok_or_else(other)
    });
    let of = of.transpose()?;
    args.gain.map_or(Ok(()), |gain| within(range::loud(gain)))?;
    let sound = Sound {
        id: args.id,
        track: args.track,
        name: args.name.map(|name| name.0).unwrap_or_default(),
        asset: Some(args.asset),
        kind: args.kind.unwrap_or_default(),
        anchor: Anchor {
            to: if of.is_some() { "shot" } else { "film" }.into(),
            of,
            offset: args.at,
            ..Anchor::default()
        },
        from: args.from.unwrap_or_default(),
        len: args.len.map(long).transpose()?,
        gain: Value::Fixed(args.gain.unwrap_or_default()),
        ..Sound::default()
    };
    let at = Place::Row(Home::Film(film), RowId::Sound(args.id));
    work.create(at, &sound)
}

fn set_clip(work: &mut Work, args: SetClip) -> Done {
    let (film, at, is) = sound(work, args.clip)?;
    if let Some(track) = args.track {
        place(work, film, track)?;
        work.set(at, &[Step::Field("track")], &track)?;
    }
    if let Some(to) = args.to {
        let begins = begins(work.project, film, &is).map_err(Refusal::bad)?;
        let anchor = match to.as_str() {
            "shot" => on_shot(work, film, begins)?,
            _ => Anchor {
                to,
                offset: begins,
                ..Anchor::default()
            },
        };
        work.set(at, &[Step::Field("anchor")], &anchor)?;
    }
    if let Some(offset) = args.at {
        let path = [Step::Field("anchor"), Step::Field("offset")];
        work.set(at, &path, &offset)?;
    }
    let (name, gain) = (args.name.map(|name| name.0), args.gain.map(Value::Fixed));
    args.gain.map_or(Ok(()), |gain| within(range::loud(gain)))?;
    let (comes, goes) = (args.fade_in, args.fade_out);
    for (name, len) in [("fadeIn", comes), ("fadeOut", goes)] {
        within(range::fade(name, len.unwrap_or_default()))?;
    }
    // A new one is all in this sound, also when the one before was cut.
    let faded = [(comes, is.faded[0]), (goes, is.faded[1])];
    let faded = faded.map(|(new, faded)| new.map_or(faded, |_| NO_TIME));
    if faded != is.faded {
        work.set(at, &FADED, &faded)?;
    }
    let end = args.on_shot_end;
    let all: [Given; 5] = [
        ("name", name.as_ref().map(|is| is as _)),
        ("gain", gain.as_ref().map(|is| is as _)),
        ("fadeIn", comes.as_ref().map(|is| is as _)),
        ("fadeOut", goes.as_ref().map(|is| is as _)),
        ("onShotEnd", end.as_ref().map(|is| is as _)),
    ];
    set_given(work, at, &[], &all)
}

/// Attached to the shot that is seen at this moment of the film.
fn on_shot(work: &Work, film: FilmId, t: Time) -> Done<Anchor> {
    let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
    let shot = frames.at(frames.rate.frame_at(t)).map(|(shot, _)| shot);
    let none = || {
        let why = Refusal::bad("no shot is seen when the sound begins");
        why.fix("let it begin elsewhere first, by \"at\"")
    };
    let shot = shot.ok_or_else(none)?;
    let first = frames.rate.start_of(shot.first);
    Ok(on(shot.shot, apart(t, first)))
}

/// All sounds that go along with a shot.
fn along(work: &Work, shot: ShotId) -> Vec<(Place, Sound)> {
    let shot = shot.to_string();
    let rows = work.project.rows.iter();
    let along = rows.filter_map(|(id, (home, row))| match row {
        Row::Sound(sound) if sound.anchor.of.as_ref() == Some(&shot) => {
            Some((Place::Row(*home, *id), (**sound).clone()))
        }
        _ => None,
    });
    along.collect()
}

const ANCHOR: [Step; 1] = [Step::Field("anchor")];
const LEN: [Step; 1] = [Step::Field("len")];
const FADE_OUT: [Step; 1] = [Step::Field("fadeOut")];
const FADED: [Step; 1] = [Step::Field("faded")];

/// A shot begins `by` later in its scene. What goes along with it stays with the same picture.
pub(super) fn shift(work: &mut Work, shot: ShotId, by: Time) -> Done {
    for (at, is) in along(work, shot) {
        if is.anchor.to == "shot" {
            let path = [Step::Field("anchor"), Step::Field("offset")];
            work.set(at, &path, &apart(is.anchor.offset, by))?;
        }
    }
    super::marker::along(work, shot, |is| match is.to.as_str() {
        "shot" => Ok(Anchor {
            offset: apart(is.offset, by),
            ..is
        }),
        _ => Ok(is),
    })
}

/// What goes along with a shot is heard so long after its first picture as `to` makes of what
/// that was. On a track that is locked nothing changes.
pub(super) fn carry(work: &mut Work, shot: ShotId, to: impl Fn(Time) -> Done<Time>) -> Done {
    let (film, is) = work.shot(shot)?;
    let (film, skip) = (*film, is.skip);
    let locked = |id| {
        work.film(film).is_ok_and(|film| {
            let mut tracks = film.audio.tracks.iter();
            tracks.any(|track| track.id == id && track.locked)
        })
    };
    let later = |is: &Anchor| -> Done<Time> {
        let own = if is.to == "map" { skip } else { NO_TIME };
        Ok(add(to(apart(is.offset, own))?, own))
    };
    let mut all = along(work, shot);
    all.retain(|(_, sound)| !locked(sound.track));
    for (at, is) in all {
        let path = [Step::Field("anchor"), Step::Field("offset")];
        work.set(at, &path, &later(&is.anchor)?)?;
    }
    super::marker::along(work, shot, |is| {
        let offset = later(&is)?;
        Ok(Anchor { offset, ..is })
    })
}

/// Attached to a shot, so long after its beginning.
fn on(shot: ShotId, offset: Time) -> Anchor {
    Anchor {
        to: "shot".into(),
        of: Some(shot.to_string()),
        offset,
        ..Anchor::default()
    }
}

/// A shot is cut in two `from` there on, and `back` is the second part. A sound goes along with
/// the part in which it begins. One that ends with its shot is cut too, so that it goes on.
pub(super) fn split(
    work: &mut Work,
    film: FilmId,
    front: ShotId,
    from: Time,
    back: ShotId,
) -> Done {
    let skip = work.shot(front)?.1.skip;
    let part = |is: &Anchor| {
        // How long after its beginning the shot is cut.
        let before = apart(from, is.offset);
        let before = if is.to == "map" {
            add(before, skip)
        } else {
            before
        };
        // The second part has the same own time.
        let offset = if is.to == "map" {
            is.offset
        } else {
            apart(is.offset, from)
        };
        let of = Some(back.to_string());
        let is = is.clone();
        (before, Anchor { of, offset, ..is })
    };
    super::marker::along(work, front, |is| match part(&is) {
        (before, there) if before <= NO_TIME => Ok(there),
        _ => Ok(is),
    })?;
    let all = along(work, front);
    if all.is_empty() {
        return Ok(());
    }
    let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
    let shot = frames.shots.iter().find(|one| one.shot == front);
    // How long the second part is.
    let rest_of_shot = shot.map_or(NO_TIME, |shot| {
        let [first, end] = [shot.first, shot.first + shot.frames];
        apart(
            apart(frames.rate.start_of(end), frames.rate.start_of(first)),
            from,
        )
    });
    for (n, (at, is)) in (0..).zip(all) {
        if !matches!(is.anchor.to.as_str(), "shot" | "map") {
            continue;
        }
        let (before, there) = part(&is.anchor);
        if before <= NO_TIME {
            work.set(at, &ANCHOR, &there)?;
        } else if is.on_shot_end == "cut" && is.len.is_none_or(|len| len > before) {
            let id = SoundId::parse(&back.nth(n, "au")).unwrap_or_default();
            let len = is.len.map(|len| apart(len, before).max(MOMENT));
            // How much of each fade is over at the cut, or comes after it. One that is cut goes
            // on in the other part.
            let over = add(is.faded[0], before);
            let comes = len.map_or(rest_of_shot, |len| len.min(rest_of_shot));
            let comes = add(is.faded[1], comes);
            let (fade_in, over) = match is.fade_in > over {
                true => (is.fade_in, over),
                false => (NO_TIME, NO_TIME),
            };
            // The file can end sooner than that, and the fade begins sooner then. Only who has
            // the file knows.
            let comes = if is.fade_out > NO_TIME {
                comes
            } else {
                NO_TIME
            };
            work.set(at, &FADED, &[is.faded[0], comes])?;
            let rest = Sound {
                id,
                anchor: on(back, NO_TIME),
                from: add(is.from, before),
                len,
                fade_in,
                faded: [over, is.faded[1]],
                ..is
            };
            work.create(Place::Row(Home::Film(film), RowId::Sound(id)), &rest)?;
        }
    }
    Ok(())
}

/// What goes along with the second one is at the same moment of the film as before.
fn join_markers(work: &mut Work, film: FilmId, front: ShotId, back: ShotId) -> Done {
    let skip = work.shot(back)?.1.skip;
    let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
    let first = |shot| {
        let is = frames.shots.iter().find(|one| one.shot == shot);
        is.map(|is| frames.rate.start_of(is.first))
    };
    let Some((front_is, back_is)) = first(front).zip(first(back)) else {
        return Ok(());
    };
    super::marker::along(work, back, |is| {
        let own = if is.to == "map" { skip } else { NO_TIME };
        let later = add(apart(is.offset, own), apart(back_is, front_is));
        Ok(on(front, later))
    })
}

/// Two shots become one. What goes along with the second one has to go along with the first one
/// then, and is heard when it was.
pub(super) fn join(work: &mut Work, film: FilmId, front: ShotId, back: ShotId) -> Done {
    join_markers(work, film, front, back)?;
    let [ends, mut moves] = [front, back].map(|shot| along(work, shot));
    if ends.is_empty() && moves.is_empty() {
        return Ok(());
    }
    let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
    let first = |shot| {
        let is = frames.shots.iter().find(|one| one.shot == shot);
        is.map_or(NO_TIME, |shot| frames.rate.start_of(shot.first))
    };
    let (first, cut) = (first(front), first(back));
    // One that ended with the first shot does not go on now, unless the second one has the rest.
    for (at, is) in ends {
        let Ok(begins) = begins(work.project, film, &is) else {
            continue;
        };
        let heard = apart(cut, begins).max(MOMENT);
        if is.on_shot_end != "cut" || is.len.is_some_and(|len| len <= heard) {
            continue;
        }
        let rest = moves.iter().position(|(_, rest)| {
            let whole = Sound {
                id: is.id,
                anchor: is.anchor.clone(),
                from: is.from,
                len: is.len,
                fade_in: is.fade_in,
                fade_out: is.fade_out,
                faded: is.faded,
                ..rest.clone()
            };
            rest.anchor == on(back, NO_TIME) && rest.from == add(is.from, heard) && whole == is
        });
        let Some((gone, rest)) = rest.map(|rest| moves.remove(rest)) else {
            work.set(at, &LEN, &Some(heard))?;
            continue;
        };
        work.delete(gone)?;
        work.set(at, &LEN, &rest.len.map(|len| add(heard, len)))?;
        work.set(at, &FADE_OUT, &rest.fade_out)?;
        work.set(at, &FADED, &[is.faded[0], rest.faded[1]])?;
    }
    for (at, is) in moves {
        if let Ok(begins) = begins(work.project, film, &is) {
            work.set(at, &ANCHOR, &on(front, apart(begins, first)))?;
        }
    }
    Ok(())
}

fn trim_clip(work: &mut Work, TrimClip { clip, start, len }: TrimClip) -> Done {
    let (_, at, is) = sound(work, clip)?;
    let mut left = is.len;
    if let Some(start) = start {
        if add(is.from, start) < NO_TIME {
            let why = "its file has nothing more before that";
            return Err(Refusal::range(why).fix("\"from\" of the sound says how much there is"));
        }
        let path = [Step::Field("anchor"), Step::Field("offset")];
        work.set(at, &path, &add(is.anchor.offset, start))?;
        work.set(at, &[Step::Field("from")], &add(is.from, start))?;
        left = left.map(|len| apart(len, start));
    }
    match len.or(left) {
        Some(len) if Some(len) != is.len => work.set(at, &[Step::Field("len")], &long(len)?),
        _ => Ok(()),
    }
}

fn delete_clip(work: &mut Work, DeleteClip { clip }: DeleteClip) -> Done {
    let (_, at, _) = sound(work, clip)?;
    work.delete(at)
}
