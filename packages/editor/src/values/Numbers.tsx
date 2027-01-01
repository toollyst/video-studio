import { type Mark, NumberCells } from "@kopfkino/ui";
import { use } from "react";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Name } from "../bridge/messages.ts";
import { type Count, called, countOf, movedBy, timeText } from "../bridge/time.ts";
import { CellsContext } from "./cells.ts";

export type As = Args["amount.read"]["as"];
/**
 * Times are in flicks. What begins at 0, a moment of the film, how long something is, and how much
 * later it comes.
 */
const TIMES = { moment: "scene", film: "moment", span: "length", shift: "shift" } as const;
type Timed = keyof typeof TIMES;
type Kind = { unit: string; step: number; show: (x: number) => string };

/** So many kilometers in an hour are one meter in a second. */
export const KMH = 3.6;
/** With so many places behind the point at most, and never -0. */
export const short = (x: number, places = 3) => String(Number(x.toFixed(places)) + 0);
/** The same for what somebody typed: what is not 0 does not look like it. */
export function brief(x: number, places: number): string {
  const is = short(x, places);
  // Less than that comes from calculating.
  return is === "0" && Math.abs(x) > 1e-6 ? String(Number(x.toPrecision(2))) : is;
}

/** `0.5` is `[1, 2]`. It is the simplest one that nobody can tell from the number. */
export function fraction(speed: number): [number, number] {
  const far = Math.abs(speed);
  let [above, below, before, under] = [Math.floor(far), 1, 1, 0];
  let rest = far - above;
  // Each step is the best of all with numbers of that size.
  while (Math.abs(far - above / below) > far * 1e-9 && rest > 0) {
    const next = Math.floor(1 / rest);
    rest = 1 / rest - next;
    [above, below, before, under] = [next * above + before, next * below + under, above, below];
  }
  return [Math.sign(speed) * above, below];
}

/** How each is shown, and how much of it one pixel is. All are in the units of the commands. */
export const KINDS: Record<As, Kind> = {
  length: { unit: "m", step: 0.01, show: String },
  angle: { unit: "°", step: 0.5, show: (x) => short(x) },
  lens: { unit: "mm", step: 0.1, show: String },
  temperature: { unit: "K", step: 10, show: String },
  speed: { unit: "km/h", step: 0.1 / KMH, show: (x) => (x * KMH).toFixed(1) },
  duration: { unit: "s", step: 0.01, show: (x) => x.toFixed(3) },
  percent: { unit: "%", step: 1, show: (x) => brief(x, 2) },
  number: { unit: "", step: 0.01, show: String },
};

export const FIXED: Mark = { sign: "●", says: "fixed" };
export const KEYED: Mark = { sign: "◆", says: "over time" };
export const CALCULATED: Mark = { sign: "ƒ", says: "calculated" };

export const TITLE =
  "3.2+50cm and (1+2)/4 can be typed. +12 is 12 more, -5 is below 0. Or drag it.";

/** How it came: by which of them, and by a hand that drags or by typing. */
export type How = {
  at: number;
  alone: boolean;
  hand: boolean;
  /** What it changes with, see `now`. */
  does: Name;
  /** For what has to be made for it. They stay the same as long as a hand drags. */
  ids: { take: string; layer: string };
};

const TIMED =
  "7:05 and 705 are 7 seconds and 5 frames, 7.2s and 173f can be typed too. +12 is 12 frames more.";
const LATER = `${TIMED} -12 is 12 frames below 0.`;
const BETWEEN = "between two frames";
/** Every fourth pixel is a frame. */
const timed = (count: Count, isFilm: (at: number) => boolean) => ({
  unit: "",
  step: 1 / 4,
  title: TIMED,
  show: (t: number, at: number) =>
    called(t, isFilm(at) ? { ...count, zero: count.start } : count).text,
  moved: (t: number, by: number) => movedBy(t, Math.round(by), count),
  more: (t: number) => {
    const { between, exact } = called(t, count);
    return { title: exact, ...(between && { mark: { sign: "~", says: `${BETWEEN}: ${exact}` } }) };
  },
});

