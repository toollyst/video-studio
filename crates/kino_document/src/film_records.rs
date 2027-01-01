//! What a film can say besides its row of shots: how it sounds, how one shot goes over into the
//! next, what lies on top, and what people decided and wrote about it. Apart from the sounds all of
//! it is only kept so far. The rules for names and ids are those of `scene_records`.

use kino_math::Time;

use crate::field::{Field, Inside, Notes, Read, Said, record};
use crate::id::{
    AlternateId, ApprovalId, BusId, EditionId, EntityId, FilmId, GradeId, LayerRowId, LineId,
    LocationId, MarkerId, NoteId, ParkId, PlacementId, SceneId, ScoreId, SectionId, ShotId,
    ShotLayerId, SoundId, SourceId, StorySceneId, TaskId, TitleId, TrackId, TransitionId, VoiceId,
};
use crate::json::Json;
use crate::kept::Kept;
use crate::order::Order;
use crate::records::{Content, Span, Speed, Turn, empty, usual_time};
use crate::scene_records::{Anchor, Target, Words, none};
use crate::value::Value;

record! {
    /// One step of what is done to the colors: `basic`, `cdl`, `curves`, `lut`. For `basic`,
    /// `set` has the names that the `grade` of a film has.
    GradeStep {
        id: GradeId, name: String = String::new(), on: bool = true, kind: String = String::new(),
        set: Json = empty(), cdl: Option<Cdl> = None,
    }
    /// (color × slope + offset) ^ power, and then `sat`, how strong the colors are around a
    /// brightness of 0.2126 red, 0.7152 green and 0.0722 blue. Nothing is cut off at 0 or 1, and
    /// what is below 0 gets no power. `space` is where that is calculated, and without one it is
    /// the space of the scene.
    Cdl {
        slope: [f64; 3] = [1.0; 3], offset: [f64; 3] = [0.0; 3], power: [f64; 3] = [1.0; 3],
        sat: f64 = 1.0, space: String = String::new(),
    }
    /// The hash of everything a picture is made of, and of its parts: `move`, `shape`, `light`,
    /// `color`. `how` is the way it was calculated, by which `engine`.
    Print {
        how: i64 = 0, engine: String = String::new(), all: String = String::new(),
        parts: Json = empty(),
    }
    /// What nobody may change. With nothing in `what` that is the order, the lengths, the
    /// moments, the speeds and the cameras.
    Lock {
        name: String = String::new(), by: String = String::new(), at: String = String::new(),
        what: Vec<String> = vec![],
    }
    Fade {
        kind: String = String::new(), len: Time = Time::default(), ease: String = String::new(),
        set: Json = empty(),
    }
    /// What a layer shows. Only one of these.
    Look {
        entity: Option<EntityId> = None, text: Option<Words> = None, asset: Option<String> = None,
        shot: Option<ShotId> = None, film: Option<FilmId> = None,
    }

    /// The film that this one is made of. `mode` is `borrow` or `follow`.
    BasedOn { film: FilmId, mode: String = "borrow".into(), }
    /// An `act`, a `reel` or a `group` of shots: from `first` to `last`, or the ones in `shots`.
    Section {
        id: SectionId, kind: String = "group".into(), name: String = String::new(),
        color: Option<Json> = None, first: Option<ShotId> = None, last: Option<ShotId> = None,
        shots: Vec<ShotId> = vec![], grade_before as "gradeBefore": Vec<GradeStep> = vec![],
        grade_after as "gradeAfter": Vec<GradeStep> = vec![], lock: Option<Lock> = None,
    }
    /// A row for titles and other things on top of the shots.
    LayerRow { id: LayerRowId, name: String = String::new(), on: bool = true, order: Order, }
    Audio { buses: Vec<Bus> = vec![], tracks: Vec<Track> = vec![], }
    /// `dialogue`, `effects`, `ambience`, `music` or `master`. `gain` is in dB.
    Bus {
        id: BusId, kind: String = String::new(), name: String = String::new(),
        to: Option<BusId> = None, gain: Value<f64> = Value::Fixed(0.0),
        channels: i64 = 2 => asleep, fx: Json = none() => asleep,
    }
    Track {
        id: TrackId, name: String = String::new(), bus: Option<BusId> = None, order: Order,
        on: bool = true, solo: bool = false, locked: bool = false,
    }

