import type { Color, Name } from "./bridge/messages.ts";
import { fromHex, toHex } from "./colors.ts";

type Props = {
  label: string;
  does: Name;
  color: Color;
  enter: (color: Color) => void;
};

/** A color that can be changed. It is sent once, when the choosing is over. */
export function ColorField({ label, does, color, enter }: Props) {
  // What React calls a change comes with every move of the hand.
  const listen = (input: HTMLInputElement | null) => {
    const done = () => input && enter(fromHex(input.value));
    input?.addEventListener("change", done);
    return () => input?.removeEventListener("change", done);
  };
  const hex = toHex(color);
  return (
    <label>
      {label} <input key={hex} ref={listen} type="color" data-do={does} defaultValue={hex} />
    </label>
  );
}
