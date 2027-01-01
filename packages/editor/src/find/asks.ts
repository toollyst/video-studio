import { HELP } from "@kopfkino/api/help";
import { TABLE } from "@kopfkino/api/table";
import { about } from "../all/app.ts";
import type { Color, Job, Name, Outline } from "../bridge/messages.ts";
import { countOf, timeText } from "../bridge/time.ts";
import { defaults, lookOf } from "../defaults/defaults.ts";
import { projectChoices } from "../defaults/projects.ts";
import { BY_ITSELF, fill, type Given, type Here, meant } from "../does.ts";
import { allCategories, categories, kinds, madeOf } from "../library/kinds.ts";
import { camerasIn, insideOf, nextName, numbered, placementName } from "../names.ts";
import { SETS } from "../scene/SetPicker.tsx";
import { SKIES, skyOf } from "../scene/Sky.tsx";
import { ASPECTS, aspectOf, sizes as filmSizes, RATES, rate } from "../timeline/FilmSettings.tsx";
import { about as aboutProject } from "../top/Projects.tsx";
import { LOOKS, targetsOf } from "../values/Facing.tsx";
import { fraction } from "../values/Numbers.tsx";
import { fieldOf, MAIN, measuresOf, type Part, shapeOf } from "../values/table.ts";

type Options = [value: string, label: string][];
/** What begins at 0 and how long something is are read in the same way. */
type Timed = "length" | "shift";
type As = ((said: never) => unknown) | undefined;
/**
 * One thing to ask for. `usual` is what it is now, `blank` what an empty field stands for, and
 * `as` makes the argument of what somebody chose or wrote.
 */
export type Step = { arg: string; label: string; usual?: unknown; as?: As; blank?: string } & (
  | { options: Options }
  | { type: "text" | "number" | "numbers" | "color" }
  | { type: "time"; time: Timed }
);

/** One line of the list. Most names have one. Only a line of its own way has a title. */
export type Way = {
  name: Name;
  title?: { ko: string; en: string };
  given?: Given;
  /** What it asks for. Without it that follows from the arguments. Nothing is what it cannot. */
  ask?: (here: Here, given: Given) => (Step | undefined)[];
};

/** What a shape without a color looks like: it sends half of the light back. */
const GREY: Color = { space: "srgb", v: [188 / 255, 188 / 255, 188 / 255] };

/** Asks which of the arguments that can be left out is meant. */
export const WHICH = "";

const pick = (arg: string, label: string, options: Options, usual?: unknown, as?: As) => {
  return { arg, label, options, usual, as };
};
/** What there is, each with its id and what it is called. */
const listed = <R extends { id: string }>(rows: R[] = [], say: (row: R) => string): Options =>
  rows.map((row) => [row.id, say(row)]);
const byName = ({ name }: { name: string }) => name;
const byNumber = ({ number, name }: { number: string; name: string }) => `${number} ${name}`;
const words = (all: string[]): Options => all.map((word) => [word, word]);
/** A name for something new. */
const called = (kind: string, all: { name: string }[] = []): Step[] => {
  const blank = nextName(kind, all.map(byName));
  return [{ arg: "name", label: "Name", type: "text", blank }];
};
const camera = (arg: string, { outline }: Here, scene?: string | null, usual?: string | null) => {
  const cameras = outline ? numbered(outline, camerasIn(outline, scene)) : [];
  return [pick(arg, "Camera", cameras, usual)];
};
const ofShot = (here: Here) => camera("camera", here, here.shot?.scene, here.shot?.camera);
const NAMES: Options = TABLE.map(({ name, title }) => [name, title.en]);
const anyName = () => [pick("name", "What", NAMES)];
/** Nothing has to be given, but something should be. */
const which = (name: Name) => (_: Here, given: Given) => {
  const left = about(name)?.args.filter(({ needed }) => !needed) ?? [];
  if (left.some((arg) => arg.name in given)) return [];
  return [pick(WHICH, "What to change", words(left.map(byName)))];
};
/** Asks which job is meant, of those for which this makes sense. */
const job =
  (when: (job: Job) => boolean) =>
  ({ jobs }: Here) => {
    return [
      pick(
        "job",
        "Job",
        listed(jobs.filter(when), ({ title }) => title),
      ),
    ];
  };
