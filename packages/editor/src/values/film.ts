import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Refused } from "../bridge/messages.ts";
import { countOf, FLICKS_PER_SECOND, timeText } from "../bridge/time.ts";
import { useWatch } from "../use.ts";
import { CellsContext } from "./cells.ts";

type Seen = Exclude<Answers["film.where"], Refused>["moments"][number];
type Where = {
  engine: Engine | undefined;
  /** The film that is on screen. Without one all is in the time of the scene. */
  film: string | undefined;
  /** The scene that the moments are of, and the shot on screen. */
  scene: string | undefined;
  shot: string | undefined;
};

const NOWHERE: Seen = { seen: [], beside: null };
const joined = (all: number[]) => `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`;

/**
 * Moments of a scene as somebody who sees a film wants to hear of them: when that is in the film,
 * and in which of its shots. One that several shots show is the one in the shot on screen.
 */
export function useFilmTime({ engine, film, scene, shot }: Where, moments: number[]) {
  const { count = countOf(), numberOf } = use(CellsContext) ?? {};
  const isIn = film !== undefined && scene !== undefined;
  const asks = isIn && moments.length > 0 ? engine : undefined;
  const said = useWatch(asks, "film.where", { film, scene, moments });
  // Until the answer to new ones comes, they stay as they were.
  const [last, setLast] = useState<{ moments: number[]; all: Seen[] }>({ moments: [], all: [] });
  if (said && "moments" in said && said.moments !== last.all) {
    setLast({ moments, all: said.moments });
  }
  const seen = moments.map((t, at) => {
    const known = last.moments.length === moments.length ? at : last.moments.indexOf(t);
    return last.all[known];
  });
  const name = (shot: string) => `shot ${numberOf?.(shot) ?? "?"}`;
  const one = (at: number) => {
    const { seen: all, beside } = seen[at] ?? NOWHERE;
    return { all, beside, here: all.find((one) => one.shot === shot) ?? all[0] };
  };
  /** The moment of the film, or of the scene when that is seen alone. */
  const value = (at: number) => {
    if (!isIn) return moments[at] ?? Number.NaN;
    const { here, beside } = one(at);
    return here?.from ?? beside?.T ?? Number.NaN;
  };
  return {
    /** How a number field has to read it. */
    as: isIn ? ("film" as const) : ("moment" as const),
    value,
    text: (at: number) => {
      const t = value(at);
      if (Number.isNaN(t)) return "…";
      return timeText(t, isIn ? { ...count, zero: count.start } : count);
    },
    /** What is not usual about when that is: that several shots show it, or none. */
    say: (at: number) => {
      if (!isIn || !seen[at]) return undefined;
      const { all, beside } = one(at);
      const shots = [...new Set(all.map(({ shot }) => numberOf?.(shot) ?? 0))];
      if (shots.length > 1) return `Shots ${joined(shots)} show this`;
      if (all.length > 0) return undefined;
      if (!beside) return "Not in the film";
      if (beside.by === 0) return `Not in the film: ${name(beside.shot)} jumps over it`;
      const seconds = Math.round((Math.abs(beside.by) / FLICKS_PER_SECOND) * 100) / 100;
      const when = `${seconds} s ${beside.by > 0 ? "after" : "before"}`;
      return `Not in the film: ${when} ${name(beside.shot)}`;
    },
    isSeen: (at: number) => !isIn || !seen[at] || one(at).all.length > 0,
    /**
     * The moment of the scene that somebody means who says when that is in the film: what is seen
     * then, or else what this shot would show. A hand that drags stays with the shot in which it
     * began.
     */
    ofScene: async (at: number, film_: number, hand: boolean) => {
      if (!isIn) return film_;
      const ask = async (shot?: string) => {
        const args = { film, T: film_, ...(shot && { shot }) };
        const said = await engine?.ask("film.at", args);
        return said && "t" in said && said.scene === scene ? (said.t ?? undefined) : undefined;
      };
      const { here, beside } = one(at);
      const its = here?.shot ?? beside?.shot ?? shot;
      return (hand ? undefined : await ask()) ?? (its && (await ask(its))) ?? undefined;
    },
  };
}
