import { Choice } from "@kopfkino/ui";
import { useState } from "react";
import { newId } from "../bridge/id.ts";
import type { Args, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import type { meant } from "../does.ts";
import { byId, insideOf, placementName } from "../names.ts";
import { Numbers } from "./Numbers.tsx";

type Is = Args["placement.setInside"];

/** Makes one of what is chosen, or shows what is made of others and what of that is different. */
export function Grouped({
  outline,
  chosen,
}: {
  outline: Outline;
  chosen: ReturnType<typeof meant>;
}) {
  const { entity, placement } = chosen;
  const inside = insideOf(entity);
  const [wanted, want] = useState("");
  const all = outline.placements.filter(({ scene }) => scene === inside);
  const one = byId(all, wanted) ?? all[0];
  const only = placement?.only?.filter(
    ({ inside }) => inside.length === 1 && inside[0] === one?.id,
  );
  const here = (field: Is["field"]) => only?.find((is) => is.field === field)?.value;
  const given = { placement: placement?.id, inside: [one?.id] };
  const seen = (here("show.picture") ?? one?.shown) === true;
  const p = (here("at.p") ?? one?.p) as number[] | null | undefined;
  return (
    <>
      <Do name="entity.groupFrom">Make one of these</Do>
      {inside && (
        <fieldset>
          <legend>Made of {all.length}</legend>
          <Do name="view.inside" given={placement ? {} : { entity: entity?.id }}>
            Go into it
          </Do>{" "}
          {placement && <Do name="placement.ungroup">Take apart</Do>}
          {placement && one && (
            <p>
              <Choice
                label="Different only here"
                does="placement.setInside"
                value={one.id}
                options={all.map(({ id }) => [id, placementName(outline, id)])}
                choose={want}
              />{" "}
              <Do
                name="placement.setInside"
                given={{ ...given, field: "show.picture", value: !seen }}
              >
                {seen ? "Hide it only here" : "Show it here"}
              </Do>{" "}
              {p && !one.moves && (
                <Numbers
                  key={`${placement.id} ${one.id}`}
                  as="length"
                  labels={["x only here", "y only here", "z only here"]}
                  values={p}
                  does="placement.setInside"
                  args={(value) => ({ ...given, field: "at.p", value, seed: newId("sd") })}
                />
              )}{" "}
              {only?.map(({ field }) => (
                <Do key={field} name="placement.setInside" given={{ ...given, field, value: null }}>
                  {field === "at.p" ? "Its place as everywhere" : "As everywhere"}
                </Do>
              ))}
            </p>
          )}
        </fieldset>
      )}
    </>
  );
}
