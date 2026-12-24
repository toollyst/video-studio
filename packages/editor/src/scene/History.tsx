import type { Engine } from "../bridge/engine.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  run: (command: Command) => Promise<boolean>;
  /** How many steps are shown, and how to see more. */
  last: number;
  more: () => void;
};

/** What was done. Pressing a line goes back or forth to when it was the last thing. */
export function History({ engine, outline, run, last, more }: Props) {
  const list = useWatch(engine, "history.list", { last });
  if (!list) return null;

  const line = (step: number, text: string, done: boolean) => (
    // The engine calls a step by its number when it refuses something.
    <li key={step} value={step} aria-current={step === list.at ? "step" : undefined}>
      <button
        type="button"
        data-do="history.goTo"
        style={{ opacity: done ? 1 : 0.5 }}
        onClick={() => run({ name: "history.goTo", args: { step } })}
      >
        {text}
      </button>
      {step === list.at && " ◀"}
    </li>
  );
  return (
    <>
      <h2>History</h2>
      {list.more && (
        <button type="button" data-do="history.more" onClick={more}>
          Show older
        </button>
      )}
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
