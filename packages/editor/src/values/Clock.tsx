import { Choice } from "@kopfkino/ui";
import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Command, Name, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useWatch } from "../use.ts";
import { useFilmTime } from "./film.ts";
import { fraction, Numbers, short, useLength, useTimeText } from "./Numbers.tsx";
import { type Now, useEnds } from "./OverTime.tsx";

/** How time goes for one thing alone, and which moment of its own it is at `t`. */
export function useClock(engine: Engine | undefined, placement: string, t = 0) {
  const said = useWatch(engine, "clock.of", { placement, t });
  if (!said || !("rate" in said)) return undefined;
  const speed = said.rate[0] / said.rate[1];
  const usual = !said.shift && speed === 1 && !said.hold.length && !said.step.length;
  return { ...said, speed, usual };
}

/** Said where there are lengths and speeds. */
export const IN_ITS_OWN = "Lengths and speeds are in its own time";
const BY_HAND: [string, string] = ["", "set by hand"];
const EVERY: [string, string][] = [
  ["1", "frame"],
  ["2", "2 frames"],
  ["3", "3 frames"],
  ["4", "4 frames"],
];

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: string;
  now: Now;
  run: (command: Command) => Promise<boolean>;
};

/** When it comes, how fast its time goes, and where it holds still. */
export function Clock({ engine, outline, placement, now, run }: Props) {
  // While it plays, all stays as it was when that began.
  const [t, setT] = useState(now.t);
  if (now.t !== undefined && now.t !== t) setT(now.t);
  const said = useClock(engine, placement, t);
  const [last, setLast] = useState(said);
  if (said && JSON.stringify(said) !== JSON.stringify(last)) setLast(said);
  const [frames, setFrames] = useState("4");
  const lengthOf = useLength();
  const textOf = useTimeText();
  const ends = useEnds(engine, now);
  const seen = { engine, film: now.film?.id, scene: now.scene, shot: now.moment?.shot };
  const film = useFilmTime(seen, last?.hold.map(({ t }) => t ?? 0) ?? []);
  if (!last) return null;
  const { shift, speed, hold, step, own } = last;
  const fps = outline.films.find(({ id }) => id === now.film?.id)?.fps ?? [24, 1];
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  const tell = (name: Name, args: object, seen = {}) =>
    run({ name, args: { placement, ...args }, ...seen } as Command);
  const set = (args: object) => tell("clock.set", args);
  /** Another length, or none any more. `hold` may not know yet what was pressed just before. */
  const holding = async (which: (typeof hold)[number], len?: number, hand = false) => {
    const now = await engine?.ask("clock.of", { placement, t: 0 });
    const all = now && "hold" in now ? now.hold.map(({ at, len }) => ({ at, len })) : [];
    // A hand has changed how long it is already.
    const n = all.findIndex(({ at, len }) => at === which.at && (hand || len === which.len));
    if (n < 0) return undefined;
    all.splice(n, 1, ...(len === undefined ? [] : [{ at: which.at, len }]));
    return { placement, hold: all };
  };
  const holdHere = async () => {
    const len = await lengthOf(frames);
    if (len !== undefined) tell("clock.hold", { ...when, len }, { seenShot });
  };
  const remove = async (which: (typeof hold)[number]) => {
    const args = await holding(which);
    if (args) set(args);
  };
  const [first] = step;
  const every = !first ? "1" : step.length > 1 || first.range ? "" : String(first.every);
  const known = EVERY.some(([one]) => one === every);
  return (
    <fieldset aria-label="Its own time">
      <legend>Its own time</legend>
      <Numbers
        as="shift"
        labels={["Later by"]}
        values={[shift]}
        does="clock.set"
        args={([shift = 0]) => ({ placement, shift })}
      />
      <Numbers
        as="number"
        labels={["Speed of time"]}
        values={[speed]}
        show={(x) => (Math.abs(x) < 0.01 ? String(Number(x.toPrecision(4))) : short(x, 4))}
        unit="×"
        does="clock.set"
        args={([speed = 1]) => ({ placement, rate: fraction(speed) })}
      />
      {speed < 0 && ' It runs back until "Later by", and stays at its beginning from then on.'}{" "}
      <Choice
        label="Moves every"
        does="clock.set"
        value={known ? every : ""}
        options={known ? EVERY : [BY_HAND, ...EVERY]}
        choose={(to) => set({ step: to === "1" ? [] : [{ every: Number(to), fps }] })}
      />
      <br />
      <label>
        Frames{" "}
        <input
          size={3}
          data-do="clock.hold"
          value={frames}
          onChange={({ target }) => setFrames(target.value)}
        />
      </label>{" "}
      <Do
        name="clock.hold"
        off={now.t === undefined ? "Not while it plays" : undefined}
        onClick={holdHere}
      >
        Hold here
      </Do>
      <ol aria-label="Holds still">
        {hold.map((one, at) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: they have no other name than their place
          <li key={at}>
            <Do
              name={now.film ? "view.frame" : "view.time"}
              off={one.t === null ? "Its time never comes there" : ends.why(one.t)}
              onClick={() => one.t !== null && ends.go(one.t)}
            >
              {one.t === null ? "never" : film.text(at)}
            </Do>{" "}
            <Numbers
              as="span"
              labels={[`Hold ${at + 1} for`]}
              values={[one.len]}
              min={0}
              does="clock.set"
              args={([len = 0], { hand }) => holding(one, len, hand)}
            />
            <Do name="clock.set" onClick={() => remove(one)}>
              Remove
            </Do>
          </li>
        ))}
      </ol>
      <p>own time {textOf(own)}</p>
    </fieldset>
  );
}
