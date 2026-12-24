import type { Engine } from "../bridge/engine.ts";
import { Do } from "../Do.tsx";
import { useWatch } from "../use.ts";

type Props = { engine: Engine | undefined; open: number | undefined };

/** What is wrong in the project. Choosing one goes to its record and says what to do. */
export function Problems({ engine, open }: Props) {
  const all = useWatch(engine, "project.problems")?.problems ?? [];
  if (all.length === 0) return null;
  return (
    <>
      <h2>Problems ({all.length})</h2>
      <ul aria-label="Problems">
        {all.map(({ rule, of, path, say, fix, file, line, stops, text }, at) => (
          <li key={[rule, of ?? `${file} ${line}`, ...path].join(" ")}>
            <Do name="problems.show" given={{ problem: at }} aria-expanded={at === open}>
              {stops && "Stopped: "}
              {of === null && `${file}, line ${line}: `}
              {say}
            </Do>
            {at === open && <p>{fix}</p>}
            {at === open && text !== undefined && <pre>{text}</pre>}
          </li>
        ))}
      </ul>
    </>
  );
}
