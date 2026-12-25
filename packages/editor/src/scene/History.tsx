import { memo } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  /** How many steps are shown. */
  last: number;
};

/** What was done. Pressing a line goes back or forth to when it was the last thing. */
export function History({ engine, outline, last }: Props) {
  const list = useWatch(engine, "history.list", { last });
  const size = useWatch(engine, "history.size", {});
  if (!list) return null;

  return (
    <>
      <h2>History</h2>
      {size && <p>Undo: {megabytes(size.bytes + size.parts)}</p>}
      {list.more && <Do name="history.more">Show older</Do>}
      <ol aria-label="History">
        <Line step={0} name="Beginning" done isLast={list.at === 0} />
        {list.steps.map(({ step, name, records, when, done }) => (
          <Line
            key={step}
            {...{ step, name, when, done }}
            of={nameOf(outline, records[0])}
            isLast={step === list.at}
          />
        ))}
      </ol>
    </>
  );
}

type LineProps = {
  step: number;
  name: string;
  /** What people call what it changed. */
  of?: string | undefined;
  when?: number | undefined;
  done: boolean;
  isLast: boolean;
};

const Line = memo(function Line({ step, name, of, when, done, isLast }: LineProps) {
  const time = when === undefined ? "" : new Date(when).toLocaleTimeString();
  return (
    // The engine calls a step by its number when it refuses something.
    <li value={step} aria-current={isLast ? "step" : undefined}>
      <Do name="history.goTo" given={{ step }} style={{ opacity: done ? 1 : 0.5 }}>
        {[name, of, time].filter(Boolean).join(" · ")}
      </Do>
      {isLast && " ◀"}
    </li>
  );
});

function megabytes(bytes: number): string {
  return bytes < 1e6 ? "under 1 MB" : `${Math.round(bytes / 1e6)} MB`;
}

/** What people call the record with this id, as far as it is still there. */
export function nameOf(outline: Outline, id: string | undefined): string | undefined {
  if (id === "project") return outline.name;
  const named = [outline.entities, outline.scenes, outline.locations, outline.films].flat();
  return (
    (placementName(outline, id) || undefined) ??
    named.find((one) => one.id === id)?.name ??
    outline.shots.find((shot) => shot.id === id)?.number
  );
}
