import { useMemo, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Refused, Size } from "../bridge/messages.ts";
import type { Spot } from "../move/plane.ts";
import { useWatch } from "../use.ts";
import { drawn, eyeOf, nearer, type Plan, sightOf, turned } from "./plan.ts";

/** What somebody made of the plan of a scene, and what it was before it was seen from the side. */
type Own = { scene: string; plan: Plan; before?: Plan | undefined };

/** Seen from the side when nobody says how much, and from which one. */
const ASIDE = { tilt: 50, turn: 30 };

/** What the engine says, as a plan. */
const planOf = (is: Answers["view.plan"] | undefined): Plan | undefined =>
  is && "p" in is && is.across !== null
    ? { middle: is.p, across: is.across, tilt: 0, turn: 0 }
    : undefined;

export type Planned = ReturnType<typeof usePlan>;

/**
 * From where the plan of a scene is seen. That is in no project. As long as nobody changed it,
 * everything is in it, also what comes later. `scene` is only there when somebody sees the plan.
 */
export function usePlan(engine: Engine | undefined, scene: string | undefined, shape: Size) {
  const [own, setOwn] = useState<Own>();
  const [cut, setCut] = useState<number>();
  const [width, height] = shape;
  const aspect = width / height;
  const all = useWatch(scene ? engine : undefined, "view.plan", { scene, aspect });
  const usual = useMemo(() => planOf(all), [all]);
  const mine = own?.scene === scene ? own : undefined;
  const plan = mine?.plan ?? usual;
  const seen = useMemo(
    () => plan && { eye: eyeOf(plan, cut), sight: sightOf(plan, [width, height]) },
    [plan, cut, width, height],
  );

  /** What comes fast one after another is not on the page yet, but each goes on from the last. */
  function change(how: (plan: Plan) => Plan) {
    setOwn((old) => {
      const from = old?.scene === scene ? old : undefined;
      const plan = from?.plan ?? usual;
      return scene && plan ? { ...from, scene, plan: how(plan) } : old;
    });
  }

  return {
    plan,
    eye: seen?.eye,
    sight: seen?.sight,
    cut,
    setCut,
    change,
    /** From now on it does not go along with what is in the scene. */
    hold: () => change((plan) => plan),
    /** Everything again, and also what comes later. */
    all: () => setOwn(undefined),
    /** The hand went from one point to another with the middle or the right button. */
    draw: (from: Spot, to: Spot) => change((plan) => drawn(plan, shape, from, to)),
    around: (right: number, down: number) => change((plan) => turned(plan, right, down)),
    wheel: (by: number, spot: Spot) => change((plan) => nearer(plan, shape, by, spot)),
    /** From the side, or back to what was seen before that. */
    tilt: (tilt?: number, turn?: number) =>
      setOwn((old) => {
        const from = old?.scene === scene ? old : undefined;
        const plan = from?.plan ?? usual;
        if (!scene || !plan) return old;
        const isAsked = tilt !== undefined || turn !== undefined;
        if (plan.tilt > 0 && !isAsked) {
          return { scene, plan: from?.before ?? { ...plan, tilt: 0, turn: 0 } };
        }
        const to = isAsked ? { tilt, turn } : ASIDE;
        const next = { ...plan, tilt: to.tilt ?? plan.tilt, turn: to.turn ?? plan.turn };
        return { scene, plan: next, before: plan.tilt > 0 ? from?.before : plan };
      }),
    /** All of these, as they are seen from where it is seen now. */
    async fit(ask: { t: number; shot?: string | undefined; placements: string[] }) {
      if (!engine || !scene || !seen) return undefined;
      const said = await engine.ask("view.plan", { scene, ...ask, q: seen.eye.q, aspect });
      const fits = planOf(said);
      if (fits) change(({ tilt, turn }) => ({ ...fits, tilt, turn }));
      return said && "refused" in said ? (said satisfies Refused) : undefined;
    },
  };
}
