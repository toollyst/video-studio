//! What can be done besides commands: going through the steps, dragging, asking, and what is
//! about the program and not about the project. This only describes them. Whoever does them or
//! answers reads the arguments from here.

use kino_document::{
    EntityId, FilmId, Json, LayerId, PlacementId, PointId, SceneId, ShotId, TrackId, View,
};
use kino_math::Time;

use crate::about::define;
use crate::answers::{
    AMOUNT, BAKED, BODIES, CALC, CARD, CLOCK, COMPARED, CONVERTED, CORNERS_AT, CURVES, DEFAULTS,
    DIFFERS, EXPLAINED, EXPOSED, FACING, FIELDS, FILM_AT, FILM_FRAMES, FILM_MARKERS, FILM_SOUNDS,
    FILM_WHERE, FOCUSED, FOG_AT, FOLLOW, FOUND_THINGS, FRAMES_AT, GIMBAL, HISTORY_SIZE, IN_BOX,
    LANDING, LAYERS, LEGS, LENS, MEASURED, MESH, METER, MISSING, NOT_DRAWN, NOTHING, OUTLINE,
    OVER_TIME, PASSES, PATHS, PICKED, PLACES, PLAY_STATE, PLAYS, PROBLEMS, PROJECTS, REFUSED, RIG,
    ROWS, SCENE_END, SHOT_SEEN, SIGHT, SKY_AT, SLEEPING, SNAP, STEP, STEPS, SURFACE, TIME_EFFECT,
    TIME_READ, TURNING, UNDER, VIEWS, WHERE, WORLD_AT,
};
use crate::shape::Shape::Either;

