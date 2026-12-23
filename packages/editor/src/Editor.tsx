import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";
import { type Drag, drag } from "./bridge/drag.ts";
import { Engine } from "./bridge/engine.ts";
import { readFolder } from "./bridge/folder.ts";
import type { Command, Look, Outline } from "./bridge/messages.ts";
import { apply } from "./bridge/outline.ts";
import { flicks } from "./bridge/time.ts";
import { History } from "./History.tsx";
import { shortcut } from "./keys.ts";
import { Lists } from "./Lists.tsx";

const EMPTY = new TextEncoder().encode('{"format":"project/1","name":"Untitled"}');

const NOTHING: Look = { leftOut: [], where: {} };

/** A bare page that proves the engine runs. The real editor replaces it. */
export function Editor() {
  const place = useRef<HTMLDivElement>(null);
  const engine = useRef<Engine>(undefined);
  const [state, setState] = useState("starting");
  const [message, setMessage] = useState("Starting the engine…");
  const [seconds, setSeconds] = useState(0);
  /** What stands in the box for the time while it is typed. */
  const [typed, setTyped] = useState<string>();
  const [outline, setOutline] = useState<Outline>();
  const [refused, setRefused] = useState("");
  const [can, setCan] = useState({ undo: false, redo: false });
  const [changes, setChanges] = useState(0);
  const [chosen, setChosen] = useState("");
  const [view, setView] = useState({ scene: "", camera: "" });
  const [look, setLook] = useState(NOTHING);
  const { scene, cameras, camera } = seen(outline, view);
  const held = useRef<Drag>(undefined);

  useEffect(() => {
    // A canvas can be handed to a worker only once, so every start gets a new one.
    const canvas = document.createElement("canvas");
    canvas.width = 960;
    canvas.height = 540;
    canvas.style.width = "960px";
    canvas.style.height = "540px";
    place.current?.append(canvas);
    let gone = false;
    const fail = (why: string) => {
      if (gone) return;
      engine.current = undefined;
      setMessage(why);
      setState("failed");
    };

    (async () => {
      const started = await Engine.start(canvas);
      if (gone) return started.close();
      engine.current = started;
      started.onlost = fail;
      const empty = await started.open([{ path: "project.json", bytes: EMPTY }]);
      await started.showSample(0);
      setOutline(empty);
      setState("ready");
    })().catch((error: Error) => fail(error.message));

    return () => {
      gone = true;
      engine.current?.close();
      engine.current = undefined;
      canvas.remove();
    };
  }, []);

  // Whatever changes, the picture and the numbers follow together.
  useEffect(() => {
    if (state !== "ready" || !outline) return;
    const placements = outline.placements.filter(({ entity }) => entity === chosen);
    const show = async () => {
      if (!scene) {
        await engine.current?.showSample(flicks(seconds));
        return NOTHING;
      }
      return engine.current?.look({
        scene: scene.id,
        camera: camera?.id,
        flicks: flicks(seconds),
        placements: placements.map(({ id }) => id),
      });
    };
    show().then(
      (seen) => seen && setLook(seen),
      (error: Error) => {
        setMessage(error.message);
        setState("failed");
      },
    );
  }, [state, outline, chosen, scene, camera, seconds]);

  async function openFolder(input: HTMLInputElement) {
    const chosen = [...(input.files ?? [])];
    // So that choosing the same folder again counts as a change.
    input.value = "";
    if (chosen.length === 0) return;
    setRefused("");
    try {
      const opened = await engine.current?.open(await readFolder(chosen));
      if (!opened) return;
      setOutline(opened);
      setCan({ undo: false, redo: false });
      setChanges((count) => count + 1);
    } catch (error) {
      setRefused(error instanceof Error ? error.message : String(error));
    }
  }

  /** Everything that changes the project goes through here. Says whether it was done. */
  async function run(command: Command): Promise<boolean> {
    try {
      const said = await engine.current?.run(command);
      if (!said) return false;
      if ("refused" in said) {
        const { say, fix } = said.refused;
        setRefused(fix ? `${say} (${fix})` : say);
        return false;
      }
      // This one only follows a refusal, or a key that has nothing to do with one.
      if (command.name !== "drag.cancel") setRefused("");
      setOutline((old) => old && apply(old, said.changed));
      setCan(said);
      const looks = ["drag.begin", "drag.update", "drag.cancel"].includes(command.name);
      if (!looks) setChanges((count) => count + 1);
      return true;
    } catch (error) {
      setRefused(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

  const ask = useCallback(async (last: number) => {
    // When the engine is gone, the page says so already.
    return engine.current?.steps(last).catch(() => undefined);
  }, []);

  function startDrag(name: string): Drag {
    const started = drag(run, name);
    held.current = started;
    const end = (how: () => Promise<void>) => () => {
      if (held.current === started) held.current = undefined;
      return how();
    };
    return { ...started, commit: end(started.commit), cancel: end(started.cancel) };
  }

  /** Takes back the last thing that was done to the chosen entity or where it stands. */
  function undoThis() {
    if (!outline?.entities.some(({ id }) => id === chosen)) return;
    const places = outline.placements.filter(({ entity }) => entity === chosen);
    const records = [chosen, ...places.map(({ id }) => id)];
    run({ name: "history.undoThis", args: { records } });
  }

  const press = useEffectEvent((event: KeyboardEvent) => {
    if (held.current) {
      if (event.key !== "Escape") return;
      held.current.cancel();
      held.current = undefined;
      return;
    }
    const does = shortcut(event);
    if (!does) return;
    event.preventDefault();
    if (does === "undoThis") undoThis();
    else run({ name: `history.${does}` });
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => press(event);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  const ready = state === "ready";
  return (
    <main data-state={state}>
      <p role="status">{ready ? outline?.name : message}</p>
      <p>
        <button
          type="button"
          data-do="history.undo"
          disabled={!ready || !can.undo}
          onClick={() => run({ name: "history.undo" })}
        >
          Undo
        </button>{" "}
        <button
          type="button"
          data-do="history.redo"
          disabled={!ready || !can.redo}
          onClick={() => run({ name: "history.redo" })}
        >
          Redo
        </button>{" "}
        Changes are not saved yet.
      </p>
      <div ref={place} />
      <label>
        Time{" "}
        <input
          type="range"
          min={0}
          max={10}
          step={0.01}
          value={seconds}
          disabled={!ready}
          onChange={(event) => setSeconds(event.target.valueAsNumber)}
        />
      </label>{" "}
      <input
        type="number"
        step={0.01}
        aria-label="Seconds"
        data-do="view.time"
        value={typed ?? seconds}
        disabled={!ready}
        onChange={({ target }) => {
          setTyped(target.value);
          if (Number.isFinite(target.valueAsNumber)) setSeconds(target.valueAsNumber);
        }}
        onBlur={() => setTyped(undefined)}
      />{" "}
      s
      {scene && (
        <p>
          <Choice
            label="Scene"
            does="view.scene"
            value={scene.id}
            options={outline?.scenes.map(({ id, number, name }) => [id, `${number} ${name}`])}
            choose={(id) => setView({ scene: id, camera: "" })}
          />{" "}
          {camera ? (
            <Choice
              label="Camera"
              does="view.camera"
              value={camera.id}
              options={cameras.map(({ id, entity }) => [id, nameOf(outline, entity)])}
              choose={(id) => setView({ scene: scene.id, camera: id })}
            />
          ) : (
            "This scene has no camera"
          )}
        </p>
      )}
      {scene &&
        look.leftOut.map(({ placement, say }) => (
          <p key={placement + say}>
            Not shown yet:{" "}
            {nameOf(outline, outline?.placements.find(({ id }) => id === placement)?.entity)}: {say}
          </p>
        ))}
      <p>
        <label>
          Open a project folder{" "}
          <input
            type="file"
            multiple
            webkitdirectory=""
            data-do="project.open"
            disabled={!ready}
            onChange={(event) => openFolder(event.target)}
          />
        </label>
      </p>
      {outline && (
        <Lists
          outline={outline}
          chosen={chosen}
          choose={setChosen}
          where={look.where}
          undoThis={undoThis}
          drag={startDrag}
          run={run}
        />
      )}
      {outline && <History outline={outline} changes={changes} ask={ask} run={run} />}
      {refused && <p role="alert">{refused}</p>}
    </main>
  );
}

/** The scene and the camera that were chosen, or the first ones when those are not there. */
function seen(outline: Outline | undefined, view: { scene: string; camera: string }) {
  const scenes = outline?.scenes ?? [];
  const scene = scenes.find(({ id }) => id === view.scene) ?? scenes[0];
  const kinds = new Map(outline?.entities.map(({ id, kind }) => [id, kind]));
  const cameras = (outline?.placements ?? []).filter(
    (one) => one.scene === scene?.id && kinds.get(one.entity) === "camera",
  );
  const camera = cameras.find(({ id }) => id === view.camera) ?? cameras[0];
  return { scene, cameras, camera };
}

function nameOf(outline: Outline | undefined, entity: string | undefined): string {
  return outline?.entities.find(({ id }) => id === entity)?.name ?? "";
}

type ChoiceProps = {
  label: string;
  does: string;
  value: string;
  options: [id: string, name: string][] | undefined;
  choose: (id: string) => void;
};

function Choice({ label, does, value, options, choose }: ChoiceProps) {
  return (
    <label>
      {label}{" "}
      <select data-do={does} value={value} onChange={({ target }) => choose(target.value)}>
        {options?.map(([id, name]) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}
