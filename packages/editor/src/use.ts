import { useCallback, useMemo, useState, useSyncExternalStore } from "react";
import type { Engine } from "./bridge/engine.ts";
import type { Answers } from "./bridge/messages.ts";
import { UNFETCHED } from "./bridge/parts.ts";
import type { Watched } from "./bridge/watch.ts";
import { type Defaults, defaults } from "./defaults/defaults.ts";

const NOTHING: Watched<undefined> = { value: undefined, subscribe: () => () => {} };

/** A value of the engine as it is now. */
export function useValue<T>(watched: Watched<T> | undefined): T | undefined {
  const { subscribe } = watched ?? NOTHING;
  return useSyncExternalStore<T | undefined>(subscribe, () => watched?.value);
}

/** What is done where nobody says anything, as it is now. */
export const useDefaults = (): Defaults =>
  useSyncExternalStore(defaults.subscribe, () => defaults.value);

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

/**
 * The same, and until there is an answer about another moment the one from before. A field that went
 * away meanwhile would forget what somebody types.
 */
export function useLastly<Name extends keyof Answers>(
  engine: Engine | undefined,
  name: Name,
  args?: object,
): Answers[Name] | undefined {
  const is = useWatch(engine, name, args);
  const [last, setLast] = useState(is);
  if (is !== undefined && is !== last) setLast(is);
  return is ?? last;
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

type Of<Name extends keyof Answers> = Answers[Name] | undefined;

/**
 * What is in the project, and the frames of its films. When another one is opened, the one before
 * stays until both are known, so that nothing on the page goes away for a moment and moves what
 * is below it. The second says whether another one is on its way.
 */
export function useProjectSeen(
  engine: Engine | undefined,
): [[Of<"project.outline">, Of<"film.frames">[]], boolean] {
  const outline = useWatch(engine, "project.outline");
  const films = outline?.films.map(({ id }) => ({ film: id })) ?? [];
  const frames = useWatchEach(engine, "film.frames", films);
  const [last, setLast] = useState({ engine, outline, frames });
  const had = (id: string) => last.outline?.films.some((film) => film.id === id);
  const isOther = outline && last.outline && !outline.films.some(({ id }) => had(id));
  const isComing = !!isOther && last.engine === engine && frames.includes(undefined);
  if (!isComing && (last.outline !== outline || last.frames !== frames || last.engine !== engine)) {
    setLast({ engine, outline, frames });
  }
  return [isComing ? [last.outline, last.frames] : [outline, frames], isComing];
}

const seen = new WeakMap<Element, (is: boolean) => void>();
/** One for each window looks at everything in there. */
const looking = new WeakMap<Window, IntersectionObserver>();

/** Whether somebody can see what has this ref, or has to scroll to it first. */
export function useOnScreen(): [(at: Element | null) => (() => void) | undefined, boolean] {
  const [is, setIs] = useState(false);
  const ref = useCallback((at: Element | null) => {
    const there = at?.ownerDocument.defaultView;
    if (!at || !there) return;
    const look =
      looking.get(there) ??
      new there.IntersectionObserver((all) => {
        for (const { target, isIntersecting } of all) seen.get(target)?.(isIntersecting);
      });
    looking.set(there, look);
    seen.set(at, setIs);
    look.observe(at);
    return () => look.unobserve(at);
  }, []);
  return [ref, is];
}
