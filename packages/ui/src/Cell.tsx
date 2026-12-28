import {
  type ComponentProps,
  type KeyboardEvent,
  type MouseEvent,
  memo,
  type RefObject,
  useLayoutEffect,
  useRef,
} from "react";
import { type Slide, useHand } from "./hand.ts";
import { entered, type Typed, useTyped } from "./typed.ts";
import { useSteady } from "./use.ts";

/** Which of them it is about, and whether Alt was held with Enter. */
export type By = { at: number; alone: boolean };
/** Whoever has it goes after all who had one before, and before all who get one later. */
export type Turn = { before: Promise<void>; done: () => void };

type Row<T, Its extends Turn> = {
  /**
   * What the values are about, when these fields can go on to something else: which moment, or
   * which of several. What was typed goes to what it was then, however long that takes.
   */
  about?: string | undefined;
  values: T[];
  /** What they are by now, when that can be something else than what is shown yet. */
  ask?: (() => Promise<T[] | undefined>) | undefined;
  /** What a text means, or nothing when it means none and whoever typed it was told why. */
  read: (
    text: string,
    was: T | undefined,
    turn: Its | undefined,
    at: number,
  ) => T | undefined | Promise<T | undefined>;
  enter: (values: T[], by: By, turn?: Its) => Promise<boolean>;
  /** When reading takes a while, what is done next has to wait for it. */
  turn?: (() => Its) | undefined;
};

/**
 * Values that belong together. Each is sent with the others as they are by then, so `enter` is
 * over when what it did can be seen in `values`.
 */
export function useRow<T, Its extends Turn = Turn>(row: Row<T, Its>) {
  /** The newest of what they are about now. What they were about before keeps its own. */
  const now = useRef(row);
  useLayoutEffect(() => {
    if (now.current.about === row.about) Object.assign(now.current, row);
    else now.current = row;
  });
  const going = useRef(0);
  const last = useRef<Promise<unknown>>(Promise.resolve());
  /** One after another, or the second would bring back what was there before the first. */
  const send = useSteady((at: number, text: string, alone: boolean) => {
    going.current++;
    const its = now.current;
    const turn = its.turn?.();
    const mine = async () => {
      await turn?.before;
      const asked = await its.ask?.();
      const is = await its.read(text, (asked ?? its.values)[at], turn, at);
      if (is === undefined) return false;
      const before = its.values;
      const values = (asked ?? before).with(at, is);
      const done = await its.enter(values, { at, alone }, turn);
      // What went away meanwhile does not hear what is there now.
      if (done && (its !== now.current || its.values === before)) its.values = values;
      return done;
    };
    const sent = last.current.then(mine).finally(turn?.done);
    last.current = sent.catch(() => {}).finally(() => going.current--);
    return sent;
  });
  return { now, going, last, send };
}

type CellProps = {
  label: string;
  at: number;
  is: string;
  does: string;
  list?: string | undefined;
  hint?: string | undefined;
  title?: string | undefined;
  /** Whether what is typed takes the place of all of it, also after Enter. */
  whole?: boolean | undefined;
  /** Whether nothing can be typed. */
  off?: boolean;
  going: RefObject<number>;
  send: (at: number, text: string, alone: boolean) => Promise<boolean>;
  /** When a hand can drag it: what the page calls that, and how it begins. */
  pulls?: string | undefined;
  begin?: ((at: number) => Promise<Slide>) | undefined;
};

/** A field with its name. It is only drawn again when it is another text itself. */
export const Cell = memo(function Cell(props: CellProps) {
  const { label, at, is, does, list, hint, title, whole, off, going, send, pulls, begin } = props;
  const box = useRef<HTMLSpanElement>(null);
  const input = () => box.current?.querySelector("input");
  const isIn = () => input()?.ownerDocument.activeElement === input();
  /** Whether nobody pressed or typed here since the last Enter. Then it is as if one came new. */
  const fresh = useRef(false);
  const come = () => {
    fresh.current = false;
    input()?.focus();
    input()?.select();
  };
  const hand = useHand(() => begin?.(at), come);
  // Another text loses what was selected.
  const again = useSteady(() => {
    if (fresh.current && isIn()) input()?.select();
  });
  const wholes = {
    "data-do": does,
    onKeyDown: ({ nativeEvent }: KeyboardEvent) => {
      fresh.current = entered(nativeEvent);
      again();
    },
    onInput: () => {
      fresh.current = false;
    },
    onMouseDown: (event: MouseEvent) => {
      if (event.target !== input() || isTyped(event)) return;
      // The browser would put the caret there, and sometimes only after the click.
      event.preventDefault();
      come();
    },
  };
  // Where somebody types already, a press puts the caret there and marks letters.
  const isTyped = ({ target }: { target: EventTarget }) =>
    target === input() && isIn() && !fresh.current;
  const hands = {
    ...hand,
    onPointerDown: (event: Parameters<typeof hand.onPointerDown>[0]) =>
      isTyped(event) || hand.onPointerDown(event),
    onMouseDown: (event: MouseEvent) => isTyped(event) || event.preventDefault(),
    style: { touchAction: "pan-y" },
  };
  return (
    <span
      ref={box}
      {...(whole && !off && wholes)}
      {...(pulls && !off && { ...hands, "data-do": pulls })}
    >
      {pulls && !off ? (
        <span style={{ cursor: "ew-resize", userSelect: "none" }}>{label}</span>
      ) : (
        label
      )}{" "}
      <Field
        aria-label={label}
        is={is}
        send={(text, alone) => send(at, text, alone)}
        beside={going}
        list={list}
        placeholder={hint}
        title={title}
        disabled={off}
        does={does}
        again={whole ? again : undefined}
      />{" "}
    </span>
  );
});

type FieldProps = {
  is: string;
  send: Typed["send"];
  beside: RefObject<number>;
  does: string;
  /** What comes after each time that it is drawn. */
  again?: (() => void) | undefined;
} & ComponentProps<"input">;

function Field({ is, send, beside, does, again, ...about }: FieldProps) {
  const typed = useTyped(is, send, false, beside);
  useLayoutEffect(() => again?.());
  return <input {...about} {...typed} data-do={does} />;
}
