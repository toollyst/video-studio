import { useRef, useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Choice } from "../Choice.tsx";
import { Panel } from "../Panel.tsx";
import { Fields, numberIn } from "../values/Fields.tsx";

type Film = Outline["films"][number];
type Does = {
  run: (command: Command) => Promise<boolean>;
  drag: (name: string) => Drag;
};
type Props = Does & { film: Film | undefined };

const TRANSFORMS: [id: string, name: string][] = [
  ["aces2", "ACES 2.0"],
  ["agx", "AgX"],
  ["plain", "As it is"],
];

/** The hand reaches this far, and a number can go further. */
const SLIDERS = [
  { label: "Brightness", name: "bright", min: -5, max: 5, step: 0.1 },
  { label: "Contrast", name: "contrast", min: 0.5, max: 2, step: 0.01 },
  { label: "Temperature", name: "temperature", min: 2000, max: 12000, step: 50 },
  { label: "Tint", name: "tint", min: -150, max: 150, step: 1 },
] as const;

/** How the light of a whole film becomes colors. */
export function Grade({ film, run, drag }: Props) {
  if (!film)
    return (
      <Panel is="grade" label="Color">
        There is no film yet
      </Panel>
    );
  const { transform } = film.output;
  const set = (args: object) => run({ name: "film.setGrade", args: { film: film.id, ...args } });
  const known = TRANSFORMS.some(([id]) => id === transform);
  return (
    <Panel is="grade" label="Color">
      <Choice
        label="Color transform"
        does="film.setGrade"
        value={transform}
        options={known ? TRANSFORMS : [...TRANSFORMS, [transform, `${transform} (not known here)`]]}
        choose={(transform) => set({ transform })}
      />
      {SLIDERS.map((slider) => (
        <Slider key={`${film.id} ${slider.name}`} {...slider} film={film} run={run} drag={drag} />
      ))}
      <p>
        <label>
          <input
            type="checkbox"
            data-do="film.setGrade"
            checked={film.grade.compress}
            disabled={transform === "plain" || !known}
            onChange={({ target }) => set({ compress: target.checked })}
          />{" "}
          Pull in colors that are too strong
        </label>
      </p>
    </Panel>
  );
}

type SliderProps = Does & (typeof SLIDERS)[number] & { film: Film };

/** One time that a slider is moved, by this key or by a hand. */
type Held = { drag: Drag; key: string | undefined; cancelled: boolean; over: boolean };

/** The keys that move a slider. */
const MOVES = /^(Arrow|Page|Home$|End$)/;

/**
 * A number that changes the picture while a hand moves it, and is one step when it lets go. That
 * is the same for a key that is held down.
 */
function Slider({ label, name, min, max, step, film, run, drag }: SliderProps) {
  const held = useRef<Held>(undefined);
  /** The key that is down. */
  const key = useRef<string>(undefined);
  const [at, setAt] = useState<number>();
  const is = film.grade[name];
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
      held.current = { drag: drag("film.setGrade"), ...by };
    }
    // What was taken back stays so until whoever moved it lets go.
    if (held.current.cancelled) return;
    held.current.drag.update({ film: film.id, [name]: value });
    setAt(value);
  };
  return (
    <p>
      <Fields
        labels={[label]}
        values={[String(is)]}
        does="film.setGrade"
        enter={([text = ""]) => {
          const args = { film: film.id, [name]: numberIn(text) };
          return run({ name: "film.setGrade", args });
        }}
      />
      <input
        ref={listen}
        type="range"
        aria-label={`${label} slider`}
        data-do="film.setGrade"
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
    </p>
  );
}
