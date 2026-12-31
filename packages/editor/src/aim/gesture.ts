import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Moment, Turn } from "../move/hand.ts";
import type { Spot } from "../move/plane.ts";
import { type Aimed, aimedOf, type Kind, type Start, turnOfAimed } from "./aim.ts";

/** What a hand needs that takes hold of a camera. */
export type Held = { camera: string; now: Moment; turn: Turn; engine: Engine };
export type Hands = {
  /** The camera and the moment that are on screen, or nothing when it cannot be moved. */
  begin: () => Held | undefined;
  /** What is on screen, only to ask about it. */
  now: () => Moment | undefined;
  drag: (shot: string | undefined, turn: Turn) => Drag;
  /** Asks whether one that looks somewhere is turned by hand from now on. */
  ask: (why: string, held: Held) => void;
};

export type Gesture = {
  kind: Kind;
  /** Where the camera is from now on, as somebody sees it who knows where it was. */
  to: (how: (start: Start) => Aimed) => void;
  commit: () => void;
  cancel: () => void;
};

const TURNS: Kind[] = ["turn", "lean", "around"];
const GOES: Kind[] = ["shift", "nearer", "around", "dolly"];
const LENS: Kind[] = ["lens", "dolly"];
/** They are about what is in the middle, wherever the hand is. */
const ABOUT_MIDDLE: Kind[] = ["around", "dolly"];
const MIDDLE: Spot = [0.5, 0.5];

/**
 * Takes hold of the camera that is on screen, by what is at `spot` of the picture. It is one
 * step when it is over, or none when nothing came of it.
 */
export function begin(hands: Hands, kind: Kind, spot: Spot, aspect: number): Gesture | undefined {
  const held = hands.begin();
  if (!held) return undefined;
  const { camera, now, turn, engine } = held;
  const ids = { take: newId("tk"), layer: newId("ly"), point: newId("pt"), start: newId("pt") };
  let went = false;
  let over = false;
  /** Where it is now, once it is known where it was. */
  let last: ((start: Start) => Aimed) | undefined;
  let send: (() => void) | undefined;

  const start = async (): Promise<[Start, Drag, boolean] | undefined> => {
    await turn.before;
    const point = ABOUT_MIDDLE.includes(kind) ? MIDDLE : spot;
    const picked = await engine.ask("view.pick", { ...now.ask, point, aspect, pinned: true });
    if ("refused" in picked || !picked.camera) return undefined;
    const { camera: sight, hits, t } = picked;
    const [seen] = hits;
    let turns = TURNS.includes(kind);
    if (turns) {
      const said = await engine.ask("placement.turning", { placement: camera, t, shot: now.shot });
      const why = "why" in said ? said.why : null;
      // Going around it still can, and then what it looks at decides the rest.
      if (why && kind !== "around") {
        hands.ask(why, held);
        return undefined;
      }
      turns = !why;
    }
    return [
      { sight, is: aimedOf(sight), spot, hit: seen?.at, normal: seen?.normal },
      hands.drag(now.shot, turn),
      turns,
    ];
  };
  const started = start().then((is) => {
    if (!is) {
      over = true;
      turn.done();
      return undefined;
    }
    const [from, drag, turns] = is;
    send = () => {
      if (!last) return;
      const to = last(from);
      const { p, e, lens } = from.is;
      const isElsewhere = GOES.includes(kind) && to.p.some((x, i) => x !== p[i]);
      const looks = turns && to.e.some((x, i) => x !== e[i]);
      went = isElsewhere || looks || to.lens !== lens;
      drag.update({
        camera,
        ...now.when,
        ...ids,
        ...(GOES.includes(kind) && { p: to.p }),
        ...(turns && { q: turnOfAimed(to) }),
        ...(LENS.includes(kind) && { lens: to.lens }),
      });
    };
    send();
    return drag;
  });
  const end = (how: (drag: Drag) => Promise<void>) => () => {
    if (over) return;
    over = true;
    started.then((drag) => drag && how(drag));
  };
  return {
    kind,
    to: (how) => {
      if (over) return;
      last = how;
      send?.();
    },
    commit: end((drag) => drag.commit(() => went)),
    cancel: end((drag) => drag.cancel()),
  };
}
