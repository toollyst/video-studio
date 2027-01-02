// Made by cargo xtask api from what kino_commands says. Do not change it here.

import type { Name } from "./types.ts";

/** What everything is for, and each of its arguments. */
export const HELP: Record<Name, { help: string; args: Readonly<Record<string, string>> }> = {
  "all.choose": {
    help: "Chooses something from the list of everything that can be done.",
    args: {
      name: "Its name.",
    },
  },
  "all.do": {
    help: "Does what is chosen in that list.",
    args: {},
  },
  "all.show": {
    help: "Shows this list of everything that can be done, or hides it.",
    args: {},
  },
  "all.type": {
    help: "Writes the arguments for what is chosen in that list.",
    args: {
      text: "As JSON.",
    },
  },
  "amount.read": {
    help: "How much somebody means who types an amount: `3.2+0.5`, `50cm`, `(1+2)/4`, `50km/h`. `+12` is 12 more than now, and `-5` is 5 below 0.",
    args: {
      text: "What was typed.",
      as: "What it is of. The answer is in metres, degrees, millimetres of a lens, kelvins, metres in a second, or seconds. Without a unit it is in the same, but a speed in km/h.",
      now: "How much it is now, in the unit of the answer. `+` goes on from there.",
      film: "The film whose frames are counted in `12f`.",
    },
  },
  "audio.addClip": {
    help: "Lets a sound begin at a moment of the film, or so long after a shot begins. Then it goes along with that.",
    args: {
      id: "The new sound.",
      film: "The film.",
      track: "The track that it is on.",
      asset: "The hash of its file.",
      name: "What it is called.",
      kind: "What kind of sound it is.",
      shot: "The shot that it goes along with. Without one it stays where it is in the film.",
      at: "The moment of the film, or how long after the first picture of the shot.",
      from: "Where in the file it begins.",
      len: "How long it is. Without this up to the end of the file.",
      gain: "How much louder it is than in the file, in dB. -6 is about half.",
    },
  },
  "audio.addTrack": {
    help: "Adds a track for sounds under the others. The bus that it goes into is made when there is none yet, and so is the one into which all of them go.",
    args: {
      id: "The new track.",
      film: "The film.",
      name: "What it is called.",
      bus: "Which sounds it is for. All of one kind can be made louder together.",
      newBus: "The bus, if it has to be made.",
      newMaster: "And the one of the whole film.",
    },
  },
  "audio.deleteClip": {
    help: "Takes a sound out of the film. Its file stays in the project.",
    args: {
      clip: "The sound.",
    },
  },
  "audio.deleteTrack": {
    help: "Deletes a track with all of its sounds.",
    args: {
      film: "The film.",
      track: "The track.",
    },
  },
  "audio.setClip": {
    help: "Changes a sound. Only what is given changes.",
    args: {
      clip: "The sound.",
      track: "The track that it is on from now on.",
      name: "What it is called from now on.",
      to: "What it goes along with from now on: only the film, a shot, a moment of a scene or a marker. It begins when it did. With a scene it is heard whenever that moment is seen.",
      of: "Which shot, scene or marker that is. Without it the shot, or the scene, that is seen when it begins.",
      t: "The moment of the film at which it begins from now on.",
      at: "Instead of `t` the moment of the film, or how long after the beginning of what it goes along with.",
      gain: "How much louder it is than in the file, in dB. -6 is about half.",
      fadeIn: "How long it takes until all of it is there.",
      fadeOut: "How long it takes to go away before its end.",
      onShotEnd: "What happens at the end of the shot that it goes along with, or when the film goes on to another scene: it goes on, it ends there too, or it ends with the next shot.",
    },
  },
  "audio.setTrack": {
    help: "Changes a track. Only what is given changes.",
    args: {
      film: "The film.",
      track: "The track.",
      name: "What it is called from now on.",
      on: "Whether it is heard.",
      solo: "Whether only this one is heard while somebody works, and others like it. A file always gets all of them.",
      locked: "Whether its sounds stay as they are.",
      bus: "Which sounds it is for.",
      newBus: "The bus, if it has to be made.",
      newMaster: "And the one of the whole film.",
    },
  },
  "audio.trimClip": {
    help: "Lets a sound begin or end elsewhere in its file. What is heard of it stays where it is, and at least a millisecond has to be left.",
    args: {
      clip: "The sound.",
      start: "How much goes away at its beginning. Below 0 that comes back, as far as there is any.",
      len: "How long it is then.",
    },
  },
  "batch": {
    help: "Does several commands as one step. Each sees what those before it did, and when one of them cannot be done, none is.",
    args: {
      name: "What the step is called.",
      commands: "The commands.",
    },
  },
  "calc.run": {
    help: "Calculates what takes long, like water or cloth.",
    args: {},
  },
  "camera.addSpan": {
    help: "Lets a level under a camera do something else from a moment on. What it did before goes on until this has come in.",
    args: {
      placement: "The camera.",
      level: "As for `camera.setRig`.",
      kind: "What it does: the first of the level without it, and `look` with a `target`.",
      t: "The moment of the scene at which it begins.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      len: "How long it goes on. Without it there is no end, or no beginning where its own time runs back, and only a later one covers it.",
      blend: "How long it takes to change over. Without it as long as the one before still goes on, or as long as is usual (`rig/blend`) when that has no end.",
      values: "As for `camera.setRig`.",
      p: "As for `camera.setRig`.",
      target: "What a `look` looks at.",
      seed: "Another number is another hand.",
      into: "As for `camera.setRig`.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "camera.aim": {
    help: "Puts and turns a camera so that it sees this from there at a moment, whatever carries it. When it moves, its path and its angles get a point at this moment: those that are there already stay, and after the last one it goes on looking the way it looks here.",
    args: {
      camera: "The camera in the scene.",
      p: "The place in the world from which it sees then, in meters. Without it, it stays there.",
      q: "How it is turned in the world then. With `[0,0,0,1]` it looks along -z.",
      lens: "How long its lens is, in mm. It is the same at all times, unless keys say it. With `p` too, when the camera has a path, it is this long only at this moment, as it is only there then: so what it looks at stays as large while everything behind it changes.",
      byHand: "Whether one that looks where its path goes, or at something else, is turned by hand from now on. It begins as it is turned at this moment.",
      t: "The moment of the scene. Needed when it moves or is turned over time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
      point: "Needed when it goes to another place and there is no point at this moment yet.",
      start: "Needed when the path begins earlier with this.",
    },
  },
  "camera.createFromView": {
    help: "Makes a camera that sees what is seen now, and puts it there.",
    args: {
      id: "The camera in the scene.",
      newEntity: "The camera itself.",
      scene: "The scene it is put into.",
      name: "What it is called.",
      view: "From where one looks.",
    },
  },
  "camera.decide": {
    help: "Says which shots change, when something is about a camera that several are taken with.",
    args: {
      shots: "Only the one on screen, which gets a camera of its own for it, or all of them. For all it counts until another shot is on screen. `none` leaves it as it is.",
    },
  },
  "camera.deleteFocus": {
    help: "Takes away on what a camera is sharp. Without `span` all is sharp again.",
    args: {
      camera: "The camera in the scene.",
      span: "Which part, from 0. The one before goes on then.",
      into: "As for `camera.setFocus`.",
    },
  },
  "camera.deleteSpan": {
    help: "Takes a part of a level under a camera away.",
    args: {
      placement: "The camera.",
      level: "As for `camera.setRig`.",
      span: "Which part of the level, from 0.",
      into: "As for `camera.setRig`.",
    },
  },
  "camera.explain": {
    help: "What each level under a camera does at a moment: of a camera at `t`, or of the one that a film shows at `T`.",
    args: {
      placement: "The camera.",
      t: "The moment of the scene.",
      film: "Or the film.",
      T: "The moment of the film.",
      into: "The layer that is meant. When it is not there, the one that counts.",
    },
  },
  "camera.exposure": {
    help: "What a camera is set to at a moment, with the filter that it has then, and which exposure value that is.",
    args: {
      camera: "The camera in a scene.",
      t: "The moment of the scene.",
      shot: "The shot that films it. Its film says how long a frame is. Without it the first film.",
    },
  },
  "camera.focus": {
    help: "On what a camera is sharp at a moment, and from where to where that is.",
    args: {
      camera: "The camera in a scene.",
      t: "The moment of the scene.",
      shot: "The shot that films it, because something can be different there alone.",
      between: "Two distances in meters that are both to be sharp: the answer says how, in `both`.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand and says it.",
    },
  },
  "camera.follow": {
    help: "Lets something go where something else goes, or stay in the world from a moment on. Only what is said changes. Without a side, a distance and an offset it is where it was at that moment, and goes along from there.",
    args: {
      placement: "What follows: a camera, or anything else.",
      kind: "`follow`, which it is without this, `world` to follow nothing from here on, and `off` to take away what it follows there.",
      target: "What it follows. Needed for the first time.",
      part: "Which part of that. So far it follows the whole of it.",
      side: "On which side of that it is, as seen from there. An empty one does not turn with it.",
      distance: "How far away on that side, in meters.",
      offset: "How much further it is, in meters: to the right, up and back with a side, and along the axes it stands in without one.",
      soft: "Over how many seconds it comes after that, or before.",
      when: "A little too late, exactly there, or ahead of it.",
      limit: "How many meters it can be too late at most. `null` is a tenth of how far it is away.",
      fromHere: "`true` lets it do so from the moment on, and leaves what is before that as it is. While its own time holds still, that is as soon as it goes on.",
      span: "Or which of those that begin at a moment is changed, from 0. Without both what it always follows.",
      t: "The moment of the scene at which it stays where it is. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      blend: "How long it takes to change over to it.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "camera.forkForShot": {
    help: "Gives a shot a camera of its own, which is where the old one is and moves as it does. The other shots keep the old one, and so does what goes along with it. Nothing happens when no other shot is taken with it.",
    args: {
      shot: "The shot.",
      seed: "All ids of what is new come from this.",
    },
  },
  "camera.lens": {
    help: "How much a lens sees with this sensor in a picture of this ratio, or which lens sees just so much. The picture is the largest one with that ratio out of the middle of the sensor.",
    args: {
      sensor: "How wide and how high it is, in mm.",
      aspect: "The width of the picture divided by its height.",
      lens: "How long the lens is, in mm.",
      angle: "Instead of `lens` how much is to be seen, in degrees.",
      side: "Of what that is the angle: from left to right when nothing is said, from top to bottom, or from corner to corner.",
    },
  },
  "camera.setExposure": {
    help: "Changes what a camera is set to, as on a real one. Only what is given changes. As long as it is to `keep` how bright its scene says it is, none of the first three makes the picture brighter or darker: a filter in front takes as much light as it has to.",
    args: {
      camera: "The camera in the scene.",
      aperture: "The f-number: how long the lens is, divided by how wide it is open.",
      shutter: "How long light comes in, in degrees of a turn that takes as long as a frame: 180 is half of it.",
      iso: "How little light the sensor needs. Twice of it is twice as bright.",
      filter: "How many times the filter halves the light. Whoever says it decides how bright the picture is, so nothing is kept any more.",
      brighter: "So many stops brighter than all of that says. Below 0 it is darker.",
      motionBlur: "Over how much of its way what moves is spread while the shutter is open: 1 is all of it, as on a real camera, and 0 nothing. On screen that is the thing itself, along a straight way. Its shadow, what is behind it, a shape that becomes another one and a quick turn are right in a file of which every frame is made of many pictures (`export.how`).",
      opens: "When the shutter opens, in parts of the time that it is open: with -0.5 half of it is before the moment of the picture, with 0 all of it after that and with -1 before.",
      keep: "Whether it is always as bright as its scene says. Without that it keeps the filter that it has at this moment.",
      t: "The moment of the scene. Needed when a value has keys.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "camera.setFocus": {
    help: "Says on what a camera is sharp, from a moment on or always. What is nearer and what is farther away is blurred then as its lens and its aperture do that. As long as nobody says it, all is sharp.",
    args: {
      camera: "The camera in the scene.",
      target: "What it is sharp on, wherever that goes.",
      p: "At which point of the target, in its own axes, as `view.pick` says it. Without it on where it stands.",
      distance: "Instead of a target how far away, in meters along the way that the camera looks.",
      t: "The moment of the scene from which on it is so. Without one it is always so, as long as nothing else is said.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      blend: "How long it takes to go over from what was sharp before. Without it as long as is usual (`focus/blend`).",
      span: "Which part is changed, from 0, as `camera.focus` counts them. Without it the one that begins at this moment, or a new one.",
      into: "The layer that says so. Without it the uppermost that was made by hand and says it.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "camera.setRig": {
    help: "Says what one level under a camera does, or turns that level on and off. Only what is said changes. A level with nothing yet gets a part that is always so.",
    args: {
      placement: "The camera.",
      level: "`base` is a dolly, `arm` a crane, `head` a tripod head, `hand` the hand that holds it, and `fix` puts the picture right at the end.",
      on: "Whether the level does anything.",
      span: "Which part of the level, from 0. Not needed when there is only one.",
      kind: "What the part does: `path` or `stay` for the base, `arm`, `look` or `turn` for the head, `shake`, and `add` for the last one. What did not shake before does it as is usual, where nothing else is said.",
      t: "The moment of the scene at which it begins.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      own: "Instead of both the moment of its own time at which it begins on screen. That is where `camera.explain` says that it begins, or 705600 before its end when that time runs back.",
      len: "How long it goes on. Without it as long as before, and what had no end still has none.",
      always: "`true` takes its end away, and without `t` also its beginning.",
      blend: "How long it takes to change over to it, and away from it.",
      values: "Its numbers by their names, in meters and degrees: `length raise swing` of an arm, `pan tilt roll` of a head and at the end, `size roll speed` of a hand. `null` takes one away.",
      p: "Where it stays, or how much further it goes at the end, in meters. What begins to stay without this does so where the dolly is when the part begins.",
      now: "The moment of the scene at which the dolly is where it stays, for a part that is always so and says no `p`.",
      nowT: "Instead of `now` the moment of the film, as the shot on screen shows it.",
      target: "What a `look` looks at.",
      seed: "Another number is another hand.",
      into: "The layer that says so. Without it the uppermost that has a rig, or was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "camera.setShake": {
    help: "Lets a camera shake as if a hand held it. Only what is said changes. It is as large in the picture with every lens.",
    args: {
      placement: "The camera.",
      size: "How far the picture goes from side to side, as a part of its width. At first what is usual (`shake/size`).",
      roll: "How far it leans from side to side, in degrees. At first what is usual (`shake/roll`).",
      speed: "How many times as fast.",
      waves: "How it goes: how fast each of the movements in it is, as how many random numbers there are in a second, and how much of it that is beside the others. A truck on a bad road has more of the fast ones. `[]` is a hand again.",
      seed: "Another number is another hand.",
      span: "Which part of the level `hand`, from 0. Without it the first that shakes.",
      into: "As for `camera.setRig`.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "clock.hold": {
    help: "Lets something hold still as it is at a moment. Then it goes on from there, so all that it does later comes later. Where it holds still already, it does so for longer.",
    args: {
      placement: "What holds still.",
      t: "The moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      len: "For how long, in the time of the scene.",
    },
  },
  "clock.of": {
    help: "How time goes for one thing alone, and which moment of its own it is for that.",
    args: {
      placement: "Whose time it is.",
      t: "The moment of the scene.",
    },
  },
  "clock.set": {
    help: "Says how time goes for one thing alone. Only what is said changes, and that as a whole.",
    args: {
      placement: "Whose time it is.",
      shift: "The moment of the scene at which its own time is 0. More lets it come later.",
      rate: "How fast its time goes: `[1,2]` is half as fast, less than 0 runs back, and 0 stands still.",
      hold: "When it holds still. An empty list takes all of that away.",
      step: "When it moves only every so many frames. An empty list lets it move in each.",
    },
  },
  "color.convert": {
    help: "The same color in another space, and what it looks like on a page.",
    args: {
      color: "The color as it is written.",
      to: "The other space.",
      surface: "Whether something is made of it. Then it is never brighter than white.",
    },
  },
  "data.create": {
    help: "Makes a record for data that is too big for a text, such as the points of a model. Its pieces are files, and they are there before.",
    args: {
      id: "The new data.",
      name: "What it is called.",
      mime: "What sort of data it is.",
      item: "So many bytes are never torn apart, like the 12 of a point.",
      word: "After so many bytes comes something of the same kind. At most 255.",
      parts: "The pieces, which are all of it one after another.",
    },
  },
  "data.delete": {
    help: "Takes the record away. Its pieces stay, so that this can be taken back.",
    args: {
      data: "The data.",
    },
  },
  "data.swap": {
    help: "Puts other pieces in the places of some, one after another. Whatever is done at once, like one stroke, is one step.",
    args: {
      data: "The data.",
      swaps: "What is at an index now and what will be there. Only at the end there can be nothing.",
    },
  },
  "defaults.delete": {
    help: "Takes a default away, such as one more set. What is needed stays.",
    args: {
      path: "Where: the names from the outside to the inside.",
    },
  },
  "defaults.download": {
    help: "Gives the defaults away as the files that `kino --defaults` takes.",
    args: {},
  },
  "defaults.list": {
    help: "Says all of that.",
    args: {},
  },
  "defaults.open": {
    help: "Lets somebody choose such files, one or more, and takes them.",
    args: {},
  },
  "defaults.reset": {
    help: "Makes a default, or all of them, as the app has it.",
    args: {
      path: "Where. Without it, all of them.",
    },
  },
  "defaults.set": {
    help: "Puts another value there, or something more into a group like `quality/sets`. What was made before stays as it is.",
    args: {
      path: "Where: the names from the outside to the inside.",
      value: "What is there from now on.",
    },
  },
  "defaults.show": {
    help: "Shows what is done where nobody says anything, and which numbers stand behind a name, or hides it.",
    args: {},
  },
  "drag.begin": {
    help: "Begins to drag. Until it ends, the project only looks changed.",
    args: {
      name: "The command it will be in the end.",
    },
  },
  "drag.cancel": {
    help: "Ends it as if nothing had been.",
    args: {},
  },
  "drag.commit": {
    help: "Runs the command as it was last, as one step.",
    args: {},
  },
  "drag.update": {
    help: "Says how it is now. Only the last time counts.",
    args: {
      args: "All arguments of the command.",
    },
  },
  "engine.card": {
    help: "The graphics card, and how big a picture it can make.",
    args: {},
  },
  "engine.passes": {
    help: "The parts that the big picture was made of when somebody asked for this before, one after another. Whoever asks lets the next picture be measured.",
    args: {},
  },
  "engine.restart": {
    help: "Starts the engine again after it stopped, with everything that was done.",
    args: {},
  },
  "engine.views": {
    help: "The pictures that are on screen now, and which moment each of them shows.",
    args: {},
  },
  "entity.attach": {
    help: "Puts something into an entity: a shape, a light, a camera or a point. An entity can have as many as somebody wants, and wherever it goes all of them go along. A camera or a light looks where the front of the entity is, unless this says something else.",
    args: {
      entity: "The entity.",
      kind: "What sort of thing it is.",
      body: "What it is made of, as in `entity.create`.",
      part: "What it is called in there, in letters, digits, `-` and `_`. Without it `main` when that is free, and otherwise what it is.",
      name: "What it is called for people.",
      p: "Where it is in the entity, or in its `parent`, in meters.",
      q: "How it is turned there.",
      e: "The same in degrees around x, y and z. This is kept as it is given.",
      order: "In which order these turn it, the outermost axis first. Without it as before, or YXZ.",
      s: "How many times as large it is there.",
      parent: "The part that it goes along with.",
      material: "The name of the material that a shape looks like. Without it the first shape looks like `main`, and every other one has its own, with the name of the part.",
    },
  },
  "entity.bodies": {
    help: "Everything that `entity.attach` can put into an entity, each with all its values as they are when nobody says more, and which of them keys can change.",
    args: {},
  },
  "entity.create": {
    help: "Makes something that can be put into scenes.",
    args: {
      id: "The new entity.",
      name: "What it is called.",
      kind: "What it is from the start, as its part `main`. Without it the entity is empty, and `entity.attach` puts into it what somebody wants.",
      body: "What that is made of, with its measures in meters. A shape needs one. `origin` says what of it is where it is put: its `middle`, or the `floor` that it stands on, which is what a cylinder, a cone, a capsule, stairs and a ramp do unless this says something else. The `length` of a capsule is the straight part between its two round ends. A point is only seen while a film is made, and is in no picture. A light is a `sun` of so many lux, a `point` that shines all around, or a `spot` with a `cone` of so many degrees, of which the part `soft` gets darker towards the edge. The `power` of those two is in lumens, or with `\"unit\":\"candela\"` how bright their middle is. Each can have a `temperature` in kelvins and the `color` of something in front of it, and without `shadows` its light goes through everything. A group has a `scene`, and is all that stands in there.",
      category: "Where it is found in the library. Without one, what its kind says.",
    },
  },
  "entity.delete": {
    help: "Takes an entity out of the project, everywhere it stands and with all its motions. What looked at it goes on looking where it was last. What went along with it goes by itself, from where that is. A shot that it filmed has no camera then.",
    args: {
      entity: "What goes away.",
      t: "The moment of its scenes at which nothing else moves by this. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it. In all other scenes it is the beginning.",
    },
  },
  "entity.detach": {
    help: "Takes something out of an entity. What goes along with it stays where it is. Keys that changed it stay as well, and count again when something with its name is put there.",
    args: {
      entity: "The entity.",
      part: "The name of the part.",
    },
  },
  "entity.duplicate": {
    help: "Makes another entity that is the same, right after it in the library. From then on neither changes with the other one. One that is made of others gets a scene of its own in which they stand, and only these others are the same entities in both. It stands nowhere yet.",
    args: {
      id: "The new entity.",
      entity: "The one that it becomes the same as.",
      name: "What the new one is called. Without it as the old one, with the next number.",
    },
  },
  "entity.groupFrom": {
    help: "Makes one entity of these, with all that goes along with them. They stand in a scene of its own from then on, and the entity stands where they stood, so that nothing looks different. It can be put anywhere and as often as one likes, and what is changed in that scene changes everywhere. It stands on the ground in the middle of them.",
    args: {
      id: "The new entity.",
      placements: "What becomes one, all in one scene.",
      name: "What it is called.",
      inside: "The new scene in which they stand from now on.",
      placement: "What stands where they stood.",
      p: "Where that stands in the world, in meters. Without it where the ground is in the middle of them.",
      t: "The moment of the scene at which they stand as they did. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "entity.mesh": {
    help: "What the shape of an entity is made of: how many points, faces and more there are, and how large it is before its scale.",
    args: {
      entity: "The entity.",
      part: "Which part of it. Without one its first shape.",
    },
  },
  "entity.rename": {
    help: "Gives an entity another name.",
    args: {
      entity: "The entity.",
      name: "What it is called from now on.",
    },
  },
  "entity.resetMaterial": {
    help: "Takes out what is written about the surface of an entity. It is grey plastic then.",
    args: {
      entity: "The entity.",
      slot: "The name of the material, as its shapes say it. Without one `main`.",
    },
  },
  "entity.setBody": {
    help: "Changes what a part of an entity is made of. Only what is given changes. A new shape starts with its usual size, and stands where the old one did. A size that changes with time goes on doing that.",
    args: {
      entity: "The entity.",
      part: "Which part of it. Without one `main`, or the only one that it has.",
      body: "The part of its body that changes.",
    },
  },
  "entity.setCategory": {
    help: "Says what an entity is for whoever makes the film. It is found under that in the library.",
    args: {
      entity: "The entity.",
      category: "What it counts as from now on.",
    },
  },
  "entity.setCruise": {
    help: "Says how fast an entity usually goes. Ways that are drawn with `motion.drawPath` from now on take as long as that says, and those that are there stay as they are.",
    args: {
      entity: "The entity.",
      speed: "In meters per second, more than 0. Without it as fast as its category: 1.4 for people, 13.9 for vehicles, and 1 for all others.",
    },
  },
  "entity.setMaterial": {
    help: "Changes how the surface of an entity looks. Only what is given changes. The names are those of OpenPBR Surface 1.1.",
    args: {
      entity: "The entity.",
      slot: "The name of the material, as its shapes say it. Without one `main`.",
      values: "What changes. `material.values` has all names, and how far each number can go.",
      maps: "The pictures that values come from instead, by the same names. `picture.add` says what the `asset` of a file is. `null` takes one out.",
    },
  },
  "entity.setPart": {
    help: "Changes where a part of an entity is and what it is called. Only what is given changes. What it is made of changes with `entity.setBody`.",
    args: {
      entity: "The entity.",
      part: "The name of the part. Without one `main`, or the only one that it has.",
      name: "What it is called for people.",
      p: "Where it is in the entity, or in its `parent`, in meters.",
      q: "How it is turned there.",
      e: "The same in degrees around x, y and z. This is kept as it is given.",
      order: "In which order these turn it, the outermost axis first. Without it as before, or YXZ.",
      s: "How many times as large it is there.",
      on: "Whether it is there at all, with all that goes along with it.",
      parent: "The part that it goes along with, or `null` for none. It stays where its numbers say.",
      material: "The name of the material that a shape looks like.",
    },
  },
  "entity.setSourceInfo": {
    help: "Writes down where an entity came from. Only what is given changes, and an empty text takes out what was there.",
    args: {
      entity: "The entity.",
      by: "Who made it.",
      license: "What it may be used for: a name of SPDX such as `CC-BY-4.0`, or any other text.",
      url: "The address where it was found.",
      date: "When it was received, such as `2026-12-23`.",
      made: "Whether people made it, a model, or both.",
    },
  },
  "export.how": {
    help: "Chooses how large the file of a video becomes, which codec it has, and how much is done for every picture. What is left out stays as it is.",
    args: {
      quality: "How large the file becomes, by a name that the defaults have for that, such as `small`.",
      bits: "How many bits each point of a picture gets, more than 0. Then it is called `own`.",
      noise: "So many times as much noise is in an AAC as nobody hears, more than 0.",
      codec: "The codec, or `any` for the first one that works here: H.264 opens in most places.",
      sound: "What its sound is: AAC, which every program knows, or FLAC, of which nothing is lost.",
      look: "How good its pictures are, by a name that the defaults have for that. All that follows is what such a name stands for, and with another number it is called `own`.",
      samples: "How often the edges in every point of its pictures are looked at, 1 or 4.",
      ways: "Along how many lines every point looks for what makes a corner dark, from 0 to 16.",
      within: "How far they go at most, as a part of the height of the picture, from 0.01 to 1.",
      shadows: "How many points a sun has for its shadows for each of the picture, from 0.25 to 4. The shadows of a lamp are no finer than those of a sun would be.",
      soft: "How wide the soft edge of a shadow of a sun can get, in such points, from 2 to 64.",
      lamps: "How many points a lamp can have for its shadows on every side, from 64 to 8192.",
      faint: "How bright a white surface still is where the light of a lamp ends that has no end of its own. White is 1, and it goes from 0.00001 to 0.1.",
      blur: "At how many places every point looks for what is out of focus over it, from 0 to 256. With 0 all is sharp.",
      widest: "Half of the largest circle that a point gets then, as a part of the height of the picture, from 0.001 to 0.5. What is even more out of focus stays like that.",
      streaks: "At how many places every point looks for what moves over it while the shutter is open, from 0 to 256. With 0 nothing is spread.",
      longest: "How far something is spread at most, as a part of the height of the picture, from 0.001 to 0.5.",
      pictures: "Of so many pictures every frame is the mean, from 1 to 1024. Each shows another part of the time in which the shutter is open, so what moves is blurred as it is by a camera, whatever stands behind it. It takes so many times as long.",
    },
  },
  "export.look": {
    help: "Makes one frame of the film as a file would have it, to look at it on the page.",
    args: {
      T: "The moment of the film. Without it, the frame on screen.",
      short: "As big as the film, or how many points the shorter side has. Without it, as chosen.",
      look: "How good its pictures are, by a name that the defaults have for that. Without it, as chosen.",
    },
  },
  "export.measure": {
    help: "Makes some frames from all over the film, or of a part of it, and says how long all of them would take. It leaves no file.",
    args: {
      as: "A video, or a zip with a PNG for every frame. Without it, a video.",
      short: "As big as the film, or how many points the shorter side has. Without it, as chosen.",
      look: "How good its pictures are, by a name that the defaults have for that. Without it, as chosen.",
      shots: "Only these shots.",
      from: "Nothing of the film before this moment.",
      to: "The last moment. Without these three, as chosen.",
    },
  },
  "export.open": {
    help: "Shows how a film becomes a file, or hides it.",
    args: {},
  },
  "export.part": {
    help: "Chooses what of the film goes into a file.",
    args: {
      what: "All of the film, the shots that are chosen then, or what is between two moments.",
      from: "The first moment of a range. Without it, as before.",
      to: "Its last one. The frame that is seen then is in it too. Without it, as before.",
    },
  },
  "export.pictures": {
    help: "Begins to make the film, or a part of it, into a zip or a folder with a PNG for every frame. Each is called after its number in the film.",
    args: {
      short: "As big as the film, or how many points the shorter side has. Without it, as chosen.",
      look: "How good its pictures are, by a name that the defaults have for that. Without it, as chosen.",
      shots: "Only these shots, one after another in the order of the film.",
      from: "Nothing of the film before this moment.",
      to: "The last moment. The frame that is seen then is in it too. Without these three, as chosen.",
      transparent: "Whether there is nothing behind what is there, not even a sky. Without it, as chosen.",
      bits: "How many bits each color has: 8, or 16 for a program that works on them. Without it, as chosen.",
      folder: "Whether to ask for a folder, and to put them into a new one in there instead of a zip. Not every browser can do that.",
    },
  },
  "export.size": {
    help: "Chooses how big a video and the pictures are. What cannot be as big as the film becomes as big as it can.",
    args: {
      short: "As big as the film, or how many points the shorter side has.",
    },
  },
  "export.sound": {
    help: "Begins to make a WAV file out of all sounds of the film, or of a part of it, with 24 bits and 48000 samples in a second.",
    args: {
      as: "What the file is. Nothing is lost with either, and FLAC is smaller. Without it, WAV.",
      shots: "Only these shots, one after another in the order of the film.",
      from: "Nothing of the film before this moment.",
      to: "The last moment. The frame that is seen then is in it too. Without these three, as chosen.",
    },
  },
  "export.stop": {
    help: "Ends the first export in the row of jobs. Nothing is left of it.",
    args: {},
  },
  "export.video": {
    help: "Begins to make the film, or a part of it, into a video.",
    args: {
      short: "As big as the film, or how many points the shorter side has. Without it, as chosen.",
      look: "How good its pictures are, by a name that the defaults have for that. Without it, as chosen.",
      quality: "How large the file becomes. Without it, as chosen.",
      codec: "Its codec, or `any`. Without it, as chosen.",
      sound: "What its sound is. Without it, as chosen.",
      shots: "Only these shots, one after another in the order of the film.",
      from: "Nothing of the film before this moment.",
      to: "The last moment. The frame that is seen then is in it too. Without these three, as chosen.",
    },
  },
  "film.at": {
    help: "What a film shows at a moment: which shot, and which moment of its scene.",
    args: {
      film: "The film.",
      T: "The moment of the film.",
      shot: "The shot that is meant, as if it had begun before and went on after its end. Without it the one that is seen then.",
    },
  },
  "film.choose": {
    help: "Chooses the film that the timeline and everything else is about, and looks at it.",
    args: {
      id: "The film.",
    },
  },
  "film.create": {
    help: "Makes a film without any shot.",
    args: {
      id: "The new film.",
      name: "What it is called.",
    },
  },
  "film.frames": {
    help: "How the frames of a film are spread over its shots.",
    args: {
      film: "The film.",
    },
  },
  "film.framesAt": {
    help: "The frames of the shot at a frame of a film that come nearest to these moments of its scene. One moment can be seen several times, when the scene runs back.",
    args: {
      film: "The film.",
      at: "The number of any frame of the shot.",
      moments: "The moments of the scene.",
    },
  },
  "film.markers": {
    help: "The markers of a film, and those of other films at a moment of a scene that it shows.",
    args: {
      film: "The film.",
    },
  },
  "film.setFormat": {
    help: "Changes the size, the frame rate or the first timecode of a film. Only what is given changes.",
    args: {
      film: "The film.",
      size: "How many points a picture has, across and down.",
      aspect: "The ratio of the sides. The size becomes the one with this ratio.",
      fps: "So many frames in so many seconds.",
      startTimecode: "What the first frame is called: hours, minutes, seconds, frames. With `;` before the frames, 29.97 and 59.94 are counted with drop frame. When only the rate changes, it becomes one that there is.",
    },
  },
  "film.setGrade": {
    help: "Changes how the light of a film becomes colors, and what is done to it before that. Only what is given changes.",
    args: {
      film: "The film.",
      transform: "The way from light to the colors of a screen.",
      bright: "In stops: 1 is twice the light. From -20 to 20.",
      contrast: "How far bright and dark are from each other, from 0 to 10. 1 is as it is.",
      temperature: "In kelvin, from 1000 to 1000000. More is warmer, and 6500 is as it is.",
      tint: "Above 0 more magenta, below 0 more green, from -150 to 150.",
      middle: "How bright the light is that contrast leaves as it is, where 1 is white: what is brighter gets brighter still, and what is darker darker. From 0.0001 to 10000, and 0.18 is middle grey.",
      compress: "Whether colors that are too strong for the screen are pulled in.",
    },
  },
  "film.setLastShotAuto": {
    help: "Whether the last shot gets longer by itself, until 3 seconds after the last thing in its scene has moved. That ends when somebody lets it end elsewhere.",
    args: {
      film: "The film.",
      on: "Whether it does.",
    },
  },
  "film.sounds": {
    help: "The tracks of a film, and when every sound on them begins and ends.",
    args: {
      film: "The film.",
    },
  },
  "film.where": {
    help: "When a film shows these moments of a scene: never, once, or several times.",
    args: {
      film: "The film.",
      scene: "The scene.",
      moments: "The moments of the scene.",
    },
  },
  "find.open": {
    help: "Finds anything that can be done and does it. When it is open already it is closed.",
    args: {
      text: "What to look for. Then it stays open.",
    },
  },
  "find.show": {
    help: "Goes to something in the project and chooses it. The plan goes there, and what is filmed stays as it is.",
    args: {
      id: "The id of it.",
      leave: "Whether another scene may come on screen for that.",
    },
  },
  "find.things": {
    help: "Finds what is in the project by its name. It begins with the scene on screen, and done once more it looks in all scenes, and then only in that one again.",
    args: {
      text: "What to look for.",
      all: "Whether all scenes count, or only the one on screen.",
      on: "`false` closes it.",
    },
  },
  "help.show": {
    help: "Tells what a button does and when it can be pressed.",
    args: {
      name: "The name of what it does. Without it the help is closed.",
    },
  },
  "history.goTo": {
    help: "Takes back or does again until this step is the last one that is done.",
    args: {
      step: "The number of the step, or 0 for the beginning.",
    },
  },
  "history.list": {
    help: "What was done, the oldest step first.",
    args: {
      last: "So many of the newest steps. Without it 200.",
    },
  },
  "history.more": {
    help: "Shows older steps.",
    args: {},
  },
  "history.redo": {
    help: "Does the step again that was taken back last.",
    args: {},
  },
  "history.size": {
    help: "How much memory the steps need.",
    args: {},
  },
  "history.undo": {
    help: "Takes back the last step.",
    args: {},
  },
  "history.undoThis": {
    help: "Takes back the last thing that was done to these records, and nothing that was done to others since. It becomes a new step.",
    args: {
      records: "The ids of the records.",
    },
  },
  "job.cancel": {
    help: "Ends a job. Nothing is left of it.",
    args: {
      job: "The id of the job.",
    },
  },
  "job.pause": {
    help: "Lets a job rest. What it has done so far stays, and the next one goes on.",
    args: {
      job: "The id of the job.",
    },
  },
  "job.reorder": {
    help: "Puts a job somewhere else in the row. The first one is done first.",
    args: {
      job: "The id of the job.",
      before: "The job that comes right after it. Without one it goes to the end.",
    },
  },
  "job.resume": {
    help: "Lets a job go on that rests.",
    args: {
      job: "The id of the job.",
    },
  },
  "job.retry": {
    help: "Does a job again that failed, with the film as it is now.",
    args: {
      job: "The id of the job.",
      as: "What to make now. Without it, the same as before.",
    },
  },
  "jobs.show": {
    help: "Shows what the program is busy with, or hides it.",
    args: {},
  },
  "layer.add": {
    help: "Lays an empty layer on what moves something. What is changed in it changes what is seen, and nothing below it. As long as it is empty, all stays as it is.",
    args: {
      placement: "What moves.",
      layer: "The new layer.",
      take: "Needed when nothing moves it yet.",
      mode: "Whether it says how much more, or covers what is below it. Without it `add`.",
      addBy: "How the angles of one that adds are added: all three as one turn in its own axes, or each to the same one below. Without it `layer`.",
      name: "What it is called.",
      index: "How many layers are below it. Without it all are.",
    },
  },
  "layer.convert": {
    help: "Lets a layer add that covered what is below it, or the other way around, and changes what is in it so that all is seen as before. `layer.set` with a `mode` changes only what it means.",
    args: {
      placement: "What moves.",
      layer: "The layer.",
      mode: "Whether it says how much more, or covers what is below it.",
      addBy: "How the angles of one that adds are added: all three as one turn in its own axes, or each to the same one below. Without it `layer`.",
    },
  },
  "layer.delete": {
    help: "Takes a layer away. What is below it is seen again as it was.",
    args: {
      placement: "What moves.",
      layer: "The layer.",
    },
  },
  "layer.fade": {
    help: "Lets a layer go away gently, so that it does nothing from a moment on, or nothing until then.",
    args: {
      placement: "What moves.",
      layer: "The layer.",
      t: "The moment of the scene from which on, or up to which, it does nothing.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      len: "How long it takes until then, or from then on. It does not begin before the scene does.",
      side: "Whether it does nothing after the moment, or before it. Without it `after`.",
    },
  },
  "layer.mergeDown": {
    help: "Makes one layer of this one and the next one below it, which keeps its id and its name. All is seen as before at every picture. What cannot be written as it was gets the points and keys that it needs for that, and the answer says how much it is off at most.",
    args: {
      placement: "What moves.",
      layer: "The upper one of the two. It goes away.",
    },
  },
  "layer.reorder": {
    help: "Puts a layer between two others, or below or on top of all.",
    args: {
      placement: "What moves.",
      layer: "The layer.",
      index: "How many of the others are below it.",
    },
  },
  "layer.set": {
    help: "Says how a layer counts. Only what is said changes.",
    args: {
      placement: "What moves.",
      layer: "The layer.",
      name: "What it is called.",
      on: "Whether it counts at all.",
      solo: "Whether only this one is seen, and others that say so too. A film that is made has all.",
      locked: "Whether nobody can change it. Nothing else can be said together with that.",
      fields: "Which values it is about: `position`, `facing` and any that has keys. None is all.",
      mode: "Whether it says how much more, or covers what is below it. What is in it stays, and so means something else then.",
      addBy: "How the angles of one that adds are added: all three as one turn in its own axes, or each to the same one below. One that begins to add gets `layer`.",
      weight: "How much of it counts: 1 is all, and 0 is nothing.",
      t: "Only with `weight`: the moment of the scene at which it is this much. Without a moment it always is.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "layout.resize": {
    help: "Makes a panel bigger or smaller.",
    args: {
      edge: "Which one.",
      size: "In points of the screen.",
    },
  },
  "location.setEarth": {
    help: "Says where on earth a location is. From that follows where the sun stands in its scenes. Only what is given changes.",
    args: {
      location: "The location.",
      latlong: "In degrees to the north, and to the east. To the south and to the west is below 0.",
      north: "How many degrees north is to the right of where a camera looks that is not turned.",
      zone: "How many hours the clocks there are ahead of those in Greenwich. As long as nobody says it the sun is highest at about 12.",
    },
  },
  "marker.add": {
    help: "Gives a moment a name. It stays where it is in the film, or goes along with a shot, with a moment of a scene or with another marker, whatever happens to the film.",
    args: {
      id: "The new marker.",
      film: "The film.",
      name: "What it is called.",
      t: "The moment of the film.",
      to: "What it goes along with. Without it only the film.",
      of: "Which shot, scene or marker that is. Without it the shot, or the scene, that is seen at `t`.",
      at: "Instead of `t` how long after the beginning of that it is.",
      color: "Its color.",
      note: "What somebody has to say about it.",
    },
  },
  "marker.delete": {
    help: "Deletes a marker. What went along with it stays where it is.",
    args: {
      marker: "The marker.",
    },
  },
  "marker.set": {
    help: "Changes a marker. Only what is given changes. When it goes along with something else it stays at the same moment, and when it moves, all that goes along with it moves too.",
    args: {
      marker: "The marker.",
      name: "What it is called from now on.",
      t: "The moment of the film at which it is from now on.",
      film: "Of which film `t` is a moment. Without it of the one in which the marker was made.",
      to: "What it goes along with from now on.",
      of: "Which shot, scene or marker that is. Without it the shot, or the scene, that is seen then.",
      at: "Instead of `t` how long after the beginning of that it is.",
      nearest: "Whether it goes as far as what goes along with it can when something is in the way, instead of not at all.",
      color: "Its color, or `null` for the usual one.",
      note: "What somebody has to say about it.",
    },
  },
  "material.notDrawn": {
    help: "What is written about surfaces and is not seen in pictures.",
    args: {
      entity: "Only this entity, and otherwise all of them.",
    },
  },
  "material.values": {
    help: "Everything that can be said about the surface of an entity, and what it is now.",
    args: {
      entity: "The entity.",
      slot: "Which part of it. A basic shape has only `main`.",
    },
  },
  "motion.clear": {
    help: "Takes away everything that moves something, and what turns it over time. It stands still from now on. Other values that change with time go on doing that.",
    args: {
      placement: "What stands still.",
      keep: "`now` leaves it where it is seen at a moment, and turned like that. `start` is where it was placed, which is usual.",
      t: "The moment of the scene, for `now`.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      p: "Instead of `keep` where it stands, in meters.",
    },
  },
  "motion.clearPointTime": {
    help: "Takes the moment of a point away. It only bends the path from now on, and nothing else has another moment.",
    args: {
      placement: "What moves along the path.",
      point: "The point: neither the first nor the last one with a moment.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.copyKeys": {
    help: "Says once more what some keys say, so that the first of them is at this moment. It takes the place of what is said at the same moments. What the other one cannot change stays as it is, and the answer says so under `left`.",
    args: {
      from: "Whose values they are.",
      keys: "The keys of each value.",
      to: "Who does that too. It can be the same one.",
      t: "The moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
    },
  },
  "motion.deleteKeys": {
    help: "Takes the moment away at which a value was said, or all of them. Then the value does not change with time any more. The size, and whether it is seen, stay as they were last.",
    args: {
      of: "Whose value it is.",
      field: "The way to the value.",
      t: "The moment of the scene, as `value.overTime` lists it.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      own: "Instead of both the moment of its own time, as `value.overTime` lists it too.",
      all: "Whether all go away, and not only this one. It stays as it is at this moment then.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.deletePoints": {
    help: "Takes points out of a path. When the first or the last one goes, the one that is at that end now gets the moment at which it was passed.",
    args: {
      placement: "What moves along the path.",
      points: "The points.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.drawPath": {
    help: "Lets something go to these places, one after another, as fast as it usually goes. It begins at this moment from where it stands. What has a path already goes on from the end of that, and nothing before changes. It comes to each place just when a frame begins.",
    args: {
      placement: "What goes there.",
      points: "The places, each as seen from what it goes along with, which mostly is the world.",
      t: "The moment of the scene. One that has a path leaves the end of it then, or when it gets there if that is later. Without this it does at once.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      seed: "What all new ids come from.",
    },
  },
  "motion.evenSpeed": {
    help: "Makes something equally fast on its whole path. It begins, ends and stays when it did.",
    args: {
      placement: "What moves along the path.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.facing": {
    help: "What decides which way something looks.",
    args: {
      placement: "What looks there.",
      t: "The moment of the scene at which another layer can decide. Without it nothing is said about other layers.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "motion.follow": {
    help: "What something follows, and how late it is then.",
    args: {
      placement: "What moves.",
      t: "The moment of the scene.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "motion.gimbal": {
    help: "How much two of the three axes lie on each other around which something is turned: from 0 to 100. The more, the faster it can spin around where it goes from one moment to another.",
    args: {
      placement: "What is turned.",
      order: "How it would be in this order, the outermost axis first. Without it as it is.",
      t: "The moment of the scene.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "motion.goWith": {
    help: "Lets points and keys go along with a marker of their scene. They stay where they are, and move by as much as the marker from then on.",
    args: {
      of: "What moves.",
      points: "Which points of its path. Each has a moment.",
      keys: "Which keys of its values, by their own time.",
      marker: "The marker, or `null` for none any more.",
      into: "The layer with the keys. Without it the uppermost that was made by hand.",
    },
  },
  "motion.insertPoint": {
    help: "Puts a point between two others that only bends the path. The path stays as it is, or the new point goes somewhere at once.",
    args: {
      placement: "What moves along the path.",
      after: "The point right before the new one.",
      u: "Where on the curve from that to the next point: more than 0 and less than 1.",
      by: "How far the new point goes from there, in meters.",
      point: "The new point.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.layers": {
    help: "What lies on what of all that moves something, the lowest layer first.",
    args: {
      placement: "What moves.",
      t: "The moment of the scene.",
    },
  },
  "motion.legs": {
    help: "How something moves along its path: when it comes to each point and how fast it is there, and from each point with a moment to the next, how far that is, how long it takes and how fast it is on average.",
    args: {
      placement: "What moves.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "motion.mirror": {
    help: "Lets something move as in a mirror that stands where it begins. Twice is as before. What it follows and what a camera stands on stay as they are, and the answer says so under `left`.",
    args: {
      placement: "What moves.",
      axis: "Which way is turned around, as seen from what it goes along with. `x` is left and right, which is usual, `y` up and down, and `z` front and back.",
    },
  },
  "motion.moveKeys": {
    help: "Takes keys to another moment, all by as much, and those of one value also to another value. None of them goes past a key that stays.",
    args: {
      of: "Whose values they are.",
      keys: "The keys of each value. Without it all that are at `from`, whatever they are about.",
      by: "How much later in its own time. Below 0 it is earlier.",
      from: "A moment of the scene. Instead of `by`, `t` or `T` says when what is there comes from now on.",
      t: "The moment of the scene to which that comes.",
      T: "The same as a moment of the film, as the shot on screen shows it.",
      add: "How much more each of them says, for one value that is a number or several.",
      nearest: "Whether they go as far as they can when something is in the way, instead of not at all.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.movePoints": {
    help: "Moves points of a path. Each keeps its moment and its handles.",
    args: {
      placement: "What moves along the path.",
      points: "The points.",
      by: "How far they go, in meters. Of a layer that adds it is how far the thing itself goes at that moment, however much of the layer counts.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.paste": {
    help: "Gives others all that moves something: its path, where it looks, its values, its layers and what a camera stands on. Whatever moved them before goes away. What one of them cannot have is left out, and the answer says so under `left`.",
    args: {
      from: "What moves like that already. It stays as it is.",
      to: "What moves like that from now on. It can stand in another scene.",
      place: "`start` begins where each of them stands, which is usual, and `keep` goes where the other one goes.",
      seed: "The ids of all that is new come from this.",
    },
  },
  "motion.path": {
    help: "The points where things have to be and when, and the way through them.",
    args: {
      placements: "What moves.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "motion.reverse": {
    help: "Lets something move the other way around in the same time: from where it ended to where it began. Twice is as before. What it follows, what a camera stands on for a while, and how far away it is sharp, stay as they are, and the answer says so under `left`.",
    args: {
      placement: "What moves.",
    },
  },
  "motion.setArrive": {
    help: "Says how fast something comes to a point.",
    args: {
      placement: "What moves along the path.",
      point: "The point.",
      to: "As it fits, as fast as on the way there, gently until it stands, or so many meters per second.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setFacing": {
    help: "Says which way something looks: as it was turned by hand, where its path goes, or at something else that stands in the scene. Only one of these counts at a time.",
    args: {
      placement: "What looks there.",
      kind: "`stand` is as it was turned by hand, `along` where its path goes, and `at` at `target`.",
      reach: "Only for `along`: over how many meters of the path it turns. Without it as before, or 2.5.",
      backwards: "Only for `along`: whether it goes backwards.",
      tilt: "Only for `along`: whether it looks up and down with the path.",
      early: "Only for `along`: from when on, while its path has not begun. `start` is only when that begins, `always` from the beginning, and `here` from a moment on. `usual` is `always` for a path that begins at 0 of its own time, and else `start`.",
      t: "Only for `early` `here`: the moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      target: "Only for `at`: at what.",
      part: "Only for `at`: a part of that. So far it looks at the whole of it.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setKeyShape": {
    help: "Says how a value goes on from a moment to the next one.",
    args: {
      of: "Whose value it is.",
      field: "The way to the value.",
      t: "The moment of the scene, as `value.overTime` lists it.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      own: "Instead of both the moment of its own time, as `value.overTime` lists it too.",
      shape: "`auto` is smooth and never goes too far, `line` is even, `step` waits and jumps, `jump` jumps at once and waits, and `free` goes where the handles say. It begins with those that change nothing.",
      in: "How far from here the handle is on the way in.",
      out: "The same on the way out.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setLeave": {
    help: "Says how fast something leaves a point.",
    args: {
      placement: "What moves along the path.",
      point: "The point.",
      to: "As it fits, as fast as on the way from there, gently from where it stands, or so many meters per second.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setPointAt": {
    help: "Says where something is at a moment. The first time this makes a path from where it stood when the shot on screen began.",
    args: {
      placement: "What moves.",
      t: "The moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      p: "Where it is then, in meters. When it goes along with something else, as seen from there. The layer gets what it needs for that.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
      point: "Needed when there is no point at this moment yet.",
      start: "Needed when the path begins earlier with this.",
    },
  },
  "motion.setPointName": {
    help: "Gives a point of a path a name.",
    args: {
      placement: "What moves.",
      point: "The point.",
      name: "What it is called from now on. An empty text takes the name away.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setPointShape": {
    help: "Says how a path goes through a point. Points at one place are one corner and get the same.",
    args: {
      placement: "What moves along the path.",
      point: "The point.",
      shape: "Smoothly, straight in and out, or as two handles say.",
      in: "How far from the point the handle on the way in is, in meters. Only when it is free. Without it the way stays as it is there.",
      out: "The same on the way out.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setPointTime": {
    help: "Says when something comes to a point of its path. What comes later moves along just as much. A point that only bent the path has a moment from now on.",
    args: {
      placement: "What moves along the path.",
      point: "The point.",
      t: "The moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      own: "Instead of both the moment of its own time, as `motion.legs` has it.",
      keepRest: "Whether all other points keep their moments.",
      nearest: "Whether it comes there as near to that moment as it can when another point is in the way, instead of not at all.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setRotationOrder": {
    help: "Says in which order the three angles of something turn it, and gives it others with which it is turned as before at every moment. What changes with time gets the keys it needs for that: at any picture it is a tenth of a degree off at most.",
    args: {
      placement: "What is turned.",
      order: "The outermost axis first. \"YXZ\" turns around z first and around y last. It is what USD, Maya and Blender call ZXY.",
    },
  },
  "motion.setSpeed": {
    help: "Says how fast something goes from a point to the next one with a moment. So it comes there at another moment, and what comes later moves along.",
    args: {
      placement: "What moves along the path.",
      from: "The point where that begins.",
      speed: "How fast it is on average, in meters per second.",
      keepRest: "Whether all points but the next one keep their moments.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setStay": {
    help: "Says how long something stands still at a point. It comes there when it did, and what comes later moves along.",
    args: {
      placement: "What moves along the path.",
      point: "The point.",
      stay: "How long.",
      t: "Instead of `stay` the moment of the scene at which it leaves.",
      T: "The same as a moment of the film, as the shot on screen shows it.",
      keepRest: "Whether all other points keep their moments.",
      nearest: "Whether it stays as nearly so long as it can when another point is in the way, instead of as before.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.setValueKey": {
    help: "Says what a value is at a moment, and so makes it change with time. Between two such moments it goes from the one to the other. `place.x`, `place.y` and `place.z` are where something is along each axis, in meters, when no path says that. `turn.x`, `turn.y` and `turn.z` are the angles in degrees by which something is turned. They can go around more than once.",
    args: {
      of: "Whose value it is: something that stands in a scene. Only there it changes.",
      field: "The way to the value. `value.overTime` lists all that can change.",
      t: "The moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      v: "The value. Without it what it is then anyway. The layer gets what it needs for that.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.shift": {
    help: "Lets something do all that it does later or earlier.",
    args: {
      placement: "What moves.",
      by: "How much later in its own time. Below 0 it is earlier.",
      from: "Instead of `by` a moment of the scene, and `t` or `T` says when what it does there comes from now on.",
      t: "The moment of the scene to which that comes.",
      T: "The same as a moment of the film, as the shot on screen shows it.",
    },
  },
  "motion.stretch": {
    help: "Lets something take more or less time for all that it does. It begins when it did, or is at another moment that stays where it is.",
    args: {
      placement: "What moves.",
      rate: "How many times as long it takes: 2 is twice as long, and so half as fast.",
      from: "Instead of `rate` a moment of the scene, and `t` or `T` says when what it does there comes from now on.",
      t: "The moment of the scene to which that comes.",
      T: "The same as a moment of the film, as the shot on screen shows it.",
      fixed: "The moment of the scene that stays where it is. Without it that is its beginning.",
    },
  },
  "motion.toAxes": {
    help: "Makes keys for each axis out of a path, so that something can go up and down in another way than to the side. All is seen as before at every picture. What looks where the path goes gets keys for its angles, too.",
    args: {
      placement: "What moves.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.toPath": {
    help: "Makes a path out of the keys for each axis, with as many points as that needs. All is seen as before at every picture.",
    args: {
      placement: "What moves.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
    },
  },
  "motion.tryAs": {
    help: "How `motion.toAxes` or `motion.toPath` would come out, without doing it: how much it would be off at most, and how many keys or points it would have.",
    args: {
      placement: "What moves.",
      as: "What it would become: keys for each axis, or a path.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "part.fetch": {
    help: "Fetches the part of the engine that reads pictures and writes videos. That comes by itself when something needs it, and once it is here no connection is needed any more.",
    args: {},
  },
  "path.back": {
    help: "Takes the last place of the way that is being drawn back. When there is none it is over.",
    args: {},
  },
  "path.cancel": {
    help: "Gives up the way that is being drawn, as if nothing had been.",
    args: {},
  },
  "path.finish": {
    help: "Ends the way that is being drawn. It is one step.",
    args: {},
  },
  "path.to": {
    help: "Lets the way that is being drawn go on to a point of the picture.",
    args: {
      point: "The point of what is filmed, from (0, 0) at the top left to (1, 1).",
      nth: "Which of the surfaces there, one behind the other, the first being 0.",
      higher: "So many meters higher than that.",
      aside: "So many meters to the right the middle of the way there is bent, below 0 to the left.",
    },
  },
  "picture.add": {
    help: "Lets somebody choose a picture, and keeps its file with the project. Nothing has it on it yet: `entity.setMaterial` does that with the `asset` it says.",
    args: {},
  },
  "picture.open": {
    help: "Shows how a frame becomes a photo, or hides it.",
    args: {},
  },
  "picture.save": {
    help: "Begins to make one frame of the film into a file. It can be larger than what the graphics card draws at once: then it is drawn in parts, which nobody sees.",
    args: {
      T: "The moment of the film. Without it, the frame on screen.",
      width: "How many points it has from left to right. Without these two, as chosen, and with only one of them it has the shape of the film.",
      height: "How many points it has from top to bottom.",
      as: "A PNG, of which nothing is lost, or a smaller JPG. Without it, as chosen.",
      transparent: "Whether there is nothing behind what is there, not even a sky. Only for a PNG.",
      bits: "How many bits each color of a PNG has: 8, or 16 for a program that works on them.",
      quality: "How good a JPG is, from 1, for the smallest file, to 100.",
      look: "How good the picture is, by a name that the defaults have for that. Without it, as chosen.",
    },
  },
  "placement.align": {
    help: "Lines these up along one axis of the world, each with all that goes along with it: where they begin, their middles or where they end. How far they reach is as they are turned at that moment. A path comes along as a whole.",
    args: {
      placements: "What is lined up, all in one scene.",
      axis: "Along which axis they go: `x`, `y`, which is up and down, or `z`.",
      to: "What of them is in one line then. `start` is their lowest number.",
      with: "With what: the `first` of the list, which stays where it is, or how far `all` of them together reach, which is usual.",
      at: "Instead of `with` a place on that axis, in meters. 0 with `y` is the floor.",
      t: "The moment of the scene at which it is so. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "placement.delete": {
    help: "Takes something out of its scene, with its motion. The entity stays. What looked at it goes on looking where it was last. What went along with it goes by itself, from where that is.",
    args: {
      placement: "What goes away.",
      t: "The moment of the scene at which nothing else moves by this. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "placement.distribute": {
    help: "Gives these the same room between them along one axis of the world. They stay in their order, and the first and the last stay where they are. A path comes along as a whole.",
    args: {
      placements: "What gets the same room, all in one scene. At least three, or two with `far`.",
      axis: "Along which axis: `x`, `y`, which is up and down, or `z`.",
      what: "What is the same: the `gaps` from where one ends to where the next begins, which is usual, or how far it is from middle to middle.",
      far: "So many meters. Then the last one also moves.",
      t: "The moment of the scene at which it is so. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "placement.drop": {
    help: "Puts an entity into a scene. The same one can stand in it many times.",
    args: {
      id: "What stands there from now on.",
      scene: "The scene.",
      entity: "What is put there.",
      p: "Where, in meters. Without it in the middle.",
      q: "Its direction, as a quaternion.",
      s: "How many times bigger it is. Below 0 is mirrored.",
    },
  },
  "placement.duplicate": {
    help: "Puts these into their scene once more, or several times, with how they move, what is different only of them, also in one shot alone, and all that goes along with them. What they look at or follow among themselves is the new one then, and anything else is the same as before. The new ones are not pinned.",
    args: {
      placements: "What there is once more then, all in one scene.",
      by: "How far away the new ones are in the world, in meters, at every moment. Without it they are right beside each other along x.",
      times: "How often, from 1 to 10000. Each time it is as much further away. Without it once.",
      t: "The moment of the scene at which it is so far away. It only makes a difference when it goes along with something that turns, or for how far these reach. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      seed: "The ids of all that is new come from this.",
    },
  },
  "placement.growBy": {
    help: "Makes something so many times as large as it is, in all directions or in one.",
    args: {
      placement: "What gets another size.",
      by: "So many times, more than 0.",
      along: "Only in one direction: the one of its own axes that is the nearest to this direction of the world.",
      about: "The place in the world from which it goes away by as much, in meters. Without it, it stays where it is.",
      t: "The moment of the scene. Needed when it moves or its size changes with time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
      point: "Needed when it goes to another place and there is no point at this moment yet.",
      start: "Needed when the path begins earlier with this.",
    },
  },
  "placement.hold": {
    help: "Takes something from the library in hand. The next press on a picture puts it there.",
    args: {
      entity: "What to put there.",
    },
  },
  "placement.move": {
    help: "Moves something that stands in a scene. Its path comes along as a whole. When it goes along with something else, `p` is as seen from there.",
    args: {
      placement: "What is moved.",
      p: "Where it goes, in meters.",
    },
  },
  "placement.pin": {
    help: "Pins these: from then on nobody can move, change or take them out by accident, and a press goes through them to what is behind. How they move stays too, and is still seen. What goes along with something else goes on doing that. They can still be called something else, and what they are made of can change.",
    args: {
      placements: "What stays as it is.",
    },
  },
  "placement.pinOthers": {
    help: "Pins everything else in a scene, but no cameras, lights and sounds.",
    args: {
      keep: "What stays free, all in one scene. How it is until now does not change.",
    },
  },
  "placement.reorder": {
    help: "Puts something at another place in the list of its scene. In the pictures nothing changes.",
    args: {
      placement: "What goes to another place.",
      after: "What stands before it then, in the same scene. `null` is the beginning.",
    },
  },
  "placement.rotate": {
    help: "Turns something that stands in a scene. Its path turns around it to the left and right, and stays where it is when it leans. What looks where its path goes goes on doing so however far it leans: past half a turn, `backwards` changes with it when nobody wrote down how far it is turned to the side. Its angles over time are turned as far as it is. What follows something and has no path turns where it is.",
    args: {
      placement: "What is turned.",
      q: "Its new direction, as a quaternion. This or `e`.",
      e: "The same as degrees around x, y and z. They stay as they are given, also when they go around more than once.",
      order: "In which order these turn it, the outermost axis first. Without it as before, or YXZ: first around z, then x, then y.",
      alone: "Whether its path stays as it is. While it looks where that goes, only how it leans shows then, and while it looks at something, nothing does.",
    },
  },
  "placement.scale": {
    help: "Makes something in a scene bigger or smaller. Its path stays as it is.",
    args: {
      placement: "What gets another size.",
      s: "How many times bigger it is than the entity. Below 0 is mirrored. Without it as before.",
      flip: "Makes it its own mirror image along this axis after that. Twice is as before.",
    },
  },
  "placement.setInside": {
    help: "Lets something in this one be different only here. Everywhere else it stays as it is.",
    args: {
      placement: "The one that is different.",
      inside: "What in it, as it stands in the scene of that. When it is in others there, all of those come before it, from the outermost on.",
      field: "Which field of that placement.",
      value: "What it is here. `null` makes it the same as everywhere.",
      seed: "Its id comes from this.",
    },
  },
  "placement.setLabel": {
    help: "Calls something in a scene differently from what it is made of, so that one of many has a name of its own.",
    args: {
      placement: "What gets the name.",
      label: "What it is called from now on. With nothing in it, it is called as before.",
    },
  },
  "placement.setParent": {
    help: "Lets something go along with something else in its scene, or by itself again. At the moment this is done nothing looks different: its place, its direction and its size, and its path, are said anew as seen from there. Only what looks where its path goes can be turned otherwise then, when it goes along with something that leans. The answer says so, and what goes along with it stays where it is.",
    args: {
      placement: "What goes along.",
      parent: "With what. `null`, or nothing at all, lets it go by itself.",
      part: "With which part of that. So far it goes along with the whole of it.",
      inheritScale: "Whether the size of that stretches it too. Without this it is as before, or yes.",
      t: "The moment of the scene at which it stays where it is. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "placement.setShow": {
    help: "Lets the camera see these, or not, and whether they throw a shadow. They stay where they are, and what goes along with them is still seen. A light that is not seen is off, and nothing throws a shadow that is not seen.",
    args: {
      placements: "What is seen or not.",
      picture: "Whether the picture has them. Without it that stays.",
      shadow: "Whether they throw a shadow in the picture. Without it that stays.",
    },
  },
  "placement.toGround": {
    help: "Puts each of these on what is right under it, with all that goes along with it. It goes straight down from its middle until the lowest of it stands on the first surface there. What it is sunk into it comes out of. What is all inside of something, as in a room, stands on the floor of that. They never stand on each other, and what goes along with another one of them only goes with that. A path comes along as a whole. What has nothing under it stays where it is.",
    args: {
      placements: "What goes there, all in one scene.",
      t: "The moment of the scene at which it stands there. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "placement.turnBy": {
    help: "Turns something by so many degrees: around one of its own axes, or around a direction of the world. What moves, or is turned over time, is only turned otherwise at this moment.",
    args: {
      placement: "What is turned.",
      by: "By how many degrees, counterclockwise for whom the axis points at. It can be more than once around.",
      axis: "The one of its three angles that changes. Then the two others stay as they are.",
      around: "Instead of `axis` a direction of the world.",
      about: "Only with `around`: the place in the world around which it goes too, in meters. Without it, it stays where it is.",
      whole: "Whether all of its path and of how it is turned over time comes along.",
      byHand: "Whether something that looks where its path goes, or at something else, is turned by hand from now on. It begins as it is turned at this moment.",
      t: "The moment of the scene. Needed when it moves or is turned over time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      into: "The layer that says so. Without it the uppermost that was made by hand.",
      take: "Needed when nothing moves it yet.",
      layer: "Needed when nobody moved it by hand yet.",
      point: "Needed when it goes to another place and there is no point at this moment yet.",
      start: "Needed when the path begins earlier with this.",
    },
  },
  "placement.turning": {
    help: "Around what a hand can turn something, and how it is turned at a moment.",
    args: {
      placement: "What is turned.",
      shot: "The shot that shows it, when that is not as in the scene.",
      t: "The moment of the scene.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "placement.ungroup": {
    help: "Lets everything that is in this one stand in its scene by itself, where it is. What moves as a whole goes on doing that: then something empty stays, and all of it goes along with that. So it is too when the whole leans or is uneven or mirrored, and something in it looks where its path goes or at something. When it stands nowhere else, the entity and its scene are gone.",
    args: {
      placement: "What is taken apart.",
      t: "The moment of the scene at which all stands as it did. Without one the beginning.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      seed: "The ids of all that is new come from this.",
    },
  },
  "placement.unpin": {
    help: "Lets these go again. They are as they were when they were pinned.",
    args: {
      placements: "What can be changed again.",
    },
  },
  "placement.vary": {
    help: "Chooses how different things are from each other that a hand puts into a scene.",
    args: {
      turn: "Up to so many degrees each is turned to either side, from 0 to 180.",
      size: "Up to such a part of its size each is larger or smaller, from 0 to 0.9.",
    },
  },
  "plan.cut": {
    help: "Leaves out of the plan what is higher than this, like the roof of a house.",
    args: {
      height: "In meters. Without it everything is seen.",
    },
  },
  "plan.fit": {
    help: "Shows all of the scene in the plan, or all of what is chosen.",
    args: {
      what: "What has to be in it.",
    },
  },
  "plan.pan": {
    help: "Moves what the plan shows.",
    args: {
      x: "So many meters to the right of what is in its middle now.",
      y: "So many meters farther up in it.",
    },
  },
  "plan.turn": {
    help: "Looks at the plan more from the side, or straight down again.",
    args: {
      tilt: "So many degrees from straight down, up to 89. Without it from the side, or back.",
      turn: "So many degrees around what is in the middle.",
    },
  },
  "plan.zoom": {
    help: "Shows more or less in the plan.",
    args: {
      across: "So many meters from left to right, from 0.01 to 100000.",
    },
  },
  "play.loop": {
    help: "Begins again at the end of that part, or at the end of the film when there is none.",
    args: {
      on: "Without it the other way than now.",
    },
  },
  "play.seek": {
    help: "Goes to a moment of a film, also while it plays.",
    args: {
      film: "The film.",
      t: "The moment of the film.",
    },
  },
  "play.setRange": {
    help: "Chooses the part of a film that comes again and again. That is no change of the project.",
    args: {
      film: "The film.",
      from: "The first moment. Without it, where the film begins.",
      to: "Its last one. The frame that is seen then is in it too. Without it, where the film ends.",
    },
  },
  "play.setSound": {
    help: "Whether a film that plays is heard, and how much later that is than this computer says. Nothing in the project and in its files changes. Every browser keeps its own delay.",
    args: {
      on: "Without it and without `late` the other way round.",
      late: "In milliseconds, from -300 to 300. With speakers that have no cable it can be a lot.",
    },
  },
  "play.shuttle": {
    help: "Plays a film from where it is so many times as fast, or backwards. As it is, it plays 1.",
    args: {
      film: "The film.",
      rate: "From 0.1 to 32, and below 0 backwards.",
    },
  },
  "play.state": {
    help: "Which film plays, and the frame it is at.",
    args: {},
  },
  "play.step": {
    help: "Stops, and goes some frames on or back.",
    args: {
      frames: "How many. Below 0 it goes back.",
    },
  },
  "play.stop": {
    help: "Stops what plays.",
    args: {},
  },
  "play.toEnd": {
    help: "Stops, and goes to the last frame of the film.",
    args: {},
  },
  "play.toPoint": {
    help: "Stops, and goes to when what is chosen comes to a point of its path before or after this moment, within the shot.",
    args: {
      by: "How many points. Below 0 it goes back.",
    },
  },
  "play.toShot": {
    help: "Stops, and goes to where a shot before or after this moment begins.",
    args: {
      by: "How many shots. Below 0 it goes back, first of all to where this one begins.",
    },
  },
  "play.toStart": {
    help: "Stops, and goes to the first frame of the film.",
    args: {},
  },
  "play.toggle": {
    help: "Plays a film from where it is, or stops it.",
    args: {
      film: "The film.",
    },
  },
  "point.choose": {
    help: "Chooses a point of the path of what is chosen.",
    args: {
      point: "The point. An empty text is none.",
      more: "Whether the others stay chosen. Then one that is chosen already is no more.",
    },
  },
  "problems.show": {
    help: "Goes to what is wrong and shows what to do about it. Doing it again hides that.",
    args: {
      problem: "Its number in the list, from 0 on. Without it the first one.",
    },
  },
  "project.calc": {
    help: "The ways of calculating that the project is made with, and those there are.",
    args: {},
  },
  "project.download": {
    help: "Gives the project away as one file.",
    args: {},
  },
  "project.downloadEarlier": {
    help: "Gives a project that is kept in this browser away as one file, just as it is there. That also works for one that cannot be opened.",
    args: {
      project: "Its id in the list of projects.",
    },
  },
  "project.editHere": {
    help: "Goes on with the project in this tab when another tab has it. That one saves everything first, and from then on only shows it.",
    args: {},
  },
  "project.find": {
    help: "Finds what is in the project by a few letters of its name, the best first. Spaces and large letters do not count, a consonant stands for every syllable that begins with it, and of several words all have to be there.",
    args: {
      text: "What is typed. With nothing in it nothing is found.",
      kinds: "Only what is one of these. Without them everything counts.",
      scene: "Only what is in this scene or shows it.",
      most: "How many of them are told at most. Without it all are.",
    },
  },
  "project.followOther": {
    help: "Gives up what could not be saved here after another tab took the project over, and shows what that one does.",
    args: {},
  },
  "project.keepInBrowser": {
    help: "Saves the project in this browser from then on, with all that was done to it. The folder it was in stays as it is, and so does what another tab made of it after it took it over.",
    args: {},
  },
  "project.list": {
    help: "Shows the projects that are kept in this browser, the newest first. Doing it again reads the list again.",
    args: {},
  },
  "project.new": {
    help: "Begins a new project, made by the commands that have this name among the defaults.",
    args: {
      kind: "What those commands are called.",
      with: "What they ask for, by name. What is not there is as they say.",
    },
  },
  "project.open": {
    help: "Lets somebody choose a project, and opens it. Nothing is saved in it.",
    args: {},
  },
  "project.openEarlier": {
    help: "Opens a project that is kept in this browser as it was left, with its history. The open one is saved first.",
    args: {
      project: "Its id in the list of projects.",
    },
  },
  "project.openExample": {
    help: "Opens the film that comes with this program, as new as the first time.",
    args: {},
  },
  "project.openFolder": {
    help: "Lets somebody choose a folder. From then on everything is saved there. The open project goes along into an empty one, and where it was before it stays as it is.",
    args: {},
  },
  "project.outline": {
    help: "Everything that is in the project, one list for every kind of record.",
    args: {},
  },
  "project.problems": {
    help: "Where something is wrong in the project, and what to do about it.",
    args: {},
  },
  "project.rename": {
    help: "Gives the project another name.",
    args: {
      name: "What it is called from now on.",
    },
  },
  "project.reopenFolder": {
    help: "Opens the folder again that the last visit ended with, and goes on saving there. The browser can ask first whether it may. Nothing is changed when no project is there any more.",
    args: {},
  },
  "project.saved": {
    help: "Shows where and when the project was saved and how big it is, or hides it.",
    args: {},
  },
  "project.setCalc": {
    help: "Calculates in another way from now on, and so moves things. `project.tryCalc` says how far before it is done.",
    args: {
      name: "What is calculated.",
      to: "The number of the way. `project.calc` says which ones there are.",
    },
  },
  "project.setShotNumbers": {
    help: "Says how shots are numbered from now on. Those that are there keep their numbers.",
    args: {
      style: "`tens` is 012-0030, `letters` is 12A.",
    },
  },
  "project.sleeping": {
    help: "What is written in the project and does nothing yet.",
    args: {},
  },
  "project.tryCalc": {
    help: "How much `project.setCalc` would change, without doing it: the greatest distance and turn, 24 times a second and at every moment of a path. More in between is not found.",
    args: {
      name: "What is calculated.",
      to: "The number of the way.",
    },
  },
  "room.enter": {
    help: "Shows the panels for one sort of work.",
    args: {
      room: "The room.",
    },
  },
  "scene.applyLook": {
    help: "Gives a scene the sky of an hour and one light from far away, such as for a night as films have it: a real one is nearly black. Suns that stand in the scene are not shown any more. All of it is made of what can also be changed by itself: the hour, the exposure and a light. When that light is there already, no other one is made.",
    args: {
      scene: "The scene.",
      name: "What the light is called.",
      up: "How many degrees above the ground it comes from.",
      aside: "How many degrees it comes from the right of whoever looks along -z, or from the left when that is less than 0.",
      power: "How bright it makes what it falls on straight, in lux.",
      color: "Its color: red, green and blue in sRGB.",
      moon: "Whether it is the moon of that sky.",
      hour: "Which hour it is, from 0 to 24.",
      haze: "How hazy the air is.",
      exposure: "The exposure of the scene. Without it that follows the light.",
      entity: "The new light, when there is none.",
      placement: "The new light in the scene.",
    },
  },
  "scene.applySet": {
    help: "Puts everything in a set into a scene, as something new.",
    args: {
      scene: "The scene.",
      set: "The set, as `kino set` makes it.",
      seed: "All ids of what is new are made from this one.",
      camera: "A camera of the scene. It goes to where the first one of the set stands, and that one does not come as one more.",
    },
  },
  "scene.corners": {
    help: "How dark the corners of a scene are at a moment, and what is said about it.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene.",
    },
  },
  "scene.create": {
    help: "Makes a scene. It is somewhere, so it also needs a location: one that is there, or a new one.",
    args: {
      id: "The new scene.",
      name: "What it is called.",
      location: "Where it is. Not together with `newLocation`.",
      newLocation: "A location that is made with it.",
      locationName: "What the new location is called. Without it like the scene.",
      sky: "What is behind everything.",
    },
  },
  "scene.deleteFog": {
    help: "Takes the fog out of a scene, or only what `scene.setFog` said for one moment. When nothing else is said about it then, it stays as it was at that moment.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene. Without it all of the fog goes.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "scene.deleteHour": {
    help: "Takes out what `scene.setHour` said for a moment. When nothing else is said about the sky it stays as it was then.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "scene.end": {
    help: "The last moment at which anything in a scene is said to happen, or that a shot shows. The last shot of a film goes on for 3 seconds after that as long as it gets longer by itself.",
    args: {
      scene: "The scene.",
    },
  },
  "scene.fog": {
    help: "The fog of a scene at a moment, and what is said about it.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene.",
    },
  },
  "scene.insertTime": {
    help: "Lets a scene take longer from a moment on. Up to there nothing changes, and all that comes after that comes later: points, keys, markers, sounds and shots. What was on its way takes longer to where it goes next. The shot that shows this moment gets longer. What belongs to the film itself stays, and so do other scenes. A marker or a sound that goes along with another marker stays as far from that as it is.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene after which there is more time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
      d: "How much longer it takes.",
      seed: "The ids of new points come from this.",
    },
  },
  "scene.removeTime": {
    help: "Takes a part out of a scene. Up to where that begins everything is where it was, and what comes after it comes earlier. Points and keys in it go away. Shots get shorter by what they show of it. Only what looks where it goes can turn otherwise before that already and after it, because it looks along its new way: then the answer says how much. A marker or a sound that goes along with another marker stays as far from that as it is.",
    args: {
      scene: "The scene.",
      from: "The moment of the scene at which it begins.",
      to: "The first moment of the scene that stays.",
      part: "Instead of both a part of a film that shows nothing but this scene: when its first frame begins, and when its last one ends.",
      film: "The film of which that is a part. Without it the first one.",
      shots: "Whether shots that show nothing else go away too. Without it nothing happens when there are some.",
      seed: "The ids of new points come from this.",
    },
  },
  "scene.resetCorners": {
    help: "Makes corners as dark as in a new scene, or takes out only what `scene.setCorners` said for one moment. When nothing else is said about it then, it stays as it was at that moment.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene. Without it all that is said about it goes.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "scene.setCorners": {
    help: "Changes how much darker it is where little of the light from all around arrives, as in corners and where things touch. Only what is given changes.",
    args: {
      scene: "The scene.",
      reach: "How many meters away something can be and still take light. For a street that is more than for a hand. At first 0.5.",
      amount: "With 1 as much light is missing as is taken, with 0 none, and with more, up to 10, it looks drawn.",
      t: "The moment of the scene at which it is so. Between two such moments it goes evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it it is the same all the time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "scene.setDaylight": {
    help: "Says how much of the light of the day comes into a scene. As long as no sun stands there it has one of its own, and in a room without windows that is too much for any lamp to be seen. What stands in the scene itself shines as before.",
    args: {
      scene: "The scene.",
      daylight: "1 is all of it, 0.5 half of it and 0 none. Without it it is all.",
      shadows: "Whether things throw shadows in the sun that the scene has as long as none stands there. Without it that stays as it is.",
    },
  },
  "scene.setExposure": {
    help: "Says how bright a scene is for all cameras that keep to it: with which exposure value, at ISO 100, its pictures are as they should be. A sunny day has 15, a room about 6 and a night in a street about 2.",
    args: {
      scene: "The scene.",
      ev: "The exposure value. One less is twice as bright. Without it it is that of a sunny day.",
      auto: "Whether it follows the light of the sky from now on: the hour and the clouds, or how bright the photo is. A night is a little darker than a day then. Not together with `ev`, which is only for as long as it does not follow anything.",
    },
  },
  "scene.setFog": {
    help: "Puts a fog into a scene, or changes the one that is there: things fade the further away they are, and what is behind everything fades most. Only what is given changes. A new one lets one see about 400 meters far, and is half as thick after each 20 meters higher up.",
    args: {
      scene: "The scene.",
      density: "Which part of the light gets lost on each meter. One sees about `3.9 / density` meters far, and with 0 there is no fog.",
      sight: "Instead of `density` how many meters far one sees, from about 0.4 up, or `null` when that has no end.",
      height: "Up to how many meters above 0 it is as thick as that.",
      falloff: "After how many meters above that it is half as thick. With `null` it is the same everywhere.",
      start: "How many meters in front of the camera it begins.",
      sunGlow: "How the light of the sun comes from it: with 0 from everywhere, with 1 mostly from where the sun is.",
      max: "The largest part of anything that it hides, up to 1.",
      dims: "How many times as thick it is for light on its way to a thing as for the eyes. With 1 shadows get paler the thicker it is, and what suns lose comes from all around. What lamps lose is gone: there is no glow around them yet. With 0 lights lose nothing, and it only hides what is far away.",
      ahead: "How straight the light of the sun goes on in it: near 1 it is seen only close around the sun, with 0 it goes everywhere, and below 0 it comes back.",
      color: "Its own color, which is just that in the picture whatever the camera is set to. With `null` it has the light of the sky and of the suns, and in front of one color things fade into that. This is the same all the time.",
      t: "The moment of the scene at which the numbers are so. Between two such moments they go evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it they are the same all the time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "scene.setHour": {
    help: "Says which hour of which day it is in a scene, and how clear. From that follows where the sun stands, and how much light of which color comes from it and from the sky. Only what is given changes. The scene gets a sky at an hour if it has another one.",
    args: {
      scene: "The scene.",
      time: "In seconds after midnight, by the clocks of the place. After a day comes the next one.",
      date: "The day, as year, month and day.",
      haze: "How much floats in the air: 1 is a clear day, 0 is nothing, and with 5 the light is milky.",
      clouds: "How much of the sky is covered by clouds, up to 1.",
      t: "The moment of the scene at which `time`, `haze` and `clouds` are so. Between two such moments they go evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it they are the same all the time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "scene.setNumber": {
    help: "Gives a scene another number. Its shots keep theirs.",
    args: {
      scene: "The scene.",
      number: "One line. Digits alone get zeros in front: 12 is 012.",
    },
  },
  "scene.setPlainDay": {
    help: "Changes the light of a scene with a plain day behind it: its sun, the light from all around and what the sky looks like. Only what is given changes. All colors are light, which is how much red, green and blue there is of sRGB without a curve.",
    args: {
      scene: "The scene.",
      lux: "How much light of its sun is on what faces it, in lux.",
      toward: "The way to its sun: how far to the right, up and back. How long that is does not matter.",
      size: "How many degrees its sun is wide. The wider, the softer shadows are at their edges.",
      color: "The color of its sun.",
      around: "How much light comes from all around, in lux.",
      aroundColor: "The color of that.",
      behind: "What the sky looks like, where 1 is white at a full day.",
    },
  },
  "scene.setSky": {
    help: "Changes what is behind everything in a scene. What shines there stays.",
    args: {
      scene: "The scene.",
      sky: "A day, the sky at an hour, one color, or the photo that the scene had. `scene.setHour` says which hour, and `scene.setSkyPhoto` which photo.",
    },
  },
  "scene.setSkyPhoto": {
    help: "Puts a photo of everything that is around a place behind a scene, and lights the scene with it. Only what is given changes. The scene gets the photo that it had if it has another sky.",
    args: {
      scene: "The scene.",
      asset: "The file, as `picture.add` answers. All around is from its left edge to its right one, and from straight up to straight down.",
      name: "What the file was called. It changes nothing.",
      turn: "By how many degrees it is turned to the right.",
      lux: "How much light a level floor gets from all of it, in lux. Files do not agree on how bright they are. Said for the first time, it is as much as the scene is exposed for.",
      shown: "Whether it is seen behind everything. Otherwise `color` is there.",
      sun: "Whether the sun in it, when there is one, is a light of its own with shadows. Without that it is only a bright point of the sky.",
      glare: "How many degrees around the brightest place are taken for the sun.",
      beside: "Up to how many degrees the sky just beside it is, which it is compared with.",
      brighter: "How many times as bright as that it has to be, or there is no sun in it.",
      part: "How strong it has to be, or there is no sun in it: its light on what faces it, as a part of all light on a level floor. So a low sun counts as much as a high one.",
      size: "How many degrees that sun is wide. The wider, the softer its shadows are at their edges.",
      color: "What is behind everything when the photo is not shown.",
    },
  },
  "scene.sky": {
    help: "Which hour a scene has at a moment, where the sun stands then, and what is said about it.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene.",
    },
  },
  "scene.timeEffect": {
    help: "What `scene.insertTime` or `scene.removeTime` would do to the shots of all films.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene after which there is more time.",
      d: "How much longer it takes. Without it a part is taken out.",
      from: "The moment of the scene at which the part begins that is taken out.",
      to: "The first moment of the scene after that.",
      part: "Instead of both a part of a film.",
      film: "The film of which that is a part. Without it the first one.",
    },
  },
  "scene.world": {
    help: "What the sky at an hour is made of in a scene, where its suns are at a moment, and when they come up. As long as a scene has no such sky it is what it would be made of.",
    args: {
      scene: "The scene.",
      t: "The moment of the scene.",
    },
  },
  "shot.add": {
    help: "Puts a shot into a film: at its end, or right after another one.",
    args: {
      id: "The new shot.",
      film: "The film it belongs to.",
      scene: "The scene it shows.",
      camera: "The camera of that scene it is taken with.",
      length: "How long it is. It becomes whole frames.",
      t: "The moment of the scene at which it begins. Without it at 0.",
      after: "The shot before it. `null` is the beginning of the film.",
    },
  },
  "shot.again": {
    help: "Shows what a shot shows once more, right after it, with another camera.",
    args: {
      id: "The new shot.",
      shot: "The one that is there already.",
      camera: "The camera of its scene that the new one is taken with.",
    },
  },
  "shot.compareCalc": {
    help: "How different a shot would look with another way of calculating, in its first frame, its last one and the one in the middle. Nothing is changed. `project.setCalc` changes all shots that have no number of their own, and `shot.setCalc` one. It is about what is seen: how far another way moves things is in `project.tryCalc`.",
    args: {
      shot: "The shot.",
      name: "What is calculated.",
      to: "The number of the way.",
    },
  },
  "shot.cutTo": {
    help: "Goes on with another camera of the scene, from the frame that is on screen at this moment to the end of the shot.",
    args: {
      id: "The new shot, which has the rest.",
      film: "The film.",
      t: "The moment of the film.",
      camera: "The camera from there on.",
    },
  },
  "shot.delete": {
    help: "Takes a shot out of its film. Nobody gets its number again.",
    args: {
      shot: "The shot.",
      sounds: "What becomes of the sounds that go along with it: they stay and wait for another place, they go too, or they go along with the shot before it.",
    },
  },
  "shot.duplicate": {
    help: "Makes a second shot like this one, with a number of its own.",
    args: {
      id: "The new shot.",
      shot: "The one it is like.",
      after: "The shot before it, without this the one it is like. `null` is the beginning.",
    },
  },
  "shot.insert": {
    help: "Puts a part of a scene into a film, and all that comes after that moment moves on. A shot that is on screen then is cut in two. Of `from`, `to`, `t` and `until` three are enough, and the fourth follows from them. With `from` and `to` alone it comes to the end of the film.",
    args: {
      id: "The new shot.",
      rest: "The second part of a shot that is cut in two. It is only there when one is.",
      film: "The film.",
      scene: "The scene that it shows.",
      camera: "The camera of that scene it is taken with.",
      from: "The moment of the scene at which it begins.",
      to: "The moment of the scene at which it ends. When that is before `from`, it runs backwards.",
      t: "The moment of the film at which it begins: right before the frame on screen then.",
      until: "The moment of the film at which it ends.",
      fit: "What counts when all four are given and the part of the film is not as long as that of the scene: `speed` lets the scene run slower or faster, `scene` takes the length of its part and `film` that of the film, from where it begins.",
    },
  },
  "shot.join": {
    help: "Makes one shot of two that show the scene without a gap.",
    args: {
      front: "The one that stays.",
      back: "The one right after it.",
    },
  },
  "shot.overwrite": {
    help: "Puts a part of a scene over what a film shows at that moment. What is under it goes away, and everything else stays where it is. The film only gets longer when this goes on behind its end. What was heard with a shot that is gone goes along with the new one. Of `from`, `to`, `t` and `until` three are enough, as with `shot.insert`.",
    args: {
      id: "The new shot.",
      rest: "What is left behind it of a shot that it lies in the middle of. It is only there when there is one.",
      film: "The film.",
      scene: "The scene that it shows.",
      camera: "The camera of that scene it is taken with.",
      from: "The moment of the scene at which it begins.",
      to: "The moment of the scene at which it ends. When that is before `from`, it runs backwards.",
      t: "The moment of the film at which it begins: right before the frame on screen then.",
      until: "The moment of the film at which it ends.",
      fit: "What counts when all four are given and do not fit, as with `shot.insert`.",
    },
  },
  "shot.rename": {
    help: "Gives a shot a name besides its number.",
    args: {
      shot: "The shot.",
      name: "What it is called from now on.",
    },
  },
  "shot.reorder": {
    help: "Puts a shot at another place of its film, or several.",
    args: {
      shot: "The shot.",
      with: "Others that go along. All of them stand in the same order then as now.",
      after: "The shot before them. `null` is the beginning of the film.",
    },
  },
  "shot.replace": {
    help: "Lets a shot show a part of a scene instead of what it shows. How long it is, its number, its name and its note stay, and what goes along with it is heard when it was. What is different in this shot alone stays as long as the scene is the same.",
    args: {
      shot: "The shot.",
      scene: "The scene that it shows from now on.",
      camera: "The camera of that scene it is taken with.",
      from: "The moment of the scene at which it begins. Without it, it ends at `to`.",
      to: "The moment of the scene at which it ends.",
      fit: "What counts when both are given and the shot is not that long: `speed` lets the scene run slower or faster, and `film` lets it end somewhere else.",
    },
  },
  "shot.roll": {
    help: "Moves the cut between two shots. The film stays as long as it is, and nothing else moves. Of both at least one frame has to be left.",
    args: {
      front: "The shot before the cut.",
      back: "The one right after it.",
      by: "How much later the cut is. Below 0 it is earlier. It becomes whole frames.",
    },
  },
  "shot.rollTo": {
    help: "Moves the cut between two shots to this moment of the film. The film stays as long as it is.",
    args: {
      front: "The shot before the cut.",
      back: "The one right after it.",
      t: "The moment of the film. The second shot begins with the frame that is on screen then.",
    },
  },
  "shot.seen": {
    help: "What the camera sees of a scene in some frames of a shot: what has at least one point in a picture, and is not behind something else there. It looks at a few frames at a time, so for a whole shot it is asked again with the `next` of the answer, and all of them count.",
    args: {
      shot: "The shot.",
      n: "From which of its frames on. Without it from the first one, which is 0.",
      every: "Only every so manieth frame, to know most of it soon. Without it every one.",
      size: "How many points the picture has. What is smaller than one of them is not seen. Without it the longer side has 960.",
    },
  },
  "shot.setCalc": {
    help: "Calculates the pictures of one shot in another way than those of its project, so that what is done stays as it is while the rest goes on. `shot.compareCalc` shows what that changes.",
    args: {
      shot: "The shot.",
      name: "What is calculated.",
      to: "The number of the way. Without it the shot has that of its project.",
    },
  },
  "shot.setCamera": {
    help: "Takes a shot with another camera of its scene, or with none.",
    args: {
      shot: "The shot.",
      camera: "The camera. `null` takes it away.",
    },
  },
  "shot.setEnabled": {
    help: "Leaves a shot out of the film, or lets it in again. It keeps its place.",
    args: {
      shot: "The shot.",
      enabled: "Whether it is in the film.",
    },
  },
  "shot.setNote": {
    help: "Writes down something about a shot.",
    args: {
      shot: "The shot.",
      note: "The whole note.",
    },
  },
  "shot.setNumber": {
    help: "Gives a shot a number somebody chose. The one it had is not used again.",
    args: {
      shot: "The shot.",
      number: "One line, which no other shot of the film has or had.",
    },
  },
  "shot.setTimeMap": {
    help: "Lets all of the scene in a shot run at one speed. What goes along with the shot is heard at the same picture as before.",
    args: {
      shot: "The shot.",
      rate: "How fast, as a fraction: [3,10] is 30 %. 0 stands still at its first picture, and below 0 it runs back, from its last picture to its first.",
      keep: "What stays: `action` is all that happens in it, and then it lasts longer or shorter, in whole frames. `length` is how long it is. Without it `action`.",
    },
  },
  "shot.slide": {
    help: "Lets a shot come a bit later in the film, or earlier, without any change in it. The one before it gets longer by that and the one after it shorter, or the other way round, and the film stays as long as it is. Of both at least one frame has to be left.",
    args: {
      shot: "The shot: neither the first nor the last one of the film.",
      by: "How much later it comes. Below 0 it is earlier. It becomes whole frames.",
    },
  },
  "shot.slip": {
    help: "Lets a shot show what comes a bit later in its scene, or earlier. Where it stands in the film and how long it is stays, and so do all other shots. What goes along with the shot is heard at the same picture as before.",
    args: {
      shot: "The shot.",
      by: "How much later that is, in the time of the film. Below 0 it is earlier, and in a shot that runs backwards the other way round: it begins so much later in itself, which is earlier in its scene. It becomes whole frames. A shot that stands still shows a moment that is so much later.",
    },
  },
  "shot.split": {
    help: "Cuts a shot in two, right before the frame that is on screen at this moment.",
    args: {
      id: "The new shot, which has the rest.",
      film: "The film.",
      t: "The moment of the film.",
    },
  },
  "shot.trim": {
    help: "Lets a shot begin or end earlier or later. The shots after it move up. At least one frame has to be left, and it can begin before the scene does: then everything waits.",
    args: {
      shot: "The shot.",
      edge: "Which end of it.",
      by: "How much later that is, in the time of the film. Below 0 it is earlier. It becomes whole frames.",
    },
  },
  "shot.trimTo": {
    help: "Leaves out what a shot shows before or after this moment of the film. The cut is right before the frame that is on screen then, as with `shot.split`, and what comes after it moves up.",
    args: {
      film: "The film.",
      t: "The moment of the film.",
      side: "`start` leaves out what comes before it, `end` that frame and what comes after it, and `near` what is shorter.",
    },
  },
  "sky.addSun": {
    help: "Puts one more sun into the sky at an hour. A moon is a sun with little light.",
    args: {
      scene: "The scene.",
      sun: "What it is called in there, in letters, digits, `-` and `_`. Without it `sun`, with a number when that is taken.",
      body: "What it is, as in `sky.setWorld`. Without it it stands still, half as high as it could.",
    },
  },
  "sky.deleteSun": {
    help: "Takes a sun out of the sky at an hour, or only what `sky.setSun` said about it for one moment. Of what nothing else is said then, it stays as it was at that moment.",
    args: {
      scene: "The scene.",
      sun: "The name of the sun.",
      t: "The moment of the scene of which what is said goes. Without it the sun goes.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "sky.setSun": {
    help: "Changes a sun of the sky at an hour: how bright and how large it is, and which way it goes. Only what is given changes.",
    args: {
      scene: "The scene.",
      sun: "The name of the sun. Without one the first.",
      name: "What it is called for people.",
      power: "How much light it has where no air is before it, in lux. Ours has 122000.",
      temperature: "The color of its light as the temperature of what glows so, in kelvins. 6500 is white.",
      color: "The color that it has besides that: red, green and blue in sRGB.",
      size: "How much of the sky it takes up from one side to the other, in degrees. Ours has 0.533.",
      high: "How high it is when it is `still`, or at most on its `circle`, in degrees.",
      around: "How far around from the north to the east it is, in degrees. For a `circle` that is where the pole is around which it goes.",
      way: "Which way it goes: it stands `still`, it goes around on a `circle`, or where a `calendar` has it.",
      every: "How many seconds it takes to go around once on a `circle`. Below 0 it goes the other way.",
      highest: "When it is highest on its `circle`, in seconds after midnight.",
      pole: "How many degrees high the pole is around which it goes on its `circle`.",
      calendar: "How the world goes around it, for the way of that name.",
      rounds: "How many times as strong it is each time that it comes up, one after another and then from the beginning.",
      shadows: "Whether things throw shadows in its light.",
      t: "The moment of the scene at which `power`, `temperature`, `size`, `high` and `around` are so. Between two such moments they go evenly from the one to the other. Said for the first time, it is where the shot on screen begins as it was. Without it they are the same all the time.",
      T: "Instead of `t` the moment of the film, as the shot on screen shows it.",
    },
  },
  "sky.setWorld": {
    help: "Changes what the sky at an hour is made of: another world, or only some of it. Only what is given changes, also within a group. The suns have commands of their own. The scene gets a sky at an hour if it has another one.",
    args: {
      scene: "The scene.",
      given: "One of those that are given, as `defaults/worlds.json` has them. All that was there before goes.",
      world: "Or all of one, as `scene.world` answers it.",
      name: "What it is called.",
      air: "The air, or `null` for none: how much `scatters` on a kilometer, for red, green and blue, `falloff`, the height at which there is half as much two thirds down, in kilometers, and `dust`.",
      ground: "The ground: its `radius` in kilometers, how much of which `color` it gives back, and how many kilometers above it one stands.",
      night: "What is seen everywhere, also when no sun is up: `lux` on a level floor, and its `color`.",
      stars: "How many times as bright as ours the stars are.",
      spin: "How far the world had turned at noon in Greenwich on 2000-01-01, and how far it turns in 24 hours, in degrees.",
      latlong: "Where on it a place is that does not say it, in degrees to the north and to the east.",
      through: "How much of all light comes through clouds that cover everything, up to 1.",
      exposure: "With which exposure a picture is taken when that follows the sky: how much the `sky` counts beside the light on a floor, up to 1, and how many stops `darker` a picture is for so much light, as pairs of lux and stops, each with more lux than the one before.",
    },
  },
  "sound.add": {
    help: "Lets somebody choose a WAV, FLAC, MP3, M4A, AAC, OGG or OPUS file, keeps it with the project and lets it begin at the frame of the film that is on screen. An effect or somebody who speaks goes along with the shot there, and music and ambience with the film.",
    args: {
      track: "The track. Without it that of the chosen sound, or the first one, or a new one.",
    },
  },
  "sound.listen": {
    help: "Makes one file out of all sounds of the film to listen to here. It goes on beside the work, and what is changed after that is not in it.",
    args: {},
  },
  "time.read": {
    help: "Which moment somebody means who types one: `7:05` and `705` are 7 seconds and 5 frames, `+12` is 12 frames later, `7.2s`, `173f` and `3.2+0.5` are counted from the beginning. How long something is and how much later are read in the same way.",
    args: {
      text: "What was typed.",
      as: "A moment of the film, what its first frame is called, a moment of a scene, how long something is, or how much later. Only `film` goes to the nearest frame, and `moment` is a moment of the film too.",
      film: "The film, for its rate and its first timecode. Without it 24 frames in a second, from 0.",
      now: "What it is now, from which `+` and `-` go on. Without it 0. Only for how much later, `-12` is 12 frames below 0, and not less than now.",
    },
  },
  "timeline.curves": {
    help: "How fast something goes along its path and every value of it that changes with time, as lines over the time of a film, or of one of its scenes alone, with all points and keys on them. They are what one layer says.",
    args: {
      film: "The film.",
      scene: "A scene whose own time counts.",
      placement: "Whose lines. Without it those of the cameras, each only while the film looks through it.",
      from: "The first moment of the film, or of the scene alone, that is wanted.",
      to: "The last one.",
      columns: "In so many steps the lines go from the one to the other.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "timeline.rows": {
    help: "When what moves, in the time of a film, or of one of its scenes alone.",
    args: {
      film: "The film.",
      scene: "A scene of which all is wanted, in its own time.",
      chosen: "Those that have a row in any case, also when they do not move or are its cameras. Of all others only the first ones do.",
      from: "Only what is seen from this moment on, of the film or of the scene alone.",
      to: "Only what is seen until then.",
      first: "So many rows are left out at the beginning, also of those that are chosen.",
      rows: "How many rows are wanted. Without it as many as the defaults say.",
      find: "Those of which it says where they stand, also when their rows are left out.",
    },
  },
  "trim.around": {
    help: "Plays what is around it again and again, or ends that.",
    args: {},
  },
  "trim.by": {
    help: "Lets it come later or earlier. Several that follow at once are one step.",
    args: {
      frames: "How many frames later. Below 0 it is earlier.",
    },
  },
  "trim.go": {
    help: "Goes to another place where a shot begins or ends, and trims there.",
    args: {
      by: "How many places. Below 0 it goes back.",
    },
  },
  "trim.side": {
    help: "What is trimmed there: the end of the shot before it, the beginning of the one after it, or both, and then the film stays as long as it is.",
    args: {
      side: "Which one.",
    },
  },
  "trim.start": {
    help: "Begins to trim the shots of the film with the keys, or ends it: at the place between two shots that is chosen, or the nearest one. The first beginning and the last end count too.",
    args: {
      on: "Without it the other way round.",
    },
  },
  "trim.two": {
    help: "Shows two pictures while shots are trimmed: the end of the one before and the beginning of the one after it, or the first and the last one of a shot that shows something else then.",
    args: {
      on: "Whether there are two. Without it, and without `over`, the other way round.",
      over: "Whether one lies on the other, so that both are seen half.",
    },
  },
  "under": {
    help: "The place on which something stands. `null` when it hangs in the air.",
    args: {
      placement: "What stands there.",
      t: "The moment of the scene.",
    },
  },
  "value.explain": {
    help: "What a value is at a moment, and who says so.",
    args: {
      of: "Whose value it is: something that stands in a scene.",
      field: "The way to the value.",
      t: "The moment of the scene.",
    },
  },
  "value.fields": {
    help: "Every field of a record, or of a group or list in it, also those that are not written.",
    args: {
      of: "The id of the record, `pl_…/motion` for how something moves, or `project`.",
      path: "Names and numbers that lead to the group. The first entry of a list is 0. Without it the whole record.",
    },
  },
  "value.overTime": {
    help: "Every value of something in a scene that can change with time, and what it is at a moment.",
    args: {
      of: "Whose values: something that stands in a scene.",
      t: "The moment of the scene.",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
    },
  },
  "value.set": {
    help: "Puts a value into any field of any record.",
    args: {
      of: "The id of the record, `pl_…/motion` for how something moves, `cd_…` for the text of a program, or `project`.",
      path: "Names and numbers that lead to the field. The first entry of a list is 0.",
      to: "As it stands in the file. Without it the field has its usual value again. A list gets longer or shorter only as a whole.",
    },
  },
  "view.aim": {
    help: "Lets a hand on the picture move the camera that it is seen by, or ends that. A drag turns it, with Shift it goes to the side and up and down, and with Alt around what is in the middle. The wheel goes nearer to what is under the mouse, and with Ctrl it takes another lens. With Ctrl and Alt it does both, so that what is in the middle stays as large while everything behind it changes. The arrow keys go one step.",
    args: {
      with: "What a drag without any key does, or a press that says on what the camera is sharp. Without it this begins, or ends.",
    },
  },
  "view.back": {
    help: "Goes back to what was seen before somebody looked around.",
    args: {},
  },
  "view.camera": {
    help: "Looks through a camera of the scene.",
    args: {
      id: "The camera in the scene. An empty text is the one of the shot.",
    },
  },
  "view.choose": {
    help: "Chooses what the panels are about.",
    args: {
      id: "An entity, something in a scene, a shot or a sound. An empty text is nothing.",
      more: "Whether the others stay chosen. Then one that is chosen already is no more.",
    },
  },
  "view.chooseAt": {
    help: "Chooses what the picture shows at a point.",
    args: {
      point: "The point of the picture, from (0, 0) at the top left to (1, 1).",
      more: "Whether the others stay chosen. Then one that is chosen already is no more.",
      pinned: "Whether that can be something pinned. Without it it cannot.",
    },
  },
  "view.chooseIn": {
    help: "Chooses all that is seen in a part of the picture and not pinned.",
    args: {
      box: "Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y.",
      more: "Whether the others stay chosen. Then these are no more when all of them are already.",
      covered: "Whether what is all behind something else is chosen too.",
    },
  },
  "view.fit": {
    help: "Looks from where all of the scene can be seen, or all of what is chosen, in the same direction. The project stays as it is.",
    args: {
      what: "What has to be seen.",
    },
  },
  "view.frame": {
    help: "Goes to a frame of the film.",
    args: {
      n: "Its number. The first one is 0.",
    },
  },
  "view.full": {
    help: "Shows nothing but the picture that is filmed, on the whole screen, or ends that.",
    args: {
      on: "Without it the other way than now.",
    },
  },
  "view.hide": {
    help: "Folds the small picture away, or shows it again.",
    args: {},
  },
  "view.inBox": {
    help: "What is seen in a part of the picture, in the order of the scene.",
    args: {
      film: "The film.",
      n: "The number of its frame. The first one is 0.",
      scene: "Or the scene.",
      t: "The moment of the scene.",
      shot: "The shot in which that is, because something can be different there alone.",
      camera: "The camera in the scene that it is seen through.",
      view: "Or from where it is seen.",
      box: "Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y.",
      size: "How many points the picture has.",
      covered: "Whether what is all behind something else is in there too.",
      pinned: "Whether what is pinned is in there. Without it it is.",
    },
  },
  "view.inside": {
    help: "Goes into something that is made of others, to see and change what is in it. What is changed there changes everywhere it stands.",
    args: {
      placement: "Into what: something in a scene, or else the entity.",
      entity: "The entity, when it stands nowhere or nobody says where.",
    },
  },
  "view.landing": {
    help: "Where an entity comes to be when a hand lets go of it at a point of the picture. It stands on what looks up, has its back to a wall, and hangs from what looks down. Where nothing is it stands at the height 0, and in the sky it is as far away as what is in the middle of the picture. `placement.drop` puts it there with this `p`, `q` and `s`.",
    args: {
      entity: "What the hand holds.",
      film: "The film.",
      n: "The number of its frame. The first one is 0.",
      scene: "Or the scene.",
      t: "The moment of the scene.",
      shot: "The shot in which that is, because something can be different there alone.",
      camera: "The camera in the scene that it is seen through.",
      view: "Or from where it is seen.",
      point: "From (0, 0) at the top left to (1, 1).",
      aspect: "The width of the picture divided by its height.",
      air: "Whether it stays in the air, whatever there is.",
      without: "What does not count, because it is in the hand already.",
      turn: "Up to so many degrees it is turned to either side. Without it not at all.",
      size: "Up to such a part of its size it is larger or smaller, below 1. Without it not at all.",
      seed: "With the same number it is turned and sized in the same way.",
    },
  },
  "view.look": {
    help: "Looks from somewhere else, around what is in the middle now. The project stays as it is.",
    args: {
      x: "So many points of the screen to the right.",
      y: "So many points of the screen down.",
      nearer: "How far the wheel goes. Less than 0 is nearer.",
      along: "How far the picture is drawn along, to the right and down, in percent of its size.",
      through: "Whether it can go through the ground. Without it, it stops above that.",
    },
  },
  "view.meter": {
    help: "How bright a part of a picture is, measured in the picture as it is drawn. A color that somebody chose for what is behind everything is no light, so it does not count.",
    args: {
      film: "The film.",
      n: "The number of its frame. The first one is 0.",
      scene: "Or the scene.",
      t: "The moment of the scene.",
      shot: "The shot in which that is, because something can be different there alone.",
      camera: "The camera in the scene that it is seen through.",
      view: "Or from where it is seen.",
      box: "Two corners of that part, each from (0, 0) at the top left to (1, 1): x, y, x, y. Without it all of the picture.",
      size: "How many points the picture has.",
    },
  },
  "view.nextLens": {
    help: "Takes the next lens for the camera on screen that is longer: 18, 25, 35, 50, 75 or 100 mm.",
    args: {
      back: "Takes the next one that is shorter instead.",
    },
  },
  "view.onlyInShot": {
    help: "Lists only what the shot on screen shows of its scene: what is seen in any of its frames, its own camera, and all light and sound.",
    args: {
      on: "Without it the other way round.",
    },
  },
  "view.outside": {
    help: "Goes out of it again, to where somebody was before.",
    args: {
      steps: "So many steps, when it is in others. Without it one.",
    },
  },
  "view.paths": {
    help: "Shows where everything goes over what is filmed too, or only what is chosen again. In the plan all of it is always seen, with a mark for every frame or every few.",
    args: {
      all: "Without it the other way round.",
    },
  },
  "view.pick": {
    help: "What is seen at a point of the picture: of frame `n` of a film, or of a scene at `t`.",
    args: {
      film: "The film.",
      n: "The number of its frame. The first one is 0.",
      scene: "Or the scene.",
      t: "The moment of the scene.",
      shot: "The shot in which that is, because something can be different there alone.",
      camera: "The camera in the scene that it is seen through.",
      view: "Or from where it is seen.",
      point: "From (0, 0) at the top left to (1, 1). A hand can go on beside the picture, and there it is what would be seen if that were wider.",
      aspect: "The width of the picture divided by its height.",
      paths: "What moves along the paths on which a hand could take something here.",
      open: "The point of these paths whose handles are seen.",
      reach: "How far from the hand that can be, in heights of the picture. Without it what is usual (`hand/reach`).",
      into: "The layer that is meant. When it is not there, the uppermost that was made by hand.",
      pinned: "Whether what is pinned counts. Without it it does.",
      inside: "Whether the answer says where each place is in the axes of what is there.",
    },
  },
  "view.plan": {
    help: "From where a plan shows all of a scene, or all of some things: from above, and nothing gets smaller with the distance. It can be the `view` of `view.pick` and of the pictures.",
    args: {
      scene: "The scene.",
      seen: "Whether only what can be in a picture counts, and no camera and no light. Without it they do.",
      placements: "These things as they are at `t`. Without them everything, at any time.",
      t: "The moment of the scene. Without it the first one.",
      shot: "The shot in which that is, because something can be different there alone.",
      q: "From where, turned as a camera is. Without it straight down.",
      aspect: "The width of the picture divided by its height.",
    },
  },
  "view.quality": {
    help: "Chooses how well pictures are drawn on this screen. Files have their own quality.",
    args: {
      quality: "The name of a set of the numbers below, such as those that the app comes with. With \"own\" they stay as they are, and each can be another one.",
      points: "How many points there are on every side, compared with the screen, from 0.1 to 1.",
      samples: "How often the edges in every point are looked at, 1 or 4.",
      ways: "Along how many lines every point looks for what makes a corner dark, from 0 to 16.",
      within: "How far they go at most, as a part of the height of the picture, from 0.01 to 1.",
      shadows: "How many points a sun has for its shadows for each of the picture, from 0.25 to 4. The shadows of a lamp are no finer than those of a sun would be.",
      soft: "How wide the soft edge of a shadow of a sun can get, in such points, from 2 to 64.",
      lamps: "How many points a lamp can have for its shadows on every side, from 64 to 8192.",
      faint: "How bright a white surface still is where the light of a lamp ends that has no end of its own. White is 1, and it goes from 0.00001 to 0.1.",
      blur: "At how many places every point looks for what is out of focus over it, from 0 to 256. With 0 all is sharp.",
      widest: "Half of the largest circle that a point gets then, as a part of the height of the picture, from 0.001 to 0.5. What is even more out of focus stays like that.",
      streaks: "At how many places every point looks for what moves over it while the shutter is open, from 0 to 256. With 0 nothing is spread.",
      longest: "How far something is spread at most, as a part of the height of the picture, from 0.001 to 0.5.",
      pictures: "Of how many pictures it becomes the mean while nothing moves, from 1 to 1024.",
    },
  },
  "view.scene": {
    help: "Looks at a scene, or at a film.",
    args: {
      id: "The scene or the film. An empty text is the film that is chosen.",
    },
  },
  "view.setArrows": {
    help: "Puts arrows for all three axes and squares for two of them at what is chosen. A hand moves it exactly so with them. Without them there is only the arrow for its height.",
    args: {
      on: "Without it the other way round.",
    },
  },
  "view.setGuides": {
    help: "Shows lines over what a camera sees that help to place things. They are in no film.",
    args: {
      on: "Without it the other way round, or on when something else is given.",
      thirds: "Lines that divide it into three parts each way. At first they are there.",
      middle: "A cross in its middle.",
      safe: "Up to where every screen shows it, and up to where letters are safe.",
      frames: "What of it would be left in pictures of these ratios, as `9:16` or `2.39`. Two at most.",
    },
  },
  "view.setLane": {
    help: "Says from where to where a line of an unfolded row goes, from its bottom to its top.",
    args: {
      placement: "Whose row it is. Without it that of the cameras.",
      field: "The way to the value, or `speed`. The speed is in km/h here.",
      low: "The value at the bottom. Without both there is room for what the line needs.",
      high: "The value at the top.",
    },
  },
  "view.setOnion": {
    help: "Shows how what is chosen stands some frames before and after, faintly over the picture and the plan, or how all that moves does when nothing is chosen. While the film plays it is not there.",
    args: {
      on: "Without it the other way round, or on when one of the numbers is given.",
      count: "How many before and as many after, from 1 to 10.",
      every: "How many frames from one to the next, from 1 to 240.",
    },
  },
  "view.setPart": {
    help: "Chooses the part of a scene that `shot.insert`, `shot.overwrite` and `shot.replace` put into a film when nobody says which. That is no change of the project.",
    args: {
      scene: "The scene that is seen alone.",
      from: "The moment at which the part begins.",
      to: "The moment at which it ends.",
    },
  },
  "view.setSnap": {
    help: "What a hand moves goes to something exact that is near. Ctrl turns that round as long as it is down. Everything that is not said stays as it was. With nothing at all that is turned on or off, and `moments` with it.",
    args: {
      on: "Without it the other way round, or on when something else is said.",
      grid: "So many meters are a step, up to 100, or 0 for no steps. At first 0.",
      things: "Sides and middles go to those of others. At first they do.",
      onto: "It goes onto what is under the hand, when it is only one. At first it does not.",
      moments: "In the timeline a moment goes to another one that is near, whatever `on` says. With Alt and Shift it goes anywhere, also between two frames. At first it does that.",
    },
  },
  "view.setStripes": {
    help: "Puts stripes where so much light comes that all is white and nothing can be seen any more. They are in no film.",
    args: {
      on: "Without it the other way round.",
    },
  },
  "view.setTimeline": {
    help: "Shows a part of the time in the timeline as wide as there is room. Without anything it is all of the film, or of the scene that is seen alone.",
    args: {
      from: "From this moment on. Without it, but with an end, from the beginning on.",
      to: "Until then. Without it, but with a beginning, until the end.",
      times: "So many times as wide as now, around the moment on screen.",
    },
  },
  "view.setTogether": {
    help: "Whether several things are turned and sized together around their middle, or each around its own.",
    args: {
      on: "Without it the other way round.",
    },
  },
  "view.small": {
    help: "Chooses what the small picture beside the big one shows.",
    args: {
      what: "The scene from above, or what is chosen, alone.",
    },
  },
  "view.snap": {
    help: "Where something comes to be that is moved near to others: where a side or the middle of it is nearly where one of something else is, it is exactly there. In a direction in which it meets nothing it can go in steps.",
    args: {
      placements: "What is moved together. Without any it is only a point.",
      to: "Where the first of them would be in the world.",
      near: "It meets what is at most so many meters away.",
      grid: "So many meters are one step, counted from the middle of the world.",
      things: "Whether it meets others. Without it only the steps count.",
      along: "It only goes along this.",
      flat: "Or it stays as far along this as it is.",
      film: "The film.",
      n: "The number of its frame. The first one is 0.",
      scene: "Or the scene.",
      t: "The moment of the scene.",
      shot: "The shot in which that is, because something can be different there alone.",
      camera: "The camera in the scene that it is seen through.",
      view: "Or from where it is seen.",
    },
  },
  "view.step": {
    help: "Where something that is there comes to be when it goes to a point of the picture, and how long that takes. It stands on what is seen there, turned as it is now, and beside a wall: on the ground there when it stood before, and else as high as the point. Where nothing is, it stays as high as before.",
    args: {
      placement: "What goes there.",
      film: "The film.",
      n: "The number of its frame. The first one is 0.",
      scene: "Or the scene.",
      t: "The moment of the scene.",
      shot: "The shot in which that is, because something can be different there alone.",
      camera: "The camera in the scene that it is seen through.",
      view: "Or from where it is seen.",
      point: "From (0, 0) at the top left to (1, 1).",
      aspect: "The width of the picture divided by its height.",
      nth: "Which of the surfaces there, one behind the other, the first being 0. After the last one comes the first again.",
      from: "From where it goes there, as `p` has it in the answer to this. Without it from where it is.",
    },
  },
  "view.swap": {
    help: "Shows in the big picture what the small one shows, and the other way round.",
    args: {},
  },
  "view.time": {
    help: "Goes to a moment of the scene.",
    args: {
      seconds: "In seconds.",
    },
  },
  "view.tool": {
    help: "Takes the tool that cuts a shot where it is pressed, or puts it away.",
    args: {},
  },
  "view.unfold": {
    help: "Shows below a row of the timeline how fast that goes and each of its values that changes, as lines. A hand can take what somebody said there up and down and to another moment.",
    args: {
      placement: "Whose row. Without it that of the cameras.",
      on: "Without it the other way round.",
    },
  },
  "where": {
    help: "Where something in a scene is at a moment, which way it faces and how fast it is.",
    args: {
      placement: "What stands in the scene.",
      placements: "Instead of `placement` several at once.",
      t: "The moment of the scene.",
      shot: "The shot in which it is seen, because something can be different there alone.",
    },
  },
  "window.second": {
    help: "Opens a second window that shows one of these, or closes it.",
    args: {
      shows: "What it shows. The panels go there and come back when it is closed.",
    },
  },
  "words.missing": {
    help: "The texts for people that are not there in a language, and how many texts there are.",
    args: {
      language: "As it stands in the texts.",
    },
  },
};
