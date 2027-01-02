import type { When } from "@kopfkino/api/table";
import { about } from "./all/app.ts";
import { newId } from "./bridge/id.ts";
import type { Answers, Job, Name, Outline, Path, Project, Refused } from "./bridge/messages.ts";
import type { OnPath } from "./move/path.ts";
import { byId, chosenIn } from "./names.ts";

export type Given = Record<string, unknown>;

/**
 * What does these finds the rest itself, from what is seen or chosen at that moment. Beside each
 * is what still has to be given.
 */
export const BY_ITSELF: Partial<Record<Name, string[]>> = {
  "camera.createFromView": [],
  "entity.groupFrom": [],
  "find.show": ["id"],
  "history.undoThis": [],
  "marker.add": [],
  "motion.drawPath": [],
  "motion.evenSpeed": [],
  "motion.setPointAt": [],
  "placement.align": ["axis", "to"],
  "placement.distribute": ["axis"],
  "placement.drop": ["entity"],
  "placement.duplicate": [],
  "placement.pin": [],
  "placement.pinOthers": [],
  "placement.setShow": [],
  "placement.toGround": [],
  "placement.ungroup": [],
  "placement.unpin": [],
  "shot.add": [],
  "shot.cutTo": ["camera"],
  "shot.insert": [],
  "shot.join": [],
  "shot.overwrite": [],
  "shot.replace": [],
  "shot.roll": ["by"],
  "shot.rollTo": [],
  "shot.split": [],
  "shot.trimTo": ["side"],
};
/** These are about a panel that is not on the page from the start. */
const PANELS = /^(all|defaults|export|find|help)\.|^(jobs\.show|project\.list|scene\.applySet)$/;

/** Whether each of these is so right now. */
export type Facts = Record<When, boolean>;

/** What to say when it is not so. */
export const WHY: Record<When, string> = {
  engine: "The engine is not running",
  entity: "Choose a thing first",
  placement: "Choose something in a scene first",
  shot: "Choose a shot first",
  scene: "There is no scene on screen",
  film: "There is no film yet",
  chosen: "Choose something first",
  joint: "Choose the place between two shots first",
  shape: "Only a shape has this",
  moves: "It does not move",
  group: "Only something that is made of others has this",
  inside: "This is not in anything else",
  here: "It is not in the scene on screen",
  anyScene: "There is no scene yet",
  stage: "There is no scene on screen",
  sceneSeen: "A film is seen now",
  filmSeen: "No film is seen now",
  camera: "There is no camera in this scene",
  undo: "Nothing was done yet",
  redo: "Nothing was taken back",
  around: "Nobody looked around",
  beside: "There is only one picture in this room",
  small: "There is no small picture in this room",
  plan: "There is no plan on screen",
  folder: "This browser cannot write to a folder",
  again: "No folder from an earlier visit is known",
  saved: "Nothing is saved",
  exporting: "Nothing is being exported",
  job: "There is no job in the list",
  dragging: "Only while something is dragged",
  drawing: "Nobody draws a way now",
  asked: "Nobody asks which shots change",
  aimed: "Nobody looks through a camera now",
  trimming: "Begin to trim with the keys first",
  list: "The list of all commands is closed",
  later: "Not here yet",
};

/** Why it cannot be done now. Whatever somebody gives with it does not have to be chosen. */
export function why(name: Name, facts: Facts, given: object = {}): string | undefined {
  const words = (about(name)?.when ?? []) as When[];
  const word = words.find((word) => !facts[word] && !(word in given));
  return word && WHY[word];
}

