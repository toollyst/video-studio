import { useRef, useState } from "react";
import { type App, refused } from "../all/app.ts";
import type { Args } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import type { Vary } from "../move/carry.ts";
import { CAMERAS, type Rooms, roomOf } from "../timeline/folds.ts";
import { GUIDES } from "./guiding.ts";
import { asNow, changedQuality, chooseQuality, chosenQuality, usualQuality } from "./quality.ts";

/** Some of what is there gets another value. What nobody says stays. */
const given = (...all: unknown[]) => all.some((one) => one !== undefined && one !== null);

/**
 * How somebody looks at things and works, which is in no project: how good the picture is, what
 * lies over it, and what a hand does by itself.
 */
export function useSettings(
  isSlow: boolean | undefined,
  later: typeof import("../later.ts") | undefined,
) {
  const [ownQuality, setOwnQuality] = useState(chosenQuality);
  const [allPaths, setAllPaths] = useState(false);
  const [onion, setOnion] = useState(() => ({ on: false, ...defaults.value.editor.ghosts }));
  const [guides, setGuides] = useState(GUIDES);
  /** Whether there are arrows for all three axes at what is chosen. */
  const [precise, setPrecise] = useState(false);
  /** Which part of the timeline was asked for last. */
  const [stretch, setStretch] = useState<Args["view.setTimeline"]>();
  /** Whose rows of the timeline are unfolded. The cameras have no name there. */
  const [unfolded, setUnfolded] = useState<string[]>([]);
  /** From where to where their lines go where somebody said that. */
  const [rooms, setRooms] = useState<Rooms>({});
  /** Whether there are stripes in the picture where all is white. */
  const [stripes, setStripes] = useState(false);
  /** Whether several are turned and sized around their middle. */
  const [asOne, setAsOne] = useState(true);
  const [snapping, setSnapping] = useState(() => ({ on: false, ...defaults.value.editor.snap }));
  /** Whether only what the shot shows is listed. */
  const [onlyInShot, setOnlyInShot] = useState(false);
  const [vary, setVary] = useState<Vary>({ turn: 0, size: 0 });
  /** What is typed in one field right after the other one must not bring back what was there. */
  const differs = (what: Partial<Vary>) => setVary((old) => ({ ...old, ...what }));

  const hasOwn = asNow(ownQuality);
  const quality = hasOwn ?? usualQuality(!isSlow);
  /** The same at once: another number can come before this one is drawn. */
  const latestQuality = useRef(ownQuality);
  const setQuality = (to: Args["view.quality"]) => {
    const is = changedQuality(asNow(latestQuality.current) ?? usualQuality(!isSlow), to);
    if (typeof is === "string") return refused("outOfRange", is);
    chooseQuality(is);
    latestQuality.current = is;
    setOwnQuality(is);
  };

  const does = {
    "view.quality": setQuality,
    "view.setOnion": ({ on, count, every }) => {
      if ((count ?? 1) < 1 || (count ?? 1) > 10)
        return refused("outOfRange", "there can be 1 to 10 before and after");
      if ((every ?? 1) < 1 || (every ?? 1) > 240)
        return refused("outOfRange", "from one to the next there can be 1 to 240 frames");
      setOnion((is) => ({
        on: on ?? (count || every ? true : !is.on),
        count: count ?? is.count,
        every: every ?? is.every,
      }));
    },
    "view.setGuides": ({ on, thirds, middle, safe, frames }) => {
      const wrong = frames?.find((one) => !later?.ratioOf(one));
      if (wrong !== undefined || (frames?.length ?? 0) > 2)
        return refused("badValue", `there can be two ratios like 16:9 or 2.39, not ${frames}`);
      setGuides((is) => ({
        on: on ?? (given(thirds, middle, safe, frames) || !is.on),
        thirds: thirds ?? is.thirds,
        middle: middle ?? is.middle,
        safe: safe ?? is.safe,
        frames: frames ?? is.frames,
      }));
    },
    "view.setTimeline": ({ from, to, times }) => {
      if ((times ?? 1) <= 0 || (from ?? 0) >= (to ?? Number.POSITIVE_INFINITY))
        return refused("outOfRange", "it ends after it begins, and `times` is above 0");
      setStretch({ from, to, times });
    },
    "view.unfold": ({ placement: its, on }) =>
      setUnfolded((is) => {
        const placement = its ?? CAMERAS;
        const others = is.filter((one) => one !== placement);
        return (on ?? others.length === is.length) ? [...others, placement] : others;
      }),
    "view.setLane": ({ placement, field, low, high }) => {
      const has = given(low) && given(high);
      if (has ? Number(low) >= Number(high) : given(low, high))
        return refused("outOfRange", "it needs both ends, and the lower one is below the other");
      setRooms(({ [roomOf(placement, field)]: _, ...others }) =>
        has ? { ...others, [roomOf(placement, field)]: [Number(low), Number(high)] } : others,
      );
    },
    "view.setStripes": ({ on }) => setStripes((is) => on ?? !is),
    "view.setArrows": ({ on }) => setPrecise((is) => on ?? !is),
    "view.setTogether": ({ on }) => setAsOne((is) => on ?? !is),
    "view.setSnap": ({ on, grid, things, onto, moments }) => {
      if (!((grid ?? 0) >= 0 && (grid ?? 0) <= 100))
        return refused("outOfRange", "a step is from 0 to 100 meters");
      // With nothing at all everything is on then, or off when it was.
      const turns = !given(on, grid, things, onto, moments);
      setSnapping((is) => ({
        on: on ?? (given(grid, things, onto) || (turns ? !(is.on && is.moments) : is.on)),
        moments: moments ?? (turns ? !(is.on && is.moments) : is.moments),
        grid: grid ?? is.grid,
        things: things ?? is.things,
        onto: onto ?? is.onto,
      }));
    },
    "view.onlyInShot": ({ on }) => setOnlyInShot((is) => on ?? !is),
    "view.paths": ({ all }) => setAllPaths((is) => all ?? !is),
    "placement.vary": ({ turn, size }) => {
      const now = { turn: turn ?? vary.turn, size: size ?? vary.size };
      if (!(now.turn >= 0 && now.turn <= 180)) {
        return refused("outOfRange", "it is turned by 0 to 180 degrees to either side");
      }
      if (!(now.size >= 0 && now.size <= 0.9)) {
        return refused("outOfRange", "it is larger or smaller by 0 to 90% (0.9) of its size");
      }
      if (typeof turn === "number") differs({ turn });
      if (typeof size === "number") differs({ size });
    },
  } satisfies Partial<App>;

  const is = { allPaths, onion, guides, precise, stretch, stripes, asOne, snapping, onlyInShot };
  return {
    ...is,
    ...{ unfolded, rooms },
    vary,
    quality,
    hasOwn: hasOwn !== undefined,
    setQuality,
    setOnion,
    setGuides,
    setSnapping,
    does,
  };
}
