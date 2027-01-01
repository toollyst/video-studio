import { useEffect, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useDefaults, useWatch } from "../use.ts";
import { SmallPicture } from "../view/SmallPicture.tsx";

type Said = Exclude<Answers["shot.compareCalc"], { refused: unknown }>;
type Shot = Outline["shots"][number];
type Props = {
  engine: Engine | undefined;
  outline: Outline;
  name: string;
  /** The number of the other way. */
  to: number;
};

/** Between two questions about a shot whose photos are still read, in milliseconds. */
const WAIT = 200;

const percent = (far: number) => `${(100 * far).toFixed(1)} %`;

/**
 * Every shot as it is and as another way of calculating would make it, the most different ones
 * first. Each can stay as it is, whatever the project does.
 */
export function Compare({ engine, outline, name, to }: Props) {
  const { most } = useDefaults().work.compare;
  const all = useCompared(engine, outline.shots, name, to);
  const looked = outline.shots.filter(({ id }) => all.has(id));
  const found = looked
    .map((shot) => ({ shot, said: all.get(shot.id) as Said }))
    .filter(({ said }) => said.far > 0 || said.own)
    .sort((a, b) => b.said.far - a.said.far);
  const count = outline.shots.length;
  // One with a number of its own is in the list too, so that it can lose that again.
  const change = found.filter(({ said }) => said.far > 0).length;
  const says = `${looked.length} of ${count} shots looked at, ${change} of them change`;
  return (
    <div>
      <output>{says}</output>
      <ul aria-label={`What changes with ${name} ${to}`} className="compared">
        {found.slice(0, most).map(({ shot, said }) => (
          <One key={shot.id} {...{ engine, name, to, shot, said }} readOnly={!!outline.readOnly} />
        ))}
      </ul>
      {found.length > most && <p>{found.length - most} more change less than these.</p>}
    </div>
  );
}

type OneProps = Omit<Props, "outline"> & { shot: Shot; said: Said; readOnly: boolean };

function One({ engine, name, to, shot, said, readOnly }: OneProps) {
  // The frame that changes most.
  const frame = said.frames.reduce((a, b) => (b.far > a.far ? b : a), { n: 0, far: -1 });
  const of = { shot: shot.id, n: frame.n };
  return (
    <li>
      <strong>{shot.number}</strong> {percent(said.far)} different, most in frame {frame.n}
      <div>
        <figure>
          <SmallPicture engine={engine} of={of} />
          <figcaption>now ({said.is})</figcaption>
        </figure>
        <figure>
          <SmallPicture engine={engine} of={{ ...of, calc: { [name]: to } }} />
          <figcaption>new ({to})</figcaption>
        </figure>
      </div>
      {!readOnly && (
        <div>
          {said.own ? (
            <Do name="shot.setCalc" given={{ shot: shot.id, name, to: undefined }}>
              As the project
            </Do>
          ) : (
            <Do name="shot.setCalc" given={{ shot: shot.id, name, to: said.is }}>
              Keep this shot as it is
            </Do>
          )}
        </div>
      )}
    </li>
  );
}

/** What was found so far. After every step it looks again, and until then the old answers stay. */
function useCompared(engine: Engine | undefined, shots: Shot[], name: string, to: number) {
  const steps = useWatch(engine, "history.list", { last: 1 });
  const [all, setAll] = useState<ReadonlyMap<string, Said>>(new Map());
  const ids = shots.map(({ id }) => id).join(" ");
  // biome-ignore lint/correctness/useExhaustiveDependencies: another step can change any of them
  useEffect(() => {
    let isOn = true;
    const look = async () => {
      for (const shot of ids.split(" ").filter(Boolean)) {
        let said: Answers["shot.compareCalc"] | undefined;
        while (isOn) {
          said = await engine?.ask("shot.compareCalc", { shot, name, to });
          if (!said || "refused" in said || !said.waits) break;
          await new Promise((done) => setTimeout(done, WAIT));
        }
        if (!isOn) return;
        if (said && !("refused" in said)) {
          const is = said;
          setAll((all) => new Map(all).set(shot, is));
        }
      }
    };
    void look();
    return () => {
      isOn = false;
    };
  }, [engine, ids, name, to, steps]);
  return all;
}