    /// The release of an entity, or of a location, that a shot holds on to.
    Pin { of: Option<Target> = None, location: Option<LocationId> = None, release: i64, }
    /// The formulas of a shot where it has others than the project, each by its number.
    OwnCalc {
        color: Option<i64> = None, light: Option<i64> = None, shadow: Option<i64> = None,
        sky: Option<i64> = None,
    }
    /// From here to there it shows the takes that were made together under this name.
    Performed { range: [Time; 2], performance: String, }
    /// A drawing. One without a length shares what is left with the others.
    Panel { asset: String, len: Time = Time::default(), }
    /// Another way to make a shot, which is not the one that is used now.
    Alternate {
        id: AlternateId, name: String = String::new(), kind: String = "live".into(),
        content: Content = Content::default(), scene: Option<SceneId> = None,
        camera: Option<PlacementId> = None, length: Time, time: Vec<Span> = usual_time(),
        skip: Time = Time::default(), takes: Vec<Performed> = vec![], note: String = String::new(),
    }
    /// A finished picture to show instead of drawing the shot: `returned` or `approved`. `start`
    /// is counted from the beginning of its file.
    Source {
        id: SourceId, kind: String = String::new(), name: String = String::new(), asset: String,
        start: Time = Time::default(), rate: Speed = Speed::default(),
        print: Option<Print> = None, by: String = String::new(), at: String = String::new(),
    }
    /// How a shot is seen in a picture of another shape.
    Framing {
        aspect: [f64; 2], camera: Option<PlacementId> = None, p: Option<[f64; 3]> = None,
        q: Option<Turn> = None, lens: Option<f64> = None, shift: [f64; 2] = [0.0; 2],
    }
    /// `inside` is the layer that this one belongs to. `side` is `before` or `after` the light
    /// becomes colors. One that only has a `grade` changes what is below it.
    ShotLayer {
        id: ShotLayerId, name: String = String::new(), on: bool = true, order: Order,
        inside: Option<ShotLayerId> = None, what: Look = Look::default(),
        start: Time = Time::default(), len: Option<Time> = None,
        opacity: Value<f64> = Value::Fixed(1.0), blend: String = "over".into(),
        side: String = "before".into(), r#box as "box": Option<[f64; 4]> = None,
        mask: Option<Mask> = None, grade: Option<GradeStep> = None,
    }
    /// Only where another layer or these things are. `by` is `shape` or `light`.
    Mask {
        layer: Option<ShotLayerId> = None, objects: Vec<Target> = vec![],
        by: String = String::new(), flip: bool = false,
    }
    /// A scene of the script that a shot shows, when it shows more than one.
    StoryPart { scene: StorySceneId, range: Option<[Time; 2]> = None, }
    /// Taken out of the film together with those that have the same `group`. It stood `after`
    /// that one, and `off` is what it was before.
    Parked {
        group: Option<ParkId> = None, name: String = String::new(), after: Option<ShotId> = None,
        picture: Option<String> = None, off: bool = false, by: String = String::new(),
        at: String = String::new(),
    }