/** Reads how long something typed for a button beside it is, in flicks. */
export function useLength() {
  const cells = use(CellsContext);
  return async (text: string) => (await cells?.time({ text, as: "length" }))?.t;
}

/** What a moment of a scene or a length is called in the frames of the film that is chosen. */
export function useTimeText() {
  const { count = countOf() } = use(CellsContext) ?? {};
  return (t: number) => timeText(t, count);
}

type NumbersProps = {
  /** What says which moment or which of several it is, when that can be another one next. */
  about?: string | undefined;
  as: As | Timed;
  /** Which of them is a moment of the film, when only one is. */
  inFilm?: number | undefined;
  labels: string[];
  /** Exactly. `NaN` is an empty field. */
  values: number[];
  does: Name;
  /** The arguments of `does` for these values, or nothing when they make no sense. */
  args: (values: number[], how: How) => object | undefined | Promise<object | undefined>;
  /** The command as it has to be by now, when only the engine knows. */
  now?: () => Promise<Name>;
  /** How each is shown, when that is not the same for all of them. */
  shows?: ((x: number, at: number) => string) | undefined;
  /** The shot on screen, when it is about the moment there. */
  seen?: string | undefined;
  /** What the change is over with. */
  after?: () => Promise<unknown>;
} & Partial<
  Pick<Kind, "unit" | "step" | "show"> &
    Pick<
      Parameters<typeof NumberCells>[0],
      "ask" | "hint" | "mark" | "off" | "empty" | "min" | "max"
    >
>;

/** Numbers of a command. Any of them can be typed with a unit, calculated and dragged. */
export function Numbers(props: NumbersProps) {
  const { as, inFilm, does, args, now, seen, after, show, shows, ...more } = props;
  const cells = use(CellsContext);
  const { drag, count = countOf() } = cells ?? {};
  const time = as in TIMES ? TIMES[as as Timed] : undefined;
  const isFilm = (at?: number) => as === "film" || (at !== undefined && at === inFilm);
  const kind = time ? timed(count, isFilm) : KINDS[as as As];
  // What it says of a number can mean something else by another one behind that.
  const says = show && ((x: number) => show(x));
  const how = (at: number, alone: boolean, hand: boolean, does: Name): How => {
    let made: How["ids"] | undefined;
    return {
      ...{ at, alone, hand, does },
      // Only when they are asked for: most commands make nothing that needs one.
      get ids() {
        made ??= { take: newId("tk"), layer: newId("ly") };
        return made;
      },
    };
  };
  return (
    <NumberCells
      title={TITLE}
      {...kind}
      show={shows ?? says ?? kind.show}
      {...(time === "shift" && { title: LATER })}
      {...more}
      does={does}
      read={async (text, is, turn, at) => {
        const now = Number.isNaN(is) ? {} : { now: is };
        const kind = isFilm(at) ? "moment" : time;
        if (kind) return (await turn?.time({ text, as: kind, ...now }))?.t;
        return turn?.read({ text, as: as as As, ...now });
      }}
      {...(cells && { turn: cells.turn })}
      enter={async (values, { at, alone }, turn) => {
        const by = how(at, alone, false, now ? await now() : does);
        const its = await args(values, by);
        const command = { name: by.does, args: its, seenShot: seen } as Command;
        const done = its && (await turn?.run(command));
        if (done) await after?.();
        return done ?? false;
      }}
      pulls="drag.begin"
      pull={
        drag &&
        ((at) => {
          const by = how(at, false, true, does);
          const held = drag(does, seen);
          const end = (how: "commit" | "cancel") => async () => {
            await held[how]();
            await after?.();
          };
          const update = (values: () => number[]) => held.update(() => args(values(), by));
          return { update, commit: end("commit"), cancel: end("cancel") };
        })
      }
    />
  );
}