/** What is there, chosen and seen right now. What a button does follows from it. */
export type Here = {
  outline: Outline | undefined;
  chosen: string;
  /** What is on screen: a scene, a shot, and the film whose shots are shown. */
  scene: string | undefined;
  shot: Outline["shots"][number] | undefined;
  film: Outline["films"][number] | undefined;
  paths: Partial<Record<string, Path>>;
  /** What is chosen of one of them. */
  on: OnPath | undefined;
  /** What lies on what of all that moves the first of these, and which one is meant. */
  layers: { id: string; name: string }[];
  layer: string | undefined;
  jobs: Job[];
  /** What is kept in the browser. */
  projects: Project[];
  /** The sounds of the film and their tracks, where they are on screen, and the chosen one. */
  sounds: Exclude<Answers["film.sounds"], Refused> | undefined;
  sound: string;
  /** The markers of the film on screen, and the chosen one. */
  markers: Exclude<Answers["film.markers"], Refused>["markers"] | undefined;
  marker: string;
  /** What is chosen of what the page keeps itself. */
  now: Partial<Record<Name, string>>;
};

/** The records that are meant when nobody says which, by what an argument calls them. */
export function meant({
  outline,
  chosen,
  scene,
  film,
  layer,
}: Pick<Here, "outline" | "chosen" | "scene" | "film"> & Partial<Pick<Here, "layer">>) {
  const { entity, placements } = chosenIn(outline, chosen);
  const shot = byId(outline?.shots ?? [], chosen);
  const here = byId(outline?.scenes ?? [], scene);
  return {
    entity,
    placement: placements[0],
    shot,
    scene: here,
    location: byId(outline?.locations ?? [], here?.location),
    film,
    layer: layer === undefined ? undefined : { id: layer },
  };
}

/** Everything that nobody has to be asked for: what is given, what is meant, and new ids. */
export function fill(name: Name, given: Given, here: Here, fresh = newId): Given {
  const all: Partial<Record<string, { id: string }>> = meant(here);
  // The camera on screen is the one to change, whatever is chosen.
  if (name === "shot.setCamera") all.shot = here.shot;
  const isAim = /^camera\.(aim|setExposure|setFocus|deleteFocus)$/.test(name);
  const camera = isAim && here.now["view.camera"];
  if (camera) all.camera = { id: camera };
  if (name.startsWith("audio.")) {
    const clip = here.sounds?.sounds.find(({ sound }) => sound === here.sound);
    if (clip) Object.assign(all, { clip: { id: clip.sound }, track: { id: clip.track } });
  }
  if (name.startsWith("marker.") && here.marker) all.marker = { id: here.marker };
  const { placement = "", points: [id = ""] = [] } = here.on ?? {};
  const onPath =
    id && /^motion\.(goWith|.+Points?(Name|Shape|Time)?|set(Speed|Arrive|Leave|Stay))$/.test(name);
  const point = { id };
  if (onPath)
    Object.assign(all, { placement: { id: placement }, point, after: point, from: point });
  // Values change where something stands.
  if (name.startsWith("motion.")) all.of = all.placement;
  if (name === "motion.paste") all.from = all.placement;
  const args = about(name)?.args ?? [];
  return Object.fromEntries(
    args.flatMap(({ name, is, needed }) => {
      if (name in given) return [[name, given[name]]];
      // A new scene also needs a new place.
      if (is.startsWith("a new ")) return [[name, fresh(is.slice(6, 8))]];
      if (onPath && name === "points") return [[name, here.on?.points]];
      const id = needed && all[name]?.id;
      return id ? [[name, id]] : [];
    }),
  );
}

/** Whether it can be done without the panels that come later, and without asking for anything. */
export function goesAlone(name: Name, given: Given, here: Here): boolean {
  if (PANELS.test(name)) return false;
  const has = fill(name, given, here, () => "new");
  const needed = about(name)?.args.flatMap(({ name, needed }) => (needed ? [name] : [])) ?? [];
  return (BY_ITSELF[name] ?? needed).every((arg) => arg in has);
}

/** Says which problem it is, wherever it is in the list and whatever things are called. */
export const whichOf = (one: Answers["project.problems"]["problems"][number]): string =>
  // The file too, since what moves in two scenes has the same id in both.
  [one.rule, one.of ?? one.line, one.file, ...one.path].join(" ");
