import { memo, useState } from "react";
import { fromHex, toHex } from "../colors.ts";
import { Do } from "../Do.tsx";
import type { Json } from "../defaults/defaults.ts";
import { projectChoices, wishesOf } from "../defaults/projects.ts";
import { useDefaults } from "../use.ts";

const isColor = (is: Json | undefined): is is [number, number, number] =>
  Array.isArray(is) && is.length === 3 && is.every((one) => typeof one === "number");

/** The ways to begin. Nothing has to be said, everything can be changed later. */
export const NewProject = memo(function NewProject() {
  const [said, setSaid] = useState<Record<string, Json>>({});
  useDefaults();
  return (
    <span>
      {projectChoices().map(([kind, title]) => {
        const all = wishesOf(kind).map(({ name, is }) => {
          return { name, is: said[`${kind}/${name}`] ?? is };
        });
        const its = all.map(({ name, is }) => [name, is]);
        return (
          <span key={kind}>
            <Do name="project.new" given={{ kind, with: Object.fromEntries(its) }}>
              New: {title}
            </Do>{" "}
            {all.map(({ name, is }) =>
              isColor(is) ? (
                <input
                  key={name}
                  type="color"
                  data-do="project.new"
                  aria-label={`New: ${title}, ${name}`}
                  value={toHex(is)}
                  onChange={({ target }) => {
                    setSaid({ ...said, [`${kind}/${name}`]: fromHex(target.value) });
                  }}
                />
              ) : null,
            )}{" "}
          </span>
        );
      })}
    </span>
  );
});
