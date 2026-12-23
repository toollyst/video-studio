import { useEffect, useRef, useState } from "react";
import { Engine } from "./bridge/engine.ts";
import { flicks } from "./bridge/time.ts";

const EMPTY = JSON.stringify({ format: "project/1", name: "Untitled" });

/** A bare page that proves the engine runs. The real editor replaces it. */
export function Editor() {
  const place = useRef<HTMLDivElement>(null);
  const engine = useRef<Engine>(undefined);
  const [state, setState] = useState("starting");
  const [message, setMessage] = useState("Starting the engine…");
  const [seconds, setSeconds] = useState(0);

  useEffect(() => {
    // A canvas can be handed to a worker only once, so every start gets a new one.
    const canvas = document.createElement("canvas");
    canvas.width = 320;
    canvas.height = 180;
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
      const name = await started.open(EMPTY);
      await started.show(0);
      setMessage(name);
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
      await engine.current?.show(flicks(next));
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
      setState("failed");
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
    </main>
  );
}
