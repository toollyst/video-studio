import { Fragment, useState } from "react";
import { type By, Cell, type Turn, useRow } from "./Cell.tsx";
import type { Slide } from "./hand.ts";
import { useSteady } from "./use.ts";

/** A sign behind a value, and what it means. */
export type Mark = { sign: string; says: string };
/** Changes something as long as a hand moves. The values are asked for when it is their turn. */
export type Pull = {
  update: (values: () => number[]) => void;
  commit: () => Promise<unknown>;
  cancel: () => Promise<unknown>;
};

type NumberCellsProps<Its extends Turn> = {
  /** What they are about, when these fields can go on to something else. */
  about?: string | undefined;
  labels: string[];
  /** Exactly, however they are shown. `NaN` is an empty field. */
  values: number[];
  /** What they are by now, when that can be something else than what is shown yet. */
  ask?: (() => Promise<number[] | undefined>) | undefined;
  show: (x: number, at: number) => string;
  /** What else there is to say about each of them. */
  more?: ((x: number, at: number) => { title: string; mark?: Mark }) | undefined;
  /** Stands behind them. */
  unit?: string;
  mark?: Mark | undefined;
  /** What the page calls that which they do. */
  does: string;
  hint?: string | undefined;
  title?: string | undefined;
  /** Why nothing can be typed. */
  off?: string | undefined;
  /** Whether an empty field says something too. */
  empty?: boolean;
  /** What a text means, or nothing when whoever typed it was told why it means none. */
  read: (text: string, was: number, turn?: Its, at?: number) => Promise<number | undefined>;
  enter: (values: number[], by: By, turn?: Its) => Promise<boolean>;
  turn?: () => Its;
  /** How one of them is dragged, when it can be. */
  pull?: ((at: number) => Pull) | undefined;
  /** What the page calls that. */
  pulls?: string;
  /** How much one pixel is, and how far a hand gets. What is typed can go further. */
  step: number;
  /** What it is after so many steps, when that is not their sum. */
  moved?: ((x: number, steps: number) => number) | undefined;
  min?: number | undefined;
  max?: number | undefined;
};

/** Without what an `f64` adds far behind the point. */
const sum = (x: number, more: number) => Number((x + more).toPrecision(12));

function Sign({ sign, says }: Mark) {
  return (
    <span role="img" title={says} aria-label={says}>
      {sign}
    </span>
  );
}

/** Numbers that belong together. They can be typed, and dragged to the side. */
export function NumberCells<Its extends Turn>(props: NumberCellsProps<Its>) {
  const { about, labels, values, show, more, unit, mark, does, hint, off, empty } = props;
  const { ask, read, enter, turn } = props;
  const row = useRow<number, Its>({
    about,
    values,
    ask,
    read: (text, was = Number.NaN, turn, at) =>
      empty && !text.trim() ? Number.NaN : read(text, was, turn, at),
    enter,
    turn,
  });
  /** The number of the hand. Nobody asks for the others again as long as it moves. */
  const [held, setHeld] = useState<{ at: number; x: number }>();
  const begin = useSteady(async (at: number): Promise<Slide> => {
    const about = row.now.current;
    // It comes after what was typed.
    await row.last.current;
    const { pull, step, moved = sum } = props;
    const { min = Number.NEGATIVE_INFINITY, max = Number.POSITIVE_INFINITY } = props;
    const its = pull?.(at);
    let from: number[] | undefined;
    const now = (by: number) => {
      from ??= about.values;
      const x = moved(from[at] || 0, by * step);
      const within = Math.min(max, Math.max(min, x));
      setHeld({ at, x: within });
      return from.with(at, within);
    };
    const over = () => setHeld(undefined);
    return {
      update: (by) => its?.update(() => now(by)),
      commit: () => its?.commit().finally(over),
      cancel: () => its?.cancel().finally(over),
    };
  });
  return (
    <>
      {labels.map((label, at) => {
        const x = held?.at === at ? held.x : (values[at] ?? Number.NaN);
        const its = Number.isNaN(x) ? undefined : more?.(x, at);
        const title = its ? `${its.title}. ${props.title}` : props.title;
        return (
          <Fragment key={label}>
            <Cell
              {...{ label, at, does, hint, begin }}
              is={Number.isNaN(x) ? "" : show(x, at)}
              title={off ?? title}
              off={off !== undefined}
              going={row.going}
              send={row.send}
              pulls={props.pull && props.pulls}
              whole
            />
            {its?.mark && <Sign {...its.mark} />}{" "}
          </Fragment>
        );
      })}
      {unit} {mark && <Sign {...mark} />}{" "}
    </>
  );
}
