import { type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Name } from "../bridge/messages.ts";
import { entered } from "../keys.ts";

/** What is not a number never becomes 0. JSON makes nothing of it, and the engine says so. */
export const numberIn = (text: string) => (text.trim() === "" ? Number.NaN : Number(text));

type FieldsProps = {
  labels: string[];
  values: string[];
  does: Name;
  enter: (texts: string[]) => Promise<boolean>;
  /** Numbers can also be changed by dragging their names, by so much from where they were. */
  slide?: (at: number) => Slide;
  /** The id of a `datalist` with texts to choose from. */
  list?: string | undefined;
};
type Slide = Pick<Drag, "commit" | "cancel"> & { update: (by: number) => void };

/**
 * Texts that belong together. Enter in any of them sends them all. After that, and when the
 * values change in another way, the fields show what is there.
 */
export function Fields({ labels, values, does, enter, slide, list }: FieldsProps) {
  const [typed, setTyped] = useState<{ over: string; texts: string[] }>();
  const over = values.join();
  const texts = typed?.over === over ? typed.texts : values;
  const press = async (event: KeyboardEvent) => {
    if (!entered(event.nativeEvent) || texts === values) return;
    await enter(texts);
    setTyped(undefined);
  };
  return labels.map((label, at) => (
    <span key={label}>
      {slide ? <Handle name={label} begin={() => slide(at)} /> : label}{" "}
      <input
        aria-label={label}
        value={texts[at]}
        list={list}
        data-do={does}
        data-unsent={texts.some((text, i) => text !== values[i]) || undefined}
        onChange={({ target }) => setTyped({ over, texts: texts.with(at, target.value) })}
        onKeyDown={press}
      />{" "}
    </span>
  ));
}

/** How much one pixel is, in meters. */
const PIXEL = 0.01;

/** The name of a number. Dragging it to the side changes the number. */
function Handle({ name, begin }: { name: string; begin: () => Slide }) {
  const held = useRef<{ slide: Slide; from: number }>(undefined);
  // When the name goes away, nobody can let go of it any more.
  useEffect(() => () => void held.current?.slide.cancel(), []);
  const end = (how: "commit" | "cancel") => () => {
    held.current?.slide[how]();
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
    if (from !== undefined) slide?.update((event.clientX - from) * PIXEL);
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
