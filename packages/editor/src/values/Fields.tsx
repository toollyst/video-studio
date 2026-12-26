import {
  type ChangeEvent,
  type ComponentProps,
  type KeyboardEvent,
  memo,
  type PointerEvent,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Name } from "../bridge/messages.ts";
import { entered } from "../keys.ts";
import { useSteady } from "../use.ts";

/** What is not a number never becomes 0. JSON makes nothing of it, and the engine says so. */
export const numberIn = (text: string) => (text.trim() === "" ? Number.NaN : Number(text));

/**
 * Fields with something in them that would be gone with the page. What begins something new is
 * only typed for the button beside it.
 */
export const UNSENT = '[data-unsent]:not([data-do="entity.create"], [data-do="all.type"])';

type Typing = HTMLInputElement | HTMLTextAreaElement;
type Typed = {
  text: string;
  /** What was on its way when this was typed, and what was there. */
  over: (string | undefined)[];
  field: Typing;
  /** `alone` is whether Alt was held with Enter. */
  send: (text: string, alone: boolean) => Promise<boolean>;
};

/**
 * What is typed in a field until it is sent, to what it was typed for. That happens once: with
 * Enter, when something else is pressed, or when the field is left or goes away. Escape drops
 * it. When it is refused, or changes in another way, the field shows what is there, and with
 * `keeps` what was refused stays. `beside` counts what is on its way from here and beside it.
 */
export function useTyped(
  is: string,
  send: Typed["send"],
  keeps = false,
  beside?: RefObject<number>,
) {
  const [typed, setTyped] = useState<Typed>();
  /** The same, as long as it is not sent. React does not tell a field that goes away of its end. */
  const held = useRef<Typed>(undefined);
  /** What is on its way. */
  const going = useRef<string>(undefined);
  const now = typed?.over.includes(is) ? typed : undefined;
  useLayoutEffect(() => {
    const mine = held.current;
    if (!mine || mine.over.includes(is)) return;
    // What is taken beside it can change this one as well, and a hand is still typing here.
    held.current = beside?.current ? { ...mine, over: [going.current, is] } : undefined;
    setTyped(held.current);
  }, [is, beside]);
  const go = useCallback(
    async (alone = false) => {
      const mine = held.current;
      held.current = undefined;
      if (!mine || mine.text === (mine.over[0] ?? mine.over[1])) return;
      going.current = mine.text;
      const done = await mine.send(mine.text, alone);
      going.current = undefined;
      if (done || !keeps) setTyped((typed) => (typed === mine ? undefined : typed));
    },
    [keeps],
  );
  useEffect(() => () => void go(), [go]);
  useEffect(() => {
    // The field is only left after this, and by then a hand has begun something else. A screen
    // reader can press without a pointer or moving the focus, and that click has no `detail`. The
    // one of a hand comes after its press, and anywhere when it marked letters.
    const press = ({ type, target, detail }: UIEvent) =>
      (type === "pointerdown" || !detail) && target !== typed?.field && go();
    const all = new AbortController();
    const early = { capture: true, signal: all.signal };
    const page = typed?.field.ownerDocument;
    for (const how of ["pointerdown", "click"] as const) page?.addEventListener(how, press, early);
    return () => all.abort();
  }, [typed, go]);
  const hold = (next: Typed | undefined) => {
    held.current = next;
    setTyped(next);
  };
  return {
    value: now?.text ?? is,
    "data-unsent": (now && now.text !== is) || undefined,
    onChange: ({ target }: ChangeEvent<Typing>) =>
      hold({ text: target.value, over: [going.current, is], field: target, send }),
    onKeyDown: ({ nativeEvent, currentTarget }: KeyboardEvent) => {
      if (entered(nativeEvent, "Escape")) hold(undefined);
      if (!entered(nativeEvent) || currentTarget.tagName === "TEXTAREA") return;
      // What was refused can be tried again.
      if (going.current === undefined) held.current ??= now;
      go(nativeEvent.altKey);
    },
    onBlur: () => void go(),
  };
}