const pointsOf = (here: Here) => here.paths[meant(here).placement?.id ?? ""]?.points ?? [];
/** Asks which point of the path of what is chosen is meant. */
const aPoint = (here: Here, arg = "point", as?: (id: string) => unknown) => {
  const all = pointsOf(here).map(({ id, name, t }, at): [string, string] => {
    const when = t === null ? "" : timeText(t, countOf(here.film));
    return [id, `Point ${at + 1} ${name ?? ""} ${when}`];
  });
  return pick(arg, "Point", all, undefined, as);
};
/** Asks which of the things that it is made of is meant. */
const aPart = (here: Here, all = meant(here).entity?.parts ?? []): Step => {
  const say = ({ part, name, kind }: Part) => `${name || part} (${kind})`;
  return pick(
    "part",
    "Which part",
    all.map((one) => [one.part, say(one)]),
  );
};
const inTime = (arg: string, label: string, time: Timed = "length"): Step => {
  return { arg, label: `${label}, like 2s or 1:12`, type: "time", time };
};
/** Any of the words, or a number. */
const pace = (here: Here): Step[] => {
  const as = (text: string) => (Number.isNaN(Number(text)) ? text : Number(text) / 3.6);
  return [aPoint(here), { arg: "to", label: "auto, even, slow or km/h", type: "text", as }];
};
/** Which value of what is chosen, and when. */
const aValue = (here: Here): Step[] => {
  const { entity } = meant(here);
  const surface = [
    "base_color",
    "specular_roughness",
    "base_metalness",
    "emission_luminance",
    "geometry_opacity",
  ];
  const parts = entity?.parts ?? [];
  const shapes = parts.filter((part) => measuresOf(part) !== undefined);
  const slots = [...new Set(shapes.map(({ material }) => material))];
  const own = (part: Part): Options => {
    const all: [string, string][] = [];
    if (part.part === entity?.camera)
      all.push(["body.lens", "Lens"], ["body.exposure.aperture", "Aperture"]);
    if (part.kind === "light")
      all.push(
        ["body.params.power", "Brightness"],
        ["body.params.temperature", "Temperature"],
        ["body.params.color", "Color of the light"],
      );
    if (shapeOf(part) === "shape.spot") all.push(["body.params.cone", "Cone"]);
    const of = part.part === MAIN ? "" : ` of ${part.name || part.part}`;
    return all.map(([field, label]) => [fieldOf(part.part, field), label + of]);
  };
  const looks = (slot: string): Options => {
    const of = slot === MAIN ? "" : ` of ${slot}`;
    return surface.map((name) => [`materials.${slot}.base.${name}`, name + of]);
  };
  const all: Options = [
    ...parts.flatMap(own),
    ...(shapes.length > 0
      ? ([
          ["at.s", "Size"],
          ["show.picture", "Seen"],
        ] as Options)
      : []),
    ...slots.flatMap(looks),
  ];
  return [pick("field", "Which value", all), inTime("t", "When")];
};
/** Asks which track or sound is meant, and what about it. Nobody knows them where none is seen. */
const heard =
  (arg: "track" | "clip" | "marker", more?: NonNullable<Way["ask"]>) =>
  (here: Here, given: Given): (Step | undefined)[] => {
    const { tracks = [], sounds = [] } = here.sounds ?? {};
    const all: Options = {
      track: () => tracks.map(({ track, name }): [string, string] => [track, name || track]),
      clip: () => sounds.map(({ sound, name }): [string, string] => [sound, name || sound]),
      marker: () => (here.markers ?? []).map((is): [string, string] => [is.marker, is.name]),
    }[arg]();
    if (all.length === 0 && !(arg in given)) return [undefined];
    return [
      pick(arg, { track: "Track", clip: "Sound", marker: "Marker" }[arg], all),
      ...(more?.(here, given) ?? []),
    ];
  };
