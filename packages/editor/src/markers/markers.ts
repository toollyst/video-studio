import type { Engine } from "../bridge/engine.ts";
import type { Answers, Color, Refused } from "../bridge/messages.ts";
import { toHex } from "../colors.ts";
import { defaults } from "../defaults/defaults.ts";
import { useWatch } from "../use.ts";

export type Marker = Exclude<Answers["film.markers"], Refused>["markers"][number];

/** The markers of a film, as soon as they are known. */
export function useMarkers(engine: Engine | undefined, film: string): Marker[] | undefined {
  const said = useWatch(engine, "film.markers", { film });
  return said && "markers" in said ? said.markers : undefined;
}

export const nameOf = ({ name }: Pick<Marker, "name">) => name || "Marker";

/** Its color, or the usual one. */
export const colorOf = ({ color }: Pick<Marker, "color">) =>
  (color ?? { space: "srgb", v: defaults.value.editor.colors.marker }) as Color;

/** About how that looks on a page. */
export const paintOf = (is: Marker) => toHex(colorOf(is).v);

/** When it is seen: in the film, which can be several times, or in a scene alone. */
export function seenAt(is: Marker, scene: string | undefined): number[] {
  if (scene === undefined) return is.at;
  return is.scene === scene && is.t !== null ? [is.t] : [];
}
