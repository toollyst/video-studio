import { memo, type ReactNode } from "react";
import type { Command, Outline } from "../bridge/messages.ts";
import { byId, placementName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { Fields } from "../values/Values.tsx";

type InsideProps = {
  outline: Outline;
  /** The scene that is on screen. */
  scene: string | undefined;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  chosen: string;
  choose: (id: string) => void;
};
type Props = InsideProps & {
  run: (command: Command) => Promise<boolean>;
  children: ReactNode;
};

/** What is in the scene that is on screen, and which scenes there are. */
export function Scene({ outline, scene, quiet, chosen, choose, run, children }: Props) {
  const now = outline.scenes.find(({ id }) => id === scene);
  return (
    <Panel is="scene" label="Scene">
      <h2>{now ? `In ${now.number} ${now.name}` : "No scene here"}</h2>
      {now && (
        <Fields
          key={`${now.id} number`}
          labels={["Scene number"]}
          values={[now.number]}
          does="scene.setNumber"
          enter={([number]) => run({ name: "scene.setNumber", args: { scene: now.id, number } })}
        />
      )}
      {/* A new list for every scene: React is slow to put thousands of rows into an old one. */}
      <Inside
        key={scene}
        outline={outline}
        scene={scene}
        quiet={quiet}
        chosen={chosen}
        choose={choose}
      />
      <h2>Scenes</h2>
      <ul aria-label="Scenes">
        {outline.scenes.map(({ id, number, name }) => (
          <li key={id}>
            {number} {name}
          </li>
        ))}
      </ul>
      {outline.notices.map(({ file, line, say }) => (
        <p key={`${file} ${line} ${say}`}>
          {file}, line {line}: {say}
        </p>
      ))}
      {children}
    </Panel>
  );
}

/** There can be thousands, so they are only gone through when something about them is new. */
const Inside = memo(function Inside({ outline, scene, quiet, chosen, choose }: InsideProps) {
  return (
    <ul aria-label="In this scene">
      {outline.placements
        .filter((placement) => placement.scene === scene && placement.entity !== quiet)
        .map(({ id, entity }) => (
          <li key={id}>
            <button type="button" aria-pressed={id === chosen} onClick={() => choose(id)}>
              {placementName(outline, id)}
              {byId(outline.entities, entity)?.kind === "camera" && " (camera)"}
            </button>
          </li>
        ))}
    </ul>
  );
});
