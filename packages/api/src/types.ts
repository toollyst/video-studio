// Made by cargo xtask api from what kino_commands says. Do not change it here.

export type CommandName =
  | "audio.addClip"
  | "audio.addTrack"
  | "audio.deleteClip"
  | "audio.deleteTrack"
  | "audio.setClip"
  | "audio.setTrack"
  | "audio.trimClip"
  | "batch"
  | "camera.addSpan"
  | "camera.aim"
  | "camera.createFromView"
  | "camera.deleteFocus"
  | "camera.deleteSpan"
  | "camera.follow"
  | "camera.forkForShot"
  | "camera.setExposure"
  | "camera.setFocus"
  | "camera.setRig"
  | "camera.setShake"
  | "clock.hold"
  | "clock.set"
  | "data.create"
  | "data.delete"
  | "data.swap"
  | "entity.attach"
  | "entity.create"
  | "entity.delete"
  | "entity.detach"
  | "entity.duplicate"
  | "entity.groupFrom"
  | "entity.rename"
  | "entity.resetMaterial"
  | "entity.setBody"
  | "entity.setCategory"
  | "entity.setCruise"
  | "entity.setMaterial"
  | "entity.setPart"
  | "entity.setSourceInfo"
  | "film.create"
  | "film.setFormat"
  | "film.setGrade"
  | "film.setLastShotAuto"
  | "layer.add"
  | "layer.convert"
  | "layer.delete"
  | "layer.fade"
  | "layer.mergeDown"
  | "layer.reorder"
  | "layer.set"
  | "location.setEarth"
  | "marker.add"
  | "marker.delete"
  | "marker.set"
  | "motion.clear"
  | "motion.clearPointTime"
  | "motion.copyKeys"
  | "motion.deleteKeys"
  | "motion.deletePoints"
  | "motion.drawPath"
  | "motion.evenSpeed"
  | "motion.goWith"
  | "motion.insertPoint"
  | "motion.mirror"
  | "motion.moveKeys"
  | "motion.movePoints"
  | "motion.paste"
  | "motion.reverse"
  | "motion.setArrive"
  | "motion.setFacing"
  | "motion.setKeyShape"
  | "motion.setLeave"
  | "motion.setPointAt"
  | "motion.setPointName"
  | "motion.setPointShape"
  | "motion.setPointTime"
  | "motion.setRotationOrder"
  | "motion.setSpeed"
  | "motion.setStay"
  | "motion.setValueKey"
  | "motion.shift"
  | "motion.stretch"
  | "motion.toAxes"
  | "motion.toPath"
  | "placement.align"
  | "placement.delete"
  | "placement.distribute"
  | "placement.drop"
  | "placement.duplicate"
  | "placement.growBy"
  | "placement.move"
  | "placement.pin"
  | "placement.pinOthers"
  | "placement.reorder"
  | "placement.rotate"
  | "placement.scale"
  | "placement.setInside"
  | "placement.setLabel"
  | "placement.setParent"
  | "placement.setShow"
  | "placement.toGround"
  | "placement.turnBy"
  | "placement.ungroup"
  | "placement.unpin"
  | "project.rename"
  | "project.setCalc"
  | "project.setShotNumbers"
  | "scene.applyLook"
  | "scene.applySet"
  | "scene.create"
  | "scene.deleteFog"
  | "scene.deleteHour"
  | "scene.insertTime"
  | "scene.removeTime"
  | "scene.resetCorners"
  | "scene.setCorners"
  | "scene.setDaylight"
  | "scene.setExposure"
  | "scene.setFog"
  | "scene.setHour"
  | "scene.setNumber"
  | "scene.setPlainDay"
  | "scene.setSky"
  | "scene.setSkyPhoto"
  | "shot.add"
  | "shot.again"
  | "shot.cutTo"
  | "shot.delete"
  | "shot.duplicate"
  | "shot.insert"
  | "shot.join"
  | "shot.overwrite"
  | "shot.rename"
  | "shot.reorder"
  | "shot.replace"
  | "shot.roll"
  | "shot.rollTo"
  | "shot.setCalc"
  | "shot.setCamera"
  | "shot.setEnabled"
  | "shot.setNote"
  | "shot.setNumber"
  | "shot.setTimeMap"
  | "shot.slide"
  | "shot.slip"
  | "shot.split"
  | "shot.trim"
  | "shot.trimTo"
  | "sky.addSun"
  | "sky.deleteSun"
  | "sky.setSun"
  | "sky.setWorld"
  | "value.set";

export type HistoryName =
  | "history.goTo"
  | "history.redo"
  | "history.undo"
  | "history.undoThis";

export type DragName =
  | "drag.begin"
  | "drag.cancel"
  | "drag.commit"
  | "drag.update";

export type QuestionName =
  | "amount.read"
  | "camera.explain"
  | "camera.exposure"
  | "camera.focus"
  | "camera.lens"
  | "clock.of"
  | "color.convert"
  | "engine.card"
  | "engine.passes"
  | "engine.views"
  | "entity.bodies"
  | "entity.mesh"
  | "film.at"
  | "film.frames"
  | "film.framesAt"
  | "film.markers"
  | "film.sounds"
  | "film.where"
  | "history.list"
  | "history.size"
  | "material.notDrawn"
  | "material.values"
  | "motion.facing"
  | "motion.follow"
  | "motion.gimbal"
  | "motion.layers"
  | "motion.legs"
  | "motion.path"
  | "motion.tryAs"
  | "placement.turning"
  | "play.state"
  | "project.calc"
  | "project.find"
  | "project.outline"
  | "project.problems"
  | "project.sleeping"
  | "project.tryCalc"
  | "scene.corners"
  | "scene.end"
  | "scene.fog"
  | "scene.sky"
  | "scene.timeEffect"
  | "scene.world"
  | "shot.compareCalc"
  | "shot.seen"
  | "time.read"
  | "timeline.curves"
  | "timeline.rows"
  | "under"
  | "value.explain"
  | "value.fields"
  | "value.overTime"
  | "view.inBox"
  | "view.landing"
  | "view.meter"
  | "view.pick"
  | "view.plan"
  | "view.snap"
  | "view.step"
  | "where"
  | "words.missing";

export type AppName =
  | "all.choose"
  | "all.do"
  | "all.show"
  | "all.type"
  | "calc.run"
  | "camera.decide"
  | "defaults.delete"
  | "defaults.download"
  | "defaults.list"
  | "defaults.open"
  | "defaults.reset"
  | "defaults.set"
  | "defaults.show"
  | "engine.restart"
  | "export.how"
  | "export.look"
  | "export.measure"
  | "export.open"
  | "export.part"
  | "export.pictures"
  | "export.size"
  | "export.sound"
  | "export.stop"
  | "export.video"
  | "film.choose"
  | "find.open"
  | "find.show"
  | "find.things"
  | "help.show"
  | "history.more"
  | "job.cancel"
  | "job.pause"
  | "job.reorder"
  | "job.resume"
  | "job.retry"
  | "jobs.show"
  | "layout.resize"
  | "part.fetch"
  | "path.back"
  | "path.cancel"
  | "path.finish"
  | "path.to"
  | "picture.add"
  | "picture.open"
  | "picture.save"
  | "placement.hold"
  | "placement.vary"
  | "plan.cut"
  | "plan.fit"
  | "plan.pan"
  | "plan.turn"
  | "plan.zoom"
  | "play.loop"
  | "play.seek"
  | "play.setRange"
  | "play.setSound"
  | "play.shuttle"
  | "play.step"
  | "play.stop"
  | "play.toEnd"
  | "play.toPoint"
  | "play.toShot"
  | "play.toStart"
  | "play.toggle"
  | "point.choose"
  | "problems.show"
  | "project.download"
  | "project.downloadEarlier"
  | "project.editHere"
  | "project.followOther"
  | "project.keepInBrowser"
  | "project.list"
  | "project.new"
  | "project.open"
  | "project.openEarlier"
  | "project.openExample"
  | "project.openFolder"
  | "project.reopenFolder"
  | "project.saved"
  | "room.enter"
  | "sound.add"
  | "sound.listen"
  | "trim.around"
  | "trim.by"
  | "trim.go"
  | "trim.side"
  | "trim.start"
  | "trim.two"
  | "view.aim"
  | "view.back"
  | "view.camera"
  | "view.choose"
  | "view.chooseAt"
  | "view.chooseIn"
  | "view.fit"
  | "view.frame"
  | "view.full"
  | "view.hide"
  | "view.inside"
  | "view.look"
  | "view.nextLens"
  | "view.onlyInShot"
  | "view.outside"
  | "view.paths"
  | "view.quality"
  | "view.scene"
  | "view.setArrows"
  | "view.setGuides"
  | "view.setLane"
  | "view.setOnion"
  | "view.setPart"
  | "view.setSnap"
  | "view.setStripes"
  | "view.setTimeline"
  | "view.setTogether"
  | "view.small"
  | "view.swap"
  | "view.time"
  | "view.tool"
  | "view.unfold"
  | "window.second";

export type Name = CommandName | HistoryName | DragName | QuestionName | AppName;

/** A name together with its arguments, which can be left out when none is needed. */
export type Call<N extends Name> = {
  [One in N]: { name: One } & ({} extends Args[One] ? { args?: Args[One] } : { args: Args[One] });
}[N];

