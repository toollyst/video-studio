import { type DragEvent, memo, type ReactNode, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { byId, inEachOther, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { useSame, useSteady } from "../use.ts";
import { Fields } from "../values/Fields.tsx";

type InsideProps = {
  outline: Outline;
  /** The scene that is on screen. */
  scene: string | undefined;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  /** The ids of what is chosen. */
  all: string[];
  /** `more` puts it to the others, or takes it away from them. */
  choose: (id: string, more: boolean) => void;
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
  const { engine, outline, scene, quiet, all, choose, run, problems, children } = props;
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
      {now && (
        <Fields
          key={`${now.id} number`}
          labels={["Scene number"]}
          values={[now.number]}
          does="scene.setNumber"
          enter={([number = ""]) =>
            run({ name: "scene.setNumber", args: { scene: now.id, number } })
          }
        />
      )}
      {/* A new list for every scene: React is slow to put thousands of rows into an old one. */}
      <Inside key={scene} {...{ outline, scene, quiet, all, choose, run }} />
      {now && (
        <ColorField
          // Not the key of the list beside it, or that one would never be taken away.
          key={`sky ${now.id}`}
          engine={engine}
          label="Color behind everything"
          does="scene.setSky"
          color={now.skyColor ?? DAY}
          enter={(color) => {
            const sky = { kind: "color", color };
            return run({ name: "scene.setSky", args: { scene: now.id, sky } });
          }}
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

type Row = { id: string; depth: number; name: string; isCamera: boolean; isFree: boolean };

/** There can be thousands, so they are only gone through when something about them is new. */
const Inside = memo(function Inside({ outline, scene, quiet, ...more }: InsideProps) {
  const here = outline.placements.filter((one) => one.scene === scene && one.entity !== quiet);
  const rows = inEachOther(here).map(
    ([{ id, entity, parent }, depth]): Row => ({
      id,
      depth,
      name: placementName(outline, id),
      isCamera: byId(outline.entities, entity)?.kind === "camera",
      isFree: parent === null,
    }),
  );
  return <Rows rows={useSame(rows)} {...more} />;
});

type RowsProps = Pick<InsideProps, "all" | "choose" | "run"> & { rows: Row[] };

const Rows = memo(function Rows({ rows, all, choose, run }: RowsProps) {
  /** What a hand drags to what it shall go along with, and over which it is. */
  const [held, setHeld] = useState<string>();
  const [over, setOver] = useState<string | null>();
  const dragOver = useSteady((event: DragEvent, parent: string | null) => {
    if (!held || held === parent) return;
    event.preventDefault();
    setOver(parent);
  });
  const drop = useSteady((event: DragEvent, parent: string | null) => {
    event.preventDefault();
    if (held) run({ name: "placement.setParent", args: { placement: held, parent } });
    setHeld(undefined);
    setOver(undefined);
  });
  const hands = { setHeld, setOver, dragOver, drop };
  return (
    <ul aria-label="In this scene">
      {held && !byId(rows, held)?.isFree && (
        <li data-do="placement.setParent" {...dropsOn(null, over === null, hands)}>
          Drop here to detach
        </li>
      )}
      {rows.map((row) => (
        <Line
          key={row.id}
          row={row}
          isChosen={all.includes(row.id)}
          isOver={over === row.id}
          choose={choose}
          {...hands}
        />
      ))}
    </ul>
  );
});

/** These are always the same, or every line would be new whenever one is. */
type Hands = {
  setHeld: (id: string | undefined) => void;
  setOver: (id: string | null | undefined) => void;
  dragOver: (event: DragEvent, parent: string | null) => void;
  drop: (event: DragEvent, parent: string | null) => void;
};
type LineProps = Hands & {
  row: Row;
  isChosen: boolean;
  isOver: boolean;
  choose: InsideProps["choose"];
};

const dropsOn = (parent: string | null, isOver: boolean, { setOver, dragOver, drop }: Hands) => ({
  onDragOver: (event: DragEvent) => dragOver(event, parent),
  onDragLeave: () => setOver(undefined),
  onDrop: (event: DragEvent) => drop(event, parent),
  style: isOver ? { outline: "1px solid" } : {},
});

const Line = memo(function Line({ row, isChosen, isOver, choose, ...hands }: LineProps) {
  const { id, depth, name, isCamera } = row;
  const { style, ...rest } = dropsOn(id, isOver, hands);
  return (
    <li
      data-do="placement.setParent"
      draggable
      onDragStart={() => hands.setHeld(id)}
      onDragEnd={() => hands.setHeld(undefined)}
      {...rest}
      style={{ ...style, marginLeft: `${depth}em` }}
    >
      <Do
        name="view.choose"
        aria-pressed={isChosen}
        onClick={({ ctrlKey, metaKey }) => choose(id, ctrlKey || metaKey)}
      >
        {name}
        {isCamera && " (camera)"}
      </Do>
    </li>
  );
});
