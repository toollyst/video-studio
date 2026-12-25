import { type DragEvent, memo, type ReactNode, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { byId, inEachOther, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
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

/** There can be thousands, so they are only gone through when something about them is new. */
const Inside = memo(function Inside({ outline, scene, quiet, all, choose, run }: InsideProps) {
  /** What a hand drags to what it shall go along with, and over which it is. */
  const [held, setHeld] = useState<string>();
  const [over, setOver] = useState<string | null>();
  const free = byId(outline.placements, held)?.parent === null;
  const drop = (parent: string | null) => ({
    onDragOver: (event: DragEvent) => {
      if (!held || held === parent) return;
      event.preventDefault();
      setOver(parent);
    },
    onDragLeave: () => setOver(undefined),
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      if (held) run({ name: "placement.setParent", args: { placement: held, parent } });
      setHeld(undefined);
      setOver(undefined);
    },
    style: over === parent ? { outline: "1px solid" } : {},
  });
  const here = outline.placements.filter((one) => one.scene === scene && one.entity !== quiet);
  return (
    <ul aria-label="In this scene">
      {held && !free && (
        <li data-do="placement.setParent" {...drop(null)}>
          Drop here to detach
        </li>
      )}
      {inEachOther(here).map(([{ id, entity }, depth]) => {
        const { style, ...rest } = drop(id);
        return (
          <li
            key={id}
            data-do="placement.setParent"
            draggable
            onDragStart={() => setHeld(id)}
            onDragEnd={() => setHeld(undefined)}
            {...rest}
            style={{ ...style, marginLeft: `${depth}em` }}
          >
            <Do
              name="view.choose"
              aria-pressed={all.includes(id)}
              onClick={({ ctrlKey, metaKey }) => choose(id, ctrlKey || metaKey)}
            >
              {placementName(outline, id)}
              {byId(outline.entities, entity)?.kind === "camera" && " (camera)"}
            </Do>
          </li>
        );
      })}
    </ul>
  );
});
