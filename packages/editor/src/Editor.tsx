import { useEffect, useRef, useState } from "react";
import { Engine } from "./bridge/engine.ts";
import { readFolder } from "./bridge/folder.ts";
import type { Outline } from "./bridge/messages.ts";
import { FLICKS_PER_SECOND, flicks } from "./bridge/time.ts";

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
      setMessage(empty.name);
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
      setMessage(opened.name);
    } catch (error) {
      setRefused(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <main data-state={state}>
      <p role="status">{message}</p>
      <div ref={place} />
      <label>
        Time{" "}
        <input
          type="range"
          min={0}
          max={10}
          step={0.01}
          value={seconds}
          disabled={state !== "ready"}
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
            disabled={state !== "ready"}
            onChange={(event) => openFolder(event.target)}
          />
        </label>
      </p>
      {refused && <p role="alert">{refused}</p>}
      {outline && <Lists outline={outline} />}
    </main>
  );
}

function Lists({ outline }: { outline: Outline }) {
  const shots = outline.films.flatMap((film) => film.shots);
  return (
    <>
      <h2>Entities</h2>
      <ul aria-label="Entities">
        {outline.entities.map(({ id, name, category }) => (
          <li key={id}>
            {name} ({category})
          </li>
        ))}
      </ul>
      <h2>Scenes</h2>
      <ul aria-label="Scenes">
        {outline.scenes.map(({ id, number, name }) => (
          <li key={id}>
            {number} {name}
          </li>
        ))}
      </ul>
      <h2>Shots</h2>
      <ul aria-label="Shots">
        {shots.map(({ id, number, length }) => (
          <li key={id}>
            {number} · {(length / FLICKS_PER_SECOND).toFixed(2)} s
          </li>
        ))}
      </ul>
      {outline.notices.map(({ file, line, say }) => (
        <p key={`${file} ${line} ${say}`}>
          {file}, line {line}: {say}
        </p>
      ))}
    </>
  );
}
