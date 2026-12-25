import { memo } from "react";
import type { Engine } from "./bridge/engine.ts";
import type { Color, Name, Point } from "./bridge/messages.ts";
import { Choice } from "./Choice.tsx";
import { fromHex, toHex } from "./colors.ts";
import { useSteady, useWatch } from "./use.ts";
import { Fields, numberIn } from "./values/Fields.tsx";

type Props = {
  engine: Engine | undefined;
  label: string;
  does: Name;
  color: Color;
  /** Whether something is made of it, and not only seen behind everything. */
  surface?: boolean;
  enter: (color: Color) => Promise<boolean>;
};

const SPACES: [Color["space"], string][] = [
  ["srgb", "sRGB"],
  ["p3", "P3"],
  ["acescg", "ACEScg"],
  ["linear", "Linear"],
];

/** A color that can be changed. It is sent once, when the choosing is over. */
export function ColorField(props: Props) {
  const { engine, label, does, color, surface, enter } = props;
  // Only another space makes other numbers. As long as it stays, they are what somebody wrote.
  const change = async (to: string) => {
    if (to === color.space) return;
    const said = await engine?.ask("color.convert", { color, to, surface });
    if (said && "color" in said) await enter(said.color);
  };
  const pick = useSteady((hex: string) => enter({ ...color, v: fromHex(hex) }));
  return (
    <span>
      {color.space === "srgb" ? (
        <Picked {...{ label, does, pick }} hex={toHex(color.v)} />
      ) : (
        <Numbers {...props} />
      )}{" "}
      <Choice
        label={`${label} space`}
        does={does}
        value={color.space}
        options={SPACES}
        choose={change}
      />
    </span>
  );
}

type PickedProps = Pick<Props, "label" | "does"> & { hex: string; pick: (hex: string) => void };

const Picked = memo(function Picked({ label, does, hex, pick }: PickedProps) {
  // What React calls a change comes with every move of the hand.
  const listen = (input: HTMLInputElement | null) => {
    const done = () => input && pick(input.value);
    input?.addEventListener("change", done);
    return () => input?.removeEventListener("change", done);
  };
  return (
    <label>
      {label} <input key={hex} ref={listen} type="color" data-do={does} defaultValue={hex} />
    </label>
  );
});

function Numbers({ engine, label, does, color, enter }: Props) {
  const said = useWatch(engine, "color.convert", { color, to: "srgb" });
  const background = said && "srgb" in said ? toHex(said.srgb) : undefined;
  return (
    <span>
      <span style={{ background, border: "1px solid" }}>&emsp;</span>{" "}
      <Fields
        labels={["red", "green", "blue"].map((part) => `${label} ${part}`)}
        values={color.v.map(String)}
        does={does}
        enter={(texts) => enter({ ...color, v: texts.map(numberIn) as Point })}
      />
    </span>
  );
}
