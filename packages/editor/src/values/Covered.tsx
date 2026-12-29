import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { layerNames, layersIn } from "../move/layer.ts";
import { useWatch } from "../use.ts";
import { short } from "./Numbers.tsx";
import { isColor, numbersIn, type Row } from "./value.ts";

export const isOn = (value: unknown) => value === true || value === 1;
export function say({ kind }: Row, value: unknown): string {
  if (kind === "switch") return isOn(value) ? "yes" : "no";
  const all = numbersIn(value)
    .map((x) => short(x))
    .join(", ");
  return all ? `${isColor(value) ? `${value.space} ` : ""}${all}` : "is not known";
}

/** The moment on screen, and while it plays the one at which that began. */
export function useStillTime(t: number | undefined): number | undefined {
  const [last, setLast] = useState(t);
  if (t !== undefined && t !== last) setLast(t);
  return t ?? last;
}

/** What a layer is called. */
export function useLayerName(
  engine: Engine | undefined,
  placement: string,
  t: number | undefined,
  id: string | null | undefined,
): string {
  const all = useWatch(id && t !== undefined ? engine : undefined, "motion.layers", {
    placement,
    t,
  });
  return layerNames(layersIn(all)).find((layer) => layer.id === id)?.name ?? "Another layer";
}

type Props = { engine: Engine | undefined; placement: string; t: number | undefined; is: Row };

/** Which layer covers a value, and what is seen for that. */
export function Covered({ engine, placement, t, is }: Props) {
  const by = is.coveredBy;
  const name = useLayerName(engine, placement, useStillTime(t), by);
  return by && <span data-covered-by={by}>{`${name} covers it: ${say(is, is.seen)}`}</span>;
}
