import { useTyped } from "@kopfkino/ui";
import type { Vary as Is } from "../move/carry.ts";
import type { Cells } from "../values/cells.ts";

type Props = { vary: Is; change: (what: Partial<Is>) => void } & Pick<Cells, "read">;

/** How different one is from the next when several are put there by hand. */
export function Vary({ vary, change, read }: Props) {
  const { turn, size } = vary;
  const typing = (value: number, as: "angle" | "number", to: (is: number) => Partial<Is>) =>
    // biome-ignore lint/correctness/useHookAtTopLevel: it is called twice, always in this order
    useTyped(`${value}`, async (text) => {
      const is = await read({ text, as });
      if (is === undefined) return false;
      change(to(is));
      return true;
    });
  const turned = typing(turn, "angle", (is) => ({ turn: Math.min(Math.max(is, 0), 180) }));
  const sized = typing(size * 100, "number", (is) => ({
    size: Math.min(Math.max(is, 0), 90) / 100,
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
