import { useTyped } from "@kopfkino/ui";
import type { Vary as Is } from "../move/carry.ts";
import type { Cells } from "../values/cells.ts";

/** `change` is whether it is done, or whoever typed it was told why not. */
type Props = { vary: Is; change: (what: Partial<Is>) => boolean } & Pick<Cells, "read">;

/** How different one is from the next when several are put there by hand. */
export function Vary({ vary, change, read }: Props) {
  const { turn, size } = vary;
  const typing = (value: number, as: "angle" | "percent", to: (is: number) => Partial<Is>) =>
    // biome-ignore lint/correctness/useHookAtTopLevel: it is called twice, always in this order
    useTyped(`${value}`, async (text) => {
      const is = await read({ text, as });
      return is !== undefined && change(to(is));
    });
  const turned = typing(turn, "angle", (turn) => ({ turn }));
  const sized = typing(Number((size * 100).toFixed(6)), "percent", (percent) => ({
    size: percent / 100,
  }));
  return (
    <p>
      Each one differs:{" "}
      <label>
        turn ± <input data-do="placement.vary" size={3} {...turned} />°
      </label>{" "}
      <label>
        size ± <input data-do="placement.vary" size={3} {...sized} />%
      </label>
    </p>
  );
}
