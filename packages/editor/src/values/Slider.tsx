import { useRef, useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Name } from "../bridge/messages.ts";

type SliderProps = {
  label: string;
  is: number;
  min: number;
  max: number;
  step: number;
  /** The command that a hand drags, and its arguments for a number. */
  does: Name;
  args: (value: number) => object;
  drag: (name: Name) => Drag;
};

/** One time that a slider is moved, by this key or by a hand. */
type Held = { drag: Drag; key: string | undefined; cancelled: boolean; over: boolean };

/** The keys that move a slider. */
const MOVES = /^(Arrow|Page|Home$|End$)/;

/**
 * A number that changes the picture while a hand moves it, and is one step when it lets go. That
 * is the same for a key that is held down.
 */
export function Slider({ label, is, min, max, step, does, args, drag }: SliderProps) {
  const held = useRef<Held>(undefined);
  /** The key that is down. */
  const key = useRef<string>(undefined);
  const [at, setAt] = useState<number>();
  const letGo = async () => {
    const mine = held.current;
    if (!mine || mine.over) return;
    mine.over = true;
    await mine.drag.commit();
    // The next one can have begun by now, and goes on from where this one was.
    if (held.current === mine) setAt(undefined);
  };
  const release = () => {
    key.current = undefined;
    letGo();
  };
  // What React calls a change comes with every move of the hand. This one comes at its end, but
  // also with every step of a key that is held down.
  const listen = (input: HTMLInputElement | null) => {
    const done = () => held.current?.key || letGo();
    input?.addEventListener("change", done);
    return () => input?.removeEventListener("change", done);
  };
  const move = (value: number) => {
    if (!held.current || held.current.over) {
      const by = { key: key.current, cancelled: false, over: false };
      held.current = { drag: drag(does), ...by };
    }
    // What was taken back stays so until whoever moved it lets go.
    if (held.current.cancelled) return;
    held.current.drag.update(args(value));
    setAt(value);
  };
  return (
    <input
      ref={listen}
      type="range"
      aria-label={`${label} slider`}
      data-do={does}
      {...{ min, max, step }}
      value={at ?? is}
      onChange={({ target }) => move(Number(target.value))}
      onKeyDown={(event) => {
        if (MOVES.test(event.key)) key.current = event.key;
        if (event.key !== "Escape" || !held.current || held.current.over) return;
        // The editor cancels every drag with this key.
        held.current.cancelled = true;
        setAt(undefined);
      }}
      onKeyUp={(event) => {
        if (key.current === event.key) key.current = undefined;
        if (held.current?.key === event.key) letGo();
      }}
      onPointerDown={release}
      onPointerUp={release}
      onBlur={release}
    />
  );
}
