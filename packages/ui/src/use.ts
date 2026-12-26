import { useCallback, useLayoutEffect, useRef } from "react";
import { same } from "./same.ts";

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
