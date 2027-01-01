import { type Slide, useHand, useSteady } from "@kopfkino/ui";
import { use, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import { meet, othersIn } from "../timeline/meet.ts";
import { useStretch, Wide } from "../timeline/Stretching.tsx";
import { CellsContext } from "../values/cells.ts";
import { type Marker, nameOf, paintOf, seenAt, useMarkers } from "./markers.ts";

/** So many rows are asked for what moves then, which a hand can meet. */
const ROWS = 15;

type Props = {
  engine: Engine | undefined;
  film: Outline["films"][number];
  /** The scene that is seen alone. Without one all is in the time of the film. */
  scene?: string | undefined;
  /** How long all of it is, in flicks. */
  whole: number;
  /** The moment on screen. */
  at: number | undefined;
  /** When the shots of the film begin. */
  cuts: number[];
  /** Whether what a hand moves meets other moments. */
  snaps: boolean;
  chosen: string;
  choose: (marker: string) => void;
  go: (t: number) => void;
};
type Seen = { id: string; is: Marker; at: number };

/**
 * Whoever had some keeps the place for them, so that nothing below moves away from a hand when
 * another project comes. Nobody else gives a line of the timeline for that.
 */
const place = { stays: false };

/** The markers of a film or a scene, right where they are. A hand takes them elsewhere. */
export function Flags(props: Props) {
  const { engine, film, scene, whole, at, cuts, snaps, chosen, choose, go } = props;
  const all = useMarkers(engine, film.id);
  const [from, to] = useStretch()?.near ?? [0, whole];
  const box = useRef<HTMLDivElement>(null);
  /** What a hand has, and where it is with it. */
  const [held, setHeld] = useState<Seen>();
  const drag = use(CellsContext)?.drag;

  const every = (all ?? []).flatMap((is) =>
    seenAt(is, scene).map((at, nth): Seen => ({ id: `${is.marker} ${nth}`, is, at })),
  );
  const take = useSteady(async (one: Seen): Promise<Slide | undefined> => {
    const width = box.current?.getBoundingClientRect().width ?? 0;
    if (!drag || width <= 0) return undefined;
    const { is } = one;
    choose(is.marker);
    setHeld(one);
    const args = { film: film.id, ...(scene && { scene }), first: 0, rows: ROWS };
    const said = snaps ? await engine?.ask("timeline.rows", args) : undefined;
    const now = at ?? 0;
    const marks = said && "rows" in said ? othersIn(said, now, cuts, []) : [now, ...cuts];
    const rest = every.filter((other) => other.is.marker !== is.marker).map(({ at }) => at);
    const others = snaps ? [...marks, ...rest] : [];
    const reach = (defaults.value.editor.hand.time / width) * whole;
    const its = drag("marker.set");
    const end = (how: "commit" | "cancel") => () =>
      void its[how]().finally(() => setHeld(undefined));
    return {
      update: (x, { altKey, shiftKey } = { altKey: false, shiftKey: false }) => {
        const by = (x / width) * whole;
        const come = altKey && shiftKey ? undefined : meet(by, [one.at], others, reach, film.fps);
        const to = Math.min(Math.max(come?.at ?? Math.round(one.at + by), 0), whole);
        setHeld({ ...one, at: to });
        const when = scene ? { at: is.after + to - one.at } : { t: to, film: film.id };
        its.update({ marker: is.marker, ...when, nearest: true });
      },
      commit: end("commit"),
      cancel: end("cancel"),
    };
  });

  // One that a hand has stays in it, also when the film shows it elsewhere for now.
  const rest = every.filter(({ id, at }) => id !== held?.id && at >= from && at <= to);
  const seen = held ? [...rest, held] : rest;
  const isEmpty = seen.length === 0 || whole <= 0;
  useEffect(() => {
    if (!isEmpty) place.stays = true;
  }, [isEmpty]);
  if (isEmpty) {
    if (!place.stays) return null;
    return (
      <Wide>
        <div className="flags" />
      </Wide>
    );
  }
  return (
    <Wide>
      {/* biome-ignore lint/a11y/useSemanticElements: it is no list of fields */}
      <div ref={box} className="flags" role="group" aria-label="Markers there">
        {seen
          .toSorted((a, b) => (a.id < b.id ? -1 : 1))
          .map((one) => (
            <Flag
              key={one.id}
              {...{ one, whole, take, go }}
              choose={choose}
              isChosen={one.is.marker === chosen}
            />
          ))}
      </div>
    </Wide>
  );
}

type FlagProps = Pick<Props, "whole" | "choose" | "go"> & {
  one: Seen;
  isChosen: boolean;
  take: (one: Seen) => Promise<Slide | undefined>;
};

function Flag({ one, whole, isChosen, take, choose, go }: FlagProps) {
  const { is, at } = one;
  const press = () => {
    choose(is.marker);
    go(at);
  };
  const hand = useHand(() => take(one), press);
  return (
    <Do
      name="view.choose"
      aria-pressed={isChosen}
      aria-label={nameOf(is)}
      data-marker={is.marker}
      style={{ left: `${(at / whole) * 100}%`, borderColor: paintOf(is) }}
      onClick={press}
      {...hand}
    >
      {nameOf(is)}
    </Do>
  );
}
