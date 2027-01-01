import { Choice, useSteady } from "@kopfkino/ui";
import { memo, use, useLayoutEffect, useRef } from "react";
import type { Engine } from "./bridge/engine.ts";
import { newId } from "./bridge/id.ts";
import type { Color, Command, Name, Point } from "./bridge/messages.ts";
import { fromHex, toHex } from "./colors.ts";
import { useWatch } from "./use.ts";
import { CellsContext } from "./values/cells.ts";
import { type How, Numbers } from "./values/Numbers.tsx";

type Props = {
  engine: Engine | undefined;
  label: string;
  does: Name;
  color: Color;
  /** Whether something is made of it, and not only seen behind everything. */
  surface?: boolean;
  /** The arguments of `does` for a color. */
  args: (color: Color, ids: How["ids"]) => object;
  seen?: string | undefined;
  /** What says which moment it is, when that can be another one next. */
  about?: string;
  /** Its numbers by now, when that can be something else than what is shown yet. */
  ask?: () => Promise<number[] | undefined>;
  /** What the change is over with. */
  after?: () => Promise<unknown>;
};

const SPACES: [Color["space"], string][] = [
  ["srgb", "sRGB"],
  ["p3", "P3"],
  ["acescg", "ACEScg"],
  ["linear", "Linear"],
];

/** A color that can be changed. It is sent once, when the choosing is over. */
export function ColorField(props: Props) {
  const { engine, label, does, color, surface, args, seen, after } = props;
  const cells = use(CellsContext);
  const enter = async (color: Color) => {
    const ids = { take: newId("tk"), layer: newId("ly") };
    const command = { name: does, args: args(color, ids), seenShot: seen } as Command;
    if (await cells?.run(command)) await after?.();
  };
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
        <Written {...props} />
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
  const field = useRef<HTMLInputElement>(null);
  // It stays the same field, so that the keys after this still go there.
  useLayoutEffect(() => {
    if (field.current) field.current.value = hex;
  }, [hex]);
  // What React calls a change comes with every move of the hand.
  const listen = (input: HTMLInputElement | null) => {
    field.current = input;
    const done = () => input && pick(input.value);
    input?.addEventListener("change", done);
    return () => input?.removeEventListener("change", done);
  };
  return (
    <label>
      {label} <input ref={listen} type="color" data-do={does} defaultValue={hex} />
    </label>
  );
});

function Written({ engine, label, does, color, args, seen, about, ask, after }: Props) {
  const said = useWatch(engine, "color.convert", { color, to: "srgb" });
  const background = said && "srgb" in said ? toHex(said.srgb) : undefined;
  return (
    <span>
      <span style={{ background, border: "1px solid" }}>&emsp;</span>{" "}
      <Numbers
        {...{ about, ask }}
        as="number"
        labels={["red", "green", "blue"].map((part) => `${label} ${part}`)}
        values={color.v}
        does={does}
        seen={seen}
        args={(v, { ids }) => args({ ...color, v: v as Point }, ids)}
        {...(after && { after })}
      />
    </span>
  );
}
