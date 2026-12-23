import { useMemo, useState } from "react";
import { cameWith, newId } from "../bridge/id.ts";
import type { Args, Command, Outline } from "../bridge/messages.ts";
import { kindOf } from "../names.ts";
import blocks from "../sets/blocks.json";

const SETS: SetFile[] = [blocks];

/** What the page reads in a set. The rest is for the engine. */
export type SetFile = { name?: string; entities?: { category?: string }[] };

type Props = {
  outline: Outline;
  scene: string;
  run: (command: Command) => Promise<boolean>;
  refuse: (why: string) => void;
};

/** Sets to begin a scene with. Only there while nothing was put into the scene. */
export function SetPicker({ outline, scene, run, refuse }: Props) {
  // Until the answer is there, a second press would put a second one in.
  const [busy, setBusy] = useState(false);
  // There can be thousands of things, and this is asked at every frame.
  const empty = useMemo(() => isEmpty(outline, scene), [outline, scene]);
  if (!empty) return null;
  async function put(set: SetFile) {
    setBusy(true);
    await run(putIn(outline, scene, set, newId("sd")));
    setBusy(false);
  }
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
    <fieldset disabled={busy}>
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

/** Whether there is nothing but cameras and what came with the new project: a floor and a sun. */
export function isEmpty(outline: Outline, scene: string): boolean {
  const here = outline.placements.filter((one) => one.scene === scene);
  return here.every(
    ({ id, entity }) => kindOf(outline, entity) === "camera" || cameWith(scene, id),
  );
}

/**
 * Puts a set into a scene as one step. A floor or a sun that came with the new project goes
 * when the set brings its own, and the camera of the first shot goes to where the set has one.
 */
export function putIn(outline: Outline, scene: string, set: SetFile, seed: string): Command {
  // The camera of a new project is moved and never taken away.
  const brings = new Set(set.entities?.map(({ category }) => category));
  brings.delete("camera");
  const category = (entity: string) => outline.entities.find(({ id }) => id === entity)?.category;
  const here = outline.placements.filter((one) => one.scene === scene);
  const gone = here.filter(
    ({ id, entity, pinned }) =>
      cameWith(scene, id) && !pinned && brings.has(category(entity) ?? ""),
  );
  const shots = outline.films.flatMap(({ id }) => outline.shots.filter((one) => one.film === id));
  const seenBy = shots.find((shot) => shot.scene === scene && shot.camera)?.camera;
  const camera = here.find(({ id, pinned, moves }) => id === seenBy && !pinned && !moves)?.id;
  const commands: Args["batch"]["commands"] = [
    ...gone.map(({ id }) => ({ name: "placement.delete" as const, args: { placement: id } })),
    { name: "scene.applySet", args: { scene, set, seed, camera } },
  ];
  return { name: "batch", args: { name: "Put in a set", commands } };
}
