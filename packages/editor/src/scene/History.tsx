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

  const line = (step: number, text: string, done: boolean) => (
    // The engine calls a step by its number when it refuses something.
    <li key={step} value={step} aria-current={step === list.at ? "step" : undefined}>
      <Do name="history.goTo" given={{ step }} style={{ opacity: done ? 1 : 0.5 }}>
        {text}
      </Do>
      {step === list.at && " ◀"}
    </li>
  );
  return (
    <>
      <h2>History</h2>
      {size && <p>Undo: {megabytes(size.bytes + size.parts)}</p>}
      {list.more && <Do name="history.more">Show older</Do>}
      <ol aria-label="History">
        {line(0, "Beginning", true)}
        {list.steps.map(({ step, name, records, when, done }) => {
          const time = when === undefined ? "" : new Date(when).toLocaleTimeString();
          const parts = [name, nameOf(outline, records[0]), time];
          return line(step, parts.filter(Boolean).join(" · "), done);
        })}
      </ol>
    </>
  );
}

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