const inRow = ({ state }: Job) => state !== "done" && state !== "failed";

const makeOne = (ko: string, one: string, given: object): Way => {
  const title = { ko: `${ko} 만들기`, en: `Make a ${one.toLowerCase()}` };
  const ask = ({ outline }: Here) => called(one, outline?.entities);
  return { name: "entity.create", title, given: { ...given }, ask };
};
/** What somebody has a name for. */
const named = (): Way[] => [
  ...Object.entries(kinds()).map(([name, { ko }]) => makeOne(ko, name, madeOf(name))),
  ...Object.entries(kinds()).flatMap(([name, { ko, kind }]): Way[] => {
    const title = { ko: `${ko} 붙이기`, en: `Attach a ${name.toLowerCase()}` };
    return kind ? [{ name: "entity.attach", title, given: madeOf(name), ask: () => [] }] : [];
  }),
  ...allCategories().flatMap((of) => (of.as ? [makeOne(of.ko, of.one, madeOf(of.as, of))] : [])),
  ...Object.values(defaults.value.nights).map((night): Way => {
    const title = { ko: night.label, en: night.says };
    return { name: "scene.applyLook", title, given: lookOf(night), ask: () => [] };
  }),
];

const format = (ko: string, en: string, step: (film: Here["film"]) => Step): Way => ({
  name: "film.setFormat",
  title: { ko: `${ko} 바꾸기`, en: `Change the ${en}` },
  ask: ({ film }) => [step(film)],
});
const pair = (text: string) => text.split("/").map(Number);
const pairs = (all: [number, number][], say: (one: [number, number]) => string): Options =>
  all.map((one) => [one.join("/"), say(one)]);
const sizes = () => pairs(filmSizes(), (size) => size.join("×"));
const aspects = ASPECTS.map(([name, one]): [string, string] => [one.join("/"), name]);

const aLevel = () => pick("level", "Which level", words(["base", "arm", "head", "hand", "fix"]));

