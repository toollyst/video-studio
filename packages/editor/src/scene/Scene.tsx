import { LongList, useSame } from "@kopfkino/ui";
import { memo, type ReactNode, useMemo } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { typedAt } from "../hangul.ts";
import { shortcut } from "../keys.ts";
import { byId, inEachOther, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { ValueRows } from "../values/ValueRows.tsx";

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
};
type Props = InsideProps & {
  engine: Engine | undefined;
  /** What is wrong in the project. */
  problems: ReactNode;
  children: ReactNode;
};

/** What a day looks like behind everything. */
export const DAY: Color = { space: "srgb", v: [137 / 255, 170 / 255, 203 / 255] };

/** What is in the scene that is on screen, and which scenes there are. */
export function Scene(props: Props) {
  const { engine, outline, scene, quiet, all, choose, folded, fold, run } = props;
  const { problems, children } = props;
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
      <Inside key={scene} {...{ outline, scene, quiet, all, choose, folded, fold, run }} />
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
const Inside = memo(function Inside({ outline, scene, quiet, ...more }: InsideProps) {
  const [free, set] = useMemo(() => {
    const here = outline.placements.filter((one) => one.scene === scene && one.entity !== quiet);
    // What is pinned is only one line, however many there are.
    const [free, set] = [here.filter((one) => !one.pinned), here.filter((one) => one.pinned)];
    return [free, set].map((these) =>
      inEachOther(these).map(([{ id, entity }, depth]) => {
        const isCamera = byId(outline.entities, entity)?.kind === "camera";
        return { id, depth, text: `${placementName(outline, id)}${isCamera ? " (camera)" : ""}` };
      }),
    );
  }, [outline, scene, quiet]);
  const [rows, pinned] = [useSame(free ?? []), useSame(set ?? [])];
  // What is chosen has to be seen.
  const isChosen = useMemo(() => {
    const chosen = new Set(more.all);
    return pinned.some(({ id }) => chosen.has(id));
  }, [pinned, more.all]);
  return (
    <>
      <Rows label="In this scene" rows={rows} {...more} />
      {pinned.length > 0 && (
        <details data-set={pinned.length} open={isChosen || undefined}>
          <summary data-do="view.hide">Set {pinned.length}</summary>
          <Do name="placement.unpin" given={{ placements: pinned.map(({ id }) => id) }}>
            Let all go
          </Do>
          <Rows label="Set" rows={pinned} {...more} />
        </details>
      )}
    </>
  );
});

type Row = { id: string; depth: number; text: string };
type RowsProps = Omit<InsideProps, "outline" | "scene" | "quiet"> & {
  label: string;
  rows: Row[];
};

const isTaken = (event: KeyboardEvent) => shortcut(event) !== undefined;
const DOES = { choose: "view.choose", carry: "placement.setParent" };
const SAYS = {
  picked: (name: string) =>
    `${name} is picked up. ↑ and ↓ go to what it shall go along with, Enter attaches it, Esc leaves it`,
  onto: (name: string, to: string) => `${name} goes along with ${to || "nothing"}`,
};

const Rows = memo(function Rows({ label, rows, all, choose, folded, fold, run }: RowsProps) {
  return (
    <LongList
      label={label}
      {...{ rows, choose, folded, fold }}
      chosen={all}
      find={typedAt}
      isTaken={isTaken}
      does={DOES}
      carry={(placement, parent) =>
        void run({ name: "placement.setParent", args: { placement, parent } })
      }
      says={SAYS}
      out="Drop here to detach"
    />
  );
});
