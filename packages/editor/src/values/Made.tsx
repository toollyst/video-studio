import type { Body, Color, Command, Outline } from "../bridge/messages.ts";
import { Fields, numberIn } from "./Fields.tsx";
import { BELOW } from "./OverTime.tsx";

type Props = {
  entity: Outline["entities"][number];
  run: (command: Command) => Promise<boolean>;
};

/** What a shape without a color looks like: it sends half of the light back. */
export const GREY: Color = { space: "srgb", v: [188 / 255, 188 / 255, 188 / 255] };

/** The measures of a shape: what they are called, what they are, and how to say new ones. */
export function measures(body: Body | null | undefined) {
  if (!body || !("shape" in body) || body.shape === "sun") return undefined;
  if (body.shape === "ball") {
    const values = body.radius === null ? null : [body.radius];
    return { labels: ["radius"], values, params: ([radius]: unknown[]) => ({ radius }) };
  }
  const labels = body.shape === "box" ? ["width", "height", "depth"] : ["width", "depth"];
  return { labels, values: body.size, params: (size: unknown[]) => ({ size }) };
}

/** What an entity is made of, everywhere it stands. */
export function Made({ entity: { id, body }, changes, run }: Props & { changes: Set<string> }) {
  const all = measures(body);
  if (!all) return null;
  const { labels, values, params } = all;
  if (changes.has(`body.params.${"radius" in params([]) ? "radius" : "size"}`))
    return (
      <p>
        {labels.join(", ")}: {BELOW}
      </p>
    );
  return (
    <p>
      {values ? (
        <Fields
          labels={labels}
          values={values.map(String)}
          does="entity.setBody"
          enter={(texts) => {
            const body = { params: params(texts.map(numberIn)) };
            return run({ name: "entity.setBody", args: { entity: id, body } });
          }}
        />
      ) : (
        `${labels.join(", ")}: not a fixed value `
      )}
    </p>
  );
}
