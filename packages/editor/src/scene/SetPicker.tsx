import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { kindOf } from "../names.ts";
import blocks from "../sets/blocks.json";

const SETS: SetFile[] = [blocks];

/** What the page reads in a set. The rest is for the engine. */
export type SetFile = { name?: string; entities?: { category?: string }[] };

type Props = {
  outline: Outline;
  scene: string;
  /** The placements that came with the new project: a floor and a sun. */
  made: string[];
  run: (command: Command) => Promise<boolean>;
  refuse: (why: string) => void;
};

/** Sets to begin a scene with. Only there while nothing was put into the scene. */
export function SetPicker({ outline, scene, made, run, refuse }: Props) {
  if (!isEmpty(outline, scene, made)) return null;
  const put = (set: SetFile) => run(putIn(outline, scene, made, set, newId("sd")));
  async function read(input: HTMLInputElement) {
    const file = input.files?.[0];
    if (!file) return;
    try {
      await put(JSON.parse(await file.text()));
    } catch {
      refuse(`${file.name} is not a set`);
    }
    // So that choosing the same file again counts as a change.
    input.value = "";
  }
  return (
    <fieldset>
      <legend>Choose a set</legend>
      {SETS.map((set) => (
        <button key={set.name} type="button" data-do="scene.applySet" onClick={() => put(set)}>
          {set.name}
        </button>
      ))}{" "}
      <label>
        From a file…{" "}
        <input
          type="file"
          accept=".json"
          data-do="scene.applySet"
          onChange={(event) => read(event.target)}
        />
      </label>
    </fieldset>
  );
}

/** Whether there is nothing but cameras and what came with the new project. */
export function isEmpty(outline: Outline, scene: string, made: string[]): boolean {
  const here = outline.placements.filter((one) => one.scene === scene);
  return here.every(({ id, entity }) => made.includes(id) || kindOf(outline, entity) === "camera");
}

/**
 * Puts a set into a scene as one step. A floor or a sun that came with the new project goes
 * when the set brings its own, and the camera of the first shot goes to where the set has one.
 */
export function putIn(
  outline: Outline,
  scene: string,
  made: string[],
  set: SetFile,
  seed: string,
): Command {
  const brings = new Set(set.entities?.map(({ category }) => category));
  const category = (entity: string) => outline.entities.find(({ id }) => id === entity)?.category;
  const here = outline.placements.filter((one) => one.scene === scene);
  const gone = here.filter(
    ({ id, entity, pinned }) => made.includes(id) && !pinned && brings.has(category(entity)),
  );
  const shots = outline.films.flatMap(({ id }) => outline.shots.filter((one) => one.film === id));
  const seenBy = shots.find((shot) => shot.scene === scene && shot.camera)?.camera;
  const camera = here.find(({ id, pinned, moves }) => id === seenBy && !pinned && !moves)?.id;
  const commands = [
    ...gone.map(({ id }) => ({ name: "placement.delete", args: { placement: id } })),
    { name: "scene.applySet", args: { scene, set, seed, camera } },
  ];
  return { name: "batch", args: { name: "Put in a set", commands } };
}
