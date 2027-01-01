import { allSent, Choice, Texts } from "@kopfkino/ui";
import { type KeyboardEvent, useRef, useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Baked, Command, Name } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { type Chosen, goesInto, handGoesInto, layerNames, layersIn } from "../move/layer.ts";
import { nextName } from "../names.ts";
import { useWatch } from "../use.ts";
import { brief, Numbers, useLength } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { Slider } from "./Slider.tsx";

type Props = {
  engine: Engine | undefined;
  placement: string;
  /** Whether it has a path. */
  moves: boolean;
  now: Now;
  /** The one that was chosen, when that is one of these. */
  layer: Chosen | undefined;
  choose: (layer: Chosen) => void;
  run: (command: Command) => Promise<boolean>;
  drag: (name: string, seenShot?: string) => Drag;
  /** What the last command says of the layers that it made into others. */
  baked: Baked[] | undefined;
};
const SWITCHES = [
  ["on", "On"],
  ["solo", "Only this"],
  ["locked", "Locked"],
] as const;
const MODES: [string, string][] = [
  ["add", "Adds"],
  ["over", "Covers"],
];
const ADDS: [string, string][] = [
  ["layer", "as one"],
  ["axes", "by axis"],
];
/** They stand with the uppermost first. */
const STEPS: Record<string, number> = { ArrowUp: 1, ArrowDown: -1 };
const HINTS: Record<string, string> = {
  layer: "For several turns around more than one axis, take by axis",
  axes: "Can flip where the middle axis below passes 90°",
};
/** One that is not among them is seen as long as it is so. */
const withIts = (all: [string, string][], is: string, name = is): [string, string][] =>
  all.some(([one]) => one === is) ? all : [...all, [is, name]];
const percent = (weight: number | null) => Math.round((weight ?? 0) * 1000) / 10;

/** What became of a layer, for whoever wants to know how much is left as it was. */
function Became({ exact, keys, most, froze, dropped }: Baked) {
  const count = `${keys} ${keys === 1 ? "key" : "keys"}`;
  const [mm, degrees] = [most.m * 1000, most.degrees].map((x) => x.toFixed(2));
  return (
    <p role="status">
      {exact ? `Moved as it was, ${count}` : `${count}, at most ${mm} mm and ${degrees}° away`}
      {froze.length > 0 && `. No longer follows what is below: ${froze.join(", ")}`}
      {dropped.length > 0 && `. Gone: ${dropped.join(", ")}`}
    </p>
  );
}