/** What each of them needs to know. */
export type Args = {
  /** Chooses something from the list of everything that can be done. */
  "all.choose": {
    /** Its name. */
    name: string;
  };
  /** Does what is chosen in that list. */
  "all.do": Record<string, never>;
  /** Shows this list of everything that can be done, or hides it. */
  "all.show": Record<string, never>;
  /** Writes the arguments for what is chosen in that list. */
  "all.type": {
    /** As JSON. */
    text: string;
  };
  /** How much somebody means who types an amount: `3.2+0.5`, `50cm`, `(1+2)/4`, `50km/h`. `+12` is 12 more than now, and `-5` is 5 below 0. */
  "amount.read": {
    /** What was typed. */
    text: string;
    /** What it is of. The answer is in metres, degrees, millimetres of a lens, kelvins, metres in a second, or seconds. Without a unit it is in the same, but a speed in km/h. */
    as: "length" | "angle" | "lens" | "temperature" | "speed" | "duration" | "percent" | "number";
    /** How much it is now, in the unit of the answer. `+` goes on from there. */
    now?: number | null | undefined;
    /** The film whose frames are counted in `12f`. */
    film?: string | null | undefined;
  };
  /** Lets a sound begin at a moment of the film, or so long after a shot begins. Then it goes along with that. */
  "audio.addClip": {
    /** The new sound. */
    id: string;
    /** The film. */
    film: string;
    /** The track that it is on. */
    track: string;
    /** The hash of its file. */
    asset: string;
    /** What it is called. */
    name?: string | null | undefined;
    /** What kind of sound it is. */
    kind?: "speech" | "voice" | "crowd" | "effect" | "foley" | "ambience" | "music" | null | undefined;
    /** The shot that it goes along with. Without one it stays where it is in the film. */
    shot?: string | null | undefined;
    /** The moment of the film, or how long after the first picture of the shot. */
    at: number;
    /** Where in the file it begins. */
    from?: number | null | undefined;
    /** How long it is. Without this up to the end of the file. */
    len?: number | null | undefined;
    /** How much louder it is than in the file, in dB. -6 is about half. */
    gain?: number | null | undefined;
  };
  /** Adds a track for sounds under the others. The bus that it goes into is made when there is none yet, and so is the one into which all of them go. */
  "audio.addTrack": {
    /** The new track. */
    id: string;
    /** The film. */
    film: string;
    /** What it is called. */
    name: string;
    /** Which sounds it is for. All of one kind can be made louder together. */
    bus: "dialogue" | "effects" | "ambience" | "music";
    /** The bus, if it has to be made. */
    newBus: string;
    /** And the one of the whole film. */
    newMaster: string;
  };
  /** Takes a sound out of the film. Its file stays in the project. */
  "audio.deleteClip": {
    /** The sound. */
    clip: string;
  };
  /** Deletes a track with all of its sounds. */
  "audio.deleteTrack": {
    /** The film. */
    film: string;
    /** The track. */
    track: string;
  };
  /** Changes a sound. Only what is given changes. */
  "audio.setClip": {
    /** The sound. */
    clip: string;
    /** The track that it is on from now on. */
    track?: string | null | undefined;
    /** What it is called from now on. */
    name?: string | null | undefined;
    /** What it goes along with from now on: only the film, a shot, a moment of a scene or a marker. It begins when it did. With a scene it is heard whenever that moment is seen. */
    to?: "film" | "shot" | "scene" | "marker" | null | undefined;
    /** Which shot, scene or marker that is. Without it the shot, or the scene, that is seen when it begins. */
    of?: string | null | undefined;
    /** The moment of the film at which it begins from now on. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, or how long after the beginning of what it goes along with. */
    at?: number | null | undefined;
    /** How much louder it is than in the file, in dB. -6 is about half. */
    gain?: number | null | undefined;
    /** How long it takes until all of it is there. */
    fadeIn?: number | null | undefined;
    /** How long it takes to go away before its end. */
    fadeOut?: number | null | undefined;
    /** What happens at the end of the shot that it goes along with, or when the film goes on to another scene: it goes on, it ends there too, or it ends with the next shot. */
    onShotEnd?: "goOn" | "cut" | "next" | null | undefined;
  };
  /** Changes a track. Only what is given changes. */
  "audio.setTrack": {
    /** The film. */
    film: string;
    /** The track. */
    track: string;
    /** What it is called from now on. */
    name?: string | null | undefined;
    /** Whether it is heard. */
    on?: boolean | null | undefined;
    /** Whether only this one is heard while somebody works, and others like it. A file always gets all of them. */
    solo?: boolean | null | undefined;
    /** Whether its sounds stay as they are. */
    locked?: boolean | null | undefined;
    /** Which sounds it is for. */
    bus?: "dialogue" | "effects" | "ambience" | "music" | null | undefined;
    /** The bus, if it has to be made. */
    newBus: string;
    /** And the one of the whole film. */
    newMaster: string;
  };
  /** Lets a sound begin or end elsewhere in its file. What is heard of it stays where it is, and at least a millisecond has to be left. */
  "audio.trimClip": {
    /** The sound. */
    clip: string;
    /** How much goes away at its beginning. Below 0 that comes back, as far as there is any. */
    start?: number | null | undefined;
    /** How long it is then. */
    len?: number | null | undefined;
  };
  /** Does several commands as one step. Each sees what those before it did, and when one of them cannot be done, none is. */
  "batch": {
    /** What the step is called. */
    name: string;
    /** The commands. */
    commands: Call<CommandName>[];
  };
  /** Calculates what takes long, like water or cloth. */
  "calc.run": Record<string, never>;
  /** Lets a level under a camera do something else from a moment on. What it did before goes on until this has come in. */
  "camera.addSpan": {
    /** The camera. */
    placement: string;
    /** As for `camera.setRig`. */
    level: "base" | "arm" | "head" | "hand" | "fix";
    /** What it does: the first of the level without it, and `look` with a `target`. */
    kind?: "path" | "stay" | "arm" | "look" | "turn" | "shake" | "add" | null | undefined;
    /** The moment of the scene at which it begins. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** How long it goes on. Without it there is no end, or no beginning where its own time runs back, and only a later one covers it. */
    len?: number | null | undefined;
    /** How long it takes to change over. Without it as long as the one before still goes on, or as long as is usual (`rig/blend`) when that has no end. */
    blend?: number | null | undefined;
    /** As for `camera.setRig`. */
    values?: unknown;
    /** As for `camera.setRig`. */
    p?: [number, number, number] | null | undefined;
    /** What a `look` looks at. */
    target?: string | null | undefined;
    /** Another number is another hand. */
    seed?: number | null | undefined;
    /** As for `camera.setRig`. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Puts and turns a camera so that it sees this from there at a moment, whatever carries it. When it moves, its path and its angles get a point at this moment: those that are there already stay, and after the last one it goes on looking the way it looks here. */
  "camera.aim": {
    /** The camera in the scene. */
    camera: string;
    /** The place in the world from which it sees then, in meters. Without it, it stays there. */
    p?: [number, number, number] | null | undefined;
    /** How it is turned in the world then. With `[0,0,0,1]` it looks along -z. */
    q?: [number, number, number, number] | null | undefined;
    /** How long its lens is, in mm. It is the same at all times, unless keys say it. With `p` too, when the camera has a path, it is this long only at this moment, as it is only there then: so what it looks at stays as large while everything behind it changes. */
    lens?: number | null | undefined;
    /** Whether one that looks where its path goes, or at something else, is turned by hand from now on. It begins as it is turned at this moment. */
    byHand?: boolean | null | undefined;
    /** The moment of the scene. Needed when it moves or is turned over time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
    /** Needed when it goes to another place and there is no point at this moment yet. */
    point?: string | null | undefined;
    /** Needed when the path begins earlier with this. */
    start?: string | null | undefined;
  };
  /** Makes a camera that sees what is seen now, and puts it there. */
  "camera.createFromView": {
    /** The camera in the scene. */
    id: string;
    /** The camera itself. */
    newEntity: string;
    /** The scene it is put into. */
    scene: string;
    /** What it is called. */
    name: string;
    /** From where one looks. */
    view: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    };
  };
  /** Says which shots change, when something is about a camera that several are taken with. */
  "camera.decide": {
    /** Only the one on screen, which gets a camera of its own for it, or all of them. For all it counts until another shot is on screen. `none` leaves it as it is. */
    shots: "thisShot" | "all" | "none";
  };
  /** Takes away on what a camera is sharp. Without `span` all is sharp again. */
  "camera.deleteFocus": {
    /** The camera in the scene. */
    camera: string;
    /** Which part, from 0. The one before goes on then. */
    span?: number | null | undefined;
    /** As for `camera.setFocus`. */
    into?: string | null | undefined;
  };
  /** Takes a part of a level under a camera away. */
  "camera.deleteSpan": {
    /** The camera. */
    placement: string;
    /** As for `camera.setRig`. */
    level: "base" | "arm" | "head" | "hand" | "fix";
    /** Which part of the level, from 0. */
    span: number;
    /** As for `camera.setRig`. */
    into?: string | null | undefined;
  };
  /** What each level under a camera does at a moment: of a camera at `t`, or of the one that a film shows at `T`. */
  "camera.explain": {
    /** The camera. */
    placement?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Or the film. */
    film?: string | null | undefined;
    /** The moment of the film. */
    T?: number | null | undefined;
    /** The layer that is meant. When it is not there, the one that counts. */
    into?: string | null | undefined;
  };
  /** What a camera is set to at a moment, with the filter that it has then, and which exposure value that is. */
  "camera.exposure": {
    /** The camera in a scene. */
    camera: string;
    /** The moment of the scene. */
    t: number;
    /** The shot that films it. Its film says how long a frame is. Without it the first film. */
    shot?: string | null | undefined;
  };
  /** On what a camera is sharp at a moment, and from where to where that is. */
  "camera.focus": {
    /** The camera in a scene. */
    camera: string;
    /** The moment of the scene. */
    t: number;
    /** The shot that films it, because something can be different there alone. */
    shot?: string | null | undefined;
    /** Two distances in meters that are both to be sharp: the answer says how, in `both`. */
    between?: [number, number] | null | undefined;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand and says it. */
    into?: string | null | undefined;
  };
  /** Lets something go where something else goes, or stay in the world from a moment on. Only what is said changes. Without a side, a distance and an offset it is where it was at that moment, and goes along from there. */
  "camera.follow": {
    /** What follows: a camera, or anything else. */
    placement: string;
    /** `follow`, which it is without this, `world` to follow nothing from here on, and `off` to take away what it follows there. */
    kind?: "follow" | "world" | "off" | null | undefined;
    /** What it follows. Needed for the first time. */
    target?: string | null | undefined;
    /** Which part of that. So far it follows the whole of it. */
    part?: string | null | undefined;
    /** On which side of that it is, as seen from there. An empty one does not turn with it. */
    side?: "" | "back" | "front" | "left" | "right" | null | undefined;
    /** How far away on that side, in meters. */
    distance?: number | null | undefined;
    /** How much further it is, in meters: to the right, up and back with a side, and along the axes it stands in without one. */
    offset?: [number, number, number] | null | undefined;
    /** Over how many seconds it comes after that, or before. */
    soft?: number | null | undefined;
    /** A little too late, exactly there, or ahead of it. */
    when?: "late" | "exact" | "early" | null | undefined;
    /** How many meters it can be too late at most. `null` is a tenth of how far it is away. */
    limit?: number | null | undefined;
    /** `true` lets it do so from the moment on, and leaves what is before that as it is. While its own time holds still, that is as soon as it goes on. */
    fromHere?: boolean | null | undefined;
    /** Or which of those that begin at a moment is changed, from 0. Without both what it always follows. */
    span?: number | null | undefined;
    /** The moment of the scene at which it stays where it is. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** How long it takes to change over to it. */
    blend?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Gives a shot a camera of its own, which is where the old one is and moves as it does. The other shots keep the old one, and so does what goes along with it. Nothing happens when no other shot is taken with it. */
  "camera.forkForShot": {
    /** The shot. */
    shot: string;
    /** All ids of what is new come from this. */
    seed: string;
  };
  /** How much a lens sees with this sensor in a picture of this ratio, or which lens sees just so much. The picture is the largest one with that ratio out of the middle of the sensor. */
  "camera.lens": {
    /** How wide and how high it is, in mm. */
    sensor: [number, number];
    /** The width of the picture divided by its height. */
    aspect: number;
    /** How long the lens is, in mm. */
    lens?: number | null | undefined;
    /** Instead of `lens` how much is to be seen, in degrees. */
    angle?: number | null | undefined;
    /** Of what that is the angle: from left to right when nothing is said, from top to bottom, or from corner to corner. */
    side?: "across" | "up" | "corner" | null | undefined;
  };
  /** Changes what a camera is set to, as on a real one. Only what is given changes. As long as it is to `keep` how bright its scene says it is, none of the first three makes the picture brighter or darker: a filter in front takes as much light as it has to. */
  "camera.setExposure": {
    /** The camera in the scene. */
    camera: string;
    /** The f-number: how long the lens is, divided by how wide it is open. */
    aperture?: number | null | undefined;
    /** How long light comes in, in degrees of a turn that takes as long as a frame: 180 is half of it. */
    shutter?: number | null | undefined;
    /** How little light the sensor needs. Twice of it is twice as bright. */
    iso?: number | null | undefined;
    /** How many times the filter halves the light. Whoever says it decides how bright the picture is, so nothing is kept any more. */
    filter?: number | null | undefined;
    /** So many stops brighter than all of that says. Below 0 it is darker. */
    brighter?: number | null | undefined;
    /** Over how much of its way what moves is spread while the shutter is open: 1 is all of it, as on a real camera, and 0 nothing. On screen that is the thing itself, along a straight way. Its shadow, what is behind it, a shape that becomes another one and a quick turn are right in a file of which every frame is made of many pictures (`export.how`). */
    motionBlur?: number | null | undefined;
    /** When the shutter opens, in parts of the time that it is open: with -0.5 half of it is before the moment of the picture, with 0 all of it after that and with -1 before. */
    opens?: number | null | undefined;
    /** Whether it is always as bright as its scene says. Without that it keeps the filter that it has at this moment. */
    keep?: boolean | null | undefined;
    /** The moment of the scene. Needed when a value has keys. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Says on what a camera is sharp, from a moment on or always. What is nearer and what is farther away is blurred then as its lens and its aperture do that. As long as nobody says it, all is sharp. */
  "camera.setFocus": {
    /** The camera in the scene. */
    camera: string;
    /** What it is sharp on, wherever that goes. */
    target?: string | null | undefined;
    /** At which point of the target, in its own axes, as `view.pick` says it. Without it on where it stands. */
    p?: [number, number, number] | null | undefined;
    /** Instead of a target how far away, in meters along the way that the camera looks. */
    distance?: number | null | undefined;
    /** The moment of the scene from which on it is so. Without one it is always so, as long as nothing else is said. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** How long it takes to go over from what was sharp before. Without it as long as is usual (`focus/blend`). */
    blend?: number | null | undefined;
    /** Which part is changed, from 0, as `camera.focus` counts them. Without it the one that begins at this moment, or a new one. */
    span?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand and says it. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Says what one level under a camera does, or turns that level on and off. Only what is said changes. A level with nothing yet gets a part that is always so. */
  "camera.setRig": {
    /** The camera. */
    placement: string;
    /** `base` is a dolly, `arm` a crane, `head` a tripod head, `hand` the hand that holds it, and `fix` puts the picture right at the end. */
    level: "base" | "arm" | "head" | "hand" | "fix";
    /** Whether the level does anything. */
    on?: boolean | null | undefined;
    /** Which part of the level, from 0. Not needed when there is only one. */
    span?: number | null | undefined;
    /** What the part does: `path` or `stay` for the base, `arm`, `look` or `turn` for the head, `shake`, and `add` for the last one. What did not shake before does it as is usual, where nothing else is said. */
    kind?: "path" | "stay" | "arm" | "look" | "turn" | "shake" | "add" | null | undefined;
    /** The moment of the scene at which it begins. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Instead of both the moment of its own time at which it begins on screen. That is where `camera.explain` says that it begins, or 705600 before its end when that time runs back. */
    own?: number | null | undefined;
    /** How long it goes on. Without it as long as before, and what had no end still has none. */
    len?: number | null | undefined;
    /** `true` takes its end away, and without `t` also its beginning. */
    always?: boolean | null | undefined;
    /** How long it takes to change over to it, and away from it. */
    blend?: number | null | undefined;
    /** Its numbers by their names, in meters and degrees: `length raise swing` of an arm, `pan tilt roll` of a head and at the end, `size roll speed` of a hand. `null` takes one away. */
    values?: unknown;
    /** Where it stays, or how much further it goes at the end, in meters. What begins to stay without this does so where the dolly is when the part begins. */
    p?: [number, number, number] | null | undefined;
    /** The moment of the scene at which the dolly is where it stays, for a part that is always so and says no `p`. */
    now?: number | null | undefined;
    /** Instead of `now` the moment of the film, as the shot on screen shows it. */
    nowT?: number | null | undefined;
    /** What a `look` looks at. */
    target?: string | null | undefined;
    /** Another number is another hand. */
    seed?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that has a rig, or was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Lets a camera shake as if a hand held it. Only what is said changes. It is as large in the picture with every lens. */
  "camera.setShake": {
    /** The camera. */
    placement: string;
    /** How far the picture goes from side to side, as a part of its width. At first what is usual (`shake/size`). */
    size?: number | null | undefined;
    /** How far it leans from side to side, in degrees. At first what is usual (`shake/roll`). */
    roll?: number | null | undefined;
    /** How many times as fast. */
    speed?: number | null | undefined;
    /** How it goes: how fast each of the movements in it is, as how many random numbers there are in a second, and how much of it that is beside the others. A truck on a bad road has more of the fast ones. `[]` is a hand again. */
    waves?: [number, number][] | null | undefined;
    /** Another number is another hand. */
    seed?: number | null | undefined;
    /** Which part of the level `hand`, from 0. Without it the first that shakes. */
    span?: number | null | undefined;
    /** As for `camera.setRig`. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Lets something hold still as it is at a moment. Then it goes on from there, so all that it does later comes later. Where it holds still already, it does so for longer. */
  "clock.hold": {
    /** What holds still. */
    placement: string;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** For how long, in the time of the scene. */
    len: number;
  };
  /** How time goes for one thing alone, and which moment of its own it is for that. */
  "clock.of": {
    /** Whose time it is. */
    placement: string;
    /** The moment of the scene. */
    t: number;
  };
  /** Says how time goes for one thing alone. Only what is said changes, and that as a whole. */
  "clock.set": {
    /** Whose time it is. */
    placement: string;
    /** The moment of the scene at which its own time is 0. More lets it come later. */
    shift?: number | null | undefined;
    /** How fast its time goes: `[1,2]` is half as fast, less than 0 runs back, and 0 stands still. */
    rate?: [number, number] | null | undefined;
    /** When it holds still. An empty list takes all of that away. */
    hold?: {
      /** Where in its own time. */
      at: number;
      /** For how long, in the time of the scene. */
      len: number;
    }[] | null | undefined;
    /** When it moves only every so many frames. An empty list lets it move in each. */
    step?: {
      /** From when to when in the scene. Without it always. */
      range?: [number, number] | undefined;
      /** How many frames it stays the same. */
      every: number;
      /** How many frames a second has, as a fraction. Without it 24. */
      fps?: [number, number] | undefined;
    }[] | null | undefined;
  };
  /** The same color in another space, and what it looks like on a page. */
  "color.convert": {
    /** The color as it is written. */
    color: unknown;
    /** The other space. */
    to: "srgb" | "p3" | "acescg" | "linear";
    /** Whether something is made of it. Then it is never brighter than white. */
    surface?: boolean | null | undefined;
  };
  /** Makes a record for data that is too big for a text, such as the points of a model. Its pieces are files, and they are there before. */
  "data.create": {
    /** The new data. */
    id: string;
    /** What it is called. */
    name: string;
    /** What sort of data it is. */
    mime?: string | null | undefined;
    /** So many bytes are never torn apart, like the 12 of a point. */
    item?: number | null | undefined;
    /** After so many bytes comes something of the same kind. At most 255. */
    word?: number | null | undefined;
    /** The pieces, which are all of it one after another. */
    parts: Piece[];
  };
  /** Takes the record away. Its pieces stay, so that this can be taken back. */
  "data.delete": {
    /** The data. */
    data: string;
  };
  /** Puts other pieces in the places of some, one after another. Whatever is done at once, like one stroke, is one step. */
  "data.swap": {
    /** The data. */
    data: string;
    /** What is at an index now and what will be there. Only at the end there can be nothing. */
    swaps: {
      /** Its number, from 0 on. */
      index: number;
      /** What is there. Nothing only right behind the last one. */
      from?: Piece | undefined;
      /** What will be there. Nothing only for the last one. */
      to?: Piece | undefined;
    }[];
  };
  /** Takes a default away, such as one more set. What is needed stays. */
  "defaults.delete": {
    /** Where: the names from the outside to the inside. */
    path: string;
  };
  /** Gives the defaults away as the files that `kino --defaults` takes. */
  "defaults.download": Record<string, never>;
  /** Says all of that. */
  "defaults.list": Record<string, never>;
  /** Lets somebody choose such files, one or more, and takes them. */
  "defaults.open": Record<string, never>;
  /** Makes a default, or all of them, as the app has it. */
  "defaults.reset": {
    /** Where. Without it, all of them. */
    path?: string | null | undefined;
  };
  /** Puts another value there, or something more into a group like `quality/sets`. What was made before stays as it is. */
  "defaults.set": {
    /** Where: the names from the outside to the inside. */
    path: string;
    /** What is there from now on. */
    value: unknown;
  };
  /** Shows what is done where nobody says anything, and which numbers stand behind a name, or hides it. */
  "defaults.show": Record<string, never>;
  /** Begins to drag. Until it ends, the project only looks changed. */
  "drag.begin": {
    /** The command it will be in the end. */
    name: string;
  };
  /** Ends it as if nothing had been. */
  "drag.cancel": Record<string, never>;
  /** Runs the command as it was last, as one step. */
  "drag.commit": Record<string, never>;
  /** Says how it is now. Only the last time counts. */
  "drag.update": {
    /** All arguments of the command. */
    args: unknown;
  };
  /** The graphics card, and how big a picture it can make. */
  "engine.card": Record<string, never>;
  /** The parts that the big picture was made of when somebody asked for this before, one after another. Whoever asks lets the next picture be measured. */
  "engine.passes": Record<string, never>;
  /** Starts the engine again after it stopped, with everything that was done. */
  "engine.restart": Record<string, never>;
  /** The pictures that are on screen now, and which moment each of them shows. */
  "engine.views": Record<string, never>;
  /** Puts something into an entity: a shape, a light, a camera or a point. An entity can have as many as somebody wants, and wherever it goes all of them go along. A camera or a light looks where the front of the entity is, unless this says something else. */
  "entity.attach": {
    /** The entity. */
    entity: string;
    /** What sort of thing it is. */
    kind: "shape" | "point" | "camera" | "light";
    /** What it is made of, as in `entity.create`. */
    body?: unknown;
    /** What it is called in there, in letters, digits, `-` and `_`. Without it `main` when that is free, and otherwise what it is. */
    part?: string | null | undefined;
    /** What it is called for people. */
    name?: string | null | undefined;
    /** Where it is in the entity, or in its `parent`, in meters. */
    p?: [number, number, number] | null | undefined;
    /** How it is turned there. */
    q?: [number, number, number, number] | null | undefined;
    /** The same in degrees around x, y and z. This is kept as it is given. */
    e?: [number, number, number] | null | undefined;
    /** In which order these turn it, the outermost axis first. Without it as before, or YXZ. */
    order?: "XYZ" | "XZY" | "YXZ" | "YZX" | "ZXY" | "ZYX" | null | undefined;
    /** How many times as large it is there. */
    s?: [number, number, number] | null | undefined;
    /** The part that it goes along with. */
    parent?: string | null | undefined;
    /** The name of the material that a shape looks like. Without it the first shape looks like `main`, and every other one has its own, with the name of the part. */
    material?: string | null | undefined;
  };
  /** Everything that `entity.attach` can put into an entity, each with all its values as they are when nobody says more, and which of them keys can change. */
  "entity.bodies": Record<string, never>;
  /** Makes something that can be put into scenes. */
  "entity.create": {
    /** The new entity. */
    id: string;
    /** What it is called. */
    name: string;
    /** What it is from the start, as its part `main`. Without it the entity is empty, and `entity.attach` puts into it what somebody wants. */
    kind?: "shape" | "point" | "camera" | "light" | "group" | null | undefined;
    /** What that is made of, with its measures in meters. A shape needs one. `origin` says what of it is where it is put: its `middle`, or the `floor` that it stands on, which is what a cylinder, a cone, a capsule, stairs and a ramp do unless this says something else. The `length` of a capsule is the straight part between its two round ends. A point is only seen while a film is made, and is in no picture. A light is a `sun` of so many lux, a `point` that shines all around, or a `spot` with a `cone` of so many degrees, of which the part `soft` gets darker towards the edge. The `power` of those two is in lumens, or with `"unit":"candela"` how bright their middle is. Each can have a `temperature` in kelvins and the `color` of something in front of it, and without `shadows` its light goes through everything. A group has a `scene`, and is all that stands in there. */
    body?: unknown;
    /** Where it is found in the library. Without one, what its kind says. */
    category?: "person" | "vehicle" | "prop" | "background" | "light" | "camera" | "sound" | "title" | "point" | null | undefined;
  };
  /** Takes an entity out of the project, everywhere it stands and with all its motions. What looked at it goes on looking where it was last. What went along with it goes by itself, from where that is. A shot that it filmed has no camera then. */
  "entity.delete": {
    /** What goes away. */
    entity: string;
    /** The moment of its scenes at which nothing else moves by this. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. In all other scenes it is the beginning. */
    T?: number | null | undefined;
  };
  /** Takes something out of an entity. What goes along with it stays where it is. Keys that changed it stay as well, and count again when something with its name is put there. */
  "entity.detach": {
    /** The entity. */
    entity: string;
    /** The name of the part. */
    part: string;
  };
  /** Makes another entity that is the same, right after it in the library. From then on neither changes with the other one. One that is made of others gets a scene of its own in which they stand, and only these others are the same entities in both. It stands nowhere yet. */
  "entity.duplicate": {
    /** The new entity. */
    id: string;
    /** The one that it becomes the same as. */
    entity: string;
    /** What the new one is called. Without it as the old one, with the next number. */
    name?: string | null | undefined;
  };
  /** Makes one entity of these, with all that goes along with them. They stand in a scene of its own from then on, and the entity stands where they stood, so that nothing looks different. It can be put anywhere and as often as one likes, and what is changed in that scene changes everywhere. It stands on the ground in the middle of them. */
  "entity.groupFrom": {
    /** The new entity. */
    id: string;
    /** What becomes one, all in one scene. */
    placements: string[];
    /** What it is called. */
    name: string;
    /** The new scene in which they stand from now on. */
    inside: string;
    /** What stands where they stood. */
    placement: string;
    /** Where that stands in the world, in meters. Without it where the ground is in the middle of them. */
    p?: [number, number, number] | null | undefined;
    /** The moment of the scene at which they stand as they did. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** What the shape of an entity is made of: how many points, faces and more there are, and how large it is before its scale. */
  "entity.mesh": {
    /** The entity. */
    entity: string;
    /** Which part of it. Without one its first shape. */
    part?: string | null | undefined;
  };
  /** Gives an entity another name. */
  "entity.rename": {
    /** The entity. */
    entity: string;
    /** What it is called from now on. */
    name: string;
  };
  /** Takes out what is written about the surface of an entity. It is grey plastic then. */
  "entity.resetMaterial": {
    /** The entity. */
    entity: string;
    /** The name of the material, as its shapes say it. Without one `main`. */
    slot?: string | null | undefined;
  };
  /** Changes what a part of an entity is made of. Only what is given changes. A new shape starts with its usual size, and stands where the old one did. A size that changes with time goes on doing that. */
  "entity.setBody": {
    /** The entity. */
    entity: string;
    /** Which part of it. Without one `main`, or the only one that it has. */
    part?: string | null | undefined;
    /** The part of its body that changes. */
    body: unknown;
  };
  /** Says what an entity is for whoever makes the film. It is found under that in the library. */
  "entity.setCategory": {
    /** The entity. */
    entity: string;
    /** What it counts as from now on. */
    category: "person" | "vehicle" | "prop" | "background" | "light" | "camera" | "sound" | "title" | "point";
  };
  /** Says how fast an entity usually goes. Ways that are drawn with `motion.drawPath` from now on take as long as that says, and those that are there stay as they are. */
  "entity.setCruise": {
    /** The entity. */
    entity: string;
    /** In meters per second, more than 0. Without it as fast as its category: 1.4 for people, 13.9 for vehicles, and 1 for all others. */
    speed?: number | null | undefined;
  };
  /** Changes how the surface of an entity looks. Only what is given changes. The names are those of OpenPBR Surface 1.1. */
  "entity.setMaterial": {
    /** The entity. */
    entity: string;
    /** The name of the material, as its shapes say it. Without one `main`. */
    slot?: string | null | undefined;
    /** What changes. `material.values` has all names, and how far each number can go. */
    values?: unknown;
    /** The pictures that values come from instead, by the same names. `picture.add` says what the `asset` of a file is. `null` takes one out. */
    maps?: unknown;
  };
  /** Changes where a part of an entity is and what it is called. Only what is given changes. What it is made of changes with `entity.setBody`. */
  "entity.setPart": {
    /** The entity. */
    entity: string;
    /** The name of the part. Without one `main`, or the only one that it has. */
    part?: string | null | undefined;
    /** What it is called for people. */
    name?: string | null | undefined;
    /** Where it is in the entity, or in its `parent`, in meters. */
    p?: [number, number, number] | null | undefined;
    /** How it is turned there. */
    q?: [number, number, number, number] | null | undefined;
    /** The same in degrees around x, y and z. This is kept as it is given. */
    e?: [number, number, number] | null | undefined;
    /** In which order these turn it, the outermost axis first. Without it as before, or YXZ. */
    order?: "XYZ" | "XZY" | "YXZ" | "YZX" | "ZXY" | "ZYX" | null | undefined;
    /** How many times as large it is there. */
    s?: [number, number, number] | null | undefined;
    /** Whether it is there at all, with all that goes along with it. */
    on?: boolean | null | undefined;
    /** The part that it goes along with, or `null` for none. It stays where its numbers say. */
    parent?: string | null | undefined;
    /** The name of the material that a shape looks like. */
    material?: string | null | undefined;
  };
  /** Writes down where an entity came from. Only what is given changes, and an empty text takes out what was there. */
  "entity.setSourceInfo": {
    /** The entity. */
    entity: string;
    /** Who made it. */
    by?: string | null | undefined;
    /** What it may be used for: a name of SPDX such as `CC-BY-4.0`, or any other text. */
    license?: string | null | undefined;
    /** The address where it was found. */
    url?: string | null | undefined;
    /** When it was received, such as `2026-12-23`. */
    date?: string | null | undefined;
    /** Whether people made it, a model, or both. */
    made?: "human" | "mixed" | "ai" | "unknown" | null | undefined;
  };
  /** Chooses how large the file of a video becomes, which codec it has, and how much is done for every picture. What is left out stays as it is. */
  "export.how": {
    /** How large the file becomes, by a name that the defaults have for that, such as `small`. */
    quality?: string | null | undefined;
    /** How many bits each point of a picture gets, more than 0. Then it is called `own`. */
    bits?: number | null | undefined;
    /** So many times as much noise is in an AAC as nobody hears, more than 0. */
    noise?: number | null | undefined;
    /** The codec, or `any` for the first one that works here: H.264 opens in most places. */
    codec?: "any" | "H.264" | "VP9" | "AV1" | null | undefined;
    /** What its sound is: AAC, which every program knows, or FLAC, of which nothing is lost. */
    sound?: "AAC" | "FLAC" | null | undefined;
    /** How good its pictures are, by a name that the defaults have for that. All that follows is what such a name stands for, and with another number it is called `own`. */
    look?: string | null | undefined;
    /** How often the edges in every point of its pictures are looked at, 1 or 4. */
    samples?: number | null | undefined;
    /** Along how many lines every point looks for what makes a corner dark, from 0 to 16. */
    ways?: number | null | undefined;
    /** How far they go at most, as a part of the height of the picture, from 0.01 to 1. */
    within?: number | null | undefined;
    /** How many points a sun has for its shadows for each of the picture, from 0.25 to 4. The shadows of a lamp are no finer than those of a sun would be. */
    shadows?: number | null | undefined;
    /** How wide the soft edge of a shadow of a sun can get, in such points, from 2 to 64. */
    soft?: number | null | undefined;
    /** How many points a lamp can have for its shadows on every side, from 64 to 8192. */
    lamps?: number | null | undefined;
    /** How bright a white surface still is where the light of a lamp ends that has no end of its own. White is 1, and it goes from 0.00001 to 0.1. */
    faint?: number | null | undefined;
    /** At how many places every point looks for what is out of focus over it, from 0 to 256. With 0 all is sharp. */
    blur?: number | null | undefined;
    /** Half of the largest circle that a point gets then, as a part of the height of the picture, from 0.001 to 0.5. What is even more out of focus stays like that. */
    widest?: number | null | undefined;
    /** At how many places every point looks for what moves over it while the shutter is open, from 0 to 256. With 0 nothing is spread. */
    streaks?: number | null | undefined;
    /** How far something is spread at most, as a part of the height of the picture, from 0.001 to 0.5. */
    longest?: number | null | undefined;
    /** Of so many pictures every frame is the mean, from 1 to 1024. Each shows another part of the time in which the shutter is open, so what moves is blurred as it is by a camera, whatever stands behind it. It takes so many times as long. */
    pictures?: number | null | undefined;
  };
  /** Makes one frame of the film as a file would have it, to look at it on the page. */
  "export.look": {
    /** The moment of the film. Without it, the frame on screen. */
    T?: number | null | undefined;
    /** As big as the film, or how many points the shorter side has. Without it, as chosen. */
    short?: string | null | undefined;
    /** How good its pictures are, by a name that the defaults have for that. Without it, as chosen. */
    look?: string | null | undefined;
  };
  /** Makes some frames from all over the film, or of a part of it, and says how long all of them would take. It leaves no file. */
  "export.measure": {
    /** A video, or a zip with a PNG for every frame. Without it, a video. */
    as?: "video" | "pictures" | null | undefined;
    /** As big as the film, or how many points the shorter side has. Without it, as chosen. */
    short?: string | null | undefined;
    /** How good its pictures are, by a name that the defaults have for that. Without it, as chosen. */
    look?: string | null | undefined;
    /** Only these shots. */
    shots?: string[] | null | undefined;
    /** Nothing of the film before this moment. */
    from?: number | null | undefined;
    /** The last moment. Without these three, as chosen. */
    to?: number | null | undefined;
  };
  /** Shows how a film becomes a file, or hides it. */
  "export.open": Record<string, never>;
  /** Chooses what of the film goes into a file. */
  "export.part": {
    /** All of the film, the shots that are chosen then, or what is between two moments. */
    what: "film" | "shots" | "range";
    /** The first moment of a range. Without it, as before. */
    from?: number | null | undefined;
    /** Its last one. The frame that is seen then is in it too. Without it, as before. */
    to?: number | null | undefined;
  };
  /** Begins to make the film, or a part of it, into a zip or a folder with a PNG for every frame. Each is called after its number in the film. */
  "export.pictures": {
    /** As big as the film, or how many points the shorter side has. Without it, as chosen. */
    short?: string | null | undefined;
    /** How good its pictures are, by a name that the defaults have for that. Without it, as chosen. */
    look?: string | null | undefined;
    /** Only these shots, one after another in the order of the film. */
    shots?: string[] | null | undefined;
    /** Nothing of the film before this moment. */
    from?: number | null | undefined;
    /** The last moment. The frame that is seen then is in it too. Without these three, as chosen. */
    to?: number | null | undefined;
    /** Whether there is nothing behind what is there, not even a sky. Without it, as chosen. */
    transparent?: boolean | null | undefined;
    /** How many bits each color has: 8, or 16 for a program that works on them. Without it, as chosen. */
    bits?: number | null | undefined;
    /** Whether to ask for a folder, and to put them into a new one in there instead of a zip. Not every browser can do that. */
    folder?: boolean | null | undefined;
  };
  /** Chooses how big a video and the pictures are. What cannot be as big as the film becomes as big as it can. */
  "export.size": {
    /** As big as the film, or how many points the shorter side has. */
    short: string;
  };
  /** Begins to make a WAV file out of all sounds of the film, or of a part of it, with 24 bits and 48000 samples in a second. */
  "export.sound": {
    /** What the file is. Nothing is lost with either, and FLAC is smaller. Without it, WAV. */
    as?: "wav" | "flac" | null | undefined;
    /** Only these shots, one after another in the order of the film. */
    shots?: string[] | null | undefined;
    /** Nothing of the film before this moment. */
    from?: number | null | undefined;
    /** The last moment. The frame that is seen then is in it too. Without these three, as chosen. */
    to?: number | null | undefined;
  };
  /** Ends the first export in the row of jobs. Nothing is left of it. */
  "export.stop": Record<string, never>;
  /** Begins to make the film, or a part of it, into a video. */
  "export.video": {
    /** As big as the film, or how many points the shorter side has. Without it, as chosen. */
    short?: string | null | undefined;
    /** How good its pictures are, by a name that the defaults have for that. Without it, as chosen. */
    look?: string | null | undefined;
    /** How large the file becomes. Without it, as chosen. */
    quality?: string | null | undefined;
    /** Its codec, or `any`. Without it, as chosen. */
    codec?: "any" | "H.264" | "VP9" | "AV1" | null | undefined;
    /** What its sound is. Without it, as chosen. */
    sound?: "AAC" | "FLAC" | null | undefined;
    /** Only these shots, one after another in the order of the film. */
    shots?: string[] | null | undefined;
    /** Nothing of the film before this moment. */
    from?: number | null | undefined;
    /** The last moment. The frame that is seen then is in it too. Without these three, as chosen. */
    to?: number | null | undefined;
  };
  /** What a film shows at a moment: which shot, and which moment of its scene. */
  "film.at": {
    /** The film. */
    film: string;
    /** The moment of the film. */
    T: number;
    /** The shot that is meant, as if it had begun before and went on after its end. Without it the one that is seen then. */
    shot?: string | null | undefined;
  };
  /** Chooses the film that the timeline and everything else is about, and looks at it. */
  "film.choose": {
    /** The film. */
    id: string;
  };
  /** Makes a film without any shot. */
  "film.create": {
    /** The new film. */
    id: string;
    /** What it is called. */
    name: string;
  };
  /** How the frames of a film are spread over its shots. */
  "film.frames": {
    /** The film. */
    film: string;
  };
  /** The frames of the shot at a frame of a film that come nearest to these moments of its scene. One moment can be seen several times, when the scene runs back. */
  "film.framesAt": {
    /** The film. */
    film: string;
    /** The number of any frame of the shot. */
    at: number;
    /** The moments of the scene. */
    moments: number[];
  };
  /** The markers of a film, and those of other films at a moment of a scene that it shows. */
  "film.markers": {
    /** The film. */
    film: string;
  };
  /** Changes the size, the frame rate or the first timecode of a film. Only what is given changes. */
  "film.setFormat": {
    /** The film. */
    film: string;
    /** How many points a picture has, across and down. */
    size?: [number, number] | null | undefined;
    /** The ratio of the sides. The size becomes the one with this ratio. */
    aspect?: [number, number] | null | undefined;
    /** So many frames in so many seconds. */
    fps?: [number, number] | null | undefined;
    /** What the first frame is called: hours, minutes, seconds, frames. With `;` before the frames, 29.97 and 59.94 are counted with drop frame. When only the rate changes, it becomes one that there is. */
    startTimecode?: string | null | undefined;
  };
  /** Changes how the light of a film becomes colors, and what is done to it before that. Only what is given changes. */
  "film.setGrade": {
    /** The film. */
    film: string;
    /** The way from light to the colors of a screen. */
    transform?: "aces2" | "agx" | "plain" | null | undefined;
    /** In stops: 1 is twice the light. From -20 to 20. */
    bright?: number | null | undefined;
    /** How far bright and dark are from each other, from 0 to 10. 1 is as it is. */
    contrast?: number | null | undefined;
    /** In kelvin, from 1000 to 1000000. More is warmer, and 6500 is as it is. */
    temperature?: number | null | undefined;
    /** Above 0 more magenta, below 0 more green, from -150 to 150. */
    tint?: number | null | undefined;
    /** How bright the light is that contrast leaves as it is, where 1 is white: what is brighter gets brighter still, and what is darker darker. From 0.0001 to 10000, and 0.18 is middle grey. */
    middle?: number | null | undefined;
    /** Whether colors that are too strong for the screen are pulled in. */
    compress?: boolean | null | undefined;
  };
  /** Whether the last shot gets longer by itself, until 3 seconds after the last thing in its scene has moved. That ends when somebody lets it end elsewhere. */
  "film.setLastShotAuto": {
    /** The film. */
    film: string;
    /** Whether it does. */
    on: boolean;
  };
  /** The tracks of a film, and when every sound on them begins and ends. */
  "film.sounds": {
    /** The film. */
    film: string;
  };
  /** When a film shows these moments of a scene: never, once, or several times. */
  "film.where": {
    /** The film. */
    film: string;
    /** The scene. */
    scene: string;
    /** The moments of the scene. */
    moments: number[];
  };
  /** Finds anything that can be done and does it. When it is open already it is closed. */
  "find.open": {
    /** What to look for. Then it stays open. */
    text?: string | null | undefined;
  };
  /** Goes to something in the project and chooses it. The plan goes there, and what is filmed stays as it is. */
  "find.show": {
    /** The id of it. */
    id: string;
    /** Whether another scene may come on screen for that. */
    leave?: boolean | null | undefined;
  };
  /** Finds what is in the project by its name. It begins with the scene on screen, and done once more it looks in all scenes, and then only in that one again. */
  "find.things": {
    /** What to look for. */
    text?: string | null | undefined;
    /** Whether all scenes count, or only the one on screen. */
    all?: boolean | null | undefined;
    /** `false` closes it. */
    on?: boolean | null | undefined;
  };
  /** Tells what a button does and when it can be pressed. */
  "help.show": {
    /** The name of what it does. Without it the help is closed. */
    name?: string | null | undefined;
  };
  /** Takes back or does again until this step is the last one that is done. */
  "history.goTo": {
    /** The number of the step, or 0 for the beginning. */
    step: number;
  };
  /** What was done, the oldest step first. */
  "history.list": {
    /** So many of the newest steps. Without it 200. */
    last?: number | null | undefined;
  };
  /** Shows older steps. */
  "history.more": Record<string, never>;
  /** Does the step again that was taken back last. */
  "history.redo": Record<string, never>;
  /** How much memory the steps need. */
  "history.size": Record<string, never>;
  /** Takes back the last step. */
  "history.undo": Record<string, never>;
  /** Takes back the last thing that was done to these records, and nothing that was done to others since. It becomes a new step. */
  "history.undoThis": {
    /** The ids of the records. */
    records: string[];
  };
  /** Ends a job. Nothing is left of it. */
  "job.cancel": {
    /** The id of the job. */
    job: string;
  };
  /** Lets a job rest. What it has done so far stays, and the next one goes on. */
  "job.pause": {
    /** The id of the job. */
    job: string;
  };
  /** Puts a job somewhere else in the row. The first one is done first. */
  "job.reorder": {
    /** The id of the job. */
    job: string;
    /** The job that comes right after it. Without one it goes to the end. */
    before?: string | null | undefined;
  };
  /** Lets a job go on that rests. */
  "job.resume": {
    /** The id of the job. */
    job: string;
  };
  /** Does a job again that failed, with the film as it is now. */
  "job.retry": {
    /** The id of the job. */
    job: string;
    /** What to make now. Without it, the same as before. */
    as?: "video" | "pictures" | null | undefined;
  };
  /** Shows what the program is busy with, or hides it. */
  "jobs.show": Record<string, never>;
  /** Lays an empty layer on what moves something. What is changed in it changes what is seen, and nothing below it. As long as it is empty, all stays as it is. */
  "layer.add": {
    /** What moves. */
    placement: string;
    /** The new layer. */
    layer: string;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Whether it says how much more, or covers what is below it. Without it `add`. */
    mode?: "add" | "over" | null | undefined;
    /** How the angles of one that adds are added: all three as one turn in its own axes, or each to the same one below. Without it `layer`. */
    addBy?: "layer" | "axes" | null | undefined;
    /** What it is called. */
    name?: string | null | undefined;
    /** How many layers are below it. Without it all are. */
    index?: number | null | undefined;
  };
  /** Lets a layer add that covered what is below it, or the other way around, and changes what is in it so that all is seen as before. `layer.set` with a `mode` changes only what it means. */
  "layer.convert": {
    /** What moves. */
    placement: string;
    /** The layer. */
    layer: string;
    /** Whether it says how much more, or covers what is below it. */
    mode: "add" | "over";
    /** How the angles of one that adds are added: all three as one turn in its own axes, or each to the same one below. Without it `layer`. */
    addBy?: "layer" | "axes" | null | undefined;
  };
  /** Takes a layer away. What is below it is seen again as it was. */
  "layer.delete": {
    /** What moves. */
    placement: string;
    /** The layer. */
    layer: string;
  };
  /** Lets a layer go away gently, so that it does nothing from a moment on, or nothing until then. */
  "layer.fade": {
    /** What moves. */
    placement: string;
    /** The layer. */
    layer: string;
    /** The moment of the scene from which on, or up to which, it does nothing. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** How long it takes until then, or from then on. It does not begin before the scene does. */
    len: number;
    /** Whether it does nothing after the moment, or before it. Without it `after`. */
    side?: "after" | "before" | null | undefined;
  };
  /** Makes one layer of this one and the next one below it, which keeps its id and its name. All is seen as before at every picture. What cannot be written as it was gets the points and keys that it needs for that, and the answer says how much it is off at most. */
  "layer.mergeDown": {
    /** What moves. */
    placement: string;
    /** The upper one of the two. It goes away. */
    layer: string;
  };
  /** Puts a layer between two others, or below or on top of all. */
  "layer.reorder": {
    /** What moves. */
    placement: string;
    /** The layer. */
    layer: string;
    /** How many of the others are below it. */
    index: number;
  };
  /** Says how a layer counts. Only what is said changes. */
  "layer.set": {
    /** What moves. */
    placement: string;
    /** The layer. */
    layer: string;
    /** What it is called. */
    name?: string | null | undefined;
    /** Whether it counts at all. */
    on?: boolean | null | undefined;
    /** Whether only this one is seen, and others that say so too. A film that is made has all. */
    solo?: boolean | null | undefined;
    /** Whether nobody can change it. Nothing else can be said together with that. */
    locked?: boolean | null | undefined;
    /** Which values it is about: `position`, `facing` and any that has keys. None is all. */
    fields?: string[] | null | undefined;
    /** Whether it says how much more, or covers what is below it. What is in it stays, and so means something else then. */
    mode?: "add" | "over" | null | undefined;
    /** How the angles of one that adds are added: all three as one turn in its own axes, or each to the same one below. One that begins to add gets `layer`. */
    addBy?: "layer" | "axes" | null | undefined;
    /** How much of it counts: 1 is all, and 0 is nothing. */
    weight?: number | null | undefined;
    /** Only with `weight`: the moment of the scene at which it is this much. Without a moment it always is. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Makes a panel bigger or smaller. */
  "layout.resize": {
    /** Which one. */
    edge: "left" | "right" | "bottom";
    /** In points of the screen. */
    size: number;
  };
  /** Says where on earth a location is. From that follows where the sun stands in its scenes. Only what is given changes. */
  "location.setEarth": {
    /** The location. */
    location: string;
    /** In degrees to the north, and to the east. To the south and to the west is below 0. */
    latlong?: [number, number] | null | undefined;
    /** How many degrees north is to the right of where a camera looks that is not turned. */
    north?: number | null | undefined;
    /** How many hours the clocks there are ahead of those in Greenwich. As long as nobody says it the sun is highest at about 12. */
    zone?: number | null | undefined;
  };
  /** Gives a moment a name. It stays where it is in the film, or goes along with a shot, with a moment of a scene or with another marker, whatever happens to the film. */
  "marker.add": {
    /** The new marker. */
    id: string;
    /** The film. */
    film: string;
    /** What it is called. */
    name?: string | null | undefined;
    /** The moment of the film. */
    t?: number | null | undefined;
    /** What it goes along with. Without it only the film. */
    to?: "film" | "shot" | "scene" | "marker" | null | undefined;
    /** Which shot, scene or marker that is. Without it the shot, or the scene, that is seen at `t`. */
    of?: string | null | undefined;
    /** Instead of `t` how long after the beginning of that it is. */
    at?: number | null | undefined;
    /** Its color. */
    color?: unknown | null | undefined;
    /** What somebody has to say about it. */
    note?: string | null | undefined;
  };
  /** Deletes a marker. What went along with it stays where it is. */
  "marker.delete": {
    /** The marker. */
    marker: string;
  };
  /** Changes a marker. Only what is given changes. When it goes along with something else it stays at the same moment, and when it moves, all that goes along with it moves too. */
  "marker.set": {
    /** The marker. */
    marker: string;
    /** What it is called from now on. */
    name?: string | null | undefined;
    /** The moment of the film at which it is from now on. */
    t?: number | null | undefined;
    /** Of which film `t` is a moment. Without it of the one in which the marker was made. */
    film?: string | null | undefined;
    /** What it goes along with from now on. */
    to?: "film" | "shot" | "scene" | "marker" | null | undefined;
    /** Which shot, scene or marker that is. Without it the shot, or the scene, that is seen then. */
    of?: string | null | undefined;
    /** Instead of `t` how long after the beginning of that it is. */
    at?: number | null | undefined;
    /** Whether it goes as far as what goes along with it can when something is in the way, instead of not at all. */
    nearest?: boolean | null | undefined;
    /** Its color, or `null` for the usual one. */
    color?: unknown | null | undefined;
    /** What somebody has to say about it. */
    note?: string | null | undefined;
  };
  /** What is written about surfaces and is not seen in pictures. */
  "material.notDrawn": {
    /** Only this entity, and otherwise all of them. */
    entity?: string | null | undefined;
  };
  /** Everything that can be said about the surface of an entity, and what it is now. */
  "material.values": {
    /** The entity. */
    entity: string;
    /** Which part of it. A basic shape has only `main`. */
    slot?: string | null | undefined;
  };
  /** Takes away everything that moves something, and what turns it over time. It stands still from now on. Other values that change with time go on doing that. */
  "motion.clear": {
    /** What stands still. */
    placement: string;
    /** `now` leaves it where it is seen at a moment, and turned like that. `start` is where it was placed, which is usual. */
    keep?: "now" | "start" | null | undefined;
    /** The moment of the scene, for `now`. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Instead of `keep` where it stands, in meters. */
    p?: [number, number, number] | null | undefined;
  };
  /** Takes the moment of a point away. It only bends the path from now on, and nothing else has another moment. */
  "motion.clearPointTime": {
    /** What moves along the path. */
    placement: string;
    /** The point: neither the first nor the last one with a moment. */
    point: string;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says once more what some keys say, so that the first of them is at this moment. It takes the place of what is said at the same moments. What the other one cannot change stays as it is, and the answer says so under `left`. */
  "motion.copyKeys": {
    /** Whose values they are. */
    from: string;
    /** The keys of each value. */
    keys: {
      /** The way to the value. */
      field: string;
      /** When the keys are in its own time, as `value.overTime` lists it. */
      at: number[];
    }[];
    /** Who does that too. It can be the same one. */
    to: string;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
  };
  /** Takes the moment away at which a value was said, or all of them. Then the value does not change with time any more. The size, and whether it is seen, stay as they were last. */
  "motion.deleteKeys": {
    /** Whose value it is. */
    of: string;
    /** The way to the value. */
    field: string;
    /** The moment of the scene, as `value.overTime` lists it. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Instead of both the moment of its own time, as `value.overTime` lists it too. */
    own?: number | null | undefined;
    /** Whether all go away, and not only this one. It stays as it is at this moment then. */
    all?: boolean | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Takes points out of a path. When the first or the last one goes, the one that is at that end now gets the moment at which it was passed. */
  "motion.deletePoints": {
    /** What moves along the path. */
    placement: string;
    /** The points. */
    points: string[];
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Lets something go to these places, one after another, as fast as it usually goes. It begins at this moment from where it stands. What has a path already goes on from the end of that, and nothing before changes. It comes to each place just when a frame begins. */
  "motion.drawPath": {
    /** What goes there. */
    placement: string;
    /** The places, each as seen from what it goes along with, which mostly is the world. */
    points: {
      /** Where that is, in meters. */
      p: [number, number, number];
      /** How far the middle of the way there is beside the straight one, in meters. */
      bend?: [number, number, number] | undefined;
    }[];
    /** The moment of the scene. One that has a path leaves the end of it then, or when it gets there if that is later. Without this it does at once. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** What all new ids come from. */
    seed: string;
  };
  /** Makes something equally fast on its whole path. It begins, ends and stays when it did. */
  "motion.evenSpeed": {
    /** What moves along the path. */
    placement: string;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** What decides which way something looks. */
  "motion.facing": {
    /** What looks there. */
    placement: string;
    /** The moment of the scene at which another layer can decide. Without it nothing is said about other layers. */
    t?: number | null | undefined;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** What something follows, and how late it is then. */
  "motion.follow": {
    /** What moves. */
    placement: string;
    /** The moment of the scene. */
    t: number;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** How much two of the three axes lie on each other around which something is turned: from 0 to 100. The more, the faster it can spin around where it goes from one moment to another. */
  "motion.gimbal": {
    /** What is turned. */
    placement: string;
    /** How it would be in this order, the outermost axis first. Without it as it is. */
    order?: "XYZ" | "XZY" | "YXZ" | "YZX" | "ZXY" | "ZYX" | null | undefined;
    /** The moment of the scene. */
    t: number;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Lets points and keys go along with a marker of their scene. They stay where they are, and move by as much as the marker from then on. */
  "motion.goWith": {
    /** What moves. */
    of: string;
    /** Which points of its path. Each has a moment. */
    points?: string[] | null | undefined;
    /** Which keys of its values, by their own time. */
    keys?: {
      /** The way to the value. */
      field: string;
      /** When the keys are in its own time, as `value.overTime` lists it. */
      at: number[];
    }[] | null | undefined;
    /** The marker, or `null` for none any more. */
    marker: string | null;
    /** The layer with the keys. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Puts a point between two others that only bends the path. The path stays as it is, or the new point goes somewhere at once. */
  "motion.insertPoint": {
    /** What moves along the path. */
    placement: string;
    /** The point right before the new one. */
    after: string;
    /** Where on the curve from that to the next point: more than 0 and less than 1. */
    u: number;
    /** How far the new point goes from there, in meters. */
    by?: [number, number, number] | null | undefined;
    /** The new point. */
    point: string;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** What lies on what of all that moves something, the lowest layer first. */
  "motion.layers": {
    /** What moves. */
    placement: string;
    /** The moment of the scene. */
    t: number;
  };
  /** How something moves along its path: when it comes to each point and how fast it is there, and from each point with a moment to the next, how far that is, how long it takes and how fast it is on average. */
  "motion.legs": {
    /** What moves. */
    placement: string;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Lets something move as in a mirror that stands where it begins. Twice is as before. What it follows and what a camera stands on stay as they are, and the answer says so under `left`. */
  "motion.mirror": {
    /** What moves. */
    placement: string;
    /** Which way is turned around, as seen from what it goes along with. `x` is left and right, which is usual, `y` up and down, and `z` front and back. */
    axis?: "x" | "y" | "z" | null | undefined;
  };
  /** Takes keys to another moment, all by as much, and those of one value also to another value. None of them goes past a key that stays. */
  "motion.moveKeys": {
    /** Whose values they are. */
    of: string;
    /** The keys of each value. Without it all that are at `from`, whatever they are about. */
    keys?: {
      /** The way to the value. */
      field: string;
      /** When the keys are in its own time, as `value.overTime` lists it. */
      at: number[];
    }[] | null | undefined;
    /** How much later in its own time. Below 0 it is earlier. */
    by?: number | null | undefined;
    /** A moment of the scene. Instead of `by`, `t` or `T` says when what is there comes from now on. */
    from?: number | null | undefined;
    /** The moment of the scene to which that comes. */
    t?: number | null | undefined;
    /** The same as a moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** How much more each of them says, for one value that is a number or several. */
    add?: unknown;
    /** Whether they go as far as they can when something is in the way, instead of not at all. */
    nearest?: boolean | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Moves points of a path. Each keeps its moment and its handles. */
  "motion.movePoints": {
    /** What moves along the path. */
    placement: string;
    /** The points. */
    points: string[];
    /** How far they go, in meters. Of a layer that adds it is how far the thing itself goes at that moment, however much of the layer counts. */
    by: [number, number, number];
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Gives others all that moves something: its path, where it looks, its values, its layers and what a camera stands on. Whatever moved them before goes away. What one of them cannot have is left out, and the answer says so under `left`. */
  "motion.paste": {
    /** What moves like that already. It stays as it is. */
    from: string;
    /** What moves like that from now on. It can stand in another scene. */
    to: string[];
    /** `start` begins where each of them stands, which is usual, and `keep` goes where the other one goes. */
    place?: "start" | "keep" | null | undefined;
    /** The ids of all that is new come from this. */
    seed: string;
  };
  /** The points where things have to be and when, and the way through them. */
  "motion.path": {
    /** What moves. */
    placements: string[];
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Lets something move the other way around in the same time: from where it ended to where it began. Twice is as before. What it follows, what a camera stands on for a while, and how far away it is sharp, stay as they are, and the answer says so under `left`. */
  "motion.reverse": {
    /** What moves. */
    placement: string;
  };
  /** Says how fast something comes to a point. */
  "motion.setArrive": {
    /** What moves along the path. */
    placement: string;
    /** The point. */
    point: string;
    /** As it fits, as fast as on the way there, gently until it stands, or so many meters per second. */
    to: "auto" | "even" | "slow" | number;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says which way something looks: as it was turned by hand, where its path goes, or at something else that stands in the scene. Only one of these counts at a time. */
  "motion.setFacing": {
    /** What looks there. */
    placement: string;
    /** `stand` is as it was turned by hand, `along` where its path goes, and `at` at `target`. */
    kind: "stand" | "along" | "at";
    /** Only for `along`: over how many meters of the path it turns. Without it as before, or 2.5. */
    reach?: number | null | undefined;
    /** Only for `along`: whether it goes backwards. */
    backwards?: boolean | null | undefined;
    /** Only for `along`: whether it looks up and down with the path. */
    tilt?: boolean | null | undefined;
    /** Only for `along`: from when on, while its path has not begun. `start` is only when that begins, `always` from the beginning, and `here` from a moment on. `usual` is `always` for a path that begins at 0 of its own time, and else `start`. */
    early?: "usual" | "start" | "always" | "here" | null | undefined;
    /** Only for `early` `here`: the moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Only for `at`: at what. */
    target?: string | null | undefined;
    /** Only for `at`: a part of that. So far it looks at the whole of it. */
    part?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says how a value goes on from a moment to the next one. */
  "motion.setKeyShape": {
    /** Whose value it is. */
    of: string;
    /** The way to the value. */
    field: string;
    /** The moment of the scene, as `value.overTime` lists it. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Instead of both the moment of its own time, as `value.overTime` lists it too. */
    own?: number | null | undefined;
    /** `auto` is smooth and never goes too far, `line` is even, `step` waits and jumps, `jump` jumps at once and waits, and `free` goes where the handles say. It begins with those that change nothing. */
    shape?: "auto" | "line" | "step" | "jump" | "free" | null | undefined;
    /** How far from here the handle is on the way in. */
    in?: unknown;
    /** The same on the way out. */
    out?: unknown;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says how fast something leaves a point. */
  "motion.setLeave": {
    /** What moves along the path. */
    placement: string;
    /** The point. */
    point: string;
    /** As it fits, as fast as on the way from there, gently from where it stands, or so many meters per second. */
    to: "auto" | "even" | "slow" | number;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says where something is at a moment. The first time this makes a path from where it stood when the shot on screen began. */
  "motion.setPointAt": {
    /** What moves. */
    placement: string;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Where it is then, in meters. When it goes along with something else, as seen from there. The layer gets what it needs for that. */
    p: [number, number, number];
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
    /** Needed when there is no point at this moment yet. */
    point?: string | null | undefined;
    /** Needed when the path begins earlier with this. */
    start?: string | null | undefined;
  };
  /** Gives a point of a path a name. */
  "motion.setPointName": {
    /** What moves. */
    placement: string;
    /** The point. */
    point: string;
    /** What it is called from now on. An empty text takes the name away. */
    name: string;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says how a path goes through a point. Points at one place are one corner and get the same. */
  "motion.setPointShape": {
    /** What moves along the path. */
    placement: string;
    /** The point. */
    point: string;
    /** Smoothly, straight in and out, or as two handles say. */
    shape: "auto" | "corner" | "free";
    /** How far from the point the handle on the way in is, in meters. Only when it is free. Without it the way stays as it is there. */
    in?: [number, number, number] | null | undefined;
    /** The same on the way out. */
    out?: [number, number, number] | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says when something comes to a point of its path. What comes later moves along just as much. A point that only bent the path has a moment from now on. */
  "motion.setPointTime": {
    /** What moves along the path. */
    placement: string;
    /** The point. */
    point: string;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Instead of both the moment of its own time, as `motion.legs` has it. */
    own?: number | null | undefined;
    /** Whether all other points keep their moments. */
    keepRest?: boolean | null | undefined;
    /** Whether it comes there as near to that moment as it can when another point is in the way, instead of not at all. */
    nearest?: boolean | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says in which order the three angles of something turn it, and gives it others with which it is turned as before at every moment. What changes with time gets the keys it needs for that: at any picture it is a tenth of a degree off at most. */
  "motion.setRotationOrder": {
    /** What is turned. */
    placement: string;
    /** The outermost axis first. "YXZ" turns around z first and around y last. It is what USD, Maya and Blender call ZXY. */
    order: "XYZ" | "XZY" | "YXZ" | "YZX" | "ZXY" | "ZYX";
  };
  /** Says how fast something goes from a point to the next one with a moment. So it comes there at another moment, and what comes later moves along. */
  "motion.setSpeed": {
    /** What moves along the path. */
    placement: string;
    /** The point where that begins. */
    from: string;
    /** How fast it is on average, in meters per second. */
    speed: number;
    /** Whether all points but the next one keep their moments. */
    keepRest?: boolean | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says how long something stands still at a point. It comes there when it did, and what comes later moves along. */
  "motion.setStay": {
    /** What moves along the path. */
    placement: string;
    /** The point. */
    point: string;
    /** How long. */
    stay?: number | null | undefined;
    /** Instead of `stay` the moment of the scene at which it leaves. */
    t?: number | null | undefined;
    /** The same as a moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** Whether all other points keep their moments. */
    keepRest?: boolean | null | undefined;
    /** Whether it stays as nearly so long as it can when another point is in the way, instead of as before. */
    nearest?: boolean | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Says what a value is at a moment, and so makes it change with time. Between two such moments it goes from the one to the other. `place.x`, `place.y` and `place.z` are where something is along each axis, in meters, when no path says that. `turn.x`, `turn.y` and `turn.z` are the angles in degrees by which something is turned. They can go around more than once. */
  "motion.setValueKey": {
    /** Whose value it is: something that stands in a scene. Only there it changes. */
    of: string;
    /** The way to the value. `value.overTime` lists all that can change. */
    field: string;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The value. Without it what it is then anyway. The layer gets what it needs for that. */
    v?: unknown;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Lets something do all that it does later or earlier. */
  "motion.shift": {
    /** What moves. */
    placement: string;
    /** How much later in its own time. Below 0 it is earlier. */
    by?: number | null | undefined;
    /** Instead of `by` a moment of the scene, and `t` or `T` says when what it does there comes from now on. */
    from?: number | null | undefined;
    /** The moment of the scene to which that comes. */
    t?: number | null | undefined;
    /** The same as a moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Lets something take more or less time for all that it does. It begins when it did, or is at another moment that stays where it is. */
  "motion.stretch": {
    /** What moves. */
    placement: string;
    /** How many times as long it takes: 2 is twice as long, and so half as fast. */
    rate?: number | null | undefined;
    /** Instead of `rate` a moment of the scene, and `t` or `T` says when what it does there comes from now on. */
    from?: number | null | undefined;
    /** The moment of the scene to which that comes. */
    t?: number | null | undefined;
    /** The same as a moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The moment of the scene that stays where it is. Without it that is its beginning. */
    fixed?: number | null | undefined;
  };
  /** Makes keys for each axis out of a path, so that something can go up and down in another way than to the side. All is seen as before at every picture. What looks where the path goes gets keys for its angles, too. */
  "motion.toAxes": {
    /** What moves. */
    placement: string;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Makes a path out of the keys for each axis, with as many points as that needs. All is seen as before at every picture. */
  "motion.toPath": {
    /** What moves. */
    placement: string;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** How `motion.toAxes` or `motion.toPath` would come out, without doing it: how much it would be off at most, and how many keys or points it would have. */
  "motion.tryAs": {
    /** What moves. */
    placement: string;
    /** What it would become: keys for each axis, or a path. */
    as: "axes" | "path";
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Fetches the part of the engine that reads pictures and writes videos. That comes by itself when something needs it, and once it is here no connection is needed any more. */
  "part.fetch": Record<string, never>;
  /** Takes the last place of the way that is being drawn back. When there is none it is over. */
  "path.back": Record<string, never>;
  /** Gives up the way that is being drawn, as if nothing had been. */
  "path.cancel": Record<string, never>;
  /** Ends the way that is being drawn. It is one step. */
  "path.finish": Record<string, never>;
  /** Lets the way that is being drawn go on to a point of the picture. */
  "path.to": {
    /** The point of what is filmed, from (0, 0) at the top left to (1, 1). */
    point: [number, number];
    /** Which of the surfaces there, one behind the other, the first being 0. */
    nth?: number | null | undefined;
    /** So many meters higher than that. */
    higher?: number | null | undefined;
    /** So many meters to the right the middle of the way there is bent, below 0 to the left. */
    aside?: number | null | undefined;
  };
  /** Lets somebody choose a picture, and keeps its file with the project. Nothing has it on it yet: `entity.setMaterial` does that with the `asset` it says. */
  "picture.add": Record<string, never>;
  /** Shows how a frame becomes a photo, or hides it. */
  "picture.open": Record<string, never>;
  /** Begins to make one frame of the film into a file. It can be larger than what the graphics card draws at once: then it is drawn in parts, which nobody sees. */
  "picture.save": {
    /** The moment of the film. Without it, the frame on screen. */
    T?: number | null | undefined;
    /** How many points it has from left to right. Without these two, as chosen, and with only one of them it has the shape of the film. */
    width?: number | null | undefined;
    /** How many points it has from top to bottom. */
    height?: number | null | undefined;
    /** A PNG, of which nothing is lost, or a smaller JPG. Without it, as chosen. */
    as?: "png" | "jpg" | null | undefined;
    /** Whether there is nothing behind what is there, not even a sky. Only for a PNG. */
    transparent?: boolean | null | undefined;
    /** How many bits each color of a PNG has: 8, or 16 for a program that works on them. */
    bits?: number | null | undefined;
    /** How good a JPG is, from 1, for the smallest file, to 100. */
    quality?: number | null | undefined;
    /** How good the picture is, by a name that the defaults have for that. Without it, as chosen. */
    look?: string | null | undefined;
  };
  /** Lines these up along one axis of the world, each with all that goes along with it: where they begin, their middles or where they end. How far they reach is as they are turned at that moment. A path comes along as a whole. */
  "placement.align": {
    /** What is lined up, all in one scene. */
    placements: string[];
    /** Along which axis they go: `x`, `y`, which is up and down, or `z`. */
    axis: "x" | "y" | "z";
    /** What of them is in one line then. `start` is their lowest number. */
    to: "start" | "middle" | "end";
    /** With what: the `first` of the list, which stays where it is, or how far `all` of them together reach, which is usual. */
    with?: "first" | "all" | null | undefined;
    /** Instead of `with` a place on that axis, in meters. 0 with `y` is the floor. */
    at?: number | null | undefined;
    /** The moment of the scene at which it is so. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Takes something out of its scene, with its motion. The entity stays. What looked at it goes on looking where it was last. What went along with it goes by itself, from where that is. */
  "placement.delete": {
    /** What goes away. */
    placement: string;
    /** The moment of the scene at which nothing else moves by this. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Gives these the same room between them along one axis of the world. They stay in their order, and the first and the last stay where they are. A path comes along as a whole. */
  "placement.distribute": {
    /** What gets the same room, all in one scene. At least three, or two with `far`. */
    placements: string[];
    /** Along which axis: `x`, `y`, which is up and down, or `z`. */
    axis: "x" | "y" | "z";
    /** What is the same: the `gaps` from where one ends to where the next begins, which is usual, or how far it is from middle to middle. */
    what?: "gaps" | "middles" | null | undefined;
    /** So many meters. Then the last one also moves. */
    far?: number | null | undefined;
    /** The moment of the scene at which it is so. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Puts an entity into a scene. The same one can stand in it many times. */
  "placement.drop": {
    /** What stands there from now on. */
    id: string;
    /** The scene. */
    scene: string;
    /** What is put there. */
    entity: string;
    /** Where, in meters. Without it in the middle. */
    p?: [number, number, number] | null | undefined;
    /** Its direction, as a quaternion. */
    q?: [number, number, number, number] | null | undefined;
    /** How many times bigger it is. Below 0 is mirrored. */
    s?: [number, number, number] | null | undefined;
  };
  /** Puts these into their scene once more, or several times, with how they move, what is different only of them, also in one shot alone, and all that goes along with them. What they look at or follow among themselves is the new one then, and anything else is the same as before. The new ones are not pinned. */
  "placement.duplicate": {
    /** What there is once more then, all in one scene. */
    placements: string[];
    /** How far away the new ones are in the world, in meters, at every moment. Without it they are right beside each other along x. */
    by?: [number, number, number] | null | undefined;
    /** How often, from 1 to 10000. Each time it is as much further away. Without it once. */
    times?: number | null | undefined;
    /** The moment of the scene at which it is so far away. It only makes a difference when it goes along with something that turns, or for how far these reach. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The ids of all that is new come from this. */
    seed: string;
  };
  /** Makes something so many times as large as it is, in all directions or in one. */
  "placement.growBy": {
    /** What gets another size. */
    placement: string;
    /** So many times, more than 0. */
    by: number;
    /** Only in one direction: the one of its own axes that is the nearest to this direction of the world. */
    along?: [number, number, number] | null | undefined;
    /** The place in the world from which it goes away by as much, in meters. Without it, it stays where it is. */
    about?: [number, number, number] | null | undefined;
    /** The moment of the scene. Needed when it moves or its size changes with time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
    /** Needed when it goes to another place and there is no point at this moment yet. */
    point?: string | null | undefined;
    /** Needed when the path begins earlier with this. */
    start?: string | null | undefined;
  };
  /** Takes something from the library in hand. The next press on a picture puts it there. */
  "placement.hold": {
    /** What to put there. */
    entity: string;
  };
  /** Moves something that stands in a scene. Its path comes along as a whole. When it goes along with something else, `p` is as seen from there. */
  "placement.move": {
    /** What is moved. */
    placement: string;
    /** Where it goes, in meters. */
    p: [number, number, number];
  };
  /** Pins these: from then on nobody can move, change or take them out by accident, and a press goes through them to what is behind. How they move stays too, and is still seen. What goes along with something else goes on doing that. They can still be called something else, and what they are made of can change. */
  "placement.pin": {
    /** What stays as it is. */
    placements: string[];
  };
  /** Pins everything else in a scene, but no cameras, lights and sounds. */
  "placement.pinOthers": {
    /** What stays free, all in one scene. How it is until now does not change. */
    keep: string[];
  };
  /** Puts something at another place in the list of its scene. In the pictures nothing changes. */
  "placement.reorder": {
    /** What goes to another place. */
    placement: string;
    /** What stands before it then, in the same scene. `null` is the beginning. */
    after: string | null;
  };
  /** Turns something that stands in a scene. Its path turns around it to the left and right, and stays where it is when it leans. What looks where its path goes goes on doing so however far it leans: past half a turn, `backwards` changes with it when nobody wrote down how far it is turned to the side. Its angles over time are turned as far as it is. What follows something and has no path turns where it is. */
  "placement.rotate": {
    /** What is turned. */
    placement: string;
    /** Its new direction, as a quaternion. This or `e`. */
    q?: [number, number, number, number] | null | undefined;
    /** The same as degrees around x, y and z. They stay as they are given, also when they go around more than once. */
    e?: [number, number, number] | null | undefined;
    /** In which order these turn it, the outermost axis first. Without it as before, or YXZ: first around z, then x, then y. */
    order?: "XYZ" | "XZY" | "YXZ" | "YZX" | "ZXY" | "ZYX" | null | undefined;
    /** Whether its path stays as it is. While it looks where that goes, only how it leans shows then, and while it looks at something, nothing does. */
    alone?: boolean | null | undefined;
  };
  /** Makes something in a scene bigger or smaller. Its path stays as it is. */
  "placement.scale": {
    /** What gets another size. */
    placement: string;
    /** How many times bigger it is than the entity. Below 0 is mirrored. Without it as before. */
    s?: [number, number, number] | null | undefined;
    /** Makes it its own mirror image along this axis after that. Twice is as before. */
    flip?: "x" | "y" | "z" | null | undefined;
  };
  /** Lets something in this one be different only here. Everywhere else it stays as it is. */
  "placement.setInside": {
    /** The one that is different. */
    placement: string;
    /** What in it, as it stands in the scene of that. When it is in others there, all of those come before it, from the outermost on. */
    inside: string[];
    /** Which field of that placement. */
    field: "show.picture" | "show.shadow" | "at.p" | "at.q" | "at.s" | "label";
    /** What it is here. `null` makes it the same as everywhere. */
    value?: unknown;
    /** Its id comes from this. */
    seed: string;
  };
  /** Calls something in a scene differently from what it is made of, so that one of many has a name of its own. */
  "placement.setLabel": {
    /** What gets the name. */
    placement: string;
    /** What it is called from now on. With nothing in it, it is called as before. */
    label: string;
  };
  /** Lets something go along with something else in its scene, or by itself again. At the moment this is done nothing looks different: its place, its direction and its size, and its path, are said anew as seen from there. Only what looks where its path goes can be turned otherwise then, when it goes along with something that leans. The answer says so, and what goes along with it stays where it is. */
  "placement.setParent": {
    /** What goes along. */
    placement: string;
    /** With what. `null`, or nothing at all, lets it go by itself. */
    parent?: string | null | undefined;
    /** With which part of that. So far it goes along with the whole of it. */
    part?: string | null | undefined;
    /** Whether the size of that stretches it too. Without this it is as before, or yes. */
    inheritScale?: boolean | null | undefined;
    /** The moment of the scene at which it stays where it is. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Lets the camera see these, or not, and whether they throw a shadow. They stay where they are, and what goes along with them is still seen. A light that is not seen is off, and nothing throws a shadow that is not seen. */
  "placement.setShow": {
    /** What is seen or not. */
    placements: string[];
    /** Whether the picture has them. Without it that stays. */
    picture?: boolean | null | undefined;
    /** Whether they throw a shadow in the picture. Without it that stays. */
    shadow?: boolean | null | undefined;
  };
  /** Puts each of these on what is right under it, with all that goes along with it. It goes straight down from its middle until the lowest of it stands on the first surface there. What it is sunk into it comes out of. What is all inside of something, as in a room, stands on the floor of that. They never stand on each other, and what goes along with another one of them only goes with that. A path comes along as a whole. What has nothing under it stays where it is. */
  "placement.toGround": {
    /** What goes there, all in one scene. */
    placements: string[];
    /** The moment of the scene at which it stands there. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Turns something by so many degrees: around one of its own axes, or around a direction of the world. What moves, or is turned over time, is only turned otherwise at this moment. */
  "placement.turnBy": {
    /** What is turned. */
    placement: string;
    /** By how many degrees, counterclockwise for whom the axis points at. It can be more than once around. */
    by: number;
    /** The one of its three angles that changes. Then the two others stay as they are. */
    axis?: "x" | "y" | "z" | null | undefined;
    /** Instead of `axis` a direction of the world. */
    around?: [number, number, number] | null | undefined;
    /** Only with `around`: the place in the world around which it goes too, in meters. Without it, it stays where it is. */
    about?: [number, number, number] | null | undefined;
    /** Whether all of its path and of how it is turned over time comes along. */
    whole?: boolean | null | undefined;
    /** Whether something that looks where its path goes, or at something else, is turned by hand from now on. It begins as it is turned at this moment. */
    byHand?: boolean | null | undefined;
    /** The moment of the scene. Needed when it moves or is turned over time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The layer that says so. Without it the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Needed when nothing moves it yet. */
    take?: string | null | undefined;
    /** Needed when nobody moved it by hand yet. */
    layer?: string | null | undefined;
    /** Needed when it goes to another place and there is no point at this moment yet. */
    point?: string | null | undefined;
    /** Needed when the path begins earlier with this. */
    start?: string | null | undefined;
  };
  /** Around what a hand can turn something, and how it is turned at a moment. */
  "placement.turning": {
    /** What is turned. */
    placement: string;
    /** The shot that shows it, when that is not as in the scene. */
    shot?: string | null | undefined;
    /** The moment of the scene. */
    t: number;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Lets everything that is in this one stand in its scene by itself, where it is. What moves as a whole goes on doing that: then something empty stays, and all of it goes along with that. So it is too when the whole leans or is uneven or mirrored, and something in it looks where its path goes or at something. When it stands nowhere else, the entity and its scene are gone. */
  "placement.ungroup": {
    /** What is taken apart. */
    placement: string;
    /** The moment of the scene at which all stands as it did. Without one the beginning. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** The ids of all that is new come from this. */
    seed: string;
  };
  /** Lets these go again. They are as they were when they were pinned. */
  "placement.unpin": {
    /** What can be changed again. */
    placements: string[];
  };
  /** Chooses how different things are from each other that a hand puts into a scene. */
  "placement.vary": {
    /** Up to so many degrees each is turned to either side, from 0 to 180. */
    turn?: number | null | undefined;
    /** Up to such a part of its size each is larger or smaller, from 0 to 0.9. */
    size?: number | null | undefined;
  };
  /** Leaves out of the plan what is higher than this, like the roof of a house. */
  "plan.cut": {
    /** In meters. Without it everything is seen. */
    height?: number | null | undefined;
  };
  /** Shows all of the scene in the plan, or all of what is chosen. */
  "plan.fit": {
    /** What has to be in it. */
    what: "all" | "chosen";
  };
  /** Moves what the plan shows. */
  "plan.pan": {
    /** So many meters to the right of what is in its middle now. */
    x?: number | null | undefined;
    /** So many meters farther up in it. */
    y?: number | null | undefined;
  };
  /** Looks at the plan more from the side, or straight down again. */
  "plan.turn": {
    /** So many degrees from straight down, up to 89. Without it from the side, or back. */
    tilt?: number | null | undefined;
    /** So many degrees around what is in the middle. */
    turn?: number | null | undefined;
  };
  /** Shows more or less in the plan. */
  "plan.zoom": {
    /** So many meters from left to right, from 0.01 to 100000. */
    across: number;
  };
  /** Begins again at the end of that part, or at the end of the film when there is none. */
  "play.loop": {
    /** Without it the other way than now. */
    on?: boolean | null | undefined;
  };
  /** Goes to a moment of a film, also while it plays. */
  "play.seek": {
    /** The film. */
    film: string;
    /** The moment of the film. */
    t: number;
  };
  /** Chooses the part of a film that comes again and again. That is no change of the project. */
  "play.setRange": {
    /** The film. */
    film: string;
    /** The first moment. Without it, where the film begins. */
    from?: number | null | undefined;
    /** Its last one. The frame that is seen then is in it too. Without it, where the film ends. */
    to?: number | null | undefined;
  };
  /** Whether a film that plays is heard, and how much later that is than this computer says. Nothing in the project and in its files changes. Every browser keeps its own delay. */
  "play.setSound": {
    /** Without it and without `late` the other way round. */
    on?: boolean | null | undefined;
    /** In milliseconds, from -300 to 300. With speakers that have no cable it can be a lot. */
    late?: number | null | undefined;
  };
  /** Plays a film from where it is so many times as fast, or backwards. As it is, it plays 1. */
  "play.shuttle": {
    /** The film. */
    film: string;
    /** From 0.1 to 32, and below 0 backwards. */
    rate: number;
  };
  /** Which film plays, and the frame it is at. */
  "play.state": Record<string, never>;
  /** Stops, and goes some frames on or back. */
  "play.step": {
    /** How many. Below 0 it goes back. */
    frames: number;
  };
  /** Stops what plays. */
  "play.stop": Record<string, never>;
  /** Stops, and goes to the last frame of the film. */
  "play.toEnd": Record<string, never>;
  /** Stops, and goes to when what is chosen comes to a point of its path before or after this moment, within the shot. */
  "play.toPoint": {
    /** How many points. Below 0 it goes back. */
    by: number;
  };
  /** Stops, and goes to where a shot before or after this moment begins. */
  "play.toShot": {
    /** How many shots. Below 0 it goes back, first of all to where this one begins. */
    by: number;
  };
  /** Stops, and goes to the first frame of the film. */
  "play.toStart": Record<string, never>;
  /** Plays a film from where it is, or stops it. */
  "play.toggle": {
    /** The film. */
    film: string;
  };
  /** Chooses a point of the path of what is chosen. */
  "point.choose": {
    /** The point. An empty text is none. */
    point: string;
    /** Whether the others stay chosen. Then one that is chosen already is no more. */
    more?: boolean | null | undefined;
  };
  /** Goes to what is wrong and shows what to do about it. Doing it again hides that. */
  "problems.show": {
    /** Its number in the list, from 0 on. Without it the first one. */
    problem?: number | null | undefined;
  };
  /** The ways of calculating that the project is made with, and those there are. */
  "project.calc": Record<string, never>;
  /** Gives the project away as one file. */
  "project.download": Record<string, never>;
  /** Gives a project that is kept in this browser away as one file, just as it is there. That also works for one that cannot be opened. */
  "project.downloadEarlier": {
    /** Its id in the list of projects. */
    project: string;
  };
  /** Goes on with the project in this tab when another tab has it. That one saves everything first, and from then on only shows it. */
  "project.editHere": Record<string, never>;
  /** Finds what is in the project by a few letters of its name, the best first. Spaces and large letters do not count, a consonant stands for every syllable that begins with it, and of several words all have to be there. */
  "project.find": {
    /** What is typed. With nothing in it nothing is found. */
    text: string;
    /** Only what is one of these. Without them everything counts. */
    kinds?: string[] | null | undefined;
    /** Only what is in this scene or shows it. */
    scene?: string | null | undefined;
    /** How many of them are told at most. Without it all are. */
    most?: number | null | undefined;
  };
  /** Gives up what could not be saved here after another tab took the project over, and shows what that one does. */
  "project.followOther": Record<string, never>;
  /** Saves the project in this browser from then on, with all that was done to it. The folder it was in stays as it is, and so does what another tab made of it after it took it over. */
  "project.keepInBrowser": Record<string, never>;
  /** Shows the projects that are kept in this browser, the newest first. Doing it again reads the list again. */
  "project.list": Record<string, never>;
  /** Begins a new project, made by the commands that have this name among the defaults. */
  "project.new": {
    /** What those commands are called. */
    kind: string;
    /** What they ask for, by name. What is not there is as they say. */
    with?: unknown;
  };
  /** Lets somebody choose a project, and opens it. Nothing is saved in it. */
  "project.open": Record<string, never>;
  /** Opens a project that is kept in this browser as it was left, with its history. The open one is saved first. */
  "project.openEarlier": {
    /** Its id in the list of projects. */
    project: string;
  };
  /** Opens the film that comes with this program, as new as the first time. */
  "project.openExample": Record<string, never>;
  /** Lets somebody choose a folder. From then on everything is saved there. The open project goes along into an empty one, and where it was before it stays as it is. */
  "project.openFolder": Record<string, never>;
  /** Everything that is in the project, one list for every kind of record. */
  "project.outline": Record<string, never>;
  /** Where something is wrong in the project, and what to do about it. */
  "project.problems": Record<string, never>;
  /** Gives the project another name. */
  "project.rename": {
    /** What it is called from now on. */
    name: string;
  };
  /** Opens the folder again that the last visit ended with, and goes on saving there. The browser can ask first whether it may. Nothing is changed when no project is there any more. */
  "project.reopenFolder": Record<string, never>;
  /** Shows where and when the project was saved and how big it is, or hides it. */
  "project.saved": Record<string, never>;
  /** Calculates in another way from now on, and so moves things. `project.tryCalc` says how far before it is done. */
  "project.setCalc": {
    /** What is calculated. */
    name: "path" | "progress" | "facing" | "layers" | "evalOrder" | "expr" | "lens" | "color" | "light" | "shadow" | "sky";
    /** The number of the way. `project.calc` says which ones there are. */
    to: number;
  };
  /** Says how shots are numbered from now on. Those that are there keep their numbers. */
  "project.setShotNumbers": {
    /** `tens` is 012-0030, `letters` is 12A. */
    style: "tens" | "letters";
  };
  /** What is written in the project and does nothing yet. */
  "project.sleeping": Record<string, never>;
  /** How much `project.setCalc` would change, without doing it: the greatest distance and turn, 24 times a second and at every moment of a path. More in between is not found. */
  "project.tryCalc": {
    /** What is calculated. */
    name: "path" | "progress" | "facing" | "layers" | "evalOrder" | "expr" | "lens" | "color" | "light" | "shadow" | "sky";
    /** The number of the way. */
    to: number;
  };
  /** Shows the panels for one sort of work. */
  "room.enter": {
    /** The room. */
    room: "make" | "place" | "move" | "shoot" | "join" | "sound" | "color";
  };
  /** Gives a scene the sky of an hour and one light from far away, such as for a night as films have it: a real one is nearly black. Suns that stand in the scene are not shown any more. All of it is made of what can also be changed by itself: the hour, the exposure and a light. When that light is there already, no other one is made. */
  "scene.applyLook": {
    /** The scene. */
    scene: string;
    /** What the light is called. */
    name: string;
    /** How many degrees above the ground it comes from. */
    up: number;
    /** How many degrees it comes from the right of whoever looks along -z, or from the left when that is less than 0. */
    aside: number;
    /** How bright it makes what it falls on straight, in lux. */
    power: number;
    /** Its color: red, green and blue in sRGB. */
    color: [number, number, number];
    /** Whether it is the moon of that sky. */
    moon?: boolean | null | undefined;
    /** Which hour it is, from 0 to 24. */
    hour: number;
    /** How hazy the air is. */
    haze: number;
    /** The exposure of the scene. Without it that follows the light. */
    exposure?: number | null | undefined;
    /** The new light, when there is none. */
    entity: string;
    /** The new light in the scene. */
    placement: string;
  };
  /** Puts everything in a set into a scene, as something new. */
  "scene.applySet": {
    /** The scene. */
    scene: string;
    /** The set, as `kino set` makes it. */
    set: unknown;
    /** All ids of what is new are made from this one. */
    seed: string;
    /** A camera of the scene. It goes to where the first one of the set stands, and that one does not come as one more. */
    camera?: string | null | undefined;
  };
  /** How dark the corners of a scene are at a moment, and what is said about it. */
  "scene.corners": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. */
    t: number;
  };
  /** Makes a scene. It is somewhere, so it also needs a location: one that is there, or a new one. */
  "scene.create": {
    /** The new scene. */
    id: string;
    /** What it is called. */
    name: string;
    /** Where it is. Not together with `newLocation`. */
    location?: string | null | undefined;
    /** A location that is made with it. */
    newLocation?: string | null | undefined;
    /** What the new location is called. Without it like the scene. */
    locationName?: string | null | undefined;
    /** What is behind everything. */
    sky?: unknown;
  };
  /** Takes the fog out of a scene, or only what `scene.setFog` said for one moment. When nothing else is said about it then, it stays as it was at that moment. */
  "scene.deleteFog": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. Without it all of the fog goes. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Takes out what `scene.setHour` said for a moment. When nothing else is said about the sky it stays as it was then. */
  "scene.deleteHour": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** The last moment at which anything in a scene is said to happen, or that a shot shows. The last shot of a film goes on for 3 seconds after that as long as it gets longer by itself. */
  "scene.end": {
    /** The scene. */
    scene: string;
  };
  /** The fog of a scene at a moment, and what is said about it. */
  "scene.fog": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. */
    t: number;
  };
  /** Lets a scene take longer from a moment on. Up to there nothing changes, and all that comes after that comes later: points, keys, markers, sounds and shots. What was on its way takes longer to where it goes next. The shot that shows this moment gets longer. What belongs to the film itself stays, and so do other scenes. A marker or a sound that goes along with another marker stays as far from that as it is. */
  "scene.insertTime": {
    /** The scene. */
    scene: string;
    /** The moment of the scene after which there is more time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
    /** How much longer it takes. */
    d: number;
    /** The ids of new points come from this. */
    seed: string;
  };
  /** Takes a part out of a scene. Up to where that begins everything is where it was, and what comes after it comes earlier. Points and keys in it go away. Shots get shorter by what they show of it. Only what looks where it goes can turn otherwise before that already and after it, because it looks along its new way: then the answer says how much. A marker or a sound that goes along with another marker stays as far from that as it is. */
  "scene.removeTime": {
    /** The scene. */
    scene: string;
    /** The moment of the scene at which it begins. */
    from?: number | null | undefined;
    /** The first moment of the scene that stays. */
    to?: number | null | undefined;
    /** Instead of both a part of a film that shows nothing but this scene: when its first frame begins, and when its last one ends. */
    part?: [number, number] | null | undefined;
    /** The film of which that is a part. Without it the first one. */
    film?: string | null | undefined;
    /** Whether shots that show nothing else go away too. Without it nothing happens when there are some. */
    shots?: "delete" | null | undefined;
    /** The ids of new points come from this. */
    seed: string;
  };
  /** Makes corners as dark as in a new scene, or takes out only what `scene.setCorners` said for one moment. When nothing else is said about it then, it stays as it was at that moment. */
  "scene.resetCorners": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. Without it all that is said about it goes. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Changes how much darker it is where little of the light from all around arrives, as in corners and where things touch. Only what is given changes. */
  "scene.setCorners": {
    /** The scene. */
    scene: string;
    /** How many meters away something can be and still take light. For a street that is more than for a hand. At first 0.5. */
    reach?: number | null | undefined;
    /** With 1 as much light is missing as is taken, with 0 none, and with more, up to 10, it looks drawn. */
    amount?: number | null | undefined;
    /** The moment of the scene at which it is so. Between two such moments it goes evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it it is the same all the time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Says how much of the light of the day comes into a scene. As long as no sun stands there it has one of its own, and in a room without windows that is too much for any lamp to be seen. What stands in the scene itself shines as before. */
  "scene.setDaylight": {
    /** The scene. */
    scene: string;
    /** 1 is all of it, 0.5 half of it and 0 none. Without it it is all. */
    daylight?: number | null | undefined;
    /** Whether things throw shadows in the sun that the scene has as long as none stands there. Without it that stays as it is. */
    shadows?: boolean | null | undefined;
  };
  /** Says how bright a scene is for all cameras that keep to it: with which exposure value, at ISO 100, its pictures are as they should be. A sunny day has 15, a room about 6 and a night in a street about 2. */
  "scene.setExposure": {
    /** The scene. */
    scene: string;
    /** The exposure value. One less is twice as bright. Without it it is that of a sunny day. */
    ev?: number | null | undefined;
    /** Whether it follows the light of the sky from now on: the hour and the clouds, or how bright the photo is. A night is a little darker than a day then. Not together with `ev`, which is only for as long as it does not follow anything. */
    auto?: boolean | null | undefined;
  };
  /** Puts a fog into a scene, or changes the one that is there: things fade the further away they are, and what is behind everything fades most. Only what is given changes. A new one lets one see about 400 meters far, and is half as thick after each 20 meters higher up. */
  "scene.setFog": {
    /** The scene. */
    scene: string;
    /** Which part of the light gets lost on each meter. One sees about `3.9 / density` meters far, and with 0 there is no fog. */
    density?: number | null | undefined;
    /** Instead of `density` how many meters far one sees, from about 0.4 up, or `null` when that has no end. */
    sight?: number | null | undefined;
    /** Up to how many meters above 0 it is as thick as that. */
    height?: number | null | undefined;
    /** After how many meters above that it is half as thick. With `null` it is the same everywhere. */
    falloff?: number | null | undefined;
    /** How many meters in front of the camera it begins. */
    start?: number | null | undefined;
    /** How the light of the sun comes from it: with 0 from everywhere, with 1 mostly from where the sun is. */
    sunGlow?: number | null | undefined;
    /** The largest part of anything that it hides, up to 1. */
    max?: number | null | undefined;
    /** How many times as thick it is for light on its way to a thing as for the eyes. With 1 shadows get paler the thicker it is, and what suns lose comes from all around. What lamps lose is gone: there is no glow around them yet. With 0 lights lose nothing, and it only hides what is far away. */
    dims?: number | null | undefined;
    /** How straight the light of the sun goes on in it: near 1 it is seen only close around the sun, with 0 it goes everywhere, and below 0 it comes back. */
    ahead?: number | null | undefined;
    /** Its own color, which is just that in the picture whatever the camera is set to. With `null` it has the light of the sky and of the suns, and in front of one color things fade into that. This is the same all the time. */
    color?: unknown | null | undefined;
    /** The moment of the scene at which the numbers are so. Between two such moments they go evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it they are the same all the time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Says which hour of which day it is in a scene, and how clear. From that follows where the sun stands, and how much light of which color comes from it and from the sky. Only what is given changes. The scene gets a sky at an hour if it has another one. */
  "scene.setHour": {
    /** The scene. */
    scene: string;
    /** In seconds after midnight, by the clocks of the place. After a day comes the next one. */
    time?: number | null | undefined;
    /** The day, as year, month and day. */
    date?: string | null | undefined;
    /** How much floats in the air: 1 is a clear day, 0 is nothing, and with 5 the light is milky. */
    haze?: number | null | undefined;
    /** How much of the sky is covered by clouds, up to 1. */
    clouds?: number | null | undefined;
    /** The moment of the scene at which `time`, `haze` and `clouds` are so. Between two such moments they go evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it they are the same all the time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Gives a scene another number. Its shots keep theirs. */
  "scene.setNumber": {
    /** The scene. */
    scene: string;
    /** One line. Digits alone get zeros in front: 12 is 012. */
    number: string;
  };
  /** Changes the light of a scene with a plain day behind it: its sun, the light from all around and what the sky looks like. Only what is given changes. All colors are light, which is how much red, green and blue there is of sRGB without a curve. */
  "scene.setPlainDay": {
    /** The scene. */
    scene: string;
    /** How much light of its sun is on what faces it, in lux. */
    lux?: number | null | undefined;
    /** The way to its sun: how far to the right, up and back. How long that is does not matter. */
    toward?: [number, number, number] | null | undefined;
    /** How many degrees its sun is wide. The wider, the softer shadows are at their edges. */
    size?: number | null | undefined;
    /** The color of its sun. */
    color?: [number, number, number] | null | undefined;
    /** How much light comes from all around, in lux. */
    around?: number | null | undefined;
    /** The color of that. */
    aroundColor?: [number, number, number] | null | undefined;
    /** What the sky looks like, where 1 is white at a full day. */
    behind?: [number, number, number] | null | undefined;
  };
  /** Changes what is behind everything in a scene. What shines there stays. */
  "scene.setSky": {
    /** The scene. */
    scene: string;
    /** A day, the sky at an hour, one color, or the photo that the scene had. `scene.setHour` says which hour, and `scene.setSkyPhoto` which photo. */
    sky: unknown;
  };
  /** Puts a photo of everything that is around a place behind a scene, and lights the scene with it. Only what is given changes. The scene gets the photo that it had if it has another sky. */
  "scene.setSkyPhoto": {
    /** The scene. */
    scene: string;
    /** The file, as `picture.add` answers. All around is from its left edge to its right one, and from straight up to straight down. */
    asset?: string | null | undefined;
    /** What the file was called. It changes nothing. */
    name?: string | null | undefined;
    /** By how many degrees it is turned to the right. */
    turn?: number | null | undefined;
    /** How much light a level floor gets from all of it, in lux. Files do not agree on how bright they are. Said for the first time, it is as much as the scene is exposed for. */
    lux?: number | null | undefined;
    /** Whether it is seen behind everything. Otherwise `color` is there. */
    shown?: boolean | null | undefined;
    /** Whether the sun in it, when there is one, is a light of its own with shadows. Without that it is only a bright point of the sky. */
    sun?: boolean | null | undefined;
    /** How many degrees around the brightest place are taken for the sun. */
    glare?: number | null | undefined;
    /** Up to how many degrees the sky just beside it is, which it is compared with. */
    beside?: number | null | undefined;
    /** How many times as bright as that it has to be, or there is no sun in it. */
    brighter?: number | null | undefined;
    /** How strong it has to be, or there is no sun in it: its light on what faces it, as a part of all light on a level floor. So a low sun counts as much as a high one. */
    part?: number | null | undefined;
    /** How many degrees that sun is wide. The wider, the softer its shadows are at their edges. */
    size?: number | null | undefined;
    /** What is behind everything when the photo is not shown. */
    color?: unknown;
  };
  /** Which hour a scene has at a moment, where the sun stands then, and what is said about it. */
  "scene.sky": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. */
    t: number;
  };
  /** What `scene.insertTime` or `scene.removeTime` would do to the shots of all films. */
  "scene.timeEffect": {
    /** The scene. */
    scene: string;
    /** The moment of the scene after which there is more time. */
    t?: number | null | undefined;
    /** How much longer it takes. Without it a part is taken out. */
    d?: number | null | undefined;
    /** The moment of the scene at which the part begins that is taken out. */
    from?: number | null | undefined;
    /** The first moment of the scene after that. */
    to?: number | null | undefined;
    /** Instead of both a part of a film. */
    part?: [number, number] | null | undefined;
    /** The film of which that is a part. Without it the first one. */
    film?: string | null | undefined;
  };
  /** What the sky at an hour is made of in a scene, where its suns are at a moment, and when they come up. As long as a scene has no such sky it is what it would be made of. */
  "scene.world": {
    /** The scene. */
    scene: string;
    /** The moment of the scene. */
    t: number;
  };
  /** Puts a shot into a film: at its end, or right after another one. */
  "shot.add": {
    /** The new shot. */
    id: string;
    /** The film it belongs to. */
    film: string;
    /** The scene it shows. */
    scene: string;
    /** The camera of that scene it is taken with. */
    camera?: string | null | undefined;
    /** How long it is. It becomes whole frames. */
    length: number;
    /** The moment of the scene at which it begins. Without it at 0. */
    t?: number | null | undefined;
    /** The shot before it. `null` is the beginning of the film. */
    after?: string | null | undefined;
  };
  /** Shows what a shot shows once more, right after it, with another camera. */
  "shot.again": {
    /** The new shot. */
    id: string;
    /** The one that is there already. */
    shot: string;
    /** The camera of its scene that the new one is taken with. */
    camera: string;
  };
  /** How different a shot would look with another way of calculating, in its first frame, its last one and the one in the middle. Nothing is changed. `project.setCalc` changes all shots that have no number of their own, and `shot.setCalc` one. It is about what is seen: how far another way moves things is in `project.tryCalc`. */
  "shot.compareCalc": {
    /** The shot. */
    shot: string;
    /** What is calculated. */
    name: "color" | "light" | "shadow" | "sky";
    /** The number of the way. */
    to: number;
  };
  /** Goes on with another camera of the scene, from the frame that is on screen at this moment to the end of the shot. */
  "shot.cutTo": {
    /** The new shot, which has the rest. */
    id: string;
    /** The film. */
    film: string;
    /** The moment of the film. */
    t: number;
    /** The camera from there on. */
    camera: string;
  };
  /** Takes a shot out of its film. Nobody gets its number again. */
  "shot.delete": {
    /** The shot. */
    shot: string;
    /** What becomes of the sounds that go along with it: they stay and wait for another place, they go too, or they go along with the shot before it. */
    sounds?: "stay" | "delete" | "before" | null | undefined;
  };
  /** Makes a second shot like this one, with a number of its own. */
  "shot.duplicate": {
    /** The new shot. */
    id: string;
    /** The one it is like. */
    shot: string;
    /** The shot before it, without this the one it is like. `null` is the beginning. */
    after?: string | null | undefined;
  };
  /** Puts a part of a scene into a film, and all that comes after that moment moves on. A shot that is on screen then is cut in two. Of `from`, `to`, `t` and `until` three are enough, and the fourth follows from them. With `from` and `to` alone it comes to the end of the film. */
  "shot.insert": {
    /** The new shot. */
    id: string;
    /** The second part of a shot that is cut in two. It is only there when one is. */
    rest: string;
    /** The film. */
    film: string;
    /** The scene that it shows. */
    scene: string;
    /** The camera of that scene it is taken with. */
    camera?: string | null | undefined;
    /** The moment of the scene at which it begins. */
    from?: number | null | undefined;
    /** The moment of the scene at which it ends. When that is before `from`, it runs backwards. */
    to?: number | null | undefined;
    /** The moment of the film at which it begins: right before the frame on screen then. */
    t?: number | null | undefined;
    /** The moment of the film at which it ends. */
    until?: number | null | undefined;
    /** What counts when all four are given and the part of the film is not as long as that of the scene: `speed` lets the scene run slower or faster, `scene` takes the length of its part and `film` that of the film, from where it begins. */
    fit?: "speed" | "scene" | "film" | null | undefined;
  };
  /** Makes one shot of two that show the scene without a gap. */
  "shot.join": {
    /** The one that stays. */
    front: string;
    /** The one right after it. */
    back: string;
  };
  /** Puts a part of a scene over what a film shows at that moment. What is under it goes away, and everything else stays where it is. The film only gets longer when this goes on behind its end. What was heard with a shot that is gone goes along with the new one. Of `from`, `to`, `t` and `until` three are enough, as with `shot.insert`. */
  "shot.overwrite": {
    /** The new shot. */
    id: string;
    /** What is left behind it of a shot that it lies in the middle of. It is only there when there is one. */
    rest: string;
    /** The film. */
    film: string;
    /** The scene that it shows. */
    scene: string;
    /** The camera of that scene it is taken with. */
    camera?: string | null | undefined;
    /** The moment of the scene at which it begins. */
    from?: number | null | undefined;
    /** The moment of the scene at which it ends. When that is before `from`, it runs backwards. */
    to?: number | null | undefined;
    /** The moment of the film at which it begins: right before the frame on screen then. */
    t?: number | null | undefined;
    /** The moment of the film at which it ends. */
    until?: number | null | undefined;
    /** What counts when all four are given and do not fit, as with `shot.insert`. */
    fit?: "speed" | "scene" | "film" | null | undefined;
  };
  /** Gives a shot a name besides its number. */
  "shot.rename": {
    /** The shot. */
    shot: string;
    /** What it is called from now on. */
    name: string;
  };
  /** Puts a shot at another place of its film, or several. */
  "shot.reorder": {
    /** The shot. */
    shot: string;
    /** Others that go along. All of them stand in the same order then as now. */
    with?: string[] | null | undefined;
    /** The shot before them. `null` is the beginning of the film. */
    after: string | null;
  };
  /** Lets a shot show a part of a scene instead of what it shows. How long it is, its number, its name and its note stay, and what goes along with it is heard when it was. What is different in this shot alone stays as long as the scene is the same. */
  "shot.replace": {
    /** The shot. */
    shot: string;
    /** The scene that it shows from now on. */
    scene: string;
    /** The camera of that scene it is taken with. */
    camera?: string | null | undefined;
    /** The moment of the scene at which it begins. Without it, it ends at `to`. */
    from?: number | null | undefined;
    /** The moment of the scene at which it ends. */
    to?: number | null | undefined;
    /** What counts when both are given and the shot is not that long: `speed` lets the scene run slower or faster, and `film` lets it end somewhere else. */
    fit?: "speed" | "film" | null | undefined;
  };
  /** Moves the cut between two shots. The film stays as long as it is, and nothing else moves. Of both at least one frame has to be left. */
  "shot.roll": {
    /** The shot before the cut. */
    front: string;
    /** The one right after it. */
    back: string;
    /** How much later the cut is. Below 0 it is earlier. It becomes whole frames. */
    by: number;
  };
  /** Moves the cut between two shots to this moment of the film. The film stays as long as it is. */
  "shot.rollTo": {
    /** The shot before the cut. */
    front: string;
    /** The one right after it. */
    back: string;
    /** The moment of the film. The second shot begins with the frame that is on screen then. */
    t: number;
  };
  /** What the camera sees of a scene in some frames of a shot: what has at least one point in a picture, and is not behind something else there. It looks at a few frames at a time, so for a whole shot it is asked again with the `next` of the answer, and all of them count. */
  "shot.seen": {
    /** The shot. */
    shot: string;
    /** From which of its frames on. Without it from the first one, which is 0. */
    n?: number | null | undefined;
    /** Only every so manieth frame, to know most of it soon. Without it every one. */
    every?: number | null | undefined;
    /** How many points the picture has. What is smaller than one of them is not seen. Without it the longer side has 960. */
    size?: [number, number] | null | undefined;
  };
  /** Calculates the pictures of one shot in another way than those of its project, so that what is done stays as it is while the rest goes on. `shot.compareCalc` shows what that changes. */
  "shot.setCalc": {
    /** The shot. */
    shot: string;
    /** What is calculated. */
    name: "color" | "light" | "shadow" | "sky";
    /** The number of the way. Without it the shot has that of its project. */
    to?: number | null | undefined;
  };
  /** Takes a shot with another camera of its scene, or with none. */
  "shot.setCamera": {
    /** The shot. */
    shot: string;
    /** The camera. `null` takes it away. */
    camera: string | null;
  };
  /** Leaves a shot out of the film, or lets it in again. It keeps its place. */
  "shot.setEnabled": {
    /** The shot. */
    shot: string;
    /** Whether it is in the film. */
    enabled: boolean;
  };
  /** Writes down something about a shot. */
  "shot.setNote": {
    /** The shot. */
    shot: string;
    /** The whole note. */
    note: string;
  };
  /** Gives a shot a number somebody chose. The one it had is not used again. */
  "shot.setNumber": {
    /** The shot. */
    shot: string;
    /** One line, which no other shot of the film has or had. */
    number: string;
  };
  /** Lets all of the scene in a shot run at one speed. What goes along with the shot is heard at the same picture as before. */
  "shot.setTimeMap": {
    /** The shot. */
    shot: string;
    /** How fast, as a fraction: [3,10] is 30 %. 0 stands still at its first picture, and below 0 it runs back, from its last picture to its first. */
    rate: [number, number];
    /** What stays: `action` is all that happens in it, and then it lasts longer or shorter, in whole frames. `length` is how long it is. Without it `action`. */
    keep?: "action" | "length" | null | undefined;
  };
  /** Lets a shot come a bit later in the film, or earlier, without any change in it. The one before it gets longer by that and the one after it shorter, or the other way round, and the film stays as long as it is. Of both at least one frame has to be left. */
  "shot.slide": {
    /** The shot: neither the first nor the last one of the film. */
    shot: string;
    /** How much later it comes. Below 0 it is earlier. It becomes whole frames. */
    by: number;
  };
  /** Lets a shot show what comes a bit later in its scene, or earlier. Where it stands in the film and how long it is stays, and so do all other shots. What goes along with the shot is heard at the same picture as before. */
  "shot.slip": {
    /** The shot. */
    shot: string;
    /** How much later that is, in the time of the film. Below 0 it is earlier, and in a shot that runs backwards the other way round: it begins so much later in itself, which is earlier in its scene. It becomes whole frames. A shot that stands still shows a moment that is so much later. */
    by: number;
  };
  /** Cuts a shot in two, right before the frame that is on screen at this moment. */
  "shot.split": {
    /** The new shot, which has the rest. */
    id: string;
    /** The film. */
    film: string;
    /** The moment of the film. */
    t: number;
  };
  /** Lets a shot begin or end earlier or later. The shots after it move up. At least one frame has to be left, and it can begin before the scene does: then everything waits. */
  "shot.trim": {
    /** The shot. */
    shot: string;
    /** Which end of it. */
    edge: "start" | "end";
    /** How much later that is, in the time of the film. Below 0 it is earlier. It becomes whole frames. */
    by: number;
  };
  /** Leaves out what a shot shows before or after this moment of the film. The cut is right before the frame that is on screen then, as with `shot.split`, and what comes after it moves up. */
  "shot.trimTo": {
    /** The film. */
    film: string;
    /** The moment of the film. */
    t: number;
    /** `start` leaves out what comes before it, `end` that frame and what comes after it, and `near` what is shorter. */
    side: "start" | "end" | "near";
  };
  /** Puts one more sun into the sky at an hour. A moon is a sun with little light. */
  "sky.addSun": {
    /** The scene. */
    scene: string;
    /** What it is called in there, in letters, digits, `-` and `_`. Without it `sun`, with a number when that is taken. */
    sun?: string | null | undefined;
    /** What it is, as in `sky.setWorld`. Without it it stands still, half as high as it could. */
    body?: unknown;
  };
  /** Takes a sun out of the sky at an hour, or only what `sky.setSun` said about it for one moment. Of what nothing else is said then, it stays as it was at that moment. */
  "sky.deleteSun": {
    /** The scene. */
    scene: string;
    /** The name of the sun. */
    sun: string;
    /** The moment of the scene of which what is said goes. Without it the sun goes. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Changes a sun of the sky at an hour: how bright and how large it is, and which way it goes. Only what is given changes. */
  "sky.setSun": {
    /** The scene. */
    scene: string;
    /** The name of the sun. Without one the first. */
    sun?: string | null | undefined;
    /** What it is called for people. */
    name?: string | null | undefined;
    /** How much light it has where no air is before it, in lux. Ours has 122000. */
    power?: number | null | undefined;
    /** The color of its light as the temperature of what glows so, in kelvins. 6500 is white. */
    temperature?: number | null | undefined;
    /** The color that it has besides that: red, green and blue in sRGB. */
    color?: [number, number, number] | null | undefined;
    /** How much of the sky it takes up from one side to the other, in degrees. Ours has 0.533. */
    size?: number | null | undefined;
    /** How high it is when it is `still`, or at most on its `circle`, in degrees. */
    high?: number | null | undefined;
    /** How far around from the north to the east it is, in degrees. For a `circle` that is where the pole is around which it goes. */
    around?: number | null | undefined;
    /** Which way it goes: it stands `still`, it goes around on a `circle`, or where a `calendar` has it. */
    way?: "still" | "circle" | "calendar" | null | undefined;
    /** How many seconds it takes to go around once on a `circle`. Below 0 it goes the other way. */
    every?: number | null | undefined;
    /** When it is highest on its `circle`, in seconds after midnight. */
    highest?: number | null | undefined;
    /** How many degrees high the pole is around which it goes on its `circle`. */
    pole?: number | null | undefined;
    /** How the world goes around it, for the way of that name. */
    calendar?: unknown | null | undefined;
    /** How many times as strong it is each time that it comes up, one after another and then from the beginning. */
    rounds?: number[] | null | undefined;
    /** Whether things throw shadows in its light. */
    shadows?: boolean | null | undefined;
    /** The moment of the scene at which `power`, `temperature`, `size`, `high` and `around` are so. Between two such moments they go evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it they are the same all the time. */
    t?: number | null | undefined;
    /** Instead of `t` the moment of the film, as the shot on screen shows it. */
    T?: number | null | undefined;
  };
  /** Changes what the sky at an hour is made of: another world, or only some of it. Only what is given changes, also within a group. The suns have commands of their own. The scene gets a sky at an hour if it has another one. */
  "sky.setWorld": {
    /** The scene. */
    scene: string;
    /** One of those that are given, as `defaults/worlds.json` has them. All that was there before goes. */
    given?: string | null | undefined;
    /** Or all of one, as `scene.world` answers it. */
    world?: unknown;
    /** What it is called. */
    name?: string | null | undefined;
    /** The air, or `null` for none: how much `scatters` on a kilometer, for red, green and blue, `falloff`, the height at which there is half as much two thirds down, in kilometers, and `dust`. */
    air?: unknown | null | undefined;
    /** The ground: its `radius` in kilometers, how much of which `color` it gives back, and how many kilometers above it one stands. */
    ground?: unknown;
    /** What is seen everywhere, also when no sun is up: `lux` on a level floor, and its `color`. */
    night?: unknown;
    /** How many times as bright as ours the stars are. */
    stars?: number | null | undefined;
    /** How far the world had turned at noon in Greenwich on 2000-01-01, and how far it turns in 24 hours, in degrees. */
    spin?: [number, number] | null | undefined;
    /** Where on it a place is that does not say it, in degrees to the north and to the east. */
    latlong?: [number, number] | null | undefined;
    /** How much of all light comes through clouds that cover everything, up to 1. */
    through?: number | null | undefined;
    /** With which exposure a picture is taken when that follows the sky: how much the `sky` counts beside the light on a floor, up to 1, and how many stops `darker` a picture is for so much light, as pairs of lux and stops, each with more lux than the one before. */
    exposure?: unknown;
  };
  /** Lets somebody choose a WAV, FLAC, MP3, M4A, AAC, OGG or OPUS file, keeps it with the project and lets it begin at the frame of the film that is on screen. An effect or somebody who speaks goes along with the shot there, and music and ambience with the film. */
  "sound.add": {
    /** The track. Without it that of the chosen sound, or the first one, or a new one. */
    track?: string | null | undefined;
  };
  /** Makes one file out of all sounds of the film to listen to here. It goes on beside the work, and what is changed after that is not in it. */
  "sound.listen": Record<string, never>;
  /** Which moment somebody means who types one: `7:05` and `705` are 7 seconds and 5 frames, `+12` is 12 frames later, `7.2s`, `173f` and `3.2+0.5` are counted from the beginning. How long something is and how much later are read in the same way. */
  "time.read": {
    /** What was typed. */
    text: string;
    /** A moment of the film, what its first frame is called, a moment of a scene, how long something is, or how much later. Only `film` goes to the nearest frame, and `moment` is a moment of the film too. */
    as: "film" | "moment" | "start" | "scene" | "length" | "shift";
    /** The film, for its rate and its first timecode. Without it 24 frames in a second, from 0. */
    film?: string | null | undefined;
    /** What it is now, from which `+` and `-` go on. Without it 0. Only for how much later, `-12` is 12 frames below 0, and not less than now. */
    now?: number | null | undefined;
  };
  /** How fast something goes along its path and every value of it that changes with time, as lines over the time of a film, or of one of its scenes alone, with all points and keys on them. They are what one layer says. */
  "timeline.curves": {
    /** The film. */
    film: string;
    /** A scene whose own time counts. */
    scene?: string | null | undefined;
    /** Whose lines. Without it those of the cameras, each only while the film looks through it. */
    placement?: string | null | undefined;
    /** The first moment of the film, or of the scene alone, that is wanted. */
    from: number;
    /** The last one. */
    to: number;
    /** In so many steps the lines go from the one to the other. */
    columns: number;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** When what moves, in the time of a film, or of one of its scenes alone. */
  "timeline.rows": {
    /** The film. */
    film: string;
    /** A scene of which all is wanted, in its own time. */
    scene?: string | null | undefined;
    /** Those that have a row in any case, also when they do not move or are its cameras. Of all others only the first ones do. */
    chosen?: string[] | null | undefined;
    /** Only what is seen from this moment on, of the film or of the scene alone. */
    from?: number | null | undefined;
    /** Only what is seen until then. */
    to?: number | null | undefined;
    /** So many rows are left out at the beginning, also of those that are chosen. */
    first?: number | null | undefined;
    /** How many rows are wanted. Without it as many as the defaults say. */
    rows?: number | null | undefined;
    /** Those of which it says where they stand, also when their rows are left out. */
    find?: string[] | null | undefined;
  };
  /** Plays what is around it again and again, or ends that. */
  "trim.around": Record<string, never>;
  /** Lets it come later or earlier. Several that follow at once are one step. */
  "trim.by": {
    /** How many frames later. Below 0 it is earlier. */
    frames: number;
  };
  /** Goes to another place where a shot begins or ends, and trims there. */
  "trim.go": {
    /** How many places. Below 0 it goes back. */
    by: number;
  };
  /** What is trimmed there: the end of the shot before it, the beginning of the one after it, or both, and then the film stays as long as it is. */
  "trim.side": {
    /** Which one. */
    side: "front" | "back" | "both";
  };
  /** Begins to trim the shots of the film with the keys, or ends it: at the place between two shots that is chosen, or the nearest one. The first beginning and the last end count too. */
  "trim.start": {
    /** Without it the other way round. */
    on?: boolean | null | undefined;
  };
  /** Shows two pictures while shots are trimmed: the end of the one before and the beginning of the one after it, or the first and the last one of a shot that shows something else then. */
  "trim.two": {
    /** Whether there are two. Without it, and without `over`, the other way round. */
    on?: boolean | null | undefined;
    /** Whether one lies on the other, so that both are seen half. */
    over?: boolean | null | undefined;
  };
  /** The place on which something stands. `null` when it hangs in the air. */
  "under": {
    /** What stands there. */
    placement: string;
    /** The moment of the scene. */
    t: number;
  };
  /** What a value is at a moment, and who says so. */
  "value.explain": {
    /** Whose value it is: something that stands in a scene. */
    of: string;
    /** The way to the value. */
    field: string;
    /** The moment of the scene. */
    t: number;
  };
  /** Every field of a record, or of a group or list in it, also those that are not written. */
  "value.fields": {
    /** The id of the record, `pl_…/motion` for how something moves, or `project`. */
    of: string;
    /** Names and numbers that lead to the group. The first entry of a list is 0. Without it the whole record. */
    path?: unknown[] | null | undefined;
  };
  /** Every value of something in a scene that can change with time, and what it is at a moment. */
  "value.overTime": {
    /** Whose values: something that stands in a scene. */
    of: string;
    /** The moment of the scene. */
    t: number;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
  };
  /** Puts a value into any field of any record. */
  "value.set": {
    /** The id of the record, `pl_…/motion` for how something moves, `cd_…` for the text of a program, or `project`. */
    of: string;
    /** Names and numbers that lead to the field. The first entry of a list is 0. */
    path: unknown[];
    /** As it stands in the file. Without it the field has its usual value again. A list gets longer or shorter only as a whole. */
    to?: unknown;
  };
  /** Lets a hand on the picture move the camera that it is seen by, or ends that. A drag turns it, with Shift it goes to the side and up and down, and with Alt around what is in the middle. The wheel goes nearer to what is under the mouse, and with Ctrl it takes another lens. With Ctrl and Alt it does both, so that what is in the middle stays as large while everything behind it changes. The arrow keys go one step. */
  "view.aim": {
    /** What a drag without any key does, or a press that says on what the camera is sharp. Without it this begins, or ends. */
    with?: "turn" | "shift" | "nearer" | "lean" | "dolly" | "focus" | null | undefined;
  };
  /** Goes back to what was seen before somebody looked around. */
  "view.back": Record<string, never>;
  /** Looks through a camera of the scene. */
  "view.camera": {
    /** The camera in the scene. An empty text is the one of the shot. */
    id: string;
  };
  /** Chooses what the panels are about. */
  "view.choose": {
    /** An entity, something in a scene, a shot or a sound. An empty text is nothing. */
    id: string;
    /** Whether the others stay chosen. Then one that is chosen already is no more. */
    more?: boolean | null | undefined;
  };
  /** Chooses what the picture shows at a point. */
  "view.chooseAt": {
    /** The point of the picture, from (0, 0) at the top left to (1, 1). */
    point: [number, number];
    /** Whether the others stay chosen. Then one that is chosen already is no more. */
    more?: boolean | null | undefined;
    /** Whether that can be something pinned. Without it it cannot. */
    pinned?: boolean | null | undefined;
  };
  /** Chooses all that is seen in a part of the picture and not pinned. */
  "view.chooseIn": {
    /** Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y. */
    box: [number, number, number, number];
    /** Whether the others stay chosen. Then these are no more when all of them are already. */
    more?: boolean | null | undefined;
    /** Whether what is all behind something else is chosen too. */
    covered?: boolean | null | undefined;
  };
  /** Looks from where all of the scene can be seen, or all of what is chosen, in the same direction. The project stays as it is. */
  "view.fit": {
    /** What has to be seen. */
    what: "all" | "chosen";
  };
  /** Goes to a frame of the film. */
  "view.frame": {
    /** Its number. The first one is 0. */
    n: number;
  };
  /** Shows nothing but the picture that is filmed, on the whole screen, or ends that. */
  "view.full": {
    /** Without it the other way than now. */
    on?: boolean | null | undefined;
  };
  /** Folds the small picture away, or shows it again. */
  "view.hide": Record<string, never>;
  /** What is seen in a part of the picture, in the order of the scene. */
  "view.inBox": {
    /** The film. */
    film?: string | null | undefined;
    /** The number of its frame. The first one is 0. */
    n?: number | null | undefined;
    /** Or the scene. */
    scene?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** The camera in the scene that it is seen through. */
    camera?: string | null | undefined;
    /** Or from where it is seen. */
    view?: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    } | null | undefined;
    /** Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y. */
    box: [number, number, number, number];
    /** How many points the picture has. */
    size: [number, number];
    /** Whether what is all behind something else is in there too. */
    covered?: boolean | null | undefined;
    /** Whether what is pinned is in there. Without it it is. */
    pinned?: boolean | null | undefined;
  };
  /** Goes into something that is made of others, to see and change what is in it. What is changed there changes everywhere it stands. */
  "view.inside": {
    /** Into what: something in a scene, or else the entity. */
    placement?: string | null | undefined;
    /** The entity, when it stands nowhere or nobody says where. */
    entity?: string | null | undefined;
  };
  /** Where an entity comes to be when a hand lets go of it at a point of the picture. It stands on what looks up, has its back to a wall, and hangs from what looks down. Where nothing is it stands at the height 0, and in the sky it is as far away as what is in the middle of the picture. `placement.drop` puts it there with this `p`, `q` and `s`. */
  "view.landing": {
    /** What the hand holds. */
    entity: string;
    /** The film. */
    film?: string | null | undefined;
    /** The number of its frame. The first one is 0. */
    n?: number | null | undefined;
    /** Or the scene. */
    scene?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** The camera in the scene that it is seen through. */
    camera?: string | null | undefined;
    /** Or from where it is seen. */
    view?: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    } | null | undefined;
    /** From (0, 0) at the top left to (1, 1). */
    point: [number, number];
    /** The width of the picture divided by its height. */
    aspect: number;
    /** Whether it stays in the air, whatever there is. */
    air?: boolean | null | undefined;
    /** What does not count, because it is in the hand already. */
    without?: string | null | undefined;
    /** Up to so many degrees it is turned to either side. Without it not at all. */
    turn?: number | null | undefined;
    /** Up to such a part of its size it is larger or smaller, below 1. Without it not at all. */
    size?: number | null | undefined;
    /** With the same number it is turned and sized in the same way. */
    seed?: number | null | undefined;
  };
  /** Looks from somewhere else, around what is in the middle now. The project stays as it is. */
  "view.look": {
    /** So many points of the screen to the right. */
    x?: number | null | undefined;
    /** So many points of the screen down. */
    y?: number | null | undefined;
    /** How far the wheel goes. Less than 0 is nearer. */
    nearer?: number | null | undefined;
    /** How far the picture is drawn along, to the right and down, in percent of its size. */
    along?: [number, number] | null | undefined;
    /** Whether it can go through the ground. Without it, it stops above that. */
    through?: boolean | null | undefined;
  };
  /** How bright a part of a picture is, measured in the picture as it is drawn. A color that somebody chose for what is behind everything is no light, so it does not count. */
  "view.meter": {
    /** The film. */
    film?: string | null | undefined;
    /** The number of its frame. The first one is 0. */
    n?: number | null | undefined;
    /** Or the scene. */
    scene?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** The camera in the scene that it is seen through. */
    camera?: string | null | undefined;
    /** Or from where it is seen. */
    view?: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    } | null | undefined;
    /** Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y. Without it all of the picture. */
    box?: [number, number, number, number] | null | undefined;
    /** How many points the picture has. */
    size: [number, number];
  };
  /** Takes the next lens for the camera on screen that is longer: 18, 25, 35, 50, 75 or 100 mm. */
  "view.nextLens": {
    /** Takes the next one that is shorter instead. */
    back?: boolean | null | undefined;
  };
  /** Lists only what the shot on screen shows of its scene: what is seen in any of its frames, its own camera, and all light and sound. */
  "view.onlyInShot": {
    /** Without it the other way round. */
    on?: boolean | null | undefined;
  };
  /** Goes out of it again, to where somebody was before. */
  "view.outside": {
    /** So many steps, when it is in others. Without it one. */
    steps?: number | null | undefined;
  };
  /** Shows where everything goes over what is filmed too, or only what is chosen again. In the plan all of it is always seen, with a mark for every frame or every few. */
  "view.paths": {
    /** Without it the other way round. */
    all?: boolean | null | undefined;
  };
  /** What is seen at a point of the picture: of frame `n` of a film, or of a scene at `t`. */
  "view.pick": {
    /** The film. */
    film?: string | null | undefined;
    /** The number of its frame. The first one is 0. */
    n?: number | null | undefined;
    /** Or the scene. */
    scene?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** The camera in the scene that it is seen through. */
    camera?: string | null | undefined;
    /** Or from where it is seen. */
    view?: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    } | null | undefined;
    /** From (0, 0) at the top left to (1, 1). A hand can go on beside the picture, and there it is what would be seen if that were wider. */
    point: [number, number];
    /** The width of the picture divided by its height. */
    aspect: number;
    /** What moves along the paths on which a hand could take something here. */
    paths?: string[] | null | undefined;
    /** The point of these paths whose handles are seen. */
    open?: string | null | undefined;
    /** How far from the hand that can be, in heights of the picture. Without it what is usual (`hand/reach`). */
    reach?: number | null | undefined;
    /** The layer that is meant. When it is not there, the uppermost that was made by hand. */
    into?: string | null | undefined;
    /** Whether what is pinned counts. Without it it does. */
    pinned?: boolean | null | undefined;
    /** Whether the answer says where each place is in the axes of what is there. */
    inside?: boolean | null | undefined;
  };
  /** From where a plan shows all of a scene, or all of some things: from above, and nothing gets smaller with the distance. It can be the `view` of `view.pick` and of the pictures. */
  "view.plan": {
    /** The scene. */
    scene: string;
    /** Whether only what can be in a picture counts, and no camera and no light. Without it they do. */
    seen?: boolean | null | undefined;
    /** These things as they are at `t`. Without them everything, at any time. */
    placements?: string[] | null | undefined;
    /** The moment of the scene. Without it the first one. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** From where, turned as a camera is. Without it straight down. */
    q?: [number, number, number, number] | null | undefined;
    /** The width of the picture divided by its height. */
    aspect: number;
  };
  /** Chooses how well pictures are drawn on this screen. Files have their own quality. */
  "view.quality": {
    /** The name of a set of the numbers below, such as those that the app comes with. With "own" they stay as they are, and each can be another one. */
    quality?: string | null | undefined;
    /** How many points there are on every side, compared with the screen, from 0.1 to 1. */
    points?: number | null | undefined;
    /** How often the edges in every point are looked at, 1 or 4. */
    samples?: number | null | undefined;
    /** Along how many lines every point looks for what makes a corner dark, from 0 to 16. */
    ways?: number | null | undefined;
    /** How far they go at most, as a part of the height of the picture, from 0.01 to 1. */
    within?: number | null | undefined;
    /** How many points a sun has for its shadows for each of the picture, from 0.25 to 4. The shadows of a lamp are no finer than those of a sun would be. */
    shadows?: number | null | undefined;
    /** How wide the soft edge of a shadow of a sun can get, in such points, from 2 to 64. */
    soft?: number | null | undefined;
    /** How many points a lamp can have for its shadows on every side, from 64 to 8192. */
    lamps?: number | null | undefined;
    /** How bright a white surface still is where the light of a lamp ends that has no end of its own. White is 1, and it goes from 0.00001 to 0.1. */
    faint?: number | null | undefined;
    /** At how many places every point looks for what is out of focus over it, from 0 to 256. With 0 all is sharp. */
    blur?: number | null | undefined;
    /** Half of the largest circle that a point gets then, as a part of the height of the picture, from 0.001 to 0.5. What is even more out of focus stays like that. */
    widest?: number | null | undefined;
    /** At how many places every point looks for what moves over it while the shutter is open, from 0 to 256. With 0 nothing is spread. */
    streaks?: number | null | undefined;
    /** How far something is spread at most, as a part of the height of the picture, from 0.001 to 0.5. */
    longest?: number | null | undefined;
    /** Of how many pictures it becomes the mean while nothing moves, from 1 to 1024. */
    pictures?: number | null | undefined;
  };
  /** Looks at a scene, or at a film. */
  "view.scene": {
    /** The scene or the film. An empty text is the film that is chosen. */
    id: string;
  };
  /** Puts arrows for all three axes and squares for two of them at what is chosen. A hand moves it exactly so with them. Without them there is only the arrow for its height. */
  "view.setArrows": {
    /** Without it the other way round. */
    on?: boolean | null | undefined;
  };
  /** Shows lines over what a camera sees that help to place things. They are in no film. */
  "view.setGuides": {
    /** Without it the other way round, or on when something else is given. */
    on?: boolean | null | undefined;
    /** Lines that divide it into three parts each way. At first they are there. */
    thirds?: boolean | null | undefined;
    /** A cross in its middle. */
    middle?: boolean | null | undefined;
    /** Up to where every screen shows it, and up to where letters are safe. */
    safe?: boolean | null | undefined;
    /** What of it would be left in pictures of these ratios, as `9:16` or `2.39`. Two at most. */
    frames?: string[] | null | undefined;
  };
  /** Says from where to where a line of an unfolded row goes, from its bottom to its top. */
  "view.setLane": {
    /** Whose row it is. Without it that of the cameras. */
    placement?: string | null | undefined;
    /** The way to the value, or `speed`. The speed is in km/h here. */
    field: string;
    /** The value at the bottom. Without both there is room for what the line needs. */
    low?: number | null | undefined;
    /** The value at the top. */
    high?: number | null | undefined;
  };
  /** Shows how what is chosen stands some frames before and after, faintly over the picture and the plan, or how all that moves does when nothing is chosen. While the film plays it is not there. */
  "view.setOnion": {
    /** Without it the other way round, or on when one of the numbers is given. */
    on?: boolean | null | undefined;
    /** How many before and as many after, from 1 to 10. */
    count?: number | null | undefined;
    /** How many frames from one to the next, from 1 to 240. */
    every?: number | null | undefined;
  };
  /** Chooses the part of a scene that `shot.insert`, `shot.overwrite` and `shot.replace` put into a film when nobody says which. That is no change of the project. */
  "view.setPart": {
    /** The scene that is seen alone. */
    scene: string;
    /** The moment at which the part begins. */
    from?: number | null | undefined;
    /** The moment at which it ends. */
    to?: number | null | undefined;
  };
  /** What a hand moves goes to something exact that is near. Ctrl turns that round as long as it is down. Everything that is not said stays as it was. With nothing at all that is turned on or off, and `moments` with it. */
  "view.setSnap": {
    /** Without it the other way round, or on when something else is said. */
    on?: boolean | null | undefined;
    /** So many meters are a step, up to 100, or 0 for no steps. At first 0. */
    grid?: number | null | undefined;
    /** Sides and middles go to those of others. At first they do. */
    things?: boolean | null | undefined;
    /** It goes onto what is under the hand, when it is only one. At first it does not. */
    onto?: boolean | null | undefined;
    /** In the timeline a moment goes to another one that is near, whatever `on` says. With Alt and Shift it goes anywhere, also between two frames. At first it does that. */
    moments?: boolean | null | undefined;
  };
  /** Puts stripes where so much light comes that all is white and nothing can be seen any more. They are in no film. */
  "view.setStripes": {
    /** Without it the other way round. */
    on?: boolean | null | undefined;
  };
  /** Shows a part of the time in the timeline as wide as there is room. Without anything it is all of the film, or of the scene that is seen alone. */
  "view.setTimeline": {
    /** From this moment on. Without it, but with an end, from the beginning on. */
    from?: number | null | undefined;
    /** Until then. Without it, but with a beginning, until the end. */
    to?: number | null | undefined;
    /** So many times as wide as now, around the moment on screen. */
    times?: number | null | undefined;
  };
  /** Whether several things are turned and sized together around their middle, or each around its own. */
  "view.setTogether": {
    /** Without it the other way round. */
    on?: boolean | null | undefined;
  };
  /** Chooses what the small picture beside the big one shows. */
  "view.small": {
    /** The scene from above, or what is chosen, alone. */
    what: "above" | "chosen";
  };
  /** Where something comes to be that is moved near to others: where a side or the middle of it is nearly where one of something else is, it is exactly there. In a direction in which it meets nothing it can go in steps. */
  "view.snap": {
    /** What is moved together. Without any it is only a point. */
    placements: string[];
    /** Where the first of them would be in the world. */
    to: [number, number, number];
    /** It meets what is at most so many meters away. */
    near: number;
    /** So many meters are one step, counted from the middle of the world. */
    grid?: number | null | undefined;
    /** Whether it meets others. Without it only the steps count. */
    things?: boolean | null | undefined;
    /** It only goes along this. */
    along?: [number, number, number] | null | undefined;
    /** Or it stays as far along this as it is. */
    flat?: [number, number, number] | null | undefined;
    /** The film. */
    film?: string | null | undefined;
    /** The number of its frame. The first one is 0. */
    n?: number | null | undefined;
    /** Or the scene. */
    scene?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** The camera in the scene that it is seen through. */
    camera?: string | null | undefined;
    /** Or from where it is seen. */
    view?: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    } | null | undefined;
  };
  /** Where something that is there comes to be when it goes to a point of the picture, and how long that takes. It stands on what is seen there, turned as it is now, and beside a wall: on the ground there when it stood before, and else as high as the point. Where nothing is, it stays as high as before. */
  "view.step": {
    /** What goes there. */
    placement: string;
    /** The film. */
    film?: string | null | undefined;
    /** The number of its frame. The first one is 0. */
    n?: number | null | undefined;
    /** Or the scene. */
    scene?: string | null | undefined;
    /** The moment of the scene. */
    t?: number | null | undefined;
    /** The shot in which that is, because something can be different there alone. */
    shot?: string | null | undefined;
    /** The camera in the scene that it is seen through. */
    camera?: string | null | undefined;
    /** Or from where it is seen. */
    view?: {
      /** In meters. */
      p: [number, number, number];
      /** The direction, turned as a camera is. */
      q?: [number, number, number, number] | undefined;
      /** In millimeters. */
      lens?: number | undefined;
      /** In millimeters. */
      sensor?: [number, number] | undefined;
      /** So many meters from left to right, wherever something is, as in a plan. Without it what is farther away is smaller. */
      across?: number | undefined;
      /** What is higher than this is not seen in a plan. */
      cut?: number | undefined;
      /** By how many stops it is brighter than its scene says. */
      brighter?: number | undefined;
    } | null | undefined;
    /** From (0, 0) at the top left to (1, 1). */
    point: [number, number];
    /** The width of the picture divided by its height. */
    aspect: number;
    /** Which of the surfaces there, one behind the other, the first being 0. After the last one comes the first again. */
    nth?: number | null | undefined;
    /** From where it goes there, as `p` has it in the answer to this. Without it from where it is. */
    from?: [number, number, number] | null | undefined;
  };
  /** Shows in the big picture what the small one shows, and the other way round. */
  "view.swap": Record<string, never>;
  /** Goes to a moment of the scene. */
  "view.time": {
    /** In seconds. */
    seconds: number;
  };
  /** Takes the tool that cuts a shot where it is pressed, or puts it away. */
  "view.tool": Record<string, never>;
  /** Shows below a row of the timeline how fast that goes and each of its values that changes, as lines. A hand can take what somebody said there up and down and to another moment. */
  "view.unfold": {
    /** Whose row. Without it that of the cameras. */
    placement?: string | null | undefined;
    /** Without it the other way round. */
    on?: boolean | null | undefined;
  };
  /** Where something in a scene is at a moment, which way it faces and how fast it is. */
  "where": {
    /** What stands in the scene. */
    placement?: string | null | undefined;
    /** Instead of `placement` several at once. */
    placements?: string[] | null | undefined;
    /** The moment of the scene. */
    t: number;
    /** The shot in which it is seen, because something can be different there alone. */
    shot?: string | null | undefined;
  };
  /** Opens a second window that shows one of these, or closes it. */
  "window.second": {
    /** What it shows. The panels go there and come back when it is closed. */
    shows: "picture" | "timeline" | "library" | "none";
  };
  /** The texts for people that are not there in a language, and how many texts there are. */
  "words.missing": {
    /** As it stands in the texts. */
    language: string;
  };
};

/** What each of them answers. */
export type Answers = {
  "all.choose": Record<string, never> | Refused;
  "all.do": Record<string, never> | Refused;
  "all.show": Record<string, never> | Refused;
  "all.type": Record<string, never> | Refused;
  "amount.read": AmountRead | Refused;
  "audio.addClip": Done | Refused;
  "audio.addTrack": Done | Refused;
  "audio.deleteClip": Done | Refused;
  "audio.deleteTrack": Done | Refused;
  "audio.setClip": Done | Refused;
  "audio.setTrack": Done | Refused;
  "audio.trimClip": Done | Refused;
  "batch": Done | Refused;
  "calc.run": Record<string, never> | Refused;
  "camera.addSpan": Done | Refused;
  "camera.aim": Done | Refused;
  "camera.createFromView": Done | Refused;
  "camera.decide": Record<string, never> | Refused;
  "camera.deleteFocus": Done | Refused;
  "camera.deleteSpan": Done | Refused;
  "camera.explain": Rig | Refused;
  "camera.exposure": Exposed | Refused;
  "camera.focus": Focused | Refused;
  "camera.follow": Done | Refused;
  "camera.forkForShot": Done | Refused;
  "camera.lens": LensAngles | Refused;
  "camera.setExposure": Done | Refused;
  "camera.setFocus": Done | Refused;
  "camera.setRig": Done | Refused;
  "camera.setShake": Done | Refused;
  "clock.hold": Done | Refused;
  "clock.of": Clock | Refused;
  "clock.set": Done | Refused;
  "color.convert": {
    color: Color;
    /** Red, green and blue as sRGB has them, from 0 to 1. */
    srgb: Point;
  } | Refused;
  "data.create": Done | Refused;
  "data.delete": Done | Refused;
  "data.swap": Done | Refused;
  "defaults.delete": Record<string, never> | Refused;
  "defaults.download": Record<string, never> | Refused;
  "defaults.list": Defaults;
  "defaults.open": Record<string, never> | Refused;
  "defaults.reset": Record<string, never> | Refused;
  "defaults.set": Record<string, never> | Refused;
  "defaults.show": Record<string, never> | Refused;
  "drag.begin": Done | Refused;
  "drag.cancel": Done | Refused;
  "drag.commit": Done | Refused;
  "drag.update": Done | Refused;
  "engine.card": {
    name: string;
    /** How many points a picture can have on its longer side. */
    side: number;
    /** Whether there is no real card, and the processor does all that one would do. */
    software: boolean;
  };
  "engine.passes": Pass[];
  "engine.restart": Record<string, never> | Refused;
  "engine.views": Views;
  "entity.attach": Done | Refused;
  "entity.bodies": {
    all: BodyThere[];
  };
  "entity.create": Done | Refused;
  "entity.delete": Done | Refused;
  "entity.detach": Done | Refused;
  "entity.duplicate": Done | Refused;
  "entity.groupFrom": Done | Refused;
  "entity.mesh": MeshCounts | Refused;
  "entity.rename": Done | Refused;
  "entity.resetMaterial": Done | Refused;
  "entity.setBody": Done | Refused;
  "entity.setCategory": Done | Refused;
  "entity.setCruise": Done | Refused;
  "entity.setMaterial": Done | Refused;
  "entity.setPart": Done | Refused;
  "entity.setSourceInfo": Done | Refused;
  "export.how": Record<string, never> | Refused;
  "export.look": Record<string, never> | Refused;
  "export.measure": Measured | Refused;
  "export.open": Record<string, never> | Refused;
  "export.part": Record<string, never> | Refused;
  "export.pictures": Record<string, never> | Refused;
  "export.size": Record<string, never> | Refused;
  "export.sound": Record<string, never> | Refused;
  "export.stop": Record<string, never> | Refused;
  "export.video": Record<string, never> | Refused;
  "film.at": FilmAt | Refused;
  "film.choose": Record<string, never> | Refused;
  "film.create": Done | Refused;
  "film.frames": FilmFrames | Refused;
  "film.framesAt": {
    /** Their numbers in the film, from the first one on. */
    frames: number[];
  } | Refused;
  "film.markers": FilmMarkers | Refused;
  "film.setFormat": Done | Refused;
  "film.setGrade": Done | Refused;
  "film.setLastShotAuto": Done | Refused;
  "film.sounds": FilmSounds | Refused;
  "film.where": FilmWhere | Refused;
  "find.open": Record<string, never> | Refused;
  "find.show": Record<string, never> | Refused;
  "find.things": Record<string, never> | Refused;
  "help.show": Record<string, never> | Refused;
  "history.goTo": Done | Refused;
  "history.list": Steps;
  "history.more": Record<string, never> | Refused;
  "history.redo": Done | Refused;
  "history.size": {
    /** How many bytes the steps have. */
    bytes: number;
    /** With more than this the oldest ones go. */
    limit: number;
    steps: number;
    /** How many bytes of files are kept only because one of these steps has them. */
    parts: number;
  };
  "history.undo": Done | Refused;
  "history.undoThis": Done | Refused;
  "job.cancel": Record<string, never> | Refused;
  "job.pause": Record<string, never> | Refused;
  "job.reorder": Record<string, never> | Refused;
  "job.resume": Record<string, never> | Refused;
  "job.retry": Record<string, never> | Refused;
  "jobs.show": Record<string, never> | Refused;
  "layer.add": Done | Refused;
  "layer.convert": Done | Refused;
  "layer.delete": Done | Refused;
  "layer.fade": Done | Refused;
  "layer.mergeDown": Done | Refused;
  "layer.reorder": Done | Refused;
  "layer.set": Done | Refused;
  "layout.resize": Record<string, never> | Refused;
  "location.setEarth": Done | Refused;
  "marker.add": Done | Refused;
  "marker.delete": Done | Refused;
  "marker.set": Done | Refused;
  "material.notDrawn": NotDrawn | Refused;
  "material.values": SurfaceValues | Refused;
  "motion.clear": Done | Refused;
  "motion.clearPointTime": Done | Refused;
  "motion.copyKeys": Done | Refused;
  "motion.deleteKeys": Done | Refused;
  "motion.deletePoints": Done | Refused;
  "motion.drawPath": Done | Refused;
  "motion.evenSpeed": Done | Refused;
  "motion.facing": Facing | Refused;
  "motion.follow": Follow | Refused;
  "motion.gimbal": Overlap | Refused;
  "motion.goWith": Done | Refused;
  "motion.insertPoint": Done | Refused;
  "motion.layers": Layers | Refused;
  "motion.legs": Legs | Refused;
  "motion.mirror": Done | Refused;
  "motion.moveKeys": Done | Refused;
  "motion.movePoints": Done | Refused;
  "motion.paste": Done | Refused;
  "motion.path": {
    paths: (Path | Refused)[];
  } | Refused;
  "motion.reverse": Done | Refused;
  "motion.setArrive": Done | Refused;
  "motion.setFacing": Done | Refused;
  "motion.setKeyShape": Done | Refused;
  "motion.setLeave": Done | Refused;
  "motion.setPointAt": Done | Refused;
  "motion.setPointName": Done | Refused;
  "motion.setPointShape": Done | Refused;
  "motion.setPointTime": Done | Refused;
  "motion.setRotationOrder": Done | Refused;
  "motion.setSpeed": Done | Refused;
  "motion.setStay": Done | Refused;
  "motion.setValueKey": Done | Refused;
  "motion.shift": Done | Refused;
  "motion.stretch": Done | Refused;
  "motion.toAxes": Done | Refused;
  "motion.toPath": Done | Refused;
  "motion.tryAs": Baked | Refused;
  "part.fetch": Record<string, never> | Refused;
  "path.back": Record<string, never> | Refused;
  "path.cancel": Record<string, never> | Refused;
  "path.finish": Record<string, never> | Refused;
  "path.to": Record<string, never> | Refused;
  "picture.add": Record<string, never> | Refused;
  "picture.open": Record<string, never> | Refused;
  "picture.save": Record<string, never> | Refused;
  "placement.align": Done | Refused;
  "placement.delete": Done | Refused;
  "placement.distribute": Done | Refused;
  "placement.drop": Done | Refused;
  "placement.duplicate": Done | Refused;
  "placement.growBy": Done | Refused;
  "placement.hold": Record<string, never> | Refused;
  "placement.move": Done | Refused;
  "placement.pin": Done | Refused;
  "placement.pinOthers": Done | Refused;
  "placement.reorder": Done | Refused;
  "placement.rotate": Done | Refused;
  "placement.scale": Done | Refused;
  "placement.setInside": Done | Refused;
  "placement.setLabel": Done | Refused;
  "placement.setParent": Done | Refused;
  "placement.setShow": Done | Refused;
  "placement.toGround": Done | Refused;
  "placement.turnBy": Done | Refused;
  "placement.turning": Turning | Refused;
  "placement.ungroup": Done | Refused;
  "placement.unpin": Done | Refused;
  "placement.vary": Record<string, never> | Refused;
  "plan.cut": Record<string, never> | Refused;
  "plan.fit": Record<string, never> | Refused;
  "plan.pan": Record<string, never> | Refused;
  "plan.turn": Record<string, never> | Refused;
  "plan.zoom": Record<string, never> | Refused;
  "play.loop": PlayState | Refused;
  "play.seek": PlayState | Refused;
  "play.setRange": PlayState | Refused;
  "play.setSound": Record<string, never> | Refused;
  "play.shuttle": PlayState | Refused;
  "play.state": PlayState;
  "play.step": Record<string, never> | Refused;
  "play.stop": PlayState | Refused;
  "play.toEnd": Record<string, never> | Refused;
  "play.toPoint": Record<string, never> | Refused;
  "play.toShot": Record<string, never> | Refused;
  "play.toStart": Record<string, never> | Refused;
  "play.toggle": PlayState | Refused;
  "point.choose": Record<string, never> | Refused;
  "problems.show": Record<string, never> | Refused;
  "project.calc": Calc;
  "project.download": Record<string, never> | Refused;
  "project.downloadEarlier": Record<string, never> | Refused;
  "project.editHere": Record<string, never> | Refused;
  "project.find": FoundThings | Refused;
  "project.followOther": Record<string, never> | Refused;
  "project.keepInBrowser": Record<string, never> | Refused;
  "project.list": Projects | Refused;
  "project.new": Record<string, never> | Refused;
  "project.open": Record<string, never> | Refused;
  "project.openEarlier": Record<string, never> | Refused;
  "project.openExample": Record<string, never> | Refused;
  "project.openFolder": Record<string, never> | Refused;
  "project.outline": Outline;
  "project.problems": Problems;
  "project.rename": Done | Refused;
  "project.reopenFolder": Record<string, never> | Refused;
  "project.saved": Record<string, never> | Refused;
  "project.setCalc": Done | Refused;
  "project.setShotNumbers": Done | Refused;
  "project.sleeping": Sleeping;
  "project.tryCalc": Differs | Refused;
  "room.enter": Record<string, never> | Refused;
  "scene.applyLook": Done | Refused;
  "scene.applySet": Done | Refused;
  "scene.corners": CornersNow | Refused;
  "scene.create": Done | Refused;
  "scene.deleteFog": Done | Refused;
  "scene.deleteHour": Done | Refused;
  "scene.end": SceneEnds | Refused;
  "scene.fog": FogNow | Refused;
  "scene.insertTime": Done | Refused;
  "scene.removeTime": Done | Refused;
  "scene.resetCorners": Done | Refused;
  "scene.setCorners": Done | Refused;
  "scene.setDaylight": Done | Refused;
  "scene.setExposure": Done | Refused;
  "scene.setFog": Done | Refused;
  "scene.setHour": Done | Refused;
  "scene.setNumber": Done | Refused;
  "scene.setPlainDay": Done | Refused;
  "scene.setSky": Done | Refused;
  "scene.setSkyPhoto": Done | Refused;
  "scene.sky": SkyNow | Refused;
  "scene.timeEffect": TimeEffects | Refused;
  "scene.world": WorldNow | Refused;
  "shot.add": Done | Refused;
  "shot.again": Done | Refused;
  "shot.compareCalc": Compared | Refused;
  "shot.cutTo": Done | Refused;
  "shot.delete": Done | Refused;
  "shot.duplicate": Done | Refused;
  "shot.insert": Done | Refused;
  "shot.join": Done | Refused;
  "shot.overwrite": Done | Refused;
  "shot.rename": Done | Refused;
  "shot.reorder": Done | Refused;
  "shot.replace": Done | Refused;
  "shot.roll": Done | Refused;
  "shot.rollTo": Done | Refused;
  "shot.seen": {
    placements: string[];
    /** The first frame that it did not look at, or `null` when that was all of the shot. */
    next: number | null;
    /** How many frames the shot has. */
    frames: number;
  } | Refused;
  "shot.setCalc": Done | Refused;
  "shot.setCamera": Done | Refused;
  "shot.setEnabled": Done | Refused;
  "shot.setNote": Done | Refused;
  "shot.setNumber": Done | Refused;
  "shot.setTimeMap": Done | Refused;
  "shot.slide": Done | Refused;
  "shot.slip": Done | Refused;
  "shot.split": Done | Refused;
  "shot.trim": Done | Refused;
  "shot.trimTo": Done | Refused;
  "sky.addSun": Done | Refused;
  "sky.deleteSun": Done | Refused;
  "sky.setSun": Done | Refused;
  "sky.setWorld": Done | Refused;
  "sound.add": Record<string, never> | Refused;
  "sound.listen": Record<string, never> | Refused;
  "time.read": TimeRead | Refused;
  "timeline.curves": Curves | Refused;
  "timeline.rows": Rows | Refused;
  "trim.around": Record<string, never> | Refused;
  "trim.by": Record<string, never> | Refused;
  "trim.go": Record<string, never> | Refused;
  "trim.side": Record<string, never> | Refused;
  "trim.start": Record<string, never> | Refused;
  "trim.two": Record<string, never> | Refused;
  "under": {
    at: Point | null;
  } | Refused;
  "value.explain": Explained | Refused;
  "value.fields": Fields | Refused;
  "value.overTime": ValuesOverTime | Refused;
  "value.set": Done | Refused;
  "view.aim": Record<string, never> | Refused;
  "view.back": Record<string, never> | Refused;
  "view.camera": Record<string, never> | Refused;
  "view.choose": Record<string, never> | Refused;
  "view.chooseAt": Record<string, never> | Refused;
  "view.chooseIn": Record<string, never> | Refused;
  "view.fit": Record<string, never> | Refused;
  "view.frame": Record<string, never> | Refused;
  "view.full": Record<string, never> | Refused;
  "view.hide": Record<string, never> | Refused;
  "view.inBox": {
    placements: string[];
  } | Refused;
  "view.inside": Record<string, never> | Refused;
  "view.landing": Landing | Refused;
  "view.look": Record<string, never> | Refused;
  "view.meter": Metered | Refused;
  "view.nextLens": Record<string, never> | Refused;
  "view.onlyInShot": Record<string, never> | Refused;
  "view.outside": Record<string, never> | Refused;
  "view.paths": Record<string, never> | Refused;
  "view.pick": Picked | Refused;
  "view.plan": Sight | Refused;
  "view.quality": Record<string, never> | Refused;
  "view.scene": Record<string, never> | Refused;
  "view.setArrows": Record<string, never> | Refused;
  "view.setGuides": Record<string, never> | Refused;
  "view.setLane": Record<string, never> | Refused;
  "view.setOnion": Record<string, never> | Refused;
  "view.setPart": Record<string, never> | Refused;
  "view.setSnap": Record<string, never> | Refused;
  "view.setStripes": Record<string, never> | Refused;
  "view.setTimeline": Record<string, never> | Refused;
  "view.setTogether": Record<string, never> | Refused;
  "view.small": Record<string, never> | Refused;
  "view.snap": SnapAnswer | Refused;
  "view.step": StepAnswer | Refused;
  "view.swap": Record<string, never> | Refused;
  "view.time": Record<string, never> | Refused;
  "view.tool": Record<string, never> | Refused;
  "view.unfold": Record<string, never> | Refused;
  "where": Where | {
    all: (Where | Refused)[];
  } | Refused;
  "window.second": Record<string, never> | Refused;
  "words.missing": Missing | Refused;
};

export type AmountRead = {
  /** In the unit that belongs to `as`. */
  value: number;
};

export type Baked = {
  /** The one that is there now. */
  layer: string;
  /** Whether what was written went over as it was, and nothing had to be found anew. */
  exact: boolean;
  /** How many points and keys it has. */
  keys: number;
  /** How much anything is off at most at any picture: metres, degrees, and a part of how much a value changes. */
  most: {
    m: number;
    degrees: number;
    value: number;
  };
  /** What no longer follows what is below it or what it looked at. */
  froze: string[];
  /** What is gone: a layer that was not seen, the name of a point, or what moved only after the end of the scene. */
  dropped: string[];
};

export type Body = {
  shape: "box";
  size: Point | null;
  round: number | null;
  roundSteps: number;
  origin: "middle" | "floor";
} | {
  shape: "ball";
  radius: number | null;
  around: number;
  up: number;
  origin: "middle" | "floor";
} | {
  shape: "cylinder" | "cone";
  radius: number | null;
  height: number | null;
  around: number;
  origin: "middle" | "floor";
} | {
  shape: "plane";
  /** Along x and z. */
  size: [number, number] | null;
  origin: "middle" | "floor";
} | {
  shape: "capsule";
  radius: number | null;
  /** Only the straight part between its two round ends. */
  length: number | null;
  around: number;
  up: number;
  origin: "middle" | "floor";
} | {
  shape: "stairs";
  size: Point | null;
  steps: number;
  origin: "middle" | "floor";
} | {
  shape: "ramp";
  size: Point | null;
  origin: "middle" | "floor";
} | {
  scene: string;
} | {
  form: string;
  /** `null` when nobody gave it one. Then it is orange. */
  color: Color | null;
} | {
  shape: "sun";
  /** In lux. */
  power: number | null;
  /** In kelvins. */
  temperature: number | null;
  /** How much of the sky it takes up, in degrees. */
  size: number | null;
  /** What gets through something in front of it. */
  color: Color | null;
  /** Whether things throw a shadow in it. */
  shadows: boolean;
} | {
  shape: "point";
  /** In what `unit` says. */
  power: number | null;
  unit: "lumen" | "candela";
  temperature: number | null;
  color: Color | null;
  /** The radius of what shines, in meters. */
  size: number | null;
  /** Beyond this many meters it lights nothing. `null` when nobody said. */
  reach: number | null;
  shadows: boolean;
} | {
  shape: "spot";
  power: number | null;
  unit: "lumen" | "candela";
  temperature: number | null;
  color: Color | null;
  size: number | null;
  reach: number | null;
  /** How many degrees wide it shines in all. */
  cone: number | null;
  /** Which part of that gets darker towards the edge. */
  soft: number | null;
  shadows: boolean;
} | {
  /** In millimeters. */
  lens: number | null;
  /** In millimeters. */
  sensor: [number, number];
  aperture: number | null;
  /** In degrees. */
  shutter: number | null;
  iso: number | null;
  /** In stops. */
  filter: number | null;
  brighter: number | null;
  motionBlur: number | null;
  opens: number | null;
  keep: boolean;
};

export type BodyThere = {
  kind: string;
  /** `null` for what has only one. */
  shape: string | null;
  /** By the way to them in the `body`. */
  values: {
    name: string;
    is: unknown;
    keys: boolean;
  }[];
};

export type Calc = {
  ways: {
    name: string;
    title: string;
    /** The number the project is made with. */
    is: number;
    newest: number;
    /** All that can be calculated here. */
    known: number[];
    /** Whether it only changes what pictures look like. Then a shot can have its own. */
    pictures: boolean;
    /** The shots that do. */
    shots: {
      shot: string;
      is: number;
    }[];
  }[];
};

export type Changed = {
  list: "entities";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: EntityRow | null;
} | {
  list: "locations";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: LocationRow | null;
} | {
  list: "scenes";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: SceneRow | null;
} | {
  list: "films";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: FilmRow | null;
} | {
  list: "shots";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: ShotRow | null;
} | {
  list: "placements";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: PlacementRow | null;
} | {
  list: "project";
  id: string;
  /** As it is now, or `null` when it is gone. */
  row: Settings;
};

export type Clock = {
  /** The moment of the scene at which its own time is 0. */
  shift: number;
  /** How fast its time goes, as a fraction. */
  rate: [number, number];
  /** When it holds still, as it is written. */
  hold: Hold[];
  /** When it moves only every so many frames. */
  step: Stepped[];
  /** Which moment of its own time it is. */
  own: number;
};

export type Color = {
  space: "srgb" | "p3" | "acescg" | "linear";
  /** Red, green and blue. */
  v: Point;
  /** How bright 1 is on a screen, which is 100 when it is missing. */
  nits?: number;
};

export type Compared = {
  /** The number that the shot is made with now, and whether that is its own. */
  is: number;
  own: boolean;
  /** How different the most different of its frames looks: 0 is the same, and 1 as much as there can be. It is the mean of FLIP over the picture. */
  far: number;
  frames: {
    n: number;
    far: number;
  }[];
  /** Whether photos that are seen in it have to be read first. Then there are no frames yet, and it has to be asked again a little later. */
  waits: boolean;
};

export type CornersNow = {
  /** How many meters away something can be and still take light. */
  reach: number;
  /** How much of what is taken is missing. */
  amount: number;
  /** The moments of the scene for which something is said, and what. */
  keys: {
    t: number;
    reach: number | null;
    amount: number | null;
  }[];
};

export type Curves = {
  /** One below the other. There are none for what does not change. */
  lanes: Lane[];
};

export type Defaults = {
  /** As in the files of the folder `defaults`: a group for each of them. */
  all: unknown;
};

export type Differs = {
  /** How far something is from where it was, in metres. */
  far: number;
  /** What and when that is, or `null` when nothing is. */
  at: {
    placement: string;
    scene: string;
    time: number;
  } | null;
  /** How much something is turned otherwise, in degrees. */
  turn: number;
  turnAt: {
    placement: string;
    scene: string;
    time: number;
  } | null;
  /** How many are somewhere else or turned otherwise at some moment. */
  moved: number;
  /** How many were looked at: all in scenes in which something moves. */
  of: number;
};

export type Done = {
  /** The rows of the outline that are different now. */
  changed: Changed[];
  /** Whether there is something to undo now. */
  undo: boolean;
  /** Whether there is something to redo now. */
  redo: boolean;
  /** How many there are now, see `project.problems`. Files of pictures do not count. */
  problems: number;
  /** How many records are different that have no row there, such as sounds and data. Not there when it is none. */
  others?: number;
  /** Only after `film.setFormat`. */
  frames?: Recount;
  /** Only after a command about when something is where on its path: what is slower now than somebody said, because it would have to go back or be there in no time. */
  less?: Less[];
  /** Only after a command about a moment that a shot shows: all shots of its film that show that too, when there are others. */
  shownIn?: string[];
  /** Only after `layer.mergeDown` and `layer.convert`: what became of each layer. */
  baked?: Baked[];
  /** Only after `placement.delete`: what looked at it. It looks where that was last. */
  targetGone?: string[];
  /** Only after `scene.applySet`: the formulas with which what moves in the set was made otherwise than what is in this project. It can move a little otherwise here. */
  calcDiffers?: string[];
  /** What the command left as it was, if there is anything. */
  left?: Left[];
};

export type EntityRow = {
  id: string;
  /** Where in its list a row stands. Equal ones stand by `id`. */
  order: string;
  name: string;
  /** That of its first part, or `empty`. */
  kind: string;
  category: string;
  /** How many meters it usually goes in a second. `null` when nobody said so, and then it is as fast as its category. */
  cruise: number | null;
  /** The same, whoever says it. */
  speed: number;
  /** That of its first shape. `null` when nobody gave it one. */
  color: Color | null;
  /** The part that it films with: the first camera that is there. */
  camera: string | null;
  /** What is in it, `main` first. */
  parts: PartRow[];
};

export type Explained = {
  value: unknown;
  from: From;
  /** All that say something, the one that counts first. */
  layers: {
    layer: From;
    value: unknown;
  }[];
  /** `null` when it does not change with time. */
  keys: ValueKey[] | null;
  /** Why this is not what is seen, or not all of it. */
  say: string | null;
};

export type Exposed = {
  aperture: number;
  /** In degrees. */
  shutter: number;
  iso: number;
  /** How many times it halves the light. Below 0 so much light is missing, and no filter gives that. The picture is as bright as it should be all the same. */
  filter: number;
  /** In stops. */
  brighter: number;
  /** Over how much of its way what moves is spread while the shutter is open. 1 is all of it. */
  motionBlur: number;
  /** How much of that time before the moment of the picture it opens. -0.5 is half of it. */
  opens: number;
  keep: boolean;
  /** The exposure value at ISO 100 without the filter. */
  ev100: number;
  /** That of the scene. */
  scene: number;
  /** That of the picture, with everything. */
  ev: number;
};

export type Facing = {
  /** `stand` is as it was turned by hand, `along` where its path goes, and `at` at something. */
  kind: "stand" | "along" | "at";
  along: {
    /** Over how many meters of the path it turns. */
    reach: number;
    backwards: boolean;
    /** Whether it looks up and down with the path. */
    tilt: boolean;
    /** From when on, while its path has not begun: only when that begins, from the beginning, or from a moment on. `null` without a path that leads somewhere. */
    early: "start" | "always" | "here" | null;
    /** The moment of the scene for `here`. */
    from: number | null;
  } | null;
  at: {
    /** The id of what it looks at. */
    target: string | null;
    part: string | null;
  } | null;
  /** Whether that is not in the scene any more. Then it looks where it was last. */
  targetGone: boolean;
  /** The layer that decides at that moment which way it looks. `null` when it looks as it was placed. */
  decides: string | null;
  /** The layer that covers what this one says about it at that moment. */
  coveredBy: string | null;
};

export type Fields = {
  fields: {
    /** The name of the field, or the number of an entry of a list. */
    name: string;
    /** What is written, or `null` when it is the usual value. */
    is: unknown | null;
    /** Whether it is the usual value, which is not written. */
    usual: boolean;
    /** Whether nothing happens because of it yet. */
    asleep: boolean;
  }[];
};

export type FilmAt = {
  shot: string;
  /** Which picture of the shot that is, from 0 on. Below that before it begins. */
  k: number;
  /** `null` when the shot shows none. */
  scene: string | null;
  /** The moment of the scene. */
  t: number | null;
};

export type FilmFrames = {
  /** So many frames in so many seconds. */
  fps: [number, number];
  /** In flicks, like all times here. */
  length: number;
  frames: number;
  shots: {
    shot: string;
    start: number;
    /** The number of its first frame. */
    first: number;
    /** One that is too short has 0. */
    frames: number;
    /** How many of its first frames are before its scene begins. Everything waits in them. */
    before: number;
    /** How much later its scene goes on than the shot before it ended, when that shows the same one. Below 0 something is seen twice. */
    jump: number | null;
  }[];
  /** How much longer the last shot has to be for all of its scene to have moved. `null` when it is long enough, or would never come there. */
  goesOn: number | null;
  /** Whether that shot gets longer by itself. */
  lastShotAuto: boolean;
};

export type FilmMarker = {
  marker: string;
  /** The film that it is written in. */
  film: string;
  name: string;
  /** `null` for the usual one. */
  color: unknown | null;
  note: string;
  /** What it goes along with: `film`, `shot`, `scene` or `marker`, or something that it cannot go along with yet. */
  to: string;
  /** Which one that is. */
  of: string | null;
  /** How long after the beginning of that it is. */
  after: number;
  /** The scene that it belongs to in the end, and at which moment of that it is. */
  scene: string | null;
  t: number | null;
  shot: string | null;
  /** The moments of the film at which that is seen: none, one, or several. */
  at: number[];
  /** Whether that with which it goes along is gone. */
  lost: boolean;
  /** Why it is not seen in the film, for people. */
  say: string | null;
  /** How many points and keys go along with it. */
  moves: number;
};

export type FilmMarkers = {
  /** From the first one in the film on. Those that are not seen come last. */
  markers: FilmMarker[];
};

export type FilmRow = {
  id: string;
  order: string;
  name: string;
  /** How many points a picture has, across and down. */
  size: [number, number];
  /** So many frames in so many seconds. */
  fps: [number, number];
  startTimecode: string;
  /** How light becomes colors. */
  output: {
    transform: string;
    version: number;
  };
  /** What is done to the light before that. */
  grade: {
    /** In stops. */
    bright: number;
    contrast: number;
    /** In kelvin. */
    temperature: number;
    tint: number;
    /** The light that contrast leaves as it is. */
    middle: number;
    /** What is really done, also when the film does not say. */
    compress: boolean;
  };
};

export type FilmSounds = {
  /** From the uppermost to the lowest. */
  tracks: {
    track: string;
    name: string;
    /** `dialogue`, `effects`, `ambience` or `music`. */
    bus: string | null;
    on: boolean;
    solo: boolean;
    locked: boolean;
    /** Not when it is off, or when somebody listens to others alone. */
    heard: boolean;
  }[];
  sounds: {
    sound: string;
    track: string;
    name: string;
    kind: string;
    asset: string | null;
    /** The one that it goes along with. Without one it stays where it is in the film. */
    shot: string | null;
    /** The moment of the film. `null` when nobody can say it yet. */
    start: number | null;
    /** `null` when that is where its file ends. */
    end: number | null;
    /** Every time that it is heard: with a scene that is whenever its moment is seen. `late` is how much of it was over by then, and `shot` the one that is seen when it begins. */
    times: {
      start: number;
      end: number | null;
      late: number;
      shot: string | null;
    }[];
    /** Where in its file it begins. */
    from: number;
    /** `null` when it goes on to the end of its file. */
    len: number | null;
    /** `film`, `shot`, `scene` or `marker`, or what it cannot go along with yet. */
    to: string;
    /** Which one that is. */
    of: string | null;
    /** How long after the beginning of that. */
    at: number;
    /** In dB. `null` when it changes with time. */
    gain: number | null;
    fadeIn: number;
    fadeOut: number;
    /** How much of the first of them was over before it begins, and how much of the second one comes after its end. A sound that was cut there has the rest. */
    faded: number[];
    /** `goOn`, `cut` or `next`. */
    onShotEnd: string;
    heard: boolean;
    /** What is not as it should be, for people. */
    say: string[];
  }[];
};

export type FilmWhere = {
  /** One for each moment, in the same order. */
  moments: {
    /** Every time that the film shows it, from the beginning on. */
    seen: {
      shot: string;
      /** The first moment of the film at which it is seen. */
      from: number;
      /** The last one. That is the same, unless the scene stands still. */
      to: number;
      /** The number of the frame that comes nearest to `from`. */
      frame: number;
    }[];
    /** When it is never seen, the shot that comes nearest to it. `null` when none shows the scene. */
    beside: {
      shot: string;
      /** So much later than all that the shot shows, or earlier when it is below 0. 0 is somewhere that the shot jumps over. */
      by: number;
      /** The moment of the film if that shot began earlier or went on. `null` when it would never come there. */
      T: number | null;
    } | null;
  }[];
};

export type Focused = {
  /** How far away it is sharp, in meters along the way that the camera looks. `null` when nobody says it, and then all is. */
  distance: number | null;
  /** From where on it looks sharp. */
  near: number | null;
  /** Until where. `null` when that never ends. */
  far: number | null;
  /** How wide a circle on the sensor may be that still looks like a point, in mm. */
  limit: number;
  /** Where it has to be sharp, and with which aperture, so that all between two distances is. */
  both: {
    distance: number;
    aperture: number;
  } | null;
  layer: string | null;
  spans: {
    span: number;
    /** In its own time. */
    range: [number | null, number | null];
    blend: number;
    /** How much of it counts at this moment, from 0 to 1. */
    weight: number;
    target: string | null;
    p: [number, number, number] | null;
    /** `null` when a target or keys say it. */
    distance: number | null;
  }[];
};

export type FogNow = {
  /** Whether there is one, however thin it is at this moment. */
  is: boolean;
  density: number;
  /** How many meters far one sees, and `null` when that has no end. */
  sight: number | null;
  height: number;
  /** `null` when it is the same everywhere. */
  falloff: number | null;
  start: number;
  sunGlow: number;
  max: number;
  dims: number;
  ahead: number;
  /** `null` when that comes from the sky and the sun. */
  color: unknown | null;
  /** The moments of the scene for which something is said, and what. */
  keys: {
    t: number;
    density: number | null;
    height: number | null;
    falloff: number | null;
    start: number | null;
    sunGlow: number | null;
    max: number | null;
    dims: number | null;
    ahead: number | null;
  }[];
};

export type Follow = {
  /** Which of the spans counts at this moment. -1 is `always`, and `null` nothing. */
  now: number | null;
  always: Follows | null;
  /** Those that begin at a moment. */
  spans: FollowSpan[];
  /** How many meters it is from what it follows. */
  away: number | null;
  /** How many meters it is too late. Below 0 it is ahead. */
  late: number;
  /** Why that is not calculated. */
  why: string | null;
};

export type FollowSpan = {
  /** Its number for `camera.follow`, from 0. */
  span: number;
  is: Follows;
};

export type Follows = {
  /** The moment at which it begins, in the own time of what follows. `null` when it always does. */
  from: number | null;
  /** When it ends. Without it, when the next one begins. */
  end: number | null;
  /** How long it takes to change over to it. */
  blend: number;
  /** The id of what it follows. `null` is the world. */
  target: string | null;
  /** Whether that is not in the scene any more. */
  targetGone: boolean;
  part: string | null;
  /** `back`, `front`, `left`, `right`, or nothing. */
  side: string;
  /** In meters. */
  distance: number;
  offset: Point;
  /** In seconds. */
  soft: number;
  /** `late`, `exact` or `early`. */
  when: string;
  /** How many meters it can be too late, as somebody said it. */
  limit: number | null;
  /** The one that counts. */
  limitIs: number;
};

export type FoundThings = {
  /** How many there are, also those that are not told. */
  count: number;
  found: {
    id: string;
    /** A camera is no `placement`. */
    kind: "film" | "scene" | "location" | "entity" | "marker" | "track" | "sound" | "shot" | "camera" | "placement" | "line";
    /** What it is called. It can be empty. */
    name: string;
    /** The scene that it is in, that it shows or that it goes along with. */
    scene: string | null;
    /** The film that it is in. */
    film: string | null;
    /** Where it was found: its `name` or `number`, the name of its `entity` or of the `photo` around it, its `note`, or a `text` that somebody says. */
    field: "name" | "number" | "entity" | "photo" | "note" | "text";
    /** All of that. */
    text: string;
    /** From which letter to which one, without the last, and for each word that was typed. */
    at: number[][];
  }[];
};

export type Frame = {
  p: Point;
  axes: [Point, Point, Point];
};

export type From = "moment" | "shot" | "time" | "scene" | "placement" | "variant" | "entity" | "usual";

export type Grip = {
  /** How much later in its own time. On the way in it is below 0. */
  t: number;
  v: number[];
};

export type Held = {
  /** A point, or its handle on the way in or out. */
  is: "point" | "in" | "out";
  placement: string;
  /** The point, and those at the same place right before and after it. */
  points: string[];
  /** Where that is. */
  at: Point;
} | {
  is: "line";
  placement: string;
  /** The point right before it. */
  after: string;
  /** How far on the curve from there to the next point, from 0 to 1. */
  u: number;
  at: Point;
};

export type Hold = {
  /** Where in its own time. */
  at: number;
  /** The moment of the scene at which that begins. `null` when it never comes there. */
  t: number | null;
  /** For how long, in the time of the scene. */
  len: number;
};

export type Landing = {
  p: Point;
  q: Turn;
  s: Point;
  /** What it stands on or hangs from. */
  on: string | null;
  side: "floor" | "wall" | "ceiling" | "air";
};

export type Lane = {
  /** The way to the value, or `null` when it is how fast it goes. */
  field: string | null;
  kind: "speed" | "number" | "numbers" | "color" | "switch";
  /** The speed is in m/s. */
  unit: string;
  /** One for each shot that shows it. */
  lines: {
    placement: string;
    shot: string | null;
    from: number;
    to: number;
    /** How many numbers belong together. A color is red, green and blue, as a screen shows it from 0 to 1, and a switch is 0 or 1. */
    each: number;
    /** What it is, at moments that are equally far apart from `from` to `to`. */
    v: number[];
  }[];
  /** Where somebody said what it is. Empty when there are too many of them. */
  keys: LaneKey[];
  /** How many keys there are. */
  of: number;
};

export type LaneKey = {
  placement: string;
  shot: string | null;
  /** When that is seen. */
  at: number;
  /** The moment of the scene. */
  t: number;
  /** The same in its own time, which is how it is written. */
  own: number;
  /** The how manieth of all keys or points of it this is, from 0 on. */
  n: number;
  /** How many of them there are, also where nobody sees them. */
  among: number;
  v: number[];
  /** How it goes on from here. Empty for a speed. */
  shape: string;
  in: Grip | null;
  out: Grip | null;
  /** So many times as long as in its own time something takes here. Below 0 it runs back, and 0 is when nobody can say. */
  slow: number;
  /** For a speed the point, which of its two sides it is, how fast somebody said it is, and how fast it can be. */
  point: string | null;
  side: "arrive" | "leave" | null;
  pace: string | number | null;
  most: number | null;
  /** The marker that it goes along with. */
  marker: string | null;
};

export type LayerNow = {
  id: string;
  name: string;
  /** `hand`, or who else made it. */
  from: string;
  /** `over` covers what is below, and `add` says how much more. */
  mode: string;
  /** How the angles of one that adds are added: as one `layer`, or by `axes`. Empty when they are not. */
  addBy: string;
  /** How much of it counts at this moment. `null` when that cannot be calculated. */
  weight: number | null;
  /** Whether that changes with time. */
  weightKeys: boolean;
  on: boolean;
  solo: boolean;
  locked: boolean;
  /** What it is about, or all when it is empty. */
  fields: string[];
  /** What it says something about: `position`, `facing`, `rig` and the values with keys. */
  has: string[];
  /** Whether it is in the picture. */
  counts: boolean;
  /** Why it is not, or not all of it. */
  why: string | null;
};

export type Layers = {
  all: LayerNow[];
};

export type Left = {
  /** Whose it is. */
  placement: string;
  what: "target" | "value" | "camera" | "focus" | "path" | "parent" | "ground" | "turn" | "keys" | "marker" | "clock" | "motion" | "place" | "shot";
  /** For people. */
  why: string;
};

export type Legs = {
  /** In the order of the path. There are none when nothing moves it. */
  points: {
    id: string;
    name: string | null;
    /** The moment of the scene at which it comes there. Without one a point only bends the way. */
    t: number | null;
    /** The same in its own time, which is how it is written. */
    own: number | null;
    /** When it passes one without a moment. `null` when it never does, or when `t` says so. */
    passes: number | null;
    /** How long it stands there in its own time. */
    stay: number;
    /** How fast it comes there, as somebody said: `auto`, `even`, `slow`, or in meters per second. */
    arrive: string | number;
    /** The same for when it leaves. */
    leave: string | number;
    /** How fast it really comes there, in meters per second. It never goes back, so it can be slower than somebody said. */
    in: number;
    /** The same for when it leaves. */
    out: number;
  }[];
  /** From each point with a moment to the next one. */
  legs: {
    from: string;
    to: string;
    /** How long the way is. */
    meters: number;
    /** From when it leaves the one until it comes to the other, in its own time. */
    time: number;
    /** How fast that is on average, in meters per second. */
    speed: number;
    /** The same in kilometers per hour. */
    kmh: number;
  }[];
};

export type LensAngles = {
  /** How long it is, in mm. */
  lens: number;
  /** How wide and how high the part of the sensor is that the picture is taken with, in mm. */
  used: [number, number];
  /** How much is seen from left to right, from top to bottom, and from corner to corner, in degrees. */
  angles: [number, number, number];
};

export type Less = {
  /** The point that it comes to or leaves. */
  point: string;
  /** Which of its two sides it is. */
  what: "arrive" | "leave";
  /** In meters per second. */
  asked: number;
  /** What it is instead. */
  is: number;
};

export type LocationRow = {
  id: string;
  order: string;
  name: string;
  /** Where on earth it is, in degrees to the north and to the east. `null` when nobody said it. */
  latlong: [number, number] | null;
  /** How many degrees north is to the right of where a camera looks that is not turned. */
  north: number;
  /** How many hours the clocks are ahead of those in Greenwich. `null` when nobody said it. */
  zone: number | null;
};

export type Measured = {
  /** How many seconds all of it takes, about. */
  seconds: number;
  /** How many frames that are. */
  frames: number;
  /** Of how many of them this was measured. 0 when not even one was whole after half a minute. */
  measured: number;
};

export type MeshCounts = {
  points: number;
  /** With any number of corners. */
  faces: number;
  /** As many are drawn. */
  triangles: number;
  parts: number;
  /** The ways in which it is laid flat for pictures. */
  uvs: number;
  /** Width, height and depth in metres. */
  size: Point;
};

export type Metered = {
  /** How much light comes on average from what is there, where 1 is white. */
  average: number | null;
  /** How many stops that is above middle grey, which is 0.18. */
  stops: number | null;
  /** Which part of the picture is white without anything to be seen in it. */
  over: number;
  /** Which part of the picture has light, and not only a color behind everything, or that of a fog in front of it. The average is that of this part. */
  lit: number;
};

export type Missing = {
  /** How many texts there are that are not empty in every language. */
  all: number;
  /** How many of them are only there in another language. */
  missing: number;
  /** How many do not say in which language they are. */
  single: number;
  /** Those that are missing. */
  where: {
    /** The id of the record. */
    of: string;
    /** The way to the text. */
    path: (string | number)[];
  }[];
};

export type Moved = {
  folder: string;
  /** In milliseconds since 1970. */
  at: number;
};

export type NotDrawn = {
  all: {
    entity: string;
    slot: string;
    name: string;
    /** It is only kept so far, it changes with time or is calculated, nobody knows this name, or it cannot be read. A picture stands there as `maps.` and the name of the value. It can also be one too many, or its file cannot be used. */
    why: "notYet" | "changes" | "unknown" | "badValue" | "tooMany" | "badPicture";
  }[];
};

export type Outline = {
  name: string;
  /** How new shots are numbered: `tens` is 012-0030, `letters` is 12A. */
  shotNumbers: string;
  entities: EntityRow[];
  locations: LocationRow[];
  scenes: SceneRow[];
  films: FilmRow[];
  shots: ShotRow[];
  placements: PlacementRow[];
  /** What was kept but cannot be used yet. */
  notices: {
    file: string;
    line: number;
    say: string;
  }[];
  /** How many places there are where something is wrong. `project.problems` says which, and also which files of pictures are, as far as they were read. Those do not count here. */
  problems: number;
  /** The files with an older format, one entry for each. */
  raised: {
    from: string;
    to: string;
    files: number;
  }[];
  /** Whether they are where the project is saved. Then the next change saves them with the format there is now. Otherwise the project is a copy of them, and they stay as they are. */
  raisedHere: boolean;
  /** Why nothing can be changed: a newer version wrote a part of it. */
  readOnly: string | null;
};

export type OverPlan = {
  /** What has its name there, the most important first: the middle of it, and whether it needs a dot because hardly anything of it is seen. */
  names: {
    placement: string;
    p: Point;
    dot: boolean;
  }[];
  /** The cameras, and which ways the left and the right end of what they see are. */
  cameras: {
    placement: string;
    p: Point;
    ends: Point[];
  }[];
  /** In which direction the sun is. */
  sun: Point | null;
};

export type Overlap = {
  /** The outermost axis first. */
  order: string;
  /** At this moment: 0 is not at all, and with 100 one axis does nothing new. */
  now: number;
  worst: number;
  /** When it is that much first, or `null` when it does not turn over time. */
  worstAt: number | null;
  /** By how many degrees another order would turn it otherwise at most. */
  differs: number;
};

export type PartRow = {
  /** What commands call it. */
  part: string;
  /** What it is called for people. Often nothing. */
  name: string;
  kind: string;
  /** Whether it is there, with what goes along with it. */
  on: boolean;
  /** The part that it goes along with. */
  parent: string | null;
  /** Where it is in that, or else in the entity. */
  p: Point;
  q: number[];
  /** The same direction in degrees, as somebody gave it. */
  turn: {
    e: Point;
    order: string;
  };
  s: Point;
  /** The name of the material that a shape looks like. */
  material: string;
  /** `null` when only a newer version knows it. */
  body: Body | null;
  /** `null` when nobody gave it one. */
  color: Color | null;
};

export type Pass = {
  /** `"shadows"`, `"depth"`, `"corners"`, `"things"`, `"fog"`, `"finish"` or `"marks"`. */
  name: string;
  /** How often something was drawn in it. */
  draws: number;
  /** How many milliseconds it took. Not every card says so. */
  ms: number | null;
};

export type Path = {
  points: {
    id: string;
    name: string | null;
    p: Point;
    /** Where the middle of what is seen of it is when it goes through the point. */
    middle: Point;
    /** The moment of the scene. Without one a point only bends the way. */
    t: number | null;
    /** The same in its own time, which is how it is written. */
    own: number | null;
    /** The marker that it goes along with. */
    marker: string | null;
    /** How the path goes through it: `auto` is smoothly, `corner` straight in and out, and `free` as its handles say. */
    shape: string;
    /** How far from the point its handle on the way in is, whoever made it. In meters. */
    in: Point;
    /** The same on the way out. */
    out: Point;
  }[];
  /** The way of that middle, in 16 pieces from each point to the next. */
  line: Point[];
};

export type Picked = {
  /** The nearest first, with the place where the picture shows it. */
  hits: {
    placement: string;
    at: Point;
    /** The same place in the axes of the placement, when that was asked for and it is not flat. */
    inside: Point | null;
    /** Which way the surface looks there, on the side from which it is seen, with length 1. */
    normal: Point;
    /** How far that is from the camera, in meters. */
    distance: number;
    /** The number of the face. `null` for a point, which is drawn over the picture. */
    face: number | null;
    /** Which side of the entity that is, seen from its front. */
    side: "front" | "back" | "left" | "right" | "top" | "bottom" | null;
  }[];
  /** The moment of the scene. */
  t: number;
  /** `null` when nothing is seen. */
  camera: Sight | null;
  /** What a hand takes there of the paths that were asked about. */
  path: Held | null;
};

export type Piece = {
  /** The SHA-256 of its file. */
  hash: string;
  /** How many bytes the file has. */
  bytes: number;
  /** How many come out of it. */
  full: number;
};

export type PlacementRow = {
  id: string;
  order: string;
  scene: string;
  entity: string;
  /** Its own name in the scene. */
  label: string | null;
  /** In meters. `null` when it changes with time or is calculated, like the next two. */
  p: Point | null;
  /** The direction as a quaternion. */
  q: Turn | null;
  /** The same as angles in degrees, as somebody gave them, and the order in which they turn it. */
  turn: {
    e: Point;
    order: string;
  } | null;
  /** Whether one of these angles has keys. */
  turns: boolean;
  /** How many times bigger it is. */
  s: Point | null;
  /** How far it leans: along x with y, along x with z, and along y with z. */
  k: Point;
  /** What it goes along with, and whether the size of that stretches it too. All of the above is as seen from there. */
  parent: {
    placement: string;
    inheritScale: boolean;
  } | null;
  /** Whether a path takes it from moment to moment, or something that it follows. */
  moves: boolean;
  /** Whether it only follows something, without a path of its own. */
  follows: boolean;
  /** Whether it says what a camera stands on. */
  rig: boolean;
  pinned: boolean;
  /** Whether pictures have it. What it is made of can change that with time. */
  shown: boolean;
  /** What of all that is in it is different only here, or `null`. See `placement.setInside`. */
  only: {
    inside: string[];
    field: string;
    value: unknown;
  }[] | null;
};

export type PlayState = {
  /** The film that plays or was gone through last. */
  film: string | null;
  /** The number of the frame it is at. */
  at: number;
  playing: boolean;
  /** How many frames were left out since it began to play. */
  missed: number;
  /** How many times as fast it plays, below 0 backwards, and 0 when it does not. */
  rate: number;
  /** The part of the film that comes again and again, from its first moment to its last one. `null` is where the film begins or ends. */
  from: number | null;
  to: number | null;
  /** Whether it begins again at its end. */
  again: boolean;
};

export type Point = [number, number, number];

export type Problems = {
  problems: {
    /** `V-01` to `V-17`, or `read` for what cannot be read. */
    rule: string;
    /** The id of the record, that with `/motion`, or `project`. `null` when it cannot be read. */
    of: string | null;
    /** The way to the field in it. */
    path: (string | number)[];
    /** Why. */
    say: string;
    /** What to do about it. */
    fix: string;
    /** The others it is about. For a cycle these are on the way around, in turn. */
    with: string[];
    file: string;
    /** Where that was when the project was opened, or `null` when it came later. */
    line: number | null;
    /** Whether something is not calculated because of this. */
    stops: boolean;
    /** What stands there, when it cannot be read. */
    text?: string;
  }[];
};

export type Project = {
  /** It means nothing outside of this browser. */
  id: string;
  /** Empty when it cannot be read. */
  name: string;
  /** When it was changed last, in milliseconds since 1970, or 0 when nobody knows. */
  at: number;
  /** How many bytes it has. */
  size: number;
  /** Whether it is open here, or in another tab. */
  open: "" | "here" | "elsewhere";
  /** Why it cannot be opened, or nothing. */
  why: string;
  /** Only when this is what stayed here of a project that went to a folder: which one, and when that was. All that was done since is there. */
  moved?: Moved;
};

export type Projects = {
  /** The projects that are kept in this browser, the newest first. */
  all: Project[];
};

export type Recount = {
  /** How many frames the film had. */
  before: number;
  /** How many it has now. */
  after: number;
  /** The shots that have another number of frames now. */
  shots: {
    shot: string;
    before: number;
    after: number;
  }[];
  /** The shots that have no frame now. */
  unseen: string[];
};

export type Refused = {
  /** Why it was not done or not answered. Nothing has changed then. */
  refused: {
    /** For programs. */
    code: "unknownId" | "badValue" | "outOfRange" | "laterChange" | "notContinuous" | "notYours" | "cycle" | "pinned" | "timeOrder" | "noFirstTime" | "badNumber" | "notTheSun" | "badShot" | "locked" | "numberTaken" | "anchorCycle" | "released" | "wrongSlot" | "readOnly" | "sharedCamera" | "noCard";
    /** For people. */
    say: string;
    /** What to do instead. */
    fix?: string;
    /** What is pinned and in the way. */
    at?: string;
    /** Which shots would change together with the one on screen. */
    shared?: {
      /** The cameras that all of them are taken with. */
      cameras: string[];
      shots: string[];
      /** Whether the shot on screen can have a camera of its own. */
      own: boolean;
    };
  };
};

export type Rig = {
  /** The camera. */
  placement: string;
  /** The moment of the scene. */
  t: number;
  /** The layer whose levels these are. Without one the camera stands on nothing. */
  layer: string | null;
  /** The layer that counts at this moment. When it is another one, these levels are not seen. */
  decides: string | null;
  /** How long the lens is, in millimeters. */
  lens: number;
  /** How many meters from the camera all is sharp, when anybody says that. */
  focus: number | null;
  levels: RigLevel[];
};

export type RigLevel = {
  /** `base`, `arm`, `head`, `hand` and `fix`, always in this order. */
  level: string;
  on: boolean;
  /** Whether it does something at this moment. */
  counts: boolean;
  /** Why it does not. */
  why: string | null;
  /** Where the camera is in the world with this level and all below it. */
  p: Point;
  /** How it is turned then, in degrees: to the left, up, and around where it looks. */
  pan: number;
  tilt: number;
  roll: number;
  spans: RigSpan[];
};

export type RigSpan = {
  /** Its number in the level. */
  span: number;
  kind: string;
  /** From when until when in its own time. `null` is always, and without an end the second is `null`. Where its time runs back the first is `null` for what does not end on screen. */
  range: [number | null, number | null] | null;
  blend: number;
  /** How much of it counts at this moment, from 0 to 1. */
  weight: number;
  /** What it looks at. */
  target: string | null;
  p: Point | null;
  /** What it says of its numbers. */
  values: unknown;
  seed: number;
  /** How a `shake` goes: how fast each movement in it is, and how much of it that is. */
  waves: [number, number][];
};

export type Rows = {
  /** Those that move, in the order of the scenes in the film and then of the list of things. The cameras through which the film looks are not among them. */
  rows: {
    placement: string;
    scene: string;
    /** From when to when it moves. In a film these are several when it is seen again. */
    bars: [number, number][];
    /** The first and the last moment of the scene at which somebody said something about it. */
    ends: [number, number] | null;
    /** Where somebody said something about it. Empty when there are too many of them. */
    marks: {
      /** The moment of the film, or of the scene when that is seen alone. */
      at: number;
      /** `null` when the scene is seen alone. */
      shot: string | null;
      placement: string;
      /** The moment of the scene. */
      t: number;
      /** The point of its path to which it comes there. */
      point: string | null;
      /** The how manieth of its path that is, from 1 on. */
      n: number | null;
      /** Whether nobody said when it comes to that point, and it only passes it then. */
      passes: boolean;
      /** When it leaves the point again, or when nobody sees it there any more. The same kind of moment as `at`. `null` when it does not stay there. */
      until: number | null;
    }[];
    /** How many of them there are, each counted once. */
    of: number;
  }[];
  /** What the camera of each shot does during that shot. `null` when none of them ever moves, and when a scene is seen alone, where cameras have rows like everything else. */
  cameras: {
    bars: [number, number][];
    marks: {
      /** The moment of the film, or of the scene when that is seen alone. */
      at: number;
      /** `null` when the scene is seen alone. */
      shot: string | null;
      placement: string;
      /** The moment of the scene. */
      t: number;
      /** The point of its path to which it comes there. */
      point: string | null;
      /** The how manieth of its path that is, from 1 on. */
      n: number | null;
      /** Whether nobody said when it comes to that point, and it only passes it then. */
      passes: boolean;
      /** When it leaves the point again, or when nobody sees it there any more. The same kind of moment as `at`. `null` when it does not stay there. */
      until: number | null;
    }[];
    of: number;
  } | null;
  /** The first of these rows is the how manieth of all, from 0 on. */
  first: number;
  /** How many rows there are, with those that are left out. */
  all: number;
  /** So many of them are not among these. */
  more: number;
  /** Of those that `find` names, the how manieth of all each one is, from 0 on. */
  found: {
    placement: string;
    at: number;
  }[];
  /** Which parts of the scene the film shows, when that is seen alone. */
  used: {
    shot: string;
    from: number;
    to: number;
  }[];
};

export type SceneEnds = {
  /** 0 when nothing happens in it. */
  t: number;
};

export type SceneRow = {
  id: string;
  order: string;
  name: string;
  number: string;
  location: string;
  /** `null` when the scene does not say, or only a newer version knows it. */
  sky: "day" | "hour" | "photo" | "color" | null;
  skyColor: Color | null;
  /** The photo that is its sky, or was. See `scene.setSkyPhoto`. */
  skyPhoto: {
    asset: string;
    name: string;
    turn: number;
    lux: number;
    shown: boolean;
    sun: boolean;
    /** What of it is taken for a sun. */
    finds: {
      glare: number;
      beside: number;
      brighter: number;
      part: number;
      size: number;
    };
  } | null;
  /** What a plain day is like in it. See `scene.setPlainDay`. */
  skyPlain: {
    lux: number;
    toward: [number, number, number];
    size: number;
    color: [number, number, number];
    around: number;
    aroundColor: [number, number, number];
    behind: [number, number, number];
  };
  /** With which exposure value its pictures are as bright as they should be, as somebody said. */
  exposure: number;
  /** Whether that follows the light of the sky instead. `scene.sky` says what it is then. */
  exposureAuto: boolean;
  daylight: number;
  /** Whether things throw shadows in the sun that it has as long as none stands there. */
  sunShadows: boolean;
};

export type Settings = {
  name: string;
  shotNumbers: string;
};

export type ShotRow = {
  id: string;
  order: string;
  film: string;
  number: string;
  kind: string;
  scene: string | null;
  camera: string | null;
  /** In flicks. */
  length: number;
  /** How fast its scene runs, or `null` when that changes. */
  rate: [number, number] | null;
  name: string;
  note: string;
  /** Whether it is left out of the film. It keeps its place. */
  off: boolean;
};

export type Sight = {
  p: Point;
  /** Turned as a camera is. */
  q: Turn;
  /** In millimeters. */
  lens: number;
  /** In millimeters. */
  sensor: [number, number];
  /** So many meters from left to right, when nothing gets smaller with the distance. */
  across: number | null;
  /** By how many stops it is brighter than its scene says. Nobody works that out where only places are asked for. */
  brighter: number | null;
  /** From the middle of the picture to its right edge. */
  right: Point;
  /** From the middle of the picture to its upper edge. */
  up: Point;
  /** Against the direction in which it looks. */
  back: Point;
};

export type SkyNow = {
  /** In seconds after midnight, by the clocks of the place. */
  time: number;
  date: string;
  haze: number;
  clouds: number;
  /** Where the sun stands: how many degrees around from north to the east, and how high. `null` when the sky does not depend on the hour. */
  sun: [number, number] | null;
  /** Whether that is because a sun stands in the scene, which says itself where it is. */
  own: boolean;
  /** With which exposure value the scene is as bright as it should be then. */
  ev: number;
  /** The photo that it is instead, when it is one. */
  photo: {
    /** In points, and 0 until the file is read. */
    width: number;
    height: number;
    state: "ready" | "waiting" | "wrong";
    /** Where the sun stands in it: how many degrees to the right of ahead, and how high. `null` when none was found. */
    sun: [number, number] | null;
    /** Why it cannot be used. */
    why?: string;
  } | null;
  /** The moments of the scene for which something is said, and what. */
  keys: {
    t: number;
    time: number | null;
    haze: number | null;
    clouds: number | null;
  }[];
};

export type Sleeping = {
  all: {
    /** The id of the record, or that with `/motion`. */
    of: string;
    /** The way to the field. It is empty when it is the whole record. */
    path: (string | number)[];
    /** The name of the field or of the record. */
    name: string;
    /** The film that it is in. */
    film: string | null;
  }[];
};

export type SnapAnswer = {
  /** Where the first of them is then, in the world. */
  p: Point;
  /** What it met, at most once in every direction. */
  met: {
    placement: string;
    /** Whether the middles of both met there, and not two of their sides. */
    middle: boolean;
    /** A line along which both are as far, from the middle of the other one to the middle of this. */
    from: Point;
    to: Point;
  }[];
};

export type StepAnswer = {
  /** As seen from what it goes along with. `motion.drawPath` goes there with this. */
  p: Point;
  /** The same in the world. */
  at: Point;
  /** What it stands on. */
  on: string | null;
  /** How far that is from where it comes from, straight. */
  meters: number;
  /** How long it takes when it goes as fast as it usually does. */
  time: number;
};

export type Stepped = {
  /** From when to when in the scene, or `null` for always. */
  range: [number, number] | null;
  /** How many frames it stays the same. */
  every: number;
  /** How many frames a second has, as a fraction. */
  fps: [number, number];
};

export type Steps = {
  /** The number of the last step that is done, or 0. Those after it were taken back. */
  at: number;
  /** Whether there are older ones. */
  more: boolean;
  steps: {
    step: number;
    name: string;
    by: string;
    /** In milliseconds since 1970. */
    when?: number;
    done: boolean;
    /** The ids of what it changed, at most 8. */
    records: string[];
    /** The step that this one took back alone. */
    takes?: number;
    /** Who last took it back or did it again. */
    turned?: {
      name: string;
      by: string;
      when?: number;
    };
  }[];
};

export type SurfaceValue = {
  /** As OpenPBR Surface 1.1 calls it. */
  name: string;
  /** `switch` is 1 or 0, `factor` three numbers and `direction` a way in space. */
  kind: "number" | "color" | "factor" | "switch" | "direction";
  /** The unit, or nothing. */
  unit: string;
  /** The usual value, or `null` when it comes from the shape. */
  default: unknown | null;
  /** The least it can be. */
  min?: number;
  /** The most it can be. */
  max?: number;
  /** As it is written, or the usual one. */
  value: unknown | null;
  /** Whether it is written. */
  set: boolean;
  /** Whether it is seen in pictures yet. */
  drawn: boolean;
  /** Why `value` is not one of this kind: it changes with time or is calculated, or it cannot be read. The usual one is drawn then. */
  why?: "changes" | "badValue";
  /** Whether a picture can say it. */
  picture: boolean;
  /** The picture that says it instead, with what is written about it. */
  map?: ValuePicture;
};

export type SurfaceValues = {
  all: SurfaceValue[];
};

export type TimeEffects = {
  /** How many shots get longer or shorter, or begin at another moment of the scene. */
  shots: number;
  /** How many frames longer all films are together, or shorter when that is below 0. */
  frames: number;
  /** The shots of which nothing would be left. */
  gone: string[];
};

export type TimeRead = {
  /** The moment at which `frame` begins, or exactly what was typed when it is not one of the film. A start has neither. */
  t?: number;
  /** The frame nearest to what was typed, from 0. */
  frame?: number;
  /** It as a timecode. */
  text: string;
  /** Only when drop frame leaves out what was typed. Then it is the first one of its minute. */
  fixed?: boolean;
};

export type Turn = [number, number, number, number];

export type Turning = {
  /** Where it is in the world: around that it turns. */
  p: Point;
  /** Where the axes for x, y and z point in the world. Each one turns it by its own angle. */
  axes: [Point, Point, Point];
  /** Those three angles, in degrees. */
  e: Point;
  /** The outermost axis first. */
  order: string;
  /** Why turning it by hand does not show, because it looks somewhere. `null` when it does. */
  why: string | null;
};

export type ValueHandle = {
  t: number;
  v: unknown;
};

export type ValueKey = {
  /** The moment of the scene. */
  t: number;
  /** The same in its own time, which is how it is written. */
  own: number;
  v: unknown;
  /** How it goes on to the next one: `auto`, `line`, `step` or `free`. */
  shape: string;
  /** Where the handles are, counted from here. */
  in: ValueHandle | null;
  out: ValueHandle | null;
};

export type ValueOverTime = {
  /** The way to it, as the commands about keys take it. */
  field: string;
  kind: "number" | "numbers" | "color" | "switch";
  unit: string;
  value: unknown;
  from: From;
  /** `null` when it does not change with time. */
  keys: ValueKey[] | null;
  /** What it is when its keys go away now, or `null` when it has none. */
  off: unknown;
  /** Whether any layer that is on has keys for it. */
  keyed: boolean;
  /** Why this is not what is seen, or not all of it. */
  say: string | null;
  /** What the keys of the layer that is meant say by themselves, or `null` without any. */
  its: unknown;
  /** The layer that covers these keys, so that nothing of them is seen. */
  coveredBy: string | null;
};

export type ValuePicture = {
  /** What is written about it. What is missing is as usual. */
  is: unknown;
  /** What its numbers are taken for. Empty until the file is read. */
  uses: string;
  /** Whether nothing in the file says that. */
  guessed: boolean;
  /** In points, and 0 until the file is read. */
  width: number;
  height: number;
  state: "ready" | "waiting" | "wrong";
  /** Why it is not drawn, or not as it is written. */
  why?: string;
};

export type ValuesOverTime = {
  all: ValueOverTime[];
};

export type Views = {
  /** How often pictures were shown. Every view that was drawn for the last time has it too. */
  stamp: number;
  /** How often a moment of the project was worked out for that, however many views there are. */
  evaluated: number;
  /** The shapes on the graphics card. All views share them. */
  shapes: {
    count: number;
    bytes: number;
  };
  /** How many bytes everything has on the graphics card. */
  card: {
    /** The points of shapes. */
    shapes: number;
    /** The pictures on surfaces. Each is only as fine as it is needed. */
    pictures: number;
    /** The pictures that lights see. */
    shadows: number;
    /** What the views and other pictures are drawn into, and what they are drawn with. */
    views: number;
    /** So much there can be in all. Pictures get coarser when that is not enough. */
    limit: number;
  };
  /** The views whose place on screen is gone since this was said last. */
  gone: string[];
  views: {
    id: string;
    /** How many points it has. */
    size: [number, number];
    /** The `stamp` of its last picture, or 0. */
    stamp: number;
    /** How often it was drawn. */
    drawn: number;
    /** What it took to draw it for the last time. */
    cost: {
      /** How many bytes went to the graphics card. */
      uploaded: number;
      /** How often something was drawn, however many times it stands there. */
      draws: number;
      triangles: number;
      /** How many things may move, and how many stand still in the whole scene. */
      moving: number;
      still: number;
      /** How many of both are not in the picture, so that they were not drawn. */
      unseen: number;
      /** How many of those in the picture are hidden behind others, so that they were not drawn either. Nobody looks for them when there are few triangles. The card tells it a little later, and until then it is that of an earlier picture. */
      hidden: number;
      /** How many of the pictures that lights see were drawn anew with what stands still. */
      shadows: number;
    };
    /** Why it does not show what was wanted, or `null`. */
    say: string | null;
    /** What is written and drawn over it when it shows a plan. */
    plan: OverPlan | null;
  }[];
  /** How many surfaces are drawn in a simple way because their shaders are not ready. The same picture is another one a little later. */
  waiting: number;
  /** How many more pictures of the same moment make those better that are on screen. */
  better: number;
  /** The shaders of surfaces that cannot be used. What has them is grey squares. */
  wrong: {
    /** What the shader is called. */
    name: string;
    /** The line in its text, from 1. */
    line: number;
    why: string;
  }[];
  /** How many pictures on surfaces are not ready. Until then their surfaces are drawn without. */
  pictures: number;
  /** Those that cannot be used, and why. Colors of them are grey squares. */
  badPictures: {
    name: string;
    why: string;
  }[];
};

export type Where = {
  /** In meters. */
  p: Point;
  /** Where the middle of what is seen of it is. That is also `p` when nothing is seen of it. */
  middle: Point;
  /** How high that reaches. */
  top: number;
  /** A direction of length 1. */
  facing: Point;
  /** In meters per second. */
  speed: number;
  /** What it goes along with. A place in that is at `p` and as many times each of its `axes` in the world. */
  in: Frame | null;
};

export type WorldNow = {
  /** All of it, as `sky.setWorld` takes it. */
  world: unknown;
  /** Its suns, the first one first, as they are at this moment. There are none here as long as the sky does not depend on the hour. */
  suns: {
    /** The name of the sun. */
    sun: string;
    /** How many degrees around from north to the east it is, and how high. */
    at: [number, number];
    /** How much of its light comes onto a level floor, in lux. */
    lux: number;
    /** When it comes up next, and when it goes down, in seconds after midnight of the date. `null` when it does not within one round. */
    rises: number | null;
    /** See `rises`. */
    sets: number | null;
    /** What of it can be another one at a moment, as it is now. */
    power: number;
    temperature: number;
    size: number;
    high: number;
    around: number;
    /** The moments of the scene for which something is said, and what. */
    keys: {
      t: number;
      power: number | null;
      temperature: number | null;
      size: number | null;
      high: number | null;
      around: number | null;
    }[];
  }[];
};
