import { useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Outline } from "../bridge/messages.ts";
import { useValue } from "../use.ts";

type Props = {
  engine: Engine | undefined;
  shot: Outline["shots"][number];
  /** While something moves on screen the graphics card has enough to do. */
  busy: boolean;
  /** What was seen in it up to now. */
  found: (seen: ReadonlySet<string>) => void;
};

/** First a frame out of so many, because most of what is there is seen in those already. */
const ROUGH = 12;
/** So long nothing may change before all is looked at again, and so long others come first. */
const [QUIET, BETWEEN] = [300, 20];
const wait = (time: number) => new Promise((done) => setTimeout(done, time));

/** Looks through every frame of a shot for what is seen there, and again after every change. */
export function InShot({ engine, shot, busy, found }: Props) {
  const changes = useValue(engine?.changes);
  const [done, setDone] = useState<number>();
  /** Whether somebody still wants to know. */
  const now = useRef({ busy, found });
  now.current = { busy, found };
  const last = useRef<string>(undefined);
  const { id } = shot;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `changes` says that all can be another
  useEffect(() => {
    let gone = false;
    const look = async (engine: Engine) => {
      const seen = new Set<string>();
      const isFirst = last.current !== id;
      if (isFirst) now.current.found(seen);
      last.current = id;
      setDone(0);
      if (!isFirst) await wait(QUIET);
      for (const every of [ROUGH, 1]) {
        for (let n: number | null = 0; n !== null; ) {
          while (now.current.busy && !gone) await wait(QUIET);
          if (gone) return;
          const said: Answers["shot.seen"] = await engine.ask("shot.seen", { shot: id, n, every });
          if (gone || "refused" in said) return;
          for (const one of said.placements) seen.add(one);
          if (every === 1) setDone((said.next ?? said.frames) / said.frames);
          // Later nothing goes away that only was not looked at yet.
          if (isFirst) now.current.found(new Set(seen));
          n = said.next;
          await wait(BETWEEN);
        }
      }
      if (gone) return;
      now.current.found(seen);
      setDone(undefined);
    };
    // Without an answer the engine is gone, and the next one is asked again.
    if (engine) look(engine).catch(() => {});
    return () => {
      gone = true;
    };
  }, [engine, id, changes]);
  return done === undefined ? null : (
    <span data-looking> Looking through the shot: {Math.round(done * 100)} %</span>
  );
}
