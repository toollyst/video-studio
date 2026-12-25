import { useCallback, useLayoutEffect, useMemo, useRef, useSyncExternalStore } from "react";
import type { Engine } from "./bridge/engine.ts";
import type { Answers } from "./bridge/messages.ts";
import { UNFETCHED } from "./bridge/parts.ts";
import { same } from "./bridge/same.ts";
import type { Watched } from "./bridge/watch.ts";

const NOTHING: Watched<undefined> = { value: undefined, subscribe: () => () => {} };

/** A value of the engine as it is now. */
export function useValue<T>(watched: Watched<T> | undefined): T | undefined {
  const { subscribe } = watched ?? NOTHING;
  return useSyncExternalStore<T | undefined>(subscribe, () => watched?.value);
}

/** Why something failed, but nothing when that was a part of the engine that came since. */
export function useStillWhy(engine: Engine | undefined, why: string): string {
  const isHere = useValue(engine?.parts)?.state === "here";
  return isHere && why.startsWith(UNFETCHED) ? "" : why;
}

/** The answer to a question as it is now. */
export function useWatch<Name extends keyof Answers>(
  engine: Engine | undefined,
  name: Name,
  args?: object,
): Answers[Name] | undefined {
  return useValue(engine?.watch(name, args));
}

/** The answers to the same question about many things. */
export function useWatchEach<Name extends keyof Answers>(
  engine: Engine | undefined,
  name: Name,
  each: object[],
): (Answers[Name] | undefined)[] {
  const key = JSON.stringify(each);
  const all = useMemo(() => {
    const all = (JSON.parse(key) as object[]).map((args) => engine?.watch(name, args) ?? NOTHING);
    let last: (Answers[Name] | undefined)[] = all.map(({ value }) => value);
    return {
      subscribe: (hear: () => void) => {
        const stops = all.map(({ subscribe }) => subscribe(hear));
        return () => {
          for (const stop of stops) stop();
        };
      },
      // React wants the same list as long as nothing in it is new.
      now: () => {
        if (all.some(({ value }, at) => value !== last[at])) last = all.map(({ value }) => value);
        return last;
      },
    };
  }, [engine, name, key]);
  return useSyncExternalStore(all.subscribe, all.now);
}

/** The value, with the objects of the last time wherever nothing in them is new. */
export function useSame<T>(value: T): T {
  const last = useRef(value);
  const now = same(last.current, value);
  useLayoutEffect(() => {
    last.current = now;
  });
  return now;
}

/** Always the same function, which does what the newest one does. */
export function useSteady<Args extends unknown[], Said>(does: (...args: Args) => Said) {
  const newest = useRef(does);
  useLayoutEffect(() => {
    newest.current = does;
  });
  return useCallback((...args: Args) => newest.current(...args), []);
}
