import type { Engine } from "../bridge/engine.ts";
import { useWatch } from "../use.ts";

type Props = { engine: Engine | undefined; entity: string };

/** What the shape of an entity is made of, or why nobody can say it. */
export function Mesh({ engine, entity }: Props) {
  const is = useWatch(engine, "entity.mesh", { entity });
  if (!is) return null;
  if ("refused" in is) return <section aria-label="Shape">{is.refused.say}</section>;
  const { points, faces, triangles, parts, uvs } = is;
  return (
    <section aria-label="Shape">
      {points} points · {faces} faces · {triangles} triangles · {parts} parts · {uvs} uv{" "}
      {uvs === 1 ? "set" : "sets"}
    </section>
  );
}
