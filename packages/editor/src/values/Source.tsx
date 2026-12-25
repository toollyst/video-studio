import { memo } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Args, Command } from "../bridge/messages.ts";
import { Choice } from "../Choice.tsx";
import { useWatch } from "../use.ts";
import { Fields } from "./Fields.tsx";

type Props = {
  engine: Engine | undefined;
  entity: string;
  run: (command: Command) => Promise<boolean>;
};

/** The usual names. Any other text is taken too. */
const LICENSES = [
  "CC0-1.0",
  "CC-BY-4.0",
  "CC-BY-SA-4.0",
  "CC-BY-NC-4.0",
  "MIT",
  "Apache-2.0",
  "OFL-1.1",
];

const TEXTS = [
  ["Made by", "by"],
  ["License", "license"],
  ["Address", "url"],
  ["Received", "date"],
] as const;

const MADE: [string, string][] = [
  ["unknown", "Not known"],
  ["human", "No"],
  ["mixed", "Partly"],
  ["ai", "Yes"],
];

/** Who made an entity, and what it may be used for. */
export const Source = memo(function Source({ engine, entity, run }: Props) {
  const said = useWatch(engine, "value.fields", { of: entity, path: ["source"] });
  if (!said || !("fields" in said)) return null;
  const is = (name: string) => {
    const text = said.fields.find((field) => field.name === name)?.is;
    return typeof text === "string" ? text : "";
  };
  const set = (what: Omit<Args["entity.setSourceInfo"], "entity">) =>
    run({ name: "entity.setSourceInfo", args: { entity, ...what } });
  return (
    <fieldset>
      <legend>Where it came from</legend>
      {TEXTS.map(([label, name]) => (
        <p key={name}>
          <Fields
            labels={[label]}
            values={[is(name)]}
            does="entity.setSourceInfo"
            list={name === "license" ? "licenses" : undefined}
            enter={([text = ""]) => set({ [name]: text })}
          />
        </p>
      ))}
      <datalist id="licenses">
        {LICENSES.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      <Choice
        label="Made with AI?"
        does="entity.setSourceInfo"
        value={is("made") || "unknown"}
        options={MADE}
        choose={(made) => set({ made: made as "ai" })}
      />
    </fieldset>
  );
});
