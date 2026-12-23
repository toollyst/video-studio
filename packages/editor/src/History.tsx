import { useEffect, useState } from "react";
import type { Command, Outline, Steps } from "./bridge/messages.ts";

type Props = {
  outline: Outline;
  /** Another number whenever something was done. */
  changes: number;
  ask: (last: number) => Promise<Steps | undefined>;
  run: (command: Command) => Promise<boolean>;
};

/** What was done. Pressing a line goes back or forth to when it was the last thing. */
export function History({ outline, changes, ask, run }: Props) {
  const [last, setLast] = useState(200);
  const [list, setList] = useState<Steps>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: a change is when to ask again
  useEffect(() => {
    let old = false;
    ask(last).then((steps) => old || setList(steps));
    return () => {
      old = true;
    };
  }, [ask, last, changes]);
  if (!list) return null;

  const line = (step: number, text: string, done: boolean) => (
    <li key={step} aria-current={step === list.at ? "step" : undefined}>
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
        <button type="button" onClick={() => setLast(last + 200)}>
          Show older
        </button>
      )}
      <ul aria-label="History">
        {line(0, "Beginning", true)}
        {list.steps.map(({ step, name, records, when, done }) => {
          const time = when === undefined ? "" : new Date(when).toLocaleTimeString();
          const parts = [name, nameOf(outline, records[0]), time];
          return line(step, parts.filter(Boolean).join(" · "), done);
        })}
      </ul>
    </>
  );
}

/** What people call the record with this id, as far as it is still there. */
function nameOf(outline: Outline, id: string | undefined): string | undefined {
  if (id === "project") return outline.name;
  const placement = outline.placements.find((one) => one.id === id);
  const named = [outline.entities, outline.scenes, outline.locations, outline.films].flat();
  return (
    named.find((one) => one.id === (placement?.entity ?? id))?.name ??
    outline.shots.find((shot) => shot.id === id)?.number
  );
}