const asks: { [name in Name]?: NonNullable<Way["ask"]> } = {
  ...Object.fromEntries(Object.keys(BY_ITSELF).map((name) => [name, () => []])),
  "film.setGrade": which("film.setGrade"),
  "view.look": which("view.look"),
  "export.how": which("export.how"),
  "view.quality": ({ now }) => {
    const sets = Object.keys(defaults.value.quality.sets);
    return [pick("quality", "How well", words(sets), now["view.quality"])];
  },
  "view.unfold": (here) => {
    const these = here.outline?.placements.filter(({ scene }) => scene === here.scene) ?? [];
    const all = here.outline ? numbered(here.outline, these) : [];
    const as = (id: string) => id || undefined;
    const usual = meant(here).placement?.id ?? "";
    return [pick("placement", "Whose row", [["", "The cameras"], ...all], usual, as)];
  },
  "placement.vary": which("placement.vary"),
  "plan.pan": which("plan.pan"),
  "plan.cut": () => [{ arg: "height", label: "Above how many meters", type: "number" }],
  "play.setRange": () => [inTime("from", "From when on"), inTime("to", "Until when")],
  "entity.setSourceInfo": which("entity.setSourceInfo"),
  "help.show": anyName,
  "all.choose": anyName,
  "camera.setRig": () => [
    aLevel(),
    pick("on", "Whether it does anything", YES_NO, undefined, (said: string) => said === "true"),
  ],
  "camera.addSpan": () => [aLevel(), inTime("t", "From when on")],
  "camera.aim": (here) => [
    ...(here.now["view.camera"] ? [] : camera("camera", here, here.scene)),
    { arg: "lens", label: "How long the lens is, in mm", type: "number" },
  ],
  "camera.setExposure": (here) => [
    ...(here.now["view.camera"] ? [] : camera("camera", here, here.scene)),
    { arg: "brighter", label: "How many stops brighter, or -1 for darker", type: "number" },
  ],
  "camera.setFocus": (here) => {
    const looks = here.now["view.camera"];
    const of = here.outline?.placements.find(({ id }) => id === looks) ?? meant(here).placement;
    const on = pick("target", "On what", targetsOf(here.outline, of));
    return [...(looks ? [] : camera("camera", here, here.scene)), on];
  },
  "scene.setExposure": () => [
    { arg: "ev", label: "Exposure value: 15 in the sun, 6 in a room", type: "number" },
  ],
  "scene.setDaylight": () => [
    { arg: "daylight", label: "Daylight: 1 is all of it, 0 none", type: "number" },
  ],
  "camera.follow": (here) => [
    pick("target", "What it follows", targetsOf(here.outline, meant(here).placement)),
    inTime("t", "When it stays where it is"),
  ],
  "shot.cutTo": ofShot,
  "shot.setCamera": ofShot,
  "shot.setCalc": () => [
    pick("name", "What is calculated", words(["color", "light", "shadow", "sky"])),
    { arg: "to", label: "Number of the way. 1 is the first there was", type: "number" },
  ],
  "view.camera": (here) => camera("id", here, here.scene, here.now["view.camera"]),
  "film.create": ({ outline }) => called("Film", outline?.films),
  "scene.create": ({ outline }) => called("Scene", outline?.scenes),
  "placement.drop": ({ outline }) => [pick("entity", "What", listed(outline?.entities, byName))],
  "scene.setSky": (here) => {
    const { sky, skyColor } = meant(here).scene ?? {};
    const as = (kind: string) => skyOf(kind, skyColor);
    return [pick("sky", "Behind everything", SKIES, sky, as)];
  },
  "scene.setHour": () => {
    const as = (hour: number) => hour * 3600;
    const label = "Hour of the day: 18.5 is half past six";
    return [{ arg: "time", label, type: "number", as }];
  },
  "sky.setWorld": () => {
    const all = Object.entries(defaults.value.worlds);
    const given = all.map(([name, { label }]): [string, string] => [name, label]);
    return [pick("given", "From where one looks", given)];
  },
  "sky.setSun": () => [
    { arg: "sun", label: "Which one, like sun or sun2", type: "text" },
    { arg: "power", label: "How many lux it has without air", type: "number" },
  ],
  "sky.deleteSun": () => [{ arg: "sun", label: "Which one, like sun or sun2", type: "text" }],
  "scene.setCorners": () => [
    { arg: "amount", label: "How dark corners are, from 0 to 10", type: "number" },
  ],
  "scene.setFog": () => [{ arg: "sight", label: "How many meters far one sees", type: "number" }],
  "scene.setSkyPhoto": () => [
    { arg: "turn", label: "How far it is turned to the right, in degrees", type: "number" },
  ],
  "scene.setPlainDay": () => [
    { arg: "lux", label: "How many lux come from its sun", type: "number" },
  ],
  "scene.deleteHour": () => [inTime("t", "At which moment of the scene")],
  // The buttons say which part of the film. Here it is one of the scene.
  "scene.removeTime": (_, { part }) =>
    part
      ? []
      : [
          inTime("from", "From which moment of the scene"),
          inTime("to", "Up to which moment of the scene"),
        ],
  "location.setEarth": () => [
    {
      arg: "latlong",
      label: "Degrees to the north and to the east, like 37.6 127",
      type: "numbers",
    },
  ],
  "scene.applySet": () => {
    const as = (name: string) => SETS.find((set) => set.name === name);
    return [pick("set", "Set", words(SETS.map(({ name = "" }) => name)), undefined, as)];
  },
  "entity.setCategory": (here) => {
    const usual = meant(here).entity?.category;
    return [pick("category", "Category", categories(usual), usual)];
  },
  "entity.setCruise": (here) => {
    const usual = Number(((meant(here).entity?.speed ?? 1) * 3.6).toFixed(1));
    const as = (kmh: number) => kmh / 3.6;
    return [{ arg: "speed", label: "How fast it goes, in km/h", type: "number", usual, as }];
  },
  "entity.setBody": (here, given) => {
    const { entity } = meant(here);
    const shapes = entity?.parts.filter((part) => measuresOf(part)) ?? [];
    const which = shapes.length > 1 ? [aPart(here, shapes)] : [];
    const part = shapes.find((one) => one.part === given.part) ?? shapes[0];
    const [row] = measuresOf(part) ?? [];
    const of = { id: entity?.id ?? "", entity, part };
    const as = (all: number[]) => (row?.args(of, all, 0) as { body?: object } | undefined)?.body;
    const label = [row?.label ?? []].flat().join(", ");
    return [...which, { arg: "body", label, type: "numbers", usual: row?.read(of), as }];
  },
  // A shape needs more, and the library has all of them.
  "entity.attach": () => [pick("kind", "What", words(["point", "camera", "light"]))],
  "entity.detach": (here) => [aPart(here)],
  "entity.setPart": (here, given) => {
    const parts = meant(here).entity?.parts ?? [];
    const usual = parts.find(({ part }) => part === given.part)?.p;
    return [aPart(here), { arg: "p", label: "Part x, y and z", type: "numbers", usual }];
  },
  "entity.setMaterial": (here) => {
    const as = (color: unknown) => ({ base_color: color });
    const usual = meant(here).entity?.color ?? GREY;
    return [{ arg: "values", label: "Color", type: "color", usual, as }];
  },
  "placement.rotate": (here) => {
    const usual = meant(here).placement?.turn?.e.map(String) ?? [];
    return [{ arg: "e", label: "Turn x, y and z in degrees", type: "numbers", usual }];
  },
  "placement.scale": (here, given) => {
    if ("flip" in given) return [];
    const as = (x: number) => [x, x, x];
    const s = meant(here).placement?.s;
    const usual = s?.every((x) => x === s[0]) ? s[0] : undefined;
    return [{ arg: "s", label: "How many times as big", type: "number", usual, as }];
  },
  "placement.align": () => [
    pick("axis", "Along", words(["x", "y", "z"]), "y"),
    pick("to", "What is in one line then", words(["start", "middle", "end"]), "middle"),
  ],
  "placement.distribute": () => [pick("axis", "Along", words(["x", "y", "z"]), "x")],
  "placement.turnBy": () => [
    { arg: "by", label: "By how many degrees", type: "number", usual: 90 },
    pick("axis", "Around", words(["x", "y", "z"]), "y"),
  ],
  "placement.growBy": () => [
    { arg: "by", label: "So many times as large", type: "number", usual: 2 },
  ],
  "placement.reorder": (here) => {
    const all = targetsOf(here.outline, meant(here).placement);
    const as = (id: string) => id || null;
    return [pick("after", "What it comes after", [["", "The beginning"], ...all], "", as)];
  },
  "placement.setLabel": (here) => {
    const usual = here.outline && placementName(here.outline, meant(here).placement?.id);
    return [{ arg: "label", label: "Its own name here", type: "text", usual }];
  },
  "placement.setShow": (here) => {
    const usual = String(!meant(here).placement?.shown);
    const as = (said: string) => (said ? said === "true" : undefined);
    const shadow = [["", "as before"], ...YES_NO] as typeof YES_NO;
    return [
      pick("picture", "Seen", YES_NO, usual, as),
      pick("shadow", "Throws a shadow", shadow, "", as),
    ];
  },
  "placement.setInside": (here, given) => {
    const { entity } = meant(here);
    const inside = insideOf(entity);
    const all = here.outline?.placements.filter(({ scene }) => scene === inside);
    const say = ({ id }: { id: string }) => placementName(here.outline as Outline, id);
    const one = pick("inside", "What in it", listed(all, say), undefined, (id: string) => [id]);
    const field = pick("field", "What is different here", [
      ["show.picture", "Seen"],
      ["at.p", "Where it is"],
      ["at.s", "How large it is"],
      ["label", "Its name"],
    ]);
    const is = all?.find(({ id }) => id === (given.inside as string[] | undefined)?.[0]);
    if (given.field === "show.picture") {
      const as = (said: string) => said === "true";
      return [one, field, pick("value", "Seen", YES_NO, String(!is?.shown), as)];
    }
    if (given.field === "label") {
      const usual = is && say(is);
      return [one, field, { arg: "value", label: "Its name here", type: "text", usual }];
    }
    const usual = (given.field === "at.s" ? is?.s : is?.p) ?? undefined;
    const value: Step = { arg: "value", label: "x, y and z", type: "numbers", usual };
    return [one, field, ...(given.field ? [value] : [])];
  },
  "placement.setParent": (here) => {
    const placement = meant(here).placement;
    const all = targetsOf(here.outline, placement);
    const usual = placement?.parent?.placement ?? "";
    const as = (id: string) => id || null;
    return [pick("parent", "To what", [["", "Nothing"], ...all], usual, as)];
  },
  "motion.setFacing": (here, { kind }) => {
    const target = pick("target", "At what", targetsOf(here.outline, meant(here).placement));
    return [pick("kind", "Where it looks", LOOKS), ...(kind === "at" ? [target] : [])];
  },
  "layer.add": ({ layers }) => called("Layer", layers),
  "layer.set": which("layer.set"),
  "clock.set": () => [inTime("shift", "How much later", "shift")],
  "clock.hold": () => [inTime("t", "From when on"), inTime("len", "How long")],
  "layer.fade": () => [inTime("t", "From when on"), inTime("len", "How long it takes")],
  "motion.setPointName": (here, { point }) => {
    const usual = pointsOf(here).find(({ id }) => id === point)?.name;
    return [aPoint(here), { arg: "name", label: "Name", type: "text", usual }];
  },
  "motion.setPointShape": (here) => [
    aPoint(here),
    pick("shape", "Shape", words(["auto", "corner", "free"])),
  ],
  "motion.movePoints": (here) => [
    aPoint(here, "points", (id) => [id]),
    { arg: "by", label: "How far along x, y and z in meters", type: "numbers" },
  ],
  "motion.insertPoint": (here) => [
    aPoint(here, "after"),
    { arg: "u", label: "How far to the next point, from 0 to 1", type: "number" },
  ],
  "motion.deletePoints": (here) => [aPoint(here, "points", (id) => [id])],
  "motion.setPointTime": (here) => [aPoint(here), inTime("t", "When")],
  "motion.clearPointTime": (here) => [aPoint(here)],
  "motion.setSpeed": (here) => {
    const as = (kmh: number) => kmh / 3.6;
    return [aPoint(here, "from"), { arg: "speed", label: "How fast, in km/h", type: "number", as }];
  },
  "motion.setArrive": pace,
  "motion.setLeave": pace,
  "motion.setStay": (here) => [aPoint(here), inTime("stay", "How long")],
  "motion.setValueKey": aValue,
  "motion.deleteKeys": aValue,
  "motion.setKeyShape": (here) => [
    ...aValue(here),
    pick("shape", "How it goes on", words(["auto", "line", "step", "jump", "free"])),
  ],
  "motion.moveKeys": () => [
    inTime("from", "Where the keys are now"),
    inTime("t", "Where they come to"),
  ],
  // Which ones are meant is said by pressing them.
  "motion.copyKeys": () => [undefined],
  "motion.paste": (here) => {
    const others = targetsOf(here.outline, meant(here).placement);
    return [pick("to", "Onto what", others, undefined, (id: string) => [id])];
  },
  "motion.stretch": () => [
    { arg: "rate", label: "Length, in %", type: "number", usual: 100, as: (x: number) => x / 100 },
  ],
  "motion.shift": () => [inTime("by", "How much later", "shift")],
  "point.choose": (here) => [aPoint(here)],
  "shot.trim": () => [
    pick("edge", "Which end", [
      ["end", "The end"],
      ["start", "The beginning"],
    ]),
    inTime("by", "How much later", "shift"),
  ],
  "shot.setTimeMap": () => [
    {
      arg: "rate",
      label: "Speed, in %",
      type: "number",
      usual: 100,
      as: (x: number) => fraction(x / 100),
    },
  ],
  "shot.again": (here) => camera("camera", here, meant(here).shot?.scene),
  "shot.roll": () => [inTime("by", "How much later", "shift")],
  "shot.slip": () => [inTime("by", "How much later in the scene", "shift")],
  "shot.slide": () => [inTime("by", "How much later in the film", "shift")],
  "shot.trimTo": () => [
    pick("side", "What goes away", [
      ["start", "What comes before"],
      ["end", "What comes after"],
      ["near", "What is shorter"],
    ]),
  ],
  "shot.reorder": (here) => {
    const { shot } = meant(here);
    const same = here.outline?.shots.filter(({ film, off }) => film === shot?.film && !off);
    const others = same?.filter(({ id }) => id !== shot?.id);
    const after = listed(others, ({ number }) => `After ${number}`);
    const as = (id: string) => id || null;
    return [pick("after", "Where", [["", "At the beginning"], ...after], undefined, as)];
  },
  "project.new": () => [pick("kind", "What it begins with", projectChoices())],
  "project.openEarlier": ({ projects }) => {
    const can = projects.filter(({ open, why }) => !open && !why);
    return [pick("project", "Project", listed(can, aboutProject))];
  },
  "project.downloadEarlier": ({ projects }) => [
    pick("project", "Project", listed(projects, aboutProject)),
  ],
  "job.pause": job((one) => inRow(one) && one.state !== "paused"),
  "job.resume": job(({ state }) => state === "paused"),
  "job.cancel": job(inRow),
  "job.retry": job(({ state }) => state === "failed"),
  "job.reorder": (here, { job: id }) => {
    const others = here.jobs.filter((one) => inRow(one) && one.id !== id);
    const before = listed(others, ({ title }) => `Before ${title}`);
    const as = (id: string) => id || undefined;
    return [
      ...job(inRow)(here),
      pick("before", "Where", [["", "At the end"], ...before], undefined, as),
    ];
  },
  "audio.setTrack": heard("track", which("audio.setTrack")),
  "audio.deleteTrack": heard("track"),
  // Nobody knows the hash of a file. `sound.add` is for people.
  "audio.addClip": () => [undefined],
  "audio.setClip": heard("clip", which("audio.setClip")),
  "audio.trimClip": heard("clip", which("audio.trimClip")),
  "audio.deleteClip": heard("clip"),
  "marker.set": heard("marker", which("marker.set")),
  "marker.delete": heard("marker"),
  "motion.goWith": (here) => {
    const all = (here.markers ?? []).filter(({ scene }) => scene !== null);
    const options = all.map((is): [string, string] => [is.marker, is.name]);
    return [pick("marker", "Which marker", options)];
  },
  "film.choose": ({ outline, now }) => [
    pick("id", "Film", listed(outline?.films, byName), now["film.choose"]),
  ],
  "view.choose": ({ outline, chosen, film }) => {
    const row = outline?.shots.filter((shot) => shot.film === film?.id);
    const shots = listed(row, (shot) => `Shot ${byNumber(shot)}`);
    return [pick("id", "What", [...listed(outline?.entities, byName), ...shots], chosen)];
  },
  "view.scene": ({ outline, now }) => {
    const all = [...listed(outline?.films, byName), ...listed(outline?.scenes, byNumber)];
    return [pick("id", "Film or scene", all, now["view.scene"])];
  },
};