    /// How a shot goes over into the next one: `mix`, `black`, `white`, `push`, `wipe`, `shape`.
    /// The first one of a film has nothing `before` it. `align` says where the cut is, unless
    /// `cut` does, counted from its beginning. `blend` is `light` or `display`.
    Transition {
        id: TransitionId, before: Option<ShotId> = None, after: Option<ShotId> = None,
        kind: String = "mix".into(), len: Time, align: String = "center".into(),
        cut: Option<Time> = None, ease: String = String::new(), blend: String = "light".into(),
        sound: String = "with".into(), set: Json = empty(),
    }
    /// Something on top of the shots. `box` is left, top, width and height as parts of the
    /// picture.
    Title {
        id: TitleId, layer: LayerRowId, order: Option<Order> = None, what: Look = Look::default(),
        anchor: Anchor, len: Time, r#box as "box": Option<[f64; 4]> = None,
        opacity: Value<f64> = Value::Fixed(1.0), r#in as "in": Option<Fade> = None,
        out: Option<Fade> = None, blend: String = "over".into(), side: String = "after".into(),
    }
    Marker {
        id: MarkerId, name: String = String::new(), anchor: Anchor, color: Option<Json> = None,
        note: String = String::new(),
    }
    /// `speech`, `voice`, `crowd`, `effect`, `foley`, `ambience` or `music`. What is `spoken` is
    /// another one in each language. It begins `from` there in its file. `gain` is in dB, and
    /// the moments of its keys are those of the file. When `onShotEnd` is `cut`, it ends together
    /// with the shot that it is attached to. `faded` is how much of `fadeIn` was over before it
    /// begins, and how much of `fadeOut` comes after its end, because it was cut there.
    Sound {
        id: SoundId, track: TrackId, name: String = String::new(), asset: Option<String> = None,
        entity: Option<EntityId> = None => asleep, kind: String = String::new(),
        spoken: bool = false => asleep, anchor: Anchor,
        from: Time = Time::default(), len: Option<Time> = None,
        gain: Value<f64> = Value::Fixed(0.0), fade_in as "fadeIn": Time = Time::default(),
        fade_out as "fadeOut": Time = Time::default(), faded: [Time; 2] = [Time::default(); 2],
        on_shot_end as "onShotEnd": String = String::new(),
        line: Option<LineId> = None => asleep, fx: Json = none() => asleep,
        sends: Json = none() => asleep,
    }
    /// What somebody says. `hint` is for whoever speaks it.
    Line {
        id: LineId, order: Option<Order> = None,
        story_scene as "storyScene": Option<StorySceneId> = None, who: Option<EntityId> = None,
        says: Says = Says::default(), hint: Words = Words::default(), draft: String = String::new(),
    }
    /// A line in one language. `read` is how it sounds, when that is not how it is written.
    Spoken {
        text: String = String::new(), read: String = String::new(), takes: Vec<Voice> = vec![],
        r#use as "use": Option<VoiceId> = None, words: Vec<Timed> = vec![], mouth: Json = none(),
        captions: Vec<Timed> = vec![],
    }
    Voice { id: VoiceId, asset: String, name: String = String::new(), stars: i64 = 0, }
    Timed { at: Time, len: Time, text: String, }
    Score {
        id: ScoreId, name: String = String::new(), anchor: Anchor, key: String = String::new(),
        meter: [i64; 2] = [4, 4], bars: Json = none(), hits: Json = none(), tempo: Json = none(),
        chords: Json = none(), players: Json = none(), edits: Json = none(), loops: Json = none(),
    }
    /// How a film, or without one the project, was at a moment: the hash of every file.
    Edition {
        id: EditionId, name: String = String::new(), film: Option<FilmId> = None,
        by: String = String::new(), at: String = String::new(), files: Json = empty(),
    }
    /// Somebody said yes to one of these. It is `gone` when that was taken back.
    Approval {
        id: ApprovalId, shot: Option<ShotId> = None, section: Option<SectionId> = None,
        film: Option<FilmId> = None, story_scene as "storyScene": Option<StorySceneId> = None,
        print: Option<Print> = None, by: String = String::new(), at: String = String::new(),
        condition: String = String::new(), picture: Option<String> = None, gone: bool = false,
    }
    /// `until` is counted like the offset of its anchor. `state` is `open`, `hold` or `done`.
    Note {
        id: NoteId, anchor: Anchor, until: Option<Time> = None, edition: Option<EditionId> = None,
        text: String = String::new(), drawing: Vec<String> = vec![], by: String = String::new(),
        to: String = String::new(), at: String = String::new(), state: String = String::new(),
        replies: Vec<Reply> = vec![],
    }
    Reply { by: String = String::new(), at: String = String::new(), text: String = String::new(), }
    Task {
        id: TaskId, shot: Option<ShotId> = None, entity: Option<EntityId> = None,
        step: String = String::new(), text: String = String::new(), to: String = String::new(),
        due: String = String::new(), state: String = String::new(),
    }
}

/// What a line is in each language, `{"ko":{},"en":{}}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Says(pub Kept<String, Spoken>);

impl Field for Says {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
        self.0.read(json, notes)
    }
    fn write(&self) -> Json {
        self.0.write()
    }
    fn inside(&mut self) -> Inside<'_> {
        Inside::Free
    }
    fn said(&self) -> Option<Said> {
        Said::each(self.0.iter().map(|(language, is)| (language, &is.text)))
    }
    #[cfg(test)]
    fn shape(to: &mut crate::shape::Shapes) -> String {
        Kept::<String, Spoken>::shape(to)
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        self.0.scramble(random);
    }
}
