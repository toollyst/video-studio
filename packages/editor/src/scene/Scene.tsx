import { memo, type ReactNode } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { byId, placementName } from "../names.ts";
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
};
type Props = InsideProps & {
  engine: Engine | undefined;
  run: (command: Command) => Promise<boolean>;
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
      <Inside key={scene} outline={outline} scene={scene} quiet={quiet} all={all} choose={choose} />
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
const Inside = memo(function Inside({ outline, scene, quiet, all, choose }: InsideProps) {
  return (
    <ul aria-label="In this scene">
      {outline.placements
        .filter((placement) => placement.scene === scene && placement.entity !== quiet)
        .map(({ id, entity }) => (
          <li key={id}>
            <Do
              name="view.choose"
              aria-pressed={all.includes(id)}
              onClick={({ ctrlKey, metaKey }) => choose(id, ctrlKey || metaKey)}
            >
              {placementName(outline, id)}
              {byId(outline.entities, entity)?.kind === "camera" && " (camera)"}
            </Do>
          </li>
        ))}
    </ul>
  );
});
