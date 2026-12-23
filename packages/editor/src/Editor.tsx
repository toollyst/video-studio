import { useEffect, useRef, useState } from "react";
import { Engine } from "./bridge/engine.ts";
import { readFolder } from "./bridge/folder.ts";
import type { Command, Outline } from "./bridge/messages.ts";
import { apply } from "./bridge/outline.ts";
import { flicks } from "./bridge/time.ts";
import { Lists } from "./Lists.tsx";

const EMPTY = new TextEncoder().encode('{"format":"project/1","name":"Untitled"}');

/** A bare page that proves the engine runs. The real editor replaces it. */
export function Editor() {
  const place = useRef<HTMLDivElement>(null);
  const engine = useRef<Engine>(undefined);
  const [state, setState] = useState("starting");
  const [message, setMessage] = useState("Starting the engine…");
  const [seconds, setSeconds] = useState(0);
  const [outline, setOutline] = useState<Outline>();
  const [refused, setRefused] = useState("");
  const [can, setCan] = useState({ undo: false, redo: false });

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

  async function goTo(next: number) {
    setSeconds(next);
    try {
      await engine.current?.showSample(flicks(next));
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
      setState("failed");
    }
  }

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
      setRefused("");
      setOutline((old) => old && apply(old, said.changed));
      setCan(said);
      return true;
    } catch (error) {
      setRefused(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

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
          onChange={(event) => goTo(event.target.valueAsNumber)}
        />{" "}
        {seconds.toFixed(2)} s
      </label>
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
      {outline && <Lists outline={outline} run={run} />}
      {refused && <p role="alert">{refused}</p>}
    </main>
  );
}
