import { useEffect, useRef, useState } from "react";
import type { App } from "../all/app.ts";
import { defaults } from "../defaults/defaults.ts";
import type { Body, Edge } from "./Blocks.tsx";

/** Whether somebody sees two pictures while shots are trimmed, and how. */
export function useTwo() {
  const usual = defaults.value.editor.twoUp;
  const [how, setHow] = useState({ on: usual.on, over: usual.over });
  /** What a hand holds. */
  const [held, setHeld] = useState<Edge | Body>();
  /** Whether something changed right now. Then both are smaller, so that they come at once. */
  const [changes, setChanges] = useState(false);
  const rests = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(rests.current), []);
  const changed = () => {
    setChanges(true);
    clearTimeout(rests.current);
    const { rests: after } = defaults.value.editor.twoUp;
    rests.current = setTimeout(() => setChanges(false), after * 1000);
  };
  const does = {
    "trim.two": ({ on, over }) =>
      setHow((is) => ({
        // Who wants one on the other wants to see them.
        on: on ?? (over == null ? !is.on : over || is.on),
        over: over ?? is.over,
      })),
  } satisfies Partial<App>;
  const most = changes ? defaults.value.editor.twoUp.wide : undefined;
  return { ...how, held, setHeld, changed, most, does };
}
