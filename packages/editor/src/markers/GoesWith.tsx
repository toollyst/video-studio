import { Choice } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import { nameOf, useMarkers } from "./markers.ts";

type Props = {
  engine: Engine | undefined;
  film: string;
  scene: string | undefined;
  /** With which one all of them go, nothing with none, and `undefined` when that is not the same. */
  marker: string | null | undefined;
  choose: (marker: string | null) => void;
};

/** Which marker of a scene the chosen points or keys go along with. Not there without markers. */
export function GoesWith({ engine, film, scene, marker, choose }: Props) {
  const all = useMarkers(engine, film)?.filter(
    (one) => one.scene === scene && (one.to === "scene" || one.to === "marker"),
  );
  const known = marker && !all?.some((one) => one.marker === marker);
  if (!all?.length && !known) return null;
  return (
    <Choice
      label="Goes with"
      does="motion.goWith"
      value={marker === undefined ? "?" : (marker ?? "")}
      options={[
        ...(marker === undefined ? [["?", "–"] as [string, string]] : []),
        ["", "no marker"],
        ...(known ? [[marker, "a marker that is gone"] as [string, string]] : []),
        ...(all ?? []).map((one): [string, string] => [one.marker, nameOf(one)]),
      ]}
      choose={(to) => to !== "?" && choose(to || null)}
    />
  );
}
