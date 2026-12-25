import { useEffect, useEffectEvent } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useWatch } from "../use.ts";

type Said = Answers["project.problems"];

/** Says which problem it is, wherever it is in the list and whatever things are called. */
export const whichOf = ({ rule, of, path, file, line }: Said["problems"][number]): string =>
  // The file too, since what moves in two scenes has the same id in both.
  [rule, of ?? line, file, ...path].join(" ");

type Props = {
  engine: Engine | undefined;
  /** Which one is open. */
  open: string | undefined;
  close: () => void;
};

/** What is wrong in the project. Choosing one goes to its record and says what to do. */
export function Problems({ engine, open, close }: Props) {
  const said = useWatch(engine, "project.problems");
  // One that is gone is not open any more, also when it comes back.
  const look = useEffectEvent(({ problems }: Said) => {
    if (!problems.some((one) => whichOf(one) === open)) close();
  });
  // Only for a new answer: what was opened just now may not be in the last one yet.
  useEffect(() => {
    if (said) look(said);
  }, [said]);
  const all = said?.problems ?? [];
  if (all.length === 0) return null;
  return (
    <>
      <h2>Problems ({all.length})</h2>
      <ul aria-label="Problems">
        {all.map((one, at) => {
          const { of, say, fix, file, line, stops, text } = one;
          const which = whichOf(one);
          return (
            <li key={which}>
              <Do name="problems.show" given={{ problem: at }} aria-expanded={which === open}>
                {stops && "Stopped: "}
                {of === null && `${file}, line ${line}: `}
                {say}
              </Do>
              {which === open && <p>{fix}</p>}
              {which === open && text !== undefined && <pre>{text}</pre>}
            </li>
          );
        })}
      </ul>
    </>
  );
}