define! {
    /// Takes back the last step.
    History "history.undo", Edit, Quick, ["되돌리기", "Undo"] when ["undo"],
    Undo {}

    /// Does the step again that was taken back last.
    History "history.redo", Edit, Quick, ["다시 하기", "Redo"] when ["redo"],
    Redo {}

    /// Takes back or does again until this step is the last one that is done.
    History "history.goTo", Edit, Quick, ["이 단계로 가기", "Go to a step"],
    GoTo {
        /// The number of the step, or 0 for the beginning.
        step: i64,
    }

    /// Takes back the last thing that was done to these records, and nothing that was done to
    /// others since. It becomes a new step.
    History "history.undoThis", Edit, Quick, ["이것만 되돌리기", "Undo only this"] when ["chosen"],
    UndoThis {
        /// The ids of the records.
        records: Vec<String> => ["[\"en_…\"]"],
    }

    /// Begins to drag. Until it ends, the project only looks changed.
    Drag "drag.begin", Edit, Quick, ["끌기 시작", "Begin to drag"],
    DragBegin {
        /// The command it will be in the end.
        name: String => ["\"placement.move\""],
    }

    /// Says how it is now. Only the last time counts.
    Drag "drag.update", Edit, Quick, ["끄는 중", "Go on dragging"] when ["dragging"],
    DragUpdate {
        /// All arguments of the command.
        args: Json => [r#"{"placement":"pl_…","p":[1,0,2]}"#],
    }

    /// Runs the command as it was last, as one step.
    Drag "drag.commit", Edit, Quick, ["놓기", "Let go"] when ["dragging"],
    DragCommit {}

    /// Ends it as if nothing had been.
    Drag "drag.cancel", Edit, Quick, ["끌기 그만두기", "Give up dragging"] when ["dragging"],
    DragCancel {}

    /// Where something in a scene is at a moment, which way it faces and how fast it is.
    Question "where" -> Either(&[WHERE, PLACES, REFUSED]), See, Quick,
        ["어디에 있나", "Where something is"],
    WhereIs {
        /// What stands in the scene.
        placement: Option<PlacementId> => ["\"pl_…\""],
        /// Instead of `placement` several at once.
        placements: Option<Vec<PlacementId>>,
        /// The moment of the scene.
        t: Time,
        /// The shot in which it is seen, because something can be different there alone.
        shot: Option<ShotId>,
    }

    /// The points where things have to be and when, and the way through them.
    Question "motion.path" -> PATHS, See, Quick, ["움직이는 길", "The path of something"],
    PathOf {
        /// What moves.
        placements: Vec<PlacementId>,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// How something moves along its path: when it comes to each point and how fast it is there,
    /// and from each point with a moment to the next, how far that is, how long it takes and how
    /// fast it is on average.
    Question "motion.legs" -> Either(&[LEGS, REFUSED]), See, Quick,
        ["구간마다의 빠르기", "How fast it moves from point to point"],
    LegsOf {
        /// What moves.
        placement: PlacementId,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// What decides which way something looks.
    Question "motion.facing" -> Either(&[FACING, REFUSED]), See, Quick,
        ["어디를 보나 묻기", "What it looks at"],
    FacingOf {
        /// What looks there.
        placement: PlacementId,
        /// The moment of the scene at which another layer can decide. Without it nothing is said
        /// about other layers.
        t: Option<Time>,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// What something follows, and how late it is then.
    Question "motion.follow" -> Either(&[FOLLOW, REFUSED]), See, Quick,
        ["무엇을 따라가나 묻기", "What it follows"],
    FollowOf {
        /// What moves.
        placement: PlacementId,
        /// The moment of the scene.
        t: Time,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Around what a hand can turn something, and how it is turned at a moment.
    Question "placement.turning" -> Either(&[TURNING, REFUSED]), See, Quick,
        ["어떻게 돌아 있나 묻기", "How it is turned"],
    TurningOf {
        /// What is turned.
        placement: PlacementId,
        /// The shot that shows it, when that is not as in the scene.
        shot: Option<ShotId>,
        /// The moment of the scene.
        t: Time,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// How much two of the three axes lie on each other around which something is turned: from 0
    /// to 100. The more, the faster it can spin around where it goes from one moment to another.
    Question "motion.gimbal" -> Either(&[GIMBAL, REFUSED]), See, Quick,
        ["축이 겹치는 정도", "How much its axes overlap"],
    Gimbal {
        /// What is turned.
        placement: PlacementId,
        /// How it would be in this order, the outermost axis first. Without it as it is.
        order: Option<String> where ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"],
        /// The moment of the scene.
        t: Time,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// How `motion.toAxes` or `motion.toPath` would come out, without doing it: how much it would be
    /// off at most, and how many keys or points it would have.
    Question "motion.tryAs" -> Either(&[BAKED, REFUSED]), See, Long,
        ["바꾸면 달라지는 것", "What keys for each axis would change"],
    TryAs {
        /// What moves.
        placement: PlacementId,
        /// What it would become: keys for each axis, or a path.
        r#as as "as": String where ["axes", "path"],
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// What lies on what of all that moves something, the lowest layer first.
    Question "motion.layers" -> Either(&[LAYERS, REFUSED]), See, Quick,
        ["겹의 목록", "The layers of a motion"],
    LayersOf {
        /// What moves.
        placement: PlacementId,
        /// The moment of the scene.
        t: Time,
    }

    /// How time goes for one thing alone, and which moment of its own it is for that.
    Question "clock.of" -> Either(&[CLOCK, REFUSED]), See, Quick,
        ["제 시각은 지금", "What time it is for this one"],
    ClockOf {
        /// Whose time it is.
        placement: PlacementId,
        /// The moment of the scene.
        t: Time,
    }

    /// What each level under a camera does at a moment: of a camera at `t`, or of the one that a
    /// film shows at `T`.
    Question "camera.explain" -> Either(&[RIG, REFUSED]), See, Quick,
        ["카메라 층마다 한 일", "What each level under a camera does"],
    ExplainRig {
        /// The camera.
        placement: Option<PlacementId> => ["\"pl_…\""],
        /// The moment of the scene.
        t: Option<Time> => ["705600000"],
        /// Or the film.
        film: Option<FilmId>,
        /// The moment of the film.
        film_t as "T": Option<Time>,
        /// The layer that is meant. When it is not there, the one that counts.
        into: Option<LayerId>,
    }

    /// What is seen at a point of the picture: of frame `n` of a film, or of a scene at `t`.
    Question "view.pick" -> Either(&[PICKED, REFUSED]), See, Quick,
        ["그림에서 짚기", "What is at a point of the picture"],
    Pick {
        /// The film.
        film: Option<FilmId> => ["\"fi_…\""],
        /// The number of its frame. The first one is 0.
        n: Option<i64> => ["0"],
        /// Or the scene.
        scene: Option<SceneId>,
        /// The moment of the scene.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// The camera in the scene that it is seen through.
        camera: Option<PlacementId>,
        /// Or from where it is seen.
        view: Option<View>,
        /// From (0, 0) at the top left to (1, 1). A hand can go on beside the picture, and there
        /// it is what would be seen if that were wider.
        point: [f64; 2] => ["[0.5,0.5]"],
        /// The width of the picture divided by its height.
        aspect: f64 => ["1.7778"],
        /// What moves along the paths on which a hand could take something here.
        paths: Option<Vec<PlacementId>>,
        /// The point of these paths whose handles are seen.
        open: Option<PointId>,
        /// How far from the hand that can be, in heights of the picture. Without it what is
        /// usual (`hand/reach`).
        reach: Option<f64>,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Whether what is pinned counts. Without it it does.
        pinned: Option<bool>,
        /// Whether the answer says where each place is in the axes of what is there.
        inside: Option<bool>,
    }

    /// What is seen in a part of the picture, in the order of the scene.
    Question "view.inBox" -> Either(&[IN_BOX, REFUSED]), See, Quick,
        ["네모 안에 보이는 것", "What is in a part of the picture"],
    InBox {
        /// The film.
        film: Option<FilmId> => ["\"fi_…\""],
        /// The number of its frame. The first one is 0.
        n: Option<i64> => ["0"],
        /// Or the scene.
        scene: Option<SceneId>,
        /// The moment of the scene.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// The camera in the scene that it is seen through.
        camera: Option<PlacementId>,
        /// Or from where it is seen.
        view: Option<View>,
        /// Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y.
        r#box as "box": [f64; 4] => ["[0.2,0.2,0.6,0.5]"],
        /// How many points the picture has.
        size: [u32; 2] => ["[960,540]"],
        /// Whether what is all behind something else is in there too.
        covered: Option<bool>,
        /// Whether what is pinned is in there. Without it it is.
        pinned: Option<bool>,
    }

    /// How bright a part of a picture is, measured in the picture as it is drawn. A color
    /// that somebody chose for what is behind everything is no light, so it does not count.
    Question "view.meter" -> Either(&[METER, REFUSED]), See, Quick,
        ["밝기 재기", "Measure how bright a picture is"],
    Meter {
        /// The film.
        film: Option<FilmId> => ["\"fi_…\""],
        /// The number of its frame. The first one is 0.
        n: Option<i64> => ["0"],
        /// Or the scene.
        scene: Option<SceneId>,
        /// The moment of the scene.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// The camera in the scene that it is seen through.
        camera: Option<PlacementId>,
        /// Or from where it is seen.
        view: Option<View>,
        /// Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y.
        /// Without it all of the picture.
        r#box as "box": Option<[f64; 4]> => ["[0.2,0.2,0.6,0.5]"],
        /// How many points the picture has.
        size: [u32; 2] => ["[960,540]"],
    }

    /// From where a plan shows all of a scene, or all of some things: from above, and nothing gets
    /// smaller with the distance. It can be the `view` of `view.pick` and of the pictures.
    Question "view.plan" -> Either(&[SIGHT, REFUSED]), See, Quick,
        ["평면도에 모두 담기", "A plan of everything"],
    PlanOf {
        /// The scene.
        scene: SceneId => ["\"sc_…\""],
        /// Whether only what can be in a picture counts, and no camera and no light. Without it
        /// they do.
        seen: Option<bool>,
        /// These things as they are at `t`. Without them everything, at any time.
        placements: Option<Vec<PlacementId>>,
        /// The moment of the scene. Without it the first one.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// From where, turned as a camera is. Without it straight down.
        q: Option<[f64; 4]>,
        /// The width of the picture divided by its height.
        aspect: f64 => ["1.7778"],
    }

    /// What the camera sees of a scene in some frames of a shot: what has at least one point in a
    /// picture, and is not behind something else there. It looks at a few frames at a time, so
    /// for a whole shot it is asked again with the `next` of the answer, and all of them count.
    Question "shot.seen" -> Either(&[SHOT_SEEN, REFUSED]), See, Quick,
        ["샷에 나오는 것", "What is seen in a shot"],
    ShotSeen {
        /// The shot.
        shot: ShotId,
        /// From which of its frames on. Without it from the first one, which is 0.
        n: Option<i64> => ["0"],
        /// Only every so manieth frame, to know most of it soon. Without it every one.
        every: Option<i64> => ["1"],
        /// How many points the picture has. What is smaller than one of them is not seen. Without
        /// it the longer side has 960.
        size: Option<[u32; 2]> => ["[960,540]"],
    }

    /// How different a shot would look with another way of calculating, in its first frame, its
    /// last one and the one in the middle. Nothing is changed. `project.setCalc` changes all shots
    /// that have no number of their own, and `shot.setCalc` one. It is about what is seen: how far
    /// another way moves things is in `project.tryCalc`.
    Question "shot.compareCalc" -> Either(&[COMPARED, REFUSED]), See, Long,
        ["계산법 바꾸면 달라 보이는 것", "What a shot looks like with another way"],
    CompareCalc {
        /// The shot.
        shot: ShotId,
        /// What is calculated.
        name: String where ["color", "light", "shadow", "sky"],
        /// The number of the way.
        to: i64 => ["1"],
    }

    /// Where an entity comes to be when a hand lets go of it at a point of the picture. It stands
    /// on what looks up, has its back to a wall, and hangs from what looks down. Where nothing is
    /// it stands at the height 0, and in the sky it is as far away as what is in the middle of the
    /// picture. `placement.drop` puts it there with this `p`, `q` and `s`.
    Question "view.landing" -> Either(&[LANDING, REFUSED]), See, Quick,
        ["놓일 자리", "Where something would land"],
    LandingOf {
        /// What the hand holds.
        entity: EntityId => ["\"en_…\""],
        /// The film.
        film: Option<FilmId> => ["\"fi_…\""],
        /// The number of its frame. The first one is 0.
        n: Option<i64> => ["0"],
        /// Or the scene.
        scene: Option<SceneId>,
        /// The moment of the scene.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// The camera in the scene that it is seen through.
        camera: Option<PlacementId>,
        /// Or from where it is seen.
        view: Option<View>,
        /// From (0, 0) at the top left to (1, 1).
        point: [f64; 2] => ["[0.5,0.5]"],
        /// The width of the picture divided by its height.
        aspect: f64 => ["1.7778"],
        /// Whether it stays in the air, whatever there is.
        air: Option<bool>,
        /// What does not count, because it is in the hand already.
        without: Option<PlacementId>,
        /// Up to so many degrees it is turned to either side. Without it not at all.
        turn: Option<f64>,
        /// Up to such a part of its size it is larger or smaller, below 1. Without it not at all.
        size: Option<f64>,
        /// With the same number it is turned and sized in the same way.
        seed: Option<i64>,
    }

    /// Where something that is there comes to be when it goes to a point of the picture, and how
    /// long that takes. It stands on what is seen there, turned as it is now, and beside a wall:
    /// on the ground there when it stood before, and else as high as the point. Where nothing is,
    /// it stays as high as before.
    Question "view.step" -> Either(&[STEP, REFUSED]), See, Quick,
        ["갈 자리", "Where something would go"],
    StepOf {
        /// What goes there.
        placement: PlacementId => ["\"pl_…\""],
        /// The film.
        film: Option<FilmId> => ["\"fi_…\""],
        /// The number of its frame. The first one is 0.
        n: Option<i64> => ["0"],
        /// Or the scene.
        scene: Option<SceneId>,
        /// The moment of the scene.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// The camera in the scene that it is seen through.
        camera: Option<PlacementId>,
        /// Or from where it is seen.
        view: Option<View>,
        /// From (0, 0) at the top left to (1, 1).
        point: [f64; 2] => ["[0.5,0.5]"],
        /// The width of the picture divided by its height.
        aspect: f64 => ["1.7778"],
        /// Which of the surfaces there, one behind the other, the first being 0. After the last
        /// one comes the first again.
        nth: Option<i64> => ["1"],
        /// From where it goes there, as `p` has it in the answer to this. Without it from where it
        /// is.
        from: Option<[f64; 3]>,
    }

    /// Where something comes to be that is moved near to others: where a side or the middle of it
    /// is nearly where one of something else is, it is exactly there. In a direction in which it
    /// meets nothing it can go in steps.
    Question "view.snap" -> Either(&[SNAP, REFUSED]), See, Quick,
        ["붙는 자리", "Where something snaps to"],
    SnapOf {
        /// What is moved together. Without any it is only a point.
        placements: Vec<PlacementId>,
        /// Where the first of them would be in the world.
        to: [f64; 3],
        /// It meets what is at most so many meters away.
        near: f64 => ["0.1"],
        /// So many meters are one step, counted from the middle of the world.
        grid: Option<f64> => ["0.5"],
        /// Whether it meets others. Without it only the steps count.
        things: Option<bool>,
        /// It only goes along this.
        along: Option<[f64; 3]> => ["[0,1,0]"],
        /// Or it stays as far along this as it is.
        flat: Option<[f64; 3]> => ["[0,1,0]"],
        /// The film.
        film: Option<FilmId> => ["\"fi_…\""],
        /// The number of its frame. The first one is 0.
        n: Option<i64> => ["0"],
        /// Or the scene.
        scene: Option<SceneId>,
        /// The moment of the scene.
        t: Option<Time>,
        /// The shot in which that is, because something can be different there alone.
        shot: Option<ShotId>,
        /// The camera in the scene that it is seen through.
        camera: Option<PlacementId>,
        /// Or from where it is seen.
        view: Option<View>,
    }

    /// The place on which something stands. `null` when it hangs in the air.
    Question "under" -> UNDER, See, Quick, ["무엇 위에 있나", "What something stands on"],
    Under {
        /// What stands there.
        placement: PlacementId,
        /// The moment of the scene.
        t: Time,
    }

    /// How the frames of a film are spread over its shots.
    Question "film.frames" -> Either(&[FILM_FRAMES, REFUSED]), See, Quick,
        ["영화의 프레임", "The frames of a film"],
    FramesOf {
        /// The film.
        film: FilmId,
    }

    /// What a film shows at a moment: which shot, and which moment of its scene.
    Question "film.at" -> Either(&[FILM_AT, REFUSED]), See, Quick,
        ["영화의 이 순간에 무엇이", "What a film shows at a moment"],
    FilmAt {
        /// The film.
        film: FilmId,
        /// The moment of the film.
        film_t as "T": Time,
        /// The shot that is meant, as if it had begun before and went on after its end. Without
        /// it the one that is seen then.
        shot: Option<ShotId>,
    }

    /// When a film shows these moments of a scene: never, once, or several times.
    Question "film.where" -> Either(&[FILM_WHERE, REFUSED]), See, Quick,
        ["이 순간이 영화의 어디에", "When a film shows a moment"],
    FilmWhere {
        /// The film.
        film: FilmId,
        /// The scene.
        scene: SceneId,
        /// The moments of the scene.
        moments: Vec<Time> => ["[705600000]"],
    }

    /// The last moment at which anything in a scene is said to happen, or that a shot shows. The
    /// last shot of a film goes on for 3 seconds after that as long as it gets longer by itself.
    Question "scene.end" -> Either(&[SCENE_END, REFUSED]), See, Quick,
        ["씬이 끝나는 순간", "When a scene ends"],
    SceneEnd {
        /// The scene.
        scene: SceneId,
    }

    /// What `scene.insertTime` or `scene.removeTime` would do to the shots of all films.
    Question "scene.timeEffect" -> Either(&[TIME_EFFECT, REFUSED]), See, Quick,
        ["시간을 넣거나 빼면 바뀌는 샷", "What more or less time does to the shots"],
    TimeEffect {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene after which there is more time.
        t: Option<Time> => ["705600000"],
        /// How much longer it takes. Without it a part is taken out.
        d: Option<Time> => ["1411200000"],
        /// The moment of the scene at which the part begins that is taken out.
        from: Option<Time> => ["705600000"],
        /// The first moment of the scene after that.
        to: Option<Time> => ["1411200000"],
        /// Instead of both a part of a film.
        part: Option<[Time; 2]> => ["[705600000,1411200000]"],
        /// The film of which that is a part. Without it the first one.
        film: Option<FilmId>,
    }

    /// When what moves, in the time of a film, or of one of its scenes alone.
    Question "timeline.rows" -> Either(&[ROWS, REFUSED]), See, Quick,
        ["타임라인의 줄", "The rows of the timeline"],
    TimelineRows {
        /// The film.
        film: FilmId,
        /// A scene of which all is wanted, in its own time.
        scene: Option<SceneId>,
        /// Those that have a row in any case, also when they do not move or are its cameras. Of
        /// all others only the first ones do.
        chosen: Option<Vec<PlacementId>>,
        /// Only what is seen from this moment on, of the film or of the scene alone.
        from: Option<Time>,
        /// Only what is seen until then.
        to: Option<Time>,
        /// So many rows are left out at the beginning, also of those that are chosen.
        first: Option<i64> => ["0"],
        /// How many rows are wanted. Without it as many as the defaults say.
        rows: Option<i64> => ["40"],
        /// Those of which it says where they stand, also when their rows are left out.
        find: Option<Vec<PlacementId>>,
    }

    /// How fast something goes along its path and every value of it that changes with time, as
    /// lines over the time of a film, or of one of its scenes alone, with all points and keys on
    /// them. They are what one layer says.
    Question "timeline.curves" -> Either(&[CURVES, REFUSED]), See, Quick,
        ["타임라인의 선", "The lines of the timeline"],
    TimelineCurves {
        /// The film.
        film: FilmId,
        /// A scene whose own time counts.
        scene: Option<SceneId>,
        /// Whose lines. Without it those of the cameras, each only while the film looks through
        /// it.
        placement: Option<PlacementId>,
        /// The first moment of the film, or of the scene alone, that is wanted.
        from: Time,
        /// The last one.
        to: Time,
        /// In so many steps the lines go from the one to the other.
        columns: i64 => ["600"],
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// The frames of the shot at a frame of a film that come nearest to these moments of its
    /// scene. One moment can be seen several times, when the scene runs back.
    Question "film.framesAt" -> Either(&[FRAMES_AT, REFUSED]), See, Quick,
        ["씬의 때가 몇 프레임인가", "The frames of moments of a scene"],
    FramesAt {
        /// The film.
        film: FilmId,
        /// The number of any frame of the shot.
        at: i64 => ["0"],
        /// The moments of the scene.
        moments: Vec<Time>,
    }

    /// The tracks of a film, and when every sound on them begins and ends.
    Question "film.sounds" -> Either(&[FILM_SOUNDS, REFUSED]), See, Quick,
        ["영화의 소리", "The sounds of a film"],
    SoundsOf {
        /// The film.
        film: FilmId,
    }

    /// The markers of a film, and those of other films at a moment of a scene that it shows.
    Question "film.markers" -> Either(&[FILM_MARKERS, REFUSED]), See, Quick,
        ["영화의 마커", "The markers of a film"],
    MarkersOf {
        /// The film.
        film: FilmId,
    }

    /// Which moment somebody means who types one: `7:05` and `705` are 7 seconds and 5 frames,
    /// `+12` is 12 frames later, `7.2s`, `173f` and `3.2+0.5` are counted from the beginning.
    /// How long something is and how much later are read in the same way.
    Question "time.read" -> TIME_READ, See, Quick, ["친 시각 읽기", "Read a time"],
    TimeRead {
        /// What was typed.
        text: String => ["\"7:05\"", "\"+12\"", "\"7.2s\""],
        /// A moment of the film, what its first frame is called, a moment of a scene, how long
        /// something is, or how much later. Only `film` goes to the nearest frame, and `moment`
        /// is a moment of the film too.
        kind as "as": String where ["film", "moment", "start", "scene", "length", "shift"],
        /// The film, for its rate and its first timecode. Without it 24 frames in a second, from 0.
        film: Option<FilmId>,
        /// What it is now, from which `+` and `-` go on. Without it 0. Only for how much later,
        /// `-12` is 12 frames below 0, and not less than now.
        now: Option<Time>,
    }

    /// How much somebody means who types an amount: `3.2+0.5`, `50cm`, `(1+2)/4`, `50km/h`. `+12`
    /// is 12 more than now, and `-5` is 5 below 0.
    Question "amount.read" -> AMOUNT, See, Quick, ["친 값 읽기", "Read an amount"],
    AmountRead {
        /// What was typed.
        text: String => ["\"50cm\"", "\"+12\"", "\"3.2+0.5\""],
        /// What it is of. The answer is in metres, degrees, millimetres of a lens, kelvins,
        /// metres in a second, or seconds. Without a unit it is in the same, but a speed in km/h.
        kind as "as": String where ["length", "angle", "lens", "temperature", "speed", "duration", "percent", "number"],
        /// How much it is now, in the unit of the answer. `+` goes on from there.
        now: Option<f64>,
        /// The film whose frames are counted in `12f`.
        film: Option<FilmId>,
    }

    /// How much a lens sees with this sensor in a picture of this ratio, or which lens sees just
    /// so much. The picture is the largest one with that ratio out of the middle of the sensor.
    Question "camera.lens" -> LENS, See, Quick, ["화각 묻기", "How much a lens sees"],
    LensOf {
        /// How wide and how high it is, in mm.
        sensor: [f64; 2] => ["[36,24]"],
        /// The width of the picture divided by its height.
        aspect: f64 => ["1.85"],
        /// How long the lens is, in mm.
        lens: Option<f64> => ["35"],
        /// Instead of `lens` how much is to be seen, in degrees.
        angle: Option<f64>,
        /// Of what that is the angle: from left to right when nothing is said, from top to bottom,
        /// or from corner to corner.
        side: Option<String> where ["across", "up", "corner"],
    }

    /// What a camera is set to at a moment, with the filter that it has then, and which exposure
    /// value that is.
    Question "camera.exposure" -> Either(&[EXPOSED, REFUSED]), See, Quick,
        ["카메라의 노출", "The exposure of a camera"],
    ExposureOf {
        /// The camera in a scene.
        camera: PlacementId,
        /// The moment of the scene.
        t: Time,
        /// The shot that films it. Its film says how long a frame is. Without it the first film.
        shot: Option<ShotId>,
    }

    /// On what a camera is sharp at a moment, and from where to where that is.
    Question "camera.focus" -> Either(&[FOCUSED, REFUSED]), See, Quick,
        ["카메라의 초점", "The focus of a camera"],
    FocusOf {
        /// The camera in a scene.
        camera: PlacementId,
        /// The moment of the scene.
        t: Time,
        /// The shot that films it, because something can be different there alone.
        shot: Option<ShotId>,
        /// Two distances in meters that are both to be sharp: the answer says how, in `both`.
        between: Option<[f64; 2]> => ["[2,6]"],
        /// The layer that is meant. When it is not there, the uppermost that was made by hand and
        /// says it.
        into: Option<LayerId>,
    }

    /// Which hour a scene has at a moment, where the sun stands then, and what is said about it.
    Question "scene.sky" -> Either(&[SKY_AT, REFUSED]), See, Quick,
        ["씬의 하늘", "The sky of a scene"],
    SkyOf {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene.
        t: Time,
    }

    /// What the sky at an hour is made of in a scene, where its suns are at a moment, and when they
    /// come up. As long as a scene has no such sky it is what it would be made of.
    Question "scene.world" -> Either(&[WORLD_AT, REFUSED]), See, Quick,
        ["씬의 하늘의 세계", "What the sky of a scene is made of"],
    WorldOf {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene.
        t: Time,
    }

    /// How dark the corners of a scene are at a moment, and what is said about it.
    Question "scene.corners" -> Either(&[CORNERS_AT, REFUSED]), See, Quick,
        ["씬의 구석의 어둠", "How dark the corners of a scene are"],
    CornersOf {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene.
        t: Time,
    }

    /// The fog of a scene at a moment, and what is said about it.
    Question "scene.fog" -> Either(&[FOG_AT, REFUSED]), See, Quick,
        ["씬의 안개", "The fog of a scene"],
    FogOf {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene.
        t: Time,
    }

    /// What was done, the oldest step first.
    Question "history.list" -> STEPS, See, Quick, ["한 일의 목록", "What was done"],
    HistoryList {
        /// So many of the newest steps. Without it 200.
        last: Option<u32> => ["20"],
    }

    /// How much memory the steps need.
    Question "history.size" -> HISTORY_SIZE, See, Quick,
        ["한 일의 크기", "How big the history is"],
    HistorySize {}

    /// Everything that is in the project, one list for every kind of record.
    Question "project.outline" -> OUTLINE, See, Quick,
        ["프로젝트에 있는 것", "What is in the project"],
    ProjectOutline {}

    /// The ways of calculating that the project is made with, and those there are.
    Question "project.calc" -> CALC, See, Quick, ["계산법", "Ways of calculating"],
    ProjectCalc {}

    /// How much `project.setCalc` would change, without doing it: the greatest distance and
    /// turn, 24 times a second and at every moment of a path. More in between is not found.
    Question "project.tryCalc" -> Either(&[DIFFERS, REFUSED]), See, Long,
        ["계산법 바꾸면 달라지는 것", "What another way of calculating changes"],
    TryCalc {
        /// What is calculated.
        name: String where ["path", "progress", "facing", "layers", "evalOrder", "expr", "lens", "color", "light", "shadow", "sky"],
        /// The number of the way.
        to: i64 => ["1"],
    }

    /// Every field of a record, or of a group or list in it, also those that are not written.
    Question "value.fields" -> FIELDS, See, Quick, ["칸 모두", "All fields of something"],
    FieldsOf {
        /// The id of the record, `pl_…/motion` for how something moves, or `project`.
        of: String => ["\"project\""],
        /// Names and numbers that lead to the group. The first entry of a list is 0. Without it
        /// the whole record.
        path: Option<Vec<Json>> => ["[]"],
    }

    /// What a value is at a moment, and who says so.
    Question "value.explain" -> Either(&[EXPLAINED, REFUSED]), See, Quick,
        ["왜 이 값인가", "Why a value is what it is"],
    Explain {
        /// Whose value it is: something that stands in a scene.
        of: PlacementId,
        /// The way to the value.
        field: String => ["\"at.s\"", "\"body.lens\""],
        /// The moment of the scene.
        t: Time,
    }

    /// Every value of something in a scene that can change with time, and what it is at a moment.
    Question "value.overTime" -> Either(&[OVER_TIME, REFUSED]), See, Quick,
        ["시간마다 바뀌는 값 모두", "All values that can change with time"],
    OverTime {
        /// Whose values: something that stands in a scene.
        of: PlacementId,
        /// The moment of the scene.
        t: Time,
        /// The layer that is meant. When it is not there, the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Where something is wrong in the project, and what to do about it.
    Question "project.problems" -> PROBLEMS, See, Quick,
        ["작품에서 잘못된 곳", "What is wrong in the project"],
    ProjectProblems {}

    /// Finds what is in the project by a few letters of its name, the best first. Spaces and large
    /// letters do not count, a consonant stands for every syllable that begins with it, and of
    /// several words all have to be there.
    Question "project.find" -> Either(&[FOUND_THINGS, REFUSED]), See, Quick,
        ["작품에서 찾기", "Find in the project"],
    ProjectFind {
        /// What is typed. With nothing in it nothing is found.
        text: String => ["\"ㅈㄷㅊ\""],
        /// Only what is one of these. Without them everything counts.
        kinds: Option<Vec<String>> => [r#"["placement"]"#],
        /// Only what is in this scene or shows it.
        scene: Option<SceneId>,
        /// How many of them are told at most. Without it all are.
        most: Option<u32> => ["20"],
    }

    /// What is written in the project and does nothing yet.
    Question "project.sleeping" -> SLEEPING, See, Quick,
        ["적혀 있지만 아직 안 하는 것", "What does nothing yet"],
    ProjectSleeping {}

    /// Everything that can be said about the surface of an entity, and what it is now.
    Question "material.values" -> SURFACE, See, Quick,
        ["겉의 값 모두", "All values of a surface"],
    MaterialValues {
        /// The entity.
        entity: EntityId,
        /// Which part of it. A basic shape has only `main`.
        slot: Option<String>,
    }

    /// What is written about surfaces and is not seen in pictures.
    Question "material.notDrawn" -> NOT_DRAWN, See, Quick,
        ["겉에서 아직 안 보이는 것", "What is not seen of a surface"],
    MaterialNotDrawn {
        /// Only this entity, and otherwise all of them.
        entity: Option<EntityId>,
    }

    /// Everything that `entity.attach` can put into an entity, each with all its values as they are
    /// when nobody says more, and which of them keys can change.
    Question "entity.bodies" -> BODIES, See, Quick,
        ["붙일 수 있는 것", "What can be put into an entity"],
    BodiesThere {}

    /// What the shape of an entity is made of: how many points, faces and more there are, and how
    /// large it is before its scale.
    Question "entity.mesh" -> MESH, See, Quick, ["모양이 무엇으로 되어 있나", "What a shape is made of"],
    MeshOf {
        /// The entity.
        entity: EntityId,
        /// Which part of it. Without one its first shape.
        part: Option<String> => ["\"main\""],
    }

    /// The texts for people that are not there in a language, and how many texts there are.
    Question "words.missing" -> MISSING, See, Quick, ["빠진 글", "Which texts are missing"],
    WordsMissing {
        /// As it stands in the texts.
        language: String => ["\"en\""],
    }

    /// Which film plays, and the frame it is at.
    Question "play.state" -> PLAY_STATE, See, Quick, ["재생 상태", "What plays"],
    PlayStateIs {}

    /// The graphics card, and how big a picture it can make.
    Question "engine.card" -> CARD, See, Quick, ["그래픽카드", "The graphics card"],
    EngineCard {}

    /// The same color in another space, and what it looks like on a page.
    Question "color.convert" -> Either(&[CONVERTED, REFUSED]), See, Quick,
        ["색 공간 바꾸기", "A color in another space"],
    Convert {
        /// The color as it is written.
        color: Json => [r#"{"space":"srgb","v":[1,0,0]}"#],
        /// The other space.
        to: String where ["srgb", "p3", "acescg", "linear"],
        /// Whether something is made of it. Then it is never brighter than white.
        surface: Option<bool>,
    }

    /// The pictures that are on screen now, and which moment each of them shows.
    Question "engine.views" -> VIEWS, See, Quick, ["화면의 그림들", "The pictures on screen"],
    EngineViews {}

    /// The parts that the big picture was made of when somebody asked for this before, one after
    /// another. Whoever asks lets the next picture be measured.
    Question "engine.passes" -> PASSES, See, Quick, ["그림의 단계", "The parts of a picture"],
    EnginePasses {}

    /// Begins a new project, made by the commands that have this name among the defaults.
    App "project.new" -> NOTHING, Edit, Quick, ["새 프로젝트", "New project"] when ["engine"],
    NewProject {
        /// What those commands are called.
        kind: String => ["\"3d\""],
        /// What they ask for, by name. What is not there is as they say.
        with: Option<Json> => ["{}"],
    }

    /// Opens the film that comes with this program, as new as the first time.
    App "project.openExample" -> NOTHING, Edit, Quick, ["예제 열기", "Open the example"] when ["engine"],
    OpenExample {}

    /// Lets somebody choose a project, and opens it. Nothing is saved in it.
    App "project.open" -> NOTHING, Person, Long, ["프로젝트 열기", "Open a project"] when ["engine"],
    OpenProject {}

    /// Lets somebody choose a folder. From then on everything is saved there. The open project goes
    /// along into an empty one, and where it was before it stays as it is.
    App "project.openFolder" -> NOTHING, Person, Long,
        ["폴더 열고 저장", "Open a folder to save in"] when ["engine", "folder"],
    OpenFolder {}

    /// Opens the folder again that the last visit ended with, and goes on saving there. The
    /// browser can ask first whether it may. Nothing is changed when no project is there any more.
    App "project.reopenFolder" -> NOTHING, Person, Long,
        ["지난번 폴더 다시 열기", "Open the last folder again"] when ["engine", "again"],
    ReopenFolder {}

    /// Saves the project in this browser from then on, with all that was done to it. The folder
    /// it was in stays as it is, and so does what another tab made of it after it took it over.
    App "project.keepInBrowser" -> NOTHING, Edit, Quick,
        ["브라우저에 두기", "Keep it in this browser"] when ["engine"],
    KeepInBrowser {}

    /// Goes on with the project in this tab when another tab has it. That one saves everything
    /// first, and from then on only shows it.
    App "project.editHere" -> NOTHING, Edit, Quick, ["여기서 편집", "Edit here"] when ["engine"],
    EditHere {}

    /// Gives up what could not be saved here after another tab took the project over, and shows
    /// what that one does.
    App "project.followOther" -> NOTHING, Edit, Quick,
        ["다른 탭 따라 보기", "Follow the other tab"] when ["engine"],
    FollowOther {}

    /// Lets somebody choose a picture, and keeps its file with the project. Nothing has it on it
    /// yet: `entity.setMaterial` does that with the `asset` it says.
    App "picture.add" -> NOTHING, Person, Long, ["그림 넣기", "Add a picture"] when ["engine"],
    AddPicture {}

    /// Lets somebody choose a WAV, FLAC, MP3, M4A, AAC, OGG or OPUS file, keeps it with the project
    /// and lets it begin at the frame of the film that is on screen. An effect or somebody who speaks
    /// goes along with the shot there, and music and ambience with the film.
    App "sound.add" -> NOTHING, Person, Long, ["소리 파일 넣기", "Add a sound file"]
        when ["engine", "film"],
    AddSound {
        /// The track. Without it that of the chosen sound, or the first one, or a new one.
        track: Option<TrackId>,
    }

    /// Makes one file out of all sounds of the film to listen to here. It goes on beside the work,
    /// and what is changed after that is not in it.
    App "sound.listen" -> NOTHING, See, Long, ["소리 들어 보기", "Listen to the film"]
        when ["engine", "film"],
    Listen {}

    /// Shows the projects that are kept in this browser, the newest first. Doing it again reads
    /// the list again.
    App "project.list" -> PROJECTS, See, Quick, ["작품 목록", "Projects"] when ["engine"],
    ListProjects {}

    /// Opens a project that is kept in this browser as it was left, with its history. The open
    /// one is saved first.
    App "project.openEarlier" -> NOTHING, Edit, Long,
        ["앞 작품 열기", "Open an earlier project"] when ["engine"],
    OpenEarlier {
        /// Its id in the list of projects.
        project: String => ["\"br_…\""],
    }

    /// Gives a project that is kept in this browser away as one file, just as it is there. That
    /// also works for one that cannot be opened.
    App "project.downloadEarlier" -> NOTHING, Export, Quick,
        ["앞 작품 내려받기", "Download an earlier project"] when ["engine"],
    DownloadEarlier {
        /// Its id in the list of projects.
        project: String => ["\"br_…\""],
    }

    /// Gives the project away as one file.
    App "project.download" -> NOTHING, Export, Quick, ["프로젝트 내려받기", "Download the project"] when ["engine"],
    Download {}

    /// Shows where and when the project was saved and how big it is, or hides it.
    App "project.saved" -> NOTHING, See, Quick, ["저장 상태 보기", "Show how it is saved"] when ["saved"],
    ShowSaved {}

    /// Starts the engine again after it stopped, with everything that was done.
    App "engine.restart" -> NOTHING, See, Long, ["엔진 다시 켜기", "Restart the engine"],
    Restart {}

    /// Shows the panels for one sort of work.
    App "room.enter" -> NOTHING, See, Quick, ["방 바꾸기", "Enter a room"],
    EnterRoom {
        /// The room.
        room: String where ["make", "place", "move", "shoot", "join", "sound", "color"],
    }

    /// Chooses what the panels are about.
    App "view.choose" -> NOTHING, See, Quick, ["고르기", "Choose"],
    Choose {
        /// An entity, something in a scene, a shot or a sound. An empty text is nothing.
        id: String,
        /// Whether the others stay chosen. Then one that is chosen already is no more.
        more: Option<bool>,
    }

    /// Chooses what the picture shows at a point.
    App "view.chooseAt" -> NOTHING, See, Quick,
        ["그림의 한 점에 있는 것 고르기", "Choose what is at a point"] when ["scene"],
    ChooseAt {
        /// The point of the picture, from (0, 0) at the top left to (1, 1).
        point: [f64; 2] => ["[0.5,0.5]"],
        /// Whether the others stay chosen. Then one that is chosen already is no more.
        more: Option<bool>,
        /// Whether that can be something pinned. Without it it cannot.
        pinned: Option<bool>,
    }

    /// Chooses all that is seen in a part of the picture and not pinned.
    App "view.chooseIn" -> NOTHING, See, Quick,
        ["네모 안의 것 고르기", "Choose what is in a box"] when ["scene"],
    ChooseIn {
        /// Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y.
        r#box as "box": [f64; 4] => ["[0.2,0.2,0.6,0.5]"],
        /// Whether the others stay chosen. Then these are no more when all of them are already.
        more: Option<bool>,
        /// Whether what is all behind something else is chosen too.
        covered: Option<bool>,
    }

    /// Chooses a point of the path of what is chosen.
    App "point.choose" -> NOTHING, See, Quick, ["지점 고르기", "Choose a point of a path"] when ["moves"],
    ChoosePoint {
        /// The point. An empty text is none.
        point: String => ["\"pt_…\""],
        /// Whether the others stay chosen. Then one that is chosen already is no more.
        more: Option<bool>,
    }

    /// Goes to a frame of the film.
    App "view.frame" -> NOTHING, See, Quick, ["프레임으로 가기", "Go to a frame"] when ["filmSeen"],
    GoToFrame {
        /// Its number. The first one is 0.
        n: i64,
    }

    /// Goes to a moment of the scene.
    App "view.time" -> NOTHING, See, Quick, ["순간으로 가기", "Go to a moment"] when ["sceneSeen"],
    GoToTime {
        /// In seconds.
        seconds: f64,
    }

    /// Chooses the part of a scene that `shot.insert`, `shot.overwrite` and `shot.replace` put
    /// into a film when nobody says which. That is no change of the project.
    App "view.setPart" -> NOTHING, See, Quick, ["씬의 구간 정하기", "Choose a part of the scene"] when ["sceneSeen"],
    SetPart {
        /// The scene that is seen alone.
        scene: SceneId,
        /// The moment at which the part begins.
        from: Option<Time>,
        /// The moment at which it ends.
        to: Option<Time>,
    }

    /// Looks at a scene, or at a film.
    App "view.scene" -> NOTHING, See, Quick, ["씬이나 영화 보기", "Look at a scene"],
    LookAt {
        /// The scene or the film. An empty text is the film that is chosen.
        id: String,
    }

    /// Chooses the film that the timeline and everything else is about, and looks at it.
    App "film.choose" -> NOTHING, See, Quick, ["영화 고르기", "Choose a film"],
    ChooseFilm {
        /// The film.
        id: FilmId,
    }

    /// Looks through a camera of the scene.
    App "view.camera" -> NOTHING, See, Quick, ["카메라로 보기", "Look through a camera"] when ["camera"],
    LookThrough {
        /// The camera in the scene. An empty text is the one of the shot.
        id: String,
    }

    /// Looks from somewhere else, around what is in the middle now. The project stays as it is.
    App "view.look" -> NOTHING, See, Quick, ["둘러보기", "Look around"] when ["scene"],
    LookAround {
        /// So many points of the screen to the right.
        x: Option<f64> => ["40"],
        /// So many points of the screen down.
        y: Option<f64>,
        /// How far the wheel goes. Less than 0 is nearer.
        nearer: Option<f64>,
        /// How far the picture is drawn along, to the right and down, in percent of its size.
        along: Option<[f64; 2]>,
        /// Whether it can go through the ground. Without it, it stops above that.
        through: Option<bool>,
    }

    /// Looks from where all of the scene can be seen, or all of what is chosen, in the same
    /// direction. The project stays as it is.
    App "view.fit" -> NOTHING, See, Quick, ["모두 보이게", "See all of it"] when ["scene"],
    FitView {
        /// What has to be seen.
        what: String where ["all", "chosen"],
    }

    /// Takes something from the library in hand. The next press on a picture puts it there.
    App "placement.hold" -> NOTHING, See, Quick, ["손에 들기", "Take in hand"] when ["entity", "scene"],
    HoldEntity {
        /// What to put there.
        entity: EntityId => ["\"en_…\""],
    }

    /// Chooses how different things are from each other that a hand puts into a scene.
    App "placement.vary" -> NOTHING, See, Quick, ["하나마다 다르게", "Make each one differ"],
    VaryPlaced {
        /// Up to so many degrees each is turned to either side, from 0 to 180.
        turn: Option<f64> => ["15"],
        /// Up to such a part of its size each is larger or smaller, from 0 to 0.9.
        size: Option<f64> => ["0.1"],
    }

    /// Goes into something that is made of others, to see and change what is in it. What is
    /// changed there changes everywhere it stands.
    App "view.inside" -> NOTHING, See, Quick, ["묶음 안으로", "Go into it"] when ["group"],
    GoInside {
        /// Into what: something in a scene, or else the entity.
        placement: Option<PlacementId>,
        /// The entity, when it stands nowhere or nobody says where.
        entity: Option<EntityId>,
    }

    /// Goes out of it again, to where somebody was before.
    App "view.outside" -> NOTHING, See, Quick, ["묶음 밖으로", "Go out of it"] when ["inside"],
    GoOutside {
        /// So many steps, when it is in others. Without it one.
        steps: Option<u32> => ["2"],
    }

    /// Goes back to what was seen before somebody looked around.
    App "view.back" -> NOTHING, See, Quick, ["보던 곳으로", "Back to where you were"] when ["around"],
    LookBack {}

    /// Chooses what the small picture beside the big one shows.
    App "view.small" -> NOTHING, See, Quick, ["작은 그림 고르기", "Choose the small picture"] when ["small"],
    ChooseSmall {
        /// The scene from above, or what is chosen, alone.
        what: String where ["above", "chosen"],
    }

    /// Shows in the big picture what the small one shows, and the other way round.
    App "view.swap" -> NOTHING, See, Quick, ["바꿔 크게", "Swap the pictures"] when ["beside"],
    SwapPictures {}

    /// Folds the small picture away, or shows it again.
    App "view.hide" -> NOTHING, See, Quick, ["작은 그림 접기", "Show or hide the small picture"] when ["small"],
    HideSmall {}

    /// Moves what the plan shows.
    App "plan.pan" -> NOTHING, See, Quick, ["평면도 밀기", "Move the plan"] when ["plan"],
    PanPlan {
        /// So many meters to the right of what is in its middle now.
        x: Option<f64> => ["2"],
        /// So many meters farther up in it.
        y: Option<f64>,
    }

    /// Shows more or less in the plan.
    App "plan.zoom" -> NOTHING, See, Quick, ["평면도 넓이", "Zoom the plan"] when ["plan"],
    ZoomPlan {
        /// So many meters from left to right, from 0.01 to 100000.
        across: f64 => ["20"],
    }

    /// Lets a hand on the picture move the camera that it is seen by, or ends that. A drag turns
    /// it, with Shift it goes to the side and up and down, and with Alt around what is in the
    /// middle. The wheel goes nearer to what is under the mouse, and with Ctrl it takes another
    /// lens. With Ctrl and Alt it does both, so that what is in the middle stays as large while
    /// everything behind it changes. The arrow keys go one step.
    App "view.aim" -> NOTHING, See, Quick, ["구도 잡기", "Aim the camera"] when ["aimed"],
    AimByHand {
        /// What a drag without any key does, or a press that says on what the camera is sharp.
        /// Without it this begins, or ends.
        with: Option<String> where ["turn", "shift", "nearer", "lean", "dolly", "focus"],
    }

    /// Takes the next lens for the camera on screen that is longer: 18, 25, 35, 50, 75 or 100 mm.
    App "view.nextLens" -> NOTHING, Edit, Quick, ["다음 렌즈", "Take the next lens"] when ["aimed"],
    NextLens {
        /// Takes the next one that is shorter instead.
        back: Option<bool>,
    }

    /// Shows lines over what a camera sees that help to place things. They are in no film.
    App "view.setGuides" -> NOTHING, See, Quick, ["안내선", "Show guide lines"],
    SetGuides {
        /// Without it the other way round, or on when something else is given.
        on: Option<bool>,
        /// Lines that divide it into three parts each way. At first they are there.
        thirds: Option<bool>,
        /// A cross in its middle.
        middle: Option<bool>,
        /// Up to where every screen shows it, and up to where letters are safe.
        safe: Option<bool>,
        /// What of it would be left in pictures of these ratios, as `9:16` or `2.39`. Two at most.
        frames: Option<Vec<String>> => ["[\"9:16\"]"],
    }

    /// Says which shots change, when something is about a camera that several are taken with.
    App "camera.decide" -> NOTHING, Edit, Quick,
        ["어느 샷이 바뀌나", "Say which shots change with their camera"] when ["asked"],
    Decide {
        /// Only the one on screen, which gets a camera of its own for it, or all of them. For all
        /// it counts until another shot is on screen. `none` leaves it as it is.
        shots: String where ["thisShot", "all", "none"],
    }

    /// Shows all of the scene in the plan, or all of what is chosen.
    App "plan.fit" -> NOTHING, See, Quick, ["평면도에 담기", "Fit the plan"] when ["plan"],
    FitPlan {
        /// What has to be in it.
        what: String where ["all", "chosen"],
    }

    /// Looks at the plan more from the side, or straight down again.
    App "plan.turn" -> NOTHING, See, Quick, ["평면도 기울이기", "Tilt the plan"] when ["plan"],
    TurnPlan {
        /// So many degrees from straight down, up to 89. Without it from the side, or back.
        tilt: Option<f64> => ["45"],
        /// So many degrees around what is in the middle.
        turn: Option<f64>,
    }

    /// Leaves out of the plan what is higher than this, like the roof of a house.
    App "plan.cut" -> NOTHING, See, Quick, ["평면도에서 위를 자르기", "Cut off the plan"] when ["plan"],
    CutPlan {
        /// In meters. Without it everything is seen.
        height: Option<f64> => ["2.5"],
    }

    /// Chooses how well pictures are drawn on this screen. Files have their own quality.
    App "view.quality" -> NOTHING, See, Quick, ["그림의 화질", "Choose the quality on screen"],
    ViewQuality {
        /// The name of a set of the numbers below, such as those that the app comes with. With
        /// "own" they stay as they are, and each can be another one.
        quality: Option<String> => ["\"best\""],
        /// How many points there are on every side, compared with the screen, from 0.1 to 1.
        points: Option<f64> => ["0.5"],
        /// How often the edges in every point are looked at, 1 or 4.
        samples: Option<i64> => ["4"],
        /// Along how many lines every point looks for what makes a corner dark, from 0 to 16.
        ways: Option<i64> => ["2"],
        /// How far they go at most, as a part of the height of the picture, from 0.01 to 1.
        within: Option<f64> => ["0.5"],
        /// How many points a sun has for its shadows for each of the picture, from 0.25 to 4. The
        /// shadows of a lamp are no finer than those of a sun would be.
        shadows: Option<f64> => ["2"],
        /// How wide the soft edge of a shadow of a sun can get, in such points, from 2 to 64.
        soft: Option<f64> => ["32"],
        /// How many points a lamp can have for its shadows on every side, from 64 to 8192.
        lamps: Option<f64> => ["2048"],
        /// How bright a white surface still is where the light of a lamp ends that has no end of
        /// its own. White is 1, and it goes from 0.00001 to 0.1.
        faint: Option<f64> => ["0.0005"],
        /// At how many places every point looks for what is out of focus over it, from 0 to 256.
        /// With 0 all is sharp.
        blur: Option<i64> => ["32"],
        /// Half of the largest circle that a point gets then, as a part of the height of the
        /// picture, from 0.001 to 0.5. What is even more out of focus stays like that.
        widest: Option<f64> => ["0.04"],
        /// At how many places every point looks for what moves over it while the shutter is open,
        /// from 0 to 256. With 0 nothing is spread.
        streaks: Option<i64> => ["24"],
        /// How far something is spread at most, as a part of the height of the picture, from
        /// 0.001 to 0.5.
        longest: Option<f64> => ["0.1"],
        /// Of how many pictures it becomes the mean while nothing moves, from 1 to 1024.
        pictures: Option<i64> => ["16"],
    }

    /// Shows where everything goes over what is filmed too, or only what is chosen again. In the
    /// plan all of it is always seen, with a mark for every frame or every few.
    App "view.paths" -> NOTHING, See, Quick, ["모든 길 보기", "Show all paths"],
    ShowPaths {
        /// Without it the other way round.
        all: Option<bool>,
    }

    /// Lets the way that is being drawn go on to a point of the picture.
    App "path.to" -> NOTHING, Edit, Quick, ["다음 자리로", "Go on to a point"] when ["drawing"],
    PathTo {
        /// The point of what is filmed, from (0, 0) at the top left to (1, 1).
        point: [f64; 2] => ["[0.5,0.5]"],
        /// Which of the surfaces there, one behind the other, the first being 0.
        nth: Option<i64> => ["1"],
        /// So many meters higher than that.
        higher: Option<f64> => ["2"],
        /// So many meters to the right the middle of the way there is bent, below 0 to the left.
        aside: Option<f64> => ["1"],
    }

    /// Takes the last place of the way that is being drawn back. When there is none it is over.
    App "path.back" -> NOTHING, Edit, Quick, ["마지막 자리 빼기", "Take the last place back"] when ["drawing"],
    PathBack {}

    /// Ends the way that is being drawn. It is one step.
    App "path.finish" -> NOTHING, Edit, Quick, ["그리기 끝내기", "Finish the way"] when ["drawing"],
    PathFinish {}

    /// Gives up the way that is being drawn, as if nothing had been.
    App "path.cancel" -> NOTHING, Edit, Quick, ["그리기 그만두기", "Give up the way"] when ["drawing"],
    PathCancel {}

    /// Shows how what is chosen stands some frames before and after, faintly over the picture and
    /// the plan, or how all that moves does when nothing is chosen. While the film plays it is
    /// not there.
    App "view.setOnion" -> NOTHING, See, Quick, ["잔상 보기", "Show the frames before and after"],
    SetOnion {
        /// Without it the other way round, or on when one of the numbers is given.
        on: Option<bool>,
        /// How many before and as many after, from 1 to 10.
        count: Option<i64> => ["3"],
        /// How many frames from one to the next, from 1 to 240.
        every: Option<i64> => ["6"],
    }

    /// Puts stripes where so much light comes that all is white and nothing can be seen any more.
    /// They are in no film.
    App "view.setStripes" -> NOTHING, See, Quick, ["넘친 곳 보기", "Show what is too bright"],
    SetStripes {
        /// Without it the other way round.
        on: Option<bool>,
    }

    /// Puts arrows for all three axes and squares for two of them at what is chosen. A hand moves
    /// it exactly so with them. Without them there is only the arrow for its height.
    App "view.setArrows" -> NOTHING, See, Quick, ["정밀하게 옮기기", "Show the arrows that move exactly"],
    SetArrows {
        /// Without it the other way round.
        on: Option<bool>,
    }

    /// Whether several things are turned and sized together around their middle, or each around its
    /// own.
    App "view.setTogether" -> NOTHING, See, Quick,
        ["함께 돌리기", "Turn and size several together"],
    SetTogether {
        /// Without it the other way round.
        on: Option<bool>,
    }

    /// Shows below a row of the timeline how fast that goes and each of its values that changes, as
    /// lines. A hand can take what somebody said there up and down and to another moment.
    App "view.unfold" -> NOTHING, See, Quick, ["줄 펼치기", "Unfold a row of the timeline"],
    UnfoldRow {
        /// Whose row. Without it that of the cameras.
        placement: Option<PlacementId>,
        /// Without it the other way round.
        on: Option<bool>,
    }

    /// Says from where to where a line of an unfolded row goes, from its bottom to its top.
    App "view.setLane" -> NOTHING, See, Quick,
        ["선의 높이 범위", "What a line has room for"],
    SetLane {
        /// Whose row it is. Without it that of the cameras.
        placement: Option<PlacementId>,
        /// The way to the value, or `speed`. The speed is in km/h here.
        field: String => ["\"at.s\"", "\"speed\""],
        /// The value at the bottom. Without both there is room for what the line needs.
        low: Option<f64> => ["0"],
        /// The value at the top.
        high: Option<f64> => ["2"],
    }

    /// What a hand moves goes to something exact that is near. Ctrl turns that round as long as it
    /// is down. Everything that is not said stays as it was. With nothing at all that is turned on
    /// or off, and `moments` with it.
    App "view.setSnap" -> NOTHING, See, Quick, ["붙기", "Snap to something exact"],
    SetSnap {
        /// Without it the other way round, or on when something else is said.
        on: Option<bool>,
        /// So many meters are a step, up to 100, or 0 for no steps. At first 0.
        grid: Option<f64> => ["0.5"],
        /// Sides and middles go to those of others. At first they do.
        things: Option<bool>,
        /// It goes onto what is under the hand, when it is only one. At first it does not.
        onto: Option<bool>,
        /// In the timeline a moment goes to another one that is near, whatever `on` says. With Alt
        /// and Shift it goes anywhere, also between two frames. At first it does that.
        moments: Option<bool>,
    }

    /// Lists only what the shot on screen shows of its scene: what is seen in any of its frames,
    /// its own camera, and all light and sound.
    App "view.onlyInShot" -> NOTHING, See, Quick,
        ["이 샷에 나오는 것만", "List only what this shot shows"] when ["filmSeen"],
    OnlyInShot {
        /// Without it the other way round.
        on: Option<bool>,
    }

    /// Shows a part of the time in the timeline as wide as there is room. Without anything it is
    /// all of the film, or of the scene that is seen alone.
    App "view.setTimeline" -> NOTHING, See, Quick,
        ["타임라인 늘려 보기", "Show a part of the timeline"] when ["film"],
    SetTimeline {
        /// From this moment on. Without it, but with an end, from the beginning on.
        from: Option<Time>,
        /// Until then. Without it, but with a beginning, until the end.
        to: Option<Time>,
        /// So many times as wide as now, around the moment on screen.
        times: Option<f64> => ["2"],
    }

    /// Opens a second window that shows one of these, or closes it.
    App "window.second" -> NOTHING, See, Quick, ["두 번째 창", "Open a second window"],
    SecondWindow {
        /// What it shows. The panels go there and come back when it is closed.
        shows: String where ["picture", "timeline", "library", "none"],
    }

    /// Takes the tool that cuts a shot where it is pressed, or puts it away.
    App "view.tool" -> NOTHING, See, Quick, ["자르기 도구", "Take the cut tool"],
    TakeTool {}

    /// Begins to trim the shots of the film with the keys, or ends it: at the place between two
    /// shots that is chosen, or the nearest one. The first beginning and the last end count too.
    App "trim.start" -> NOTHING, See, Quick, ["자판으로 손질하기", "Trim with the keys"] when ["engine", "filmSeen"],
    TrimStart {
        /// Without it the other way round.
        on: Option<bool>,
    }

    /// Goes to another place where a shot begins or ends, and trims there.
    App "trim.go" -> NOTHING, See, Quick, ["다음 자른 곳으로", "Go to the next cut"] when ["trimming"],
    TrimGo {
        /// How many places. Below 0 it goes back.
        by: i64 => ["1", "-1"],
    }

    /// What is trimmed there: the end of the shot before it, the beginning of the one after it,
    /// or both, and then the film stays as long as it is.
    App "trim.side" -> NOTHING, See, Quick, ["손질할 쪽 고르기", "Choose what is trimmed"] when ["trimming"],
    TrimSide {
        /// Which one.
        side: String where ["front", "back", "both"],
    }

    /// Lets it come later or earlier. Several that follow at once are one step.
    App "trim.by" -> NOTHING, Edit, Quick, ["몇 프레임 손질하기", "Trim by some frames"] when ["trimming"],
    TrimBy {
        /// How many frames later. Below 0 it is earlier.
        frames: i64 => ["1", "-10"],
    }

    /// Plays what is around it again and again, or ends that.
    App "trim.around" -> NOTHING, See, Quick, ["둘레 되풀이하기", "Play around the cut"] when ["trimming"],
    TrimAround {}

    /// Shows two pictures while shots are trimmed: the end of the one before and the beginning of
    /// the one after it, or the first and the last one of a shot that shows something else then.
    App "trim.two" -> NOTHING, See, Quick, ["두 그림을 함께 보기", "Two pictures while trimming"] when ["engine"],
    TrimTwo {
        /// Whether there are two. Without it, and without `over`, the other way round.
        on: Option<bool>,
        /// Whether one lies on the other, so that both are seen half.
        over: Option<bool>,
    }

    /// Makes a panel bigger or smaller.
    App "layout.resize" -> NOTHING, See, Quick, ["칸 크기 바꾸기", "Resize a panel"],
    ResizePanel {
        /// Which one.
        edge: String where ["left", "right", "bottom"],
        /// In points of the screen.
        size: f64 => ["300"],
    }

    /// Shows what the program is busy with, or hides it.
    App "jobs.show" -> NOTHING, See, Quick, ["하는 일 보기", "Show or hide the jobs"],
    ShowJobs {}

    /// Fetches the part of the engine that reads pictures and writes videos. That comes by itself
    /// when something needs it, and once it is here no connection is needed any more.
    App "part.fetch" -> NOTHING, See, Long, ["그림과 비디오 조각 받기", "Get what reads pictures and writes videos"],
    FetchPart {}

    /// Goes to what is wrong and shows what to do about it. Doing it again hides that.
    App "problems.show" -> NOTHING, See, Quick, ["잘못된 곳 보기", "Show a problem"],
    ShowProblem {
        /// Its number in the list, from 0 on. Without it the first one.
        problem: Option<i64> => ["0"],
    }

    /// Shows older steps.
    App "history.more" -> NOTHING, See, Quick, ["기록 더 보기", "Show older steps"],
    ShowMore {}

    /// Shows this list of everything that can be done, or hides it.
    App "all.show" -> NOTHING, See, Quick, ["모든 일 보기", "Show or hide all commands"],
    ShowAll {}

    /// Shows what is done where nobody says anything, and which numbers stand behind a name, or
    /// hides it.
    App "defaults.show" -> NOTHING, See, Quick, ["기본값 보기", "Show or hide the defaults"],
    ShowDefaults {}

    /// Says all of that.
    App "defaults.list" -> DEFAULTS, See, Quick, ["기본값 목록", "List the defaults"],
    ListDefaults {}

    /// Puts another value there, or something more into a group like `quality/sets`. What was
    /// made before stays as it is.
    App "defaults.set" -> NOTHING, See, Quick, ["기본값 바꾸기", "Change a default"],
    SetDefault {
        /// Where: the names from the outside to the inside.
        path: String => ["\"new/fog/density\""],
        /// What is there from now on.
        value: Json => ["0.02"],
    }

    /// Takes a default away, such as one more set. What is needed stays.
    App "defaults.delete" -> NOTHING, See, Quick, ["기본값 지우기", "Delete a default"],
    DeleteDefault {
        /// Where: the names from the outside to the inside.
        path: String => ["\"quality/sets/fast\""],
    }

    /// Makes a default, or all of them, as the app has it.
    App "defaults.reset" -> NOTHING, See, Quick, ["기본값 처음대로", "Reset the defaults"],
    ResetDefaults {
        /// Where. Without it, all of them.
        path: Option<String> => ["\"new/fog\""],
    }

    /// Gives the defaults away as the files that `kino --defaults` takes.
    App "defaults.download" -> NOTHING, Export, Quick, ["기본값 내려받기", "Download the defaults"],
    DownloadDefaults {}

    /// Lets somebody choose such files, one or more, and takes them.
    App "defaults.open" -> NOTHING, Person, Long, ["기본값 파일 열기", "Open files with defaults"],
    OpenDefaults {}

    /// Chooses something from the list of everything that can be done.
    App "all.choose" -> NOTHING, See, Quick, ["모든 일에서 고르기", "Choose from all commands"],
    ChooseName {
        /// Its name.
        name: String => ["\"shot.add\""],
    }

    /// Writes the arguments for what is chosen in that list.
    App "all.type" -> NOTHING, See, Quick, ["인자 적기", "Write the arguments"] when ["list"],
    TypeArgs {
        /// As JSON.
        text: String => ["\"{}\""],
    }

    /// Does what is chosen in that list.
    App "all.do" -> NOTHING, See, Quick, ["고른 일 하기", "Do what is chosen"] when ["list"],
    DoChosen {}

    /// Finds anything that can be done and does it. When it is open already it is closed.
    App "find.open" -> NOTHING, See, Quick, ["할 일 찾기", "Find something to do"],
    OpenFind {
        /// What to look for. Then it stays open.
        text: Option<String>,
    }

    /// Finds what is in the project by its name. It begins with the scene on screen, and done once
    /// more it looks in all scenes, and then only in that one again.
    App "find.things" -> NOTHING, See, Quick, ["이름으로 찾기", "Find a thing"],
    FindThings {
        /// What to look for.
        text: Option<String> => ["\"ㅈㄷㅊ\""],
        /// Whether all scenes count, or only the one on screen.
        all: Option<bool>,
        /// `false` closes it.
        on: Option<bool>,
    }

    /// Goes to something in the project and chooses it. The plan goes there, and what is filmed
    /// stays as it is.
    App "find.show" -> NOTHING, See, Quick, ["찾은 것으로 가기", "Go to what was found"],
    ShowFound {
        /// The id of it.
        id: String => ["\"pl_…\""],
        /// Whether another scene may come on screen for that.
        leave: Option<bool>,
    }

    /// Tells what a button does and when it can be pressed.
    App "help.show" -> NOTHING, See, Quick, ["도움말 보기", "Explain a button"],
    ShowHelp {
        /// The name of what it does. Without it the help is closed.
        name: Option<String> => ["\"shot.add\""],
    }

    /// Plays a film from where it is, or stops it.
    App "play.toggle" -> PLAYS, See, Quick, ["재생하고 멈추기", "Play or stop"] when ["engine", "filmSeen"],
    Toggle {
        /// The film.
        film: FilmId,
    }

    /// Goes to a moment of a film, also while it plays.
    App "play.seek" -> PLAYS, See, Quick, ["재생 머리 옮기기", "Go to a moment of a film"] when ["engine", "filmSeen"],
    Seek {
        /// The film.
        film: FilmId,
        /// The moment of the film.
        t: Time,
    }

    /// Plays a film from where it is so many times as fast, or backwards. As it is, it plays 1.
    App "play.shuttle" -> PLAYS, See, Quick, ["빠르기 정해 재생하기", "Play faster, slower or backwards"] when ["engine", "filmSeen"],
    Shuttle {
        /// The film.
        film: FilmId,
        /// From 0.1 to 32, and below 0 backwards.
        rate: f64 => ["-1", "2"],
    }

    /// Chooses the part of a film that comes again and again. That is no change of the project.
    App "play.setRange" -> PLAYS, See, Quick, ["되풀이할 구간 정하기", "Choose the part to repeat"] when ["engine", "filmSeen"],
    SetRange {
        /// The film.
        film: FilmId,
        /// The first moment. Without it, where the film begins.
        from: Option<Time>,
        /// Its last one. The frame that is seen then is in it too. Without it, where the film ends.
        to: Option<Time>,
    }

    /// Begins again at the end of that part, or at the end of the film when there is none.
    App "play.loop" -> PLAYS, See, Quick, ["되풀이하기", "Play again and again"] when ["engine", "filmSeen"],
    Loop {
        /// Without it the other way than now.
        on: Option<bool>,
    }

    /// Whether a film that plays is heard, and how much later that is than this computer says.
    /// Nothing in the project and in its files changes. Every browser keeps its own delay.
    App "play.setSound" -> NOTHING, See, Quick, ["소리 켜고 끄기", "Hear the film, or not"] when ["engine"],
    SetSound {
        /// Without it and without `late` the other way round.
        on: Option<bool>,
        /// In milliseconds, from -300 to 300. With speakers that have no cable it can be a lot.
        late: Option<f64> => ["120"],
    }

    /// Stops, and goes some frames on or back.
    App "play.step" -> NOTHING, See, Quick, ["몇 프레임 옮기기", "Go some frames on or back"] when ["engine", "filmSeen"],
    StepFrames {
        /// How many. Below 0 it goes back.
        frames: i64 => ["1", "-10"],
    }

    /// Stops, and goes to where a shot before or after this moment begins.
    App "play.toShot" -> NOTHING, See, Quick, ["앞뒤 샷으로 가기", "Go to the shot before or after"] when ["engine", "filmSeen"],
    ToShot {
        /// How many shots. Below 0 it goes back, first of all to where this one begins.
        by: i64 => ["1", "-1"],
    }

    /// Stops, and goes to when what is chosen comes to a point of its path before or after this
    /// moment, within the shot.
    App "play.toPoint" -> NOTHING, See, Quick, ["앞뒤 지점으로 가기", "Go to the point before or after"] when ["engine", "filmSeen", "here"],
    ToPoint {
        /// How many points. Below 0 it goes back.
        by: i64 => ["1", "-1"],
    }

    /// Stops, and goes to the first frame of the film.
    App "play.toStart" -> NOTHING, See, Quick, ["처음으로 가기", "Go to the start"] when ["engine", "filmSeen"],
    ToStart {}

    /// Stops, and goes to the last frame of the film.
    App "play.toEnd" -> NOTHING, See, Quick, ["끝으로 가기", "Go to the end"] when ["engine", "filmSeen"],
    ToEnd {}

    /// Shows nothing but the picture that is filmed, on the whole screen, or ends that.
    App "view.full" -> NOTHING, See, Quick, ["크게 보기", "Watch on the whole screen"] when ["engine"],
    FullView {
        /// Without it the other way than now.
        on: Option<bool>,
    }

    /// Stops what plays.
    App "play.stop" -> PLAYS, See, Quick, ["멈추기", "Stop"] when ["engine"],
    Stop {}

    /// Shows how a film becomes a file, or hides it.
    App "export.open" -> NOTHING, See, Quick, ["내보내기 열기", "Show or hide the export"],
    OpenExport {}

    /// Chooses how big a video and the pictures are. What cannot be as big as the film becomes as
    /// big as it can.
    App "export.size" -> NOTHING, See, Quick, ["내보낼 크기", "Choose the size to export"],
    ExportSize {
        /// As big as the film, or how many points the shorter side has.
        short: String => ["\"film\""],
    }

    /// Chooses what of the film goes into a file.
    App "export.part" -> NOTHING, See, Quick, ["내보낼 부분", "Choose what of the film to export"] when ["film"],
    ExportPart {
        /// All of the film, the shots that are chosen then, or what is between two moments.
        what: String where ["film", "shots", "range"],
        /// The first moment of a range. Without it, as before.
        from: Option<Time>,
        /// Its last one. The frame that is seen then is in it too. Without it, as before.
        to: Option<Time>,
    }

    /// Chooses how large the file of a video becomes, which codec it has, and how much is done for
    /// every picture. What is left out stays as it is.
    App "export.how" -> NOTHING, See, Quick, ["비디오 파일 종류", "Choose the kind of video file"],
    ExportHow {
        /// How large the file becomes, by a name that the defaults have for that, such as `small`.
        quality: Option<String> => ["\"normal\""],
        /// How many bits each point of a picture gets, more than 0. Then it is called `own`.
        bits: Option<f64> => ["0.2"],
        /// So many times as much noise is in an AAC as nobody hears, more than 0.
        noise: Option<f64> => ["1"],
        /// The codec, or `any` for the first one that works here: H.264 opens in most places.
        codec: Option<String> where ["any", "H.264", "VP9", "AV1"],
        /// What its sound is: AAC, which every program knows, or FLAC, of which nothing is lost.
        sound: Option<String> where ["AAC", "FLAC"],
        /// How good its pictures are, by a name that the defaults have for that. All that follows
        /// is what such a name stands for, and with another number it is called `own`.
        look: Option<String> => ["\"good\""],
        /// How often the edges in every point of its pictures are looked at, 1 or 4.
        samples: Option<i64> => ["4"],
        /// Along how many lines every point looks for what makes a corner dark, from 0 to 16.
        ways: Option<i64> => ["2"],
        /// How far they go at most, as a part of the height of the picture, from 0.01 to 1.
        within: Option<f64> => ["0.5"],
        /// How many points a sun has for its shadows for each of the picture, from 0.25 to 4. The
        /// shadows of a lamp are no finer than those of a sun would be.
        shadows: Option<f64> => ["2"],
        /// How wide the soft edge of a shadow of a sun can get, in such points, from 2 to 64.
        soft: Option<f64> => ["32"],
        /// How many points a lamp can have for its shadows on every side, from 64 to 8192.
        lamps: Option<f64> => ["2048"],
        /// How bright a white surface still is where the light of a lamp ends that has no end of
        /// its own. White is 1, and it goes from 0.00001 to 0.1.
        faint: Option<f64> => ["0.0005"],
        /// At how many places every point looks for what is out of focus over it, from 0 to 256.
        /// With 0 all is sharp.
        blur: Option<i64> => ["32"],
        /// Half of the largest circle that a point gets then, as a part of the height of the
        /// picture, from 0.001 to 0.5. What is even more out of focus stays like that.
        widest: Option<f64> => ["0.04"],
        /// At how many places every point looks for what moves over it while the shutter is open,
        /// from 0 to 256. With 0 nothing is spread.
        streaks: Option<i64> => ["24"],
        /// How far something is spread at most, as a part of the height of the picture, from
        /// 0.001 to 0.5.
        longest: Option<f64> => ["0.1"],
        /// Of so many pictures every frame is the mean, from 1 to 1024. Each shows another part of
        /// the time in which the shutter is open, so what moves is blurred as it is by a camera,
        /// whatever stands behind it. It takes so many times as long.
        pictures: Option<i64> => ["16"],
    }

    /// Begins to make the film, or a part of it, into a video.
    App "export.video" -> NOTHING, Export, Stoppable, ["비디오로 내보내기", "Export a video"] when ["engine", "film"],
    ExportVideo {
        /// As big as the film, or how many points the shorter side has. Without it, as chosen.
        short: Option<String> => ["\"film\""],
        /// How good its pictures are, by a name that the defaults have for that. Without it, as
        /// chosen.
        look: Option<String> => ["\"good\""],
        /// How large the file becomes. Without it, as chosen.
        quality: Option<String> => ["\"normal\""],
        /// Its codec, or `any`. Without it, as chosen.
        codec: Option<String> where ["any", "H.264", "VP9", "AV1"],
        /// What its sound is. Without it, as chosen.
        sound: Option<String> where ["AAC", "FLAC"],
        /// Only these shots, one after another in the order of the film.
        shots: Option<Vec<ShotId>>,
        /// Nothing of the film before this moment.
        from: Option<Time>,
        /// The last moment. The frame that is seen then is in it too. Without these three, as chosen.
        to: Option<Time>,
    }

    /// Begins to make the film, or a part of it, into a zip or a folder with a PNG for every frame.
    /// Each is called after its number in the film.
    App "export.pictures" -> NOTHING, Export, Stoppable,
        ["그림으로 내보내기", "Export the pictures"] when ["engine", "film"],
    ExportPictures {
        /// As big as the film, or how many points the shorter side has. Without it, as chosen.
        short: Option<String> => ["\"film\""],
        /// How good its pictures are, by a name that the defaults have for that. Without it, as
        /// chosen.
        look: Option<String> => ["\"good\""],
        /// Only these shots, one after another in the order of the film.
        shots: Option<Vec<ShotId>>,
        /// Nothing of the film before this moment.
        from: Option<Time>,
        /// The last moment. The frame that is seen then is in it too. Without these three, as chosen.
        to: Option<Time>,
        /// Whether there is nothing behind what is there, not even a sky. Without it, as chosen.
        transparent: Option<bool> => ["true"],
        /// How many bits each color has: 8, or 16 for a program that works on them. Without it, as
        /// chosen.
        bits: Option<i64> => ["16"],
        /// Whether to ask for a folder, and to put them into a new one in there instead of a zip.
        /// Not every browser can do that.
        folder: Option<bool> => ["true"],
    }

    /// Makes one frame of the film as a file would have it, to look at it on the page.
    App "export.look" -> NOTHING, See, Stoppable, ["이 화질로 장면 보기", "See a frame as the file has it"]
        when ["engine", "film"],
    LookAtFrame {
        /// The moment of the film. Without it, the frame on screen.
        film_t as "T": Option<Time>,
        /// As big as the film, or how many points the shorter side has. Without it, as chosen.
        short: Option<String> => ["\"film\""],
        /// How good its pictures are, by a name that the defaults have for that. Without it, as
        /// chosen.
        look: Option<String> => ["\"good\""],
    }

    /// Makes some frames from all over the film, or of a part of it, and says how long all of them
    /// would take. It leaves no file.
    App "export.measure" -> MEASURED, See, Stoppable, ["걸릴 시간 재기", "Measure how long it takes"]
        when ["engine", "film"],
    MeasureExport {
        /// A video, or a zip with a PNG for every frame. Without it, a video.
        into as "as": Option<String> where ["video", "pictures"],
        /// As big as the film, or how many points the shorter side has. Without it, as chosen.
        short: Option<String> => ["\"film\""],
        /// How good its pictures are, by a name that the defaults have for that. Without it, as
        /// chosen.
        look: Option<String> => ["\"good\""],
        /// Only these shots.
        shots: Option<Vec<ShotId>>,
        /// Nothing of the film before this moment.
        from: Option<Time>,
        /// The last moment. Without these three, as chosen.
        to: Option<Time>,
    }

    /// Begins to make a WAV file out of all sounds of the film, or of a part of it, with 24 bits and
    /// 48000 samples in a second.
    App "export.sound" -> NOTHING, Export, Stoppable, ["소리로 내보내기", "Export the sound"]
        when ["engine", "film"],
    ExportSound {
        /// What the file is. Nothing is lost with either, and FLAC is smaller. Without it, WAV.
        into as "as": Option<String> where ["wav", "flac"],
        /// Only these shots, one after another in the order of the film.
        shots: Option<Vec<ShotId>>,
        /// Nothing of the film before this moment.
        from: Option<Time>,
        /// The last moment. The frame that is seen then is in it too. Without these three, as chosen.
        to: Option<Time>,
    }

    /// Ends the first export in the row of jobs. Nothing is left of it.
    App "export.stop" -> NOTHING, See, Quick, ["내보내기 멈추기", "Stop the export"] when ["exporting"],
    StopExport {}

    /// Lets a job rest. What it has done so far stays, and the next one goes on.
    App "job.pause" -> NOTHING, See, Quick, ["하는 일 멈춰 두기", "Pause a job"] when ["job"],
    PauseJob {
        /// The id of the job.
        job: String => ["\"jb_…\""],
    }

    /// Lets a job go on that rests.
    App "job.resume" -> NOTHING, See, Quick, ["하는 일 이어 하기", "Resume a job"] when ["job"],
    ResumeJob {
        /// The id of the job.
        job: String => ["\"jb_…\""],
    }

    /// Ends a job. Nothing is left of it.
    App "job.cancel" -> NOTHING, See, Quick, ["하는 일 취소", "Cancel a job"] when ["job"],
    CancelJob {
        /// The id of the job.
        job: String => ["\"jb_…\""],
    }

    /// Puts a job somewhere else in the row. The first one is done first.
    App "job.reorder" -> NOTHING, See, Quick, ["하는 일 차례 바꾸기", "Move a job"] when ["job"],
    ReorderJob {
        /// The id of the job.
        job: String => ["\"jb_…\""],
        /// The job that comes right after it. Without one it goes to the end.
        before: Option<String> => ["\"jb_…\""],
    }

    /// Does a job again that failed, with the film as it is now.
    App "job.retry" -> NOTHING, Export, Stoppable, ["하는 일 다시 하기", "Do a job again"] when ["job"],
    RetryJob {
        /// The id of the job.
        job: String => ["\"jb_…\""],
        /// What to make now. Without it, the same as before.
        into as "as": Option<String> where ["video", "pictures"],
    }

    /// Shows how a frame becomes a photo, or hides it.
    App "picture.open" -> NOTHING, See, Quick, ["큰 사진 열기", "Show or hide the photo"],
    OpenPhoto {}

    /// Begins to make one frame of the film into a file. It can be larger than what the graphics
    /// card draws at once: then it is drawn in parts, which nobody sees.
    App "picture.save" -> NOTHING, Export, Stoppable, ["사진 저장", "Save the picture"]
        when ["engine", "film"],
    SavePicture {
        /// The moment of the film. Without it, the frame on screen.
        film_t as "T": Option<Time>,
        /// How many points it has from left to right. Without these two, as chosen, and with only
        /// one of them it has the shape of the film.
        width: Option<i64> => ["3840"],
        /// How many points it has from top to bottom.
        height: Option<i64> => ["2160"],
        /// A PNG, of which nothing is lost, or a smaller JPG. Without it, as chosen.
        into as "as": Option<String> where ["png", "jpg"],
        /// Whether there is nothing behind what is there, not even a sky. Only for a PNG.
        transparent: Option<bool> => ["true"],
        /// How many bits each color of a PNG has: 8, or 16 for a program that works on them.
        bits: Option<i64> => ["16"],
        /// How good a JPG is, from 1, for the smallest file, to 100.
        quality: Option<i64> => ["90"],
        /// How good the picture is, by a name that the defaults have for that. Without it, as
        /// chosen.
        look: Option<String> => ["\"good\""],
    }

    /// Calculates what takes long, like water or cloth.
    App "calc.run" -> NOTHING, Calculate, Stoppable, ["계산하기", "Calculate"] when ["later"],
    Calculate {}
}