const WAYS: Way[] = [
  format("프레임률", "frame rate", (film) =>
    pick("fps", "Frames per second", pairs(RATES, rate), film?.fps.join("/"), pair),
  ),
  format("영화 크기", "size of the film", (film) =>
    pick("size", "Size", sizes(), film?.size.join("/"), pair),
  ),
  format("화면비", "aspect ratio", (film) => {
    const usual = aspects.find(([, name]) => film && name === aspectOf(film.size))?.[0];
    return pick("aspect", "Aspect", aspects, usual, pair);
  }),
  format("시작 타임코드", "start timecode", (film) => {
    return { arg: "startTimecode", label: "Start", type: "text", usual: film?.startTimecode };
  }),
  ...Object.entries(asks).map(([name, ask]) => ({ name: name as Name, ask })),
];
export const waysNow = (): Way[] => [...named(), ...WAYS];
const YES_NO: Options = Object.entries({ true: "Yes", false: "No" });

/** How to ask for an argument of which nothing more is known than what the table says. */
function plainly(name: Name, arg: string, here: Here): Step | undefined {
  const { args = [], kind } = about(name) ?? {};
  const { is = "" } = args.find((one) => one.name === arg) ?? {};
  const { film, shot, ...others } = meant(here);
  const rows: Record<string, object | undefined> = {
    ...others,
    film: film && { ...film, ...film.grade, ...film.output },
    shot: shot && { ...shot, enabled: !shot.off },
  };
  const target = args.find(({ name }) => name in rows)?.name;
  const row = (target ? rows[target] : here.outline) as Given | undefined;
  const usual = here.now[name] ?? (kind === "command" ? row?.[arg] : undefined);
  const label = (HELP[name].args[arg] ?? "").replace(/\.$/, "");

  if (is.startsWith('"')) {
    const all = is.split(" or ").map((word) => JSON.parse(word));
    return pick(arg, label, words(all), usual);
  }
  if (is === "true or false") {
    return pick(arg, label, YES_NO, String(usual), (said: string) => said === "true");
  }
  if (is === "a time in flicks") return inTime(arg, label);
  if (is === "a text") return { arg, label, type: "text", usual };
  const number = /^a (list of \d, each a )?(whole )?number/.exec(is);
  return number ? { arg, label, type: number[1] ? "numbers" : "number", usual } : undefined;
}

/** What still has to be asked for. Nothing at all when only the list of all commands can. */
export function stepsOf(way: Way, here: Here, given: Given, which?: string): Step[] | undefined {
  const is = about(way.name);
  if (!is || is.kind === "question" || is.kind === "drag") return undefined;
  const has = fill(way.name, { ...way.given, ...given }, here, () => "new");
  const left = which ? [which] : is.args.filter(({ needed }) => needed).map(byName);
  const steps =
    way.ask && !which
      ? way.ask(here, has)
      : left.filter((arg) => !(arg in has)).map((arg) => plainly(way.name, arg, here));
  if (steps.includes(undefined)) return undefined;
  return steps.filter((step) => step !== undefined && !(step.arg in has)) as Step[];
}

/** The line that says what is done here, when a name has more than one. */
export function wayOf(name: Name, given: Given): Way {
  const same = ({ given: its = {} }: Way) =>
    Object.keys(its).every((key) => JSON.stringify(its[key]) === JSON.stringify(given[key]));
  return waysNow().find((way) => way.name === name && same(way)) ?? { name };
}