/** What lies on what of all that moves something, the uppermost first. */
export function Layers(props: Props) {
  const { engine, placement, moves, now, layer, choose, run, drag, baked } = props;
  // While it plays, all stays as it was when that began.
  const [t, setT] = useState(now.t);
  if (now.t !== undefined && now.t !== t) setT(now.t);
  const said = useWatch(t === undefined ? undefined : engine, "motion.layers", { placement, t });
  const [last, setLast] = useState(said);
  if (said && said !== last) setLast(said);
  const [held, setHeld] = useState<string>();
  /** The one that is picked up with keys, and how many are below it by now. */
  const [lifted, setLifted] = useState<{ id: string; to: number }>();
  const [within, setWithin] = useState("0.5s");
  /** One after the other, so that each knows the names of those before it. */
  const adding = useRef(Promise.resolve());

  const all = layersIn(last);
  const names = new Map(layerNames(all).map(({ id, name }) => [id, name]));
  const goes = goesInto(all, layer);
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  const tell = (name: Name, args: object) => {
    // Only what is about a moment has something to do with the shot.
    const seen = "T" in args ? { seenShot } : {};
    return run({ name, args: { placement, ...args }, ...seen } as Command);
  };
  const add = () => {
    const next = async () => {
      // Those that are seen here can be older than what somebody did or typed just before.
      await allSent();
      const now = await engine?.ask("motion.layers", { placement, t: t ?? 0 });
      const its = layerNames(layersIn(now)).map(({ name }) => name);
      const [id, name] = [newId("ly"), nextName("Layer", its)];
      if (await tell("layer.add", { layer: id, take: newId("tk"), name }))
        choose({ placement, id });
    };
    adding.current = adding.current.then(next, next);
  };
  const lengthOf = useLength();
  const fade = (side: "after" | "before") => async () => {
    const len = await lengthOf(within);
    if (len !== undefined) tell("layer.fade", { layer: goes?.id, ...when, len, side });
  };
  const none = goes ? undefined : "There is no layer";
  const below = all[all.findIndex(({ id }) => id === goes?.id) - 1]?.id;
  const merge = async () => {
    if (below && (await tell("layer.mergeDown", { layer: goes?.id })))
      choose({ placement, id: below });
  };
  /** Goes to the next one, or picks one up and puts it somewhere else. */
  const press = (event: KeyboardEvent, id: string) => {
    const { key, shiftKey, currentTarget } = event;
    const [index, by] = [all.findIndex((one) => one.id === id), STEPS[key]];
    if (key === "Enter" && lifted) {
      setLifted(undefined);
      if (lifted.to !== index) tell("layer.reorder", { layer: id, index: lifted.to });
    } else if (key === "Enter" && shiftKey) setLifted({ id, to: index });
    else if (key === "Escape" && lifted) {
      event.preventDefault();
      setLifted(undefined);
    } else if (by && lifted) {
      setLifted({ id, to: Math.min(all.length - 1, Math.max(0, lifted.to + by)) });
    } else if (by) {
      const next = `[data-layer="${all[index + by]?.id}"] button`;
      currentTarget.closest("ol")?.querySelector<HTMLElement>(next)?.focus();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };
  const [others, up] = [all.filter(({ id }) => id !== lifted?.id), names.get(lifted?.id ?? "")];
  const under = others[(lifted?.to ?? 0) - 1];
  return (
    <fieldset aria-label="Layers">
      <legend>Layers</legend>
      <p data-into={goes?.id ?? ""}>
        Changes go into: {goes ? names.get(goes.id) : "where it stands"}
        {goes && !goes.on && " (off)"}
        {goes?.locked && " (locked)"}
        {goes && !handGoesInto(all, moves, layer) && ". A hand on it moves where it stands"}
      </p>
      {goes && (
        <p>
          Numbers for x, y, z, turns and size are where it stands, below all layers, and take their
          paths along
        </p>
      )}
      <ol style={{ listStyle: "none", padding: 0 }}>
        {all.toReversed().map((row) => {
          const { id, name, mode, addBy, weight, weightKeys, counts, why } = row;
          const called = names.get(id);
          const set = (args: object) => tell("layer.set", { layer: id, ...args });
          const much = (weight: number, over = weightKeys) => ({ weight, ...(over ? when : {}) });
          return (
            <li
              key={id}
              data-layer={id}
              data-counts={counts}
              data-do="layer.reorder"
              onDragOver={(event) => held && held !== id && event.preventDefault()}
              onDrop={(event) => {
                event.preventDefault();
                const index = all.findIndex((one) => one.id === id);
                if (held) tell("layer.reorder", { layer: held, index });
                setHeld(undefined);
              }}
            >
              {/* A slider inside of what can be dragged would drag that. */}
              <strong
                data-do="layer.reorder"
                draggable
                onDragStart={() => setHeld(id)}
                onDragEnd={() => setHeld(undefined)}
              >
                <Do
                  name="motion.layers"
                  aria-pressed={id === goes?.id}
                  onClick={() => choose({ placement, id })}
                  onKeyDown={(event) => press(event, id)}
                  onBlur={() => setLifted(undefined)}
                >
                  {called}
                </Do>
              </strong>{" "}
              <Texts
                labels={[`${called}: what it is called`]}
                values={[name]}
                does="layer.set"
                enter={([name = ""]) => set({ name })}
              />
              {SWITCHES.map(([arg, label]) => (
                <label key={arg}>
                  <input
                    type="checkbox"
                    data-do="layer.set"
                    aria-label={`${called}: ${label}`}
                    checked={row[arg]}
                    onChange={({ target }) => set({ [arg]: target.checked })}
                  />
                  {label}{" "}
                </label>
              ))}
              <Choice
                label=""
                does="layer.convert"
                value={mode}
                options={withIts(MODES, mode)}
                choose={(mode) => tell("layer.convert", { layer: id, mode })}
              />{" "}
              {mode === "add" && (
                <Choice
                  label="Turns add"
                  does="layer.set"
                  value={addBy}
                  options={withIts(ADDS, addBy, addBy || "not at all")}
                  choose={(addBy) => set({ addBy })}
                />
              )}
              <Slider
                label={called ?? ""}
                {...{ min: 0, max: 100, step: 1, is: percent(weight), does: "layer.set" }}
                args={(is) => ({ placement, layer: id, ...much(is / 100) })}
                drag={(name) => drag(name, seenShot)}
              />
              <Numbers
                about={now.about}
                as="percent"
                labels={[`${called} %`]}
                values={[(weight ?? 0) * 100]}
                show={(x) => brief(x, 1)}
                unit=""
                min={0}
                max={100}
                does="layer.set"
                seen={seenShot}
                args={([x = 0]) => ({ placement, layer: id, ...much(x / 100) })}
              />
              <label>
                <input
                  type="checkbox"
                  data-do="layer.set"
                  aria-label={`${called}: Over time`}
                  checked={weightKeys}
                  onChange={() => set(much(weight ?? 1, !weightKeys))}
                />
                Over time
              </label>
              {mode === "add" && HINTS[addBy] && <p>{HINTS[addBy]}</p>}
              {why && <p>{why}</p>}
            </li>
          );
        })}
      </ol>
      <p role="status" hidden={!lifted}>
        {lifted &&
          `${up} goes ${under ? `on top of ${names.get(under.id)}` : "below all others"}. ↑ and ↓ move it, Enter leaves it there, Esc where it was`}
      </p>
      <Do name="layer.add" onClick={add}>
        New layer
      </Do>{" "}
      <Do
        name="layer.delete"
        aria-label="Delete layer"
        off={none}
        onClick={() => tell("layer.delete", { layer: goes?.id })}
      >
        Delete
      </Do>{" "}
      <Do
        name="layer.mergeDown"
        off={none ?? (below ? undefined : "There is no layer below it")}
        onClick={merge}
      >
        Merge with the one below
      </Do>{" "}
      <Do name="layer.fade" off={none} onClick={fade("after")}>
        No effect from here
      </Do>{" "}
      <Do name="layer.fade" off={none} onClick={fade("before")}>
        No effect until here
      </Do>{" "}
      <label>
        within{" "}
        <input
          size={4}
          data-do="layer.fade"
          aria-label="How long it fades"
          value={within}
          onChange={({ target }) => setWithin(target.value)}
        />
      </label>
      {baked
        ?.filter((one) => all.some(({ id }) => id === one.layer))
        .map((one) => (
          <Became key={one.layer} {...one} />
        ))}
    </fieldset>
  );
}
