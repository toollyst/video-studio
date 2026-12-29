import { LongList, useSame } from "@kopfkino/ui";
import { memo, type ReactNode, useMemo, useRef } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { typedAt } from "../hangul.ts";
import { shortcut } from "../keys.ts";
import { byId, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { Numbers, short } from "../values/Numbers.tsx";
import { ValueRows } from "../values/ValueRows.tsx";
import { closedOf, foldedOf, headOf, type InShot, type Listed, listed } from "./groups.ts";

type InsideProps = {
  outline: Outline;
  /** The scene that is on screen. */
  scene: string | undefined;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  /** The ids of what is chosen. */
  all: string[];
  choose: (ids: string[]) => void;
  /** Those that hide what goes along with them. */
  folded: ReadonlySet<string>;
  fold: (ids: ReadonlySet<string>) => void;
  run: (command: Command) => Promise<boolean>;
  /** What the shot on screen shows, when only that is listed. */
  inShot: InShot | undefined;
};
type Props = InsideProps & {
  engine: Engine | undefined;
  /** How far the shot was looked through for that. */
  looking: ReactNode;
  /** What is wrong in the project. */
  problems: ReactNode;
  children: ReactNode;
};

/** What a day looks like behind everything. */
export const DAY: Color = { space: "srgb", v: [137 / 255, 170 / 255, 203 / 255] };

/** What is in the scene that is on screen, and which scenes there are. */
export function Scene(props: Props) {
  const { engine, outline, scene, quiet, all, choose, folded, fold, run } = props;
  const { problems, children, inShot, looking } = props;
  const now = outline.scenes.find(({ id }) => id === scene);
  return (
    <Panel is="scene" label="Scene">
      {/* First, because what is missing here is nowhere else to be seen. */}
      {outline.notices.map(({ file, line, say }) => (
        <p key={`${file} ${line} ${say}`} style={{ overflowWrap: "anywhere" }}>
          {file}, line {line}: {say}
        </p>
      ))}
      {problems}
      <h2>{now ? `In ${now.number} ${now.name}` : "No scene here"}</h2>
      {now && <ValueRows key={`${now.id} number`} kind="scene" of={{ id: now.id, scene: now }} />}
      <div>
        <Do name="view.onlyInShot" aria-pressed={inShot !== undefined}>
          Only what this shot shows
        </Do>
        {looking}
      </div>
      <Inside key={scene} {...{ outline, scene, quiet, all, choose, folded, fold, run, inShot }} />
      {now && (
        <ColorField
          // Not the key of the list beside it, or that one would never be taken away.
          key={`sky ${now.id}`}
          engine={engine}
          label="Color behind everything"
          does="scene.setSky"
          color={now.skyColor ?? DAY}
          args={(color) => ({ scene: now.id, sky: { kind: "color", color } })}
        />
      )}
      {now && (
        <p>
          <Numbers
            key={`exposure ${now.id}`}
            as="number"
            unit="EV"
            step={0.05}
            min={-6}
            max={20}
            labels={["Exposure of the scene"]}
            values={[now.exposure]}
            show={(x) => short(x, 2)}
            does="scene.setExposure"
            args={([ev]) => ({ scene: now.id, ev })}
          />{" "}
          15 in the sun, 6 in a room, 2 in a street at night{" "}
          <Numbers
            key={`daylight ${now.id}`}
            as="number"
            unit="of the day"
            step={0.05}
            min={0}
            max={1}
            labels={["Daylight"]}
            values={[now.daylight]}
            show={(x) => short(x, 4)}
            does="scene.setDaylight"
            args={([daylight]) => ({ scene: now.id, daylight })}
          />{" "}
          0 in a room without windows, where only lamps shine{" "}
          <label>
            <input
              type="checkbox"
              data-do="scene.setDaylight"
              checked={now.sunShadows}
              onChange={({ target }) =>
                run({
                  name: "scene.setDaylight",
                  args: { scene: now.id, daylight: now.daylight, shadows: target.checked },
                })
              }
            />
            Shadows of the sun, as long as none stands in the scene
          </label>
        </p>
      )}
      <h2>Scenes</h2>
      <ul aria-label="Scenes">
        {outline.scenes.map(({ id, number, name }) => (
          <li key={id}>
            {number} {name}
          </li>
        ))}
      </ul>
      {children}
    </Panel>
  );
}

/** There can be thousands, so they are only gone through when something about them is new. */
const Inside = memo(function Inside(props: InsideProps) {
  const { outline, scene, quiet, inShot, folded, fold, run, all, choose } = props;
  const rows = useSame(
    useMemo(() => listed(outline, scene, quiet, inShot), [outline, scene, quiet, inShot]),
  );
  const shut = useMemo(() => foldedOf(rows, folded), [rows, folded]);
  const pinned = useMemo(() => {
    const at = rows.findIndex(({ id }) => id === headOf("set"));
    return at < 0 ? [] : rows.slice(at + 1).map(({ id }) => id);
  }, [rows]);
  // Of many rows none is drawn again because of these.
  const now = useRef(outline);
  now.current = outline;
  const does = useMemo(() => changes(run, now), [run]);
  return (
    <>
      {inShot && <Many outline={outline} scene={scene} inShot={inShot} />}
      <Rows
        {...{ rows, all, choose }}
        folded={shut}
        fold={(ids) => fold(closedOf(rows, shut, ids))}
        does={does}
      />
      {pinned.length > 0 && (
        <Do name="placement.unpin" given={{ placements: pinned }}>
          Let all go
        </Do>
      )}
    </>
  );
});

/** What a hand changes in the list itself. */
const changes = (run: InsideProps["run"], now: { current: Outline }) => ({
  carry: (placement: string, parent: string | null) =>
    void run({ name: "placement.setParent", args: { placement, parent } }),
  put: (placement: string, { parent, after }: { parent: string | null; after: string | null }) => {
    const order = { name: "placement.reorder" as const, args: { placement, after } };
    const is = byId(now.current.placements, placement)?.parent?.placement ?? null;
    if (is === parent) return void run(order);
    const on = { name: "placement.setParent" as const, args: { placement, parent } };
    void run({ name: "batch", args: { name: "Move in the list", commands: [on, order] } });
  },
  show: (placement: string, picture: boolean) =>
    void run({ name: "placement.setShow", args: { placements: [placement], picture } }),
  rename: (placement: string, label: string) =>
    void run({ name: "placement.setLabel", args: { placement, label } }),
  nameOf: (id: string) => placementName(now.current, id),
});

/** How many of all the shot shows. */
function Many({ outline, scene, inShot }: Pick<InsideProps, "outline" | "scene" | "inShot">) {
  const all = outline.placements.filter((one) => one.scene === scene).length;
  const is = [inShot?.seen.size ?? 0, all].map((many) => many.toLocaleString("en"));
  return (
    <p data-in-shot>
      {is[0]} of {is[1]}
    </p>
  );
}

type RowsProps = Pick<InsideProps, "all" | "choose" | "folded" | "fold"> & {
  rows: Listed[];
  does: ReturnType<typeof changes>;
};

const isTaken = (event: KeyboardEvent) => shortcut(event) !== undefined;
const DOES = {
  ...{ choose: "view.choose", carry: "placement.setParent", put: "placement.reorder" },
  ...{ show: "placement.setShow", rename: "placement.setLabel", fold: "view.hide" },
};
const SAYS = {
  picked: (name: string) =>
    `${name} is picked up. ↑ and ↓ go to what it shall go along with, Enter attaches it, Esc leaves it`,
  onto: (name: string, to: string) => `${name} goes along with ${to || "nothing"}`,
};

const Rows = memo(function Rows({ rows, all, choose, folded, fold, does }: RowsProps) {
  return (
    <LongList
      label="In this scene"
      {...{ rows, choose, folded, fold, ...does }}
      chosen={all}
      find={typedAt}
      isTaken={isTaken}
      does={DOES}
      says={SAYS}
      out="Drop here to detach"
    />
  );
});