type FieldsProps = {
  labels: string[];
  values: string[];
  does: Name;
  /** `alone` is whether Alt was held with Enter, and `at` which one of them was typed. */
  enter: (texts: string[], alone: boolean, at: number) => Promise<boolean>;
  /** Numbers can also be changed by dragging their names, by so much from where they were. */
  slide?: (at: number) => Slide;
  /** The id of a `datalist` with texts to choose from. */
  list?: string | undefined;
  /** What stands in an empty field. */
  hint?: string | undefined;
};
type Slide = Pick<Drag, "commit" | "cancel"> & { update: (by: number) => void };

/**
 * Texts that belong together. Each is sent with the others as they are by then, so `enter` is
 * over when what it did can be seen in `values`.
 */
export function Fields(props: FieldsProps) {
  const { labels, values, does, slide, list, hint } = props;
  const newest = useRef(props);
  useLayoutEffect(() => {
    newest.current = props;
  });
  const going = useRef(0);
  const last = useRef<Promise<unknown>>(Promise.resolve());
  /** One after another, or the second would bring back what was there before the first. */
  const send = useSteady((at: number, text: string, alone: boolean) => {
    going.current++;
    const sent = last.current.then(async () => {
      const before = newest.current;
      const values = before.values.with(at, text);
      const done = await before.enter(values, alone, at);
      // Fields that went away meanwhile do not hear what is there now.
      if (done && newest.current === before) newest.current = { ...before, values };
      return done;
    });
    last.current = sent.catch(() => {}).finally(() => going.current--);
    return sent;
  });
  /** A hand that drags comes after what was typed, too. */
  const begin = useSteady(async (at: number) => {
    await last.current;
    return newest.current.slide?.(at);
  });
  return labels.map((label, at) => (
    <Named
      key={label}
      {...{ label, at, does, list, hint, going, send, begin }}
      is={values[at] ?? ""}
      slides={slide !== undefined}
    />
  ));
}

type NamedProps = Pick<FieldsProps, "does" | "list" | "hint"> & {
  label: string;
  at: number;
  is: string;
  slides: boolean;
  going: RefObject<number>;
  send: (at: number, text: string, alone: boolean) => Promise<boolean>;
  begin: (at: number) => Promise<Slide | undefined>;
};

/** One of them with its name. It is only drawn again when it is another text itself. */
const Named = memo(function Named(props: NamedProps) {
  const { label, at, is, does, list, hint, slides, going, send, begin } = props;
  return (
    <span>
      {slides ? <Handle name={label} begin={() => begin(at)} /> : label}{" "}
      <Field
        aria-label={label}
        is={is}
        send={(text, alone) => send(at, text, alone)}
        beside={going}
        list={list}
        placeholder={hint}
        does={does}
      />{" "}
    </span>
  );
});

type FieldProps = {
  is: string;
  send: Typed["send"];
  beside: RefObject<number>;
  does: Name;
} & ComponentProps<"input">;

function Field({ is, send, beside, does, ...about }: FieldProps) {
  return <input {...about} {...useTyped(is, send, false, beside)} data-do={does} />;
}

/** How much one pixel is, in meters. */
const PIXEL = 0.01;

/** The name of a number. Dragging it to the side changes the number. */
function Handle({ name, begin }: { name: string; begin: () => Promise<Slide | undefined> }) {
  const held = useRef<{ slide: ReturnType<typeof begin>; from: number }>(undefined);
  // When the name goes away, nobody can let go of it any more.
  useEffect(() => () => void held.current?.slide.then((slide) => slide?.cancel()), []);
  const end = (how: "commit" | "cancel") => () => {
    held.current?.slide.then((slide) => slide?.[how]());
    held.current = undefined;
  };
  const down = (event: PointerEvent) => {
    if (event.button !== 0 || held.current) return;
    // Then the hand may leave the name, and the page.
    event.currentTarget.setPointerCapture(event.pointerId);
    held.current = { slide: begin(), from: event.clientX };
  };
  const move = (event: PointerEvent) => {
    const { slide, from } = held.current ?? {};
    if (from === undefined) return;
    const by = (event.clientX - from) * PIXEL;
    slide?.then((slide) => slide?.update(by));
  };
  return (
    <span
      data-do="drag.begin"
      style={{ cursor: "ew-resize", touchAction: "none", userSelect: "none" }}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={end("commit")}
      onPointerCancel={end("cancel")}
    >
      {name}
    </span>
  );
}
