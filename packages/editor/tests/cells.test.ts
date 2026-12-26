import { Choice } from "@kopfkino/ui";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { TABLE, type ValueRow } from "../src/values/table.ts";
import { ValueRows } from "../src/values/ValueRows.tsx";

const shot = { name: "Opening", length: 3.25 } as never;
const args: ValueRow["args"] = ({ id }, [is]) => ({ shot: id, is });

test("a line in the table is all that a new value needs", () => {
  const far: ValueRow = {
    ...{ label: "far", path: "far", as: "length", does: "shot.rename", args },
    read: ({ shot }) => [Reflect.get(shot ?? {}, "length")],
  };
  const called: ValueRow = {
    ...{ label: "called", as: "text", does: "shot.rename", args },
    read: ({ shot }) => [shot?.name ?? ""],
  };
  const table = { ...TABLE, test: [far, called] };
  const of = { id: "sh_1", shot };
  const drawn = renderToStaticMarkup(createElement(ValueRows, { kind: "test", of, table }));
  const fields = [...drawn.matchAll(/<input[^>]*>/g)].map(([input]) =>
    ["aria-label", "value", "data-do"].map((name) => input.match(`${name}="([^"]*)"`)?.[1]),
  );
  expect(fields).toEqual([
    ["far", "3.25", "shot.rename"],
    ["called", "Opening", "shot.rename"],
  ]);
  expect(drawn.replace(/<[^>]*>/g, " ")).toMatch(/far\s+m\s+●\s+called/);
  expect(far.args(of, [4], 0)).toEqual({ shot: "sh_1", is: 4 });
  expect(called.args(of, ["End"], 0)).toEqual({ shot: "sh_1", is: "End" });
});

test("a turn, a size and a place say what they mean", () => {
  const [place, turn, size] = TABLE.placement ?? [];
  const moving = { moves: true, follows: false, p: [1, 2, 3], s: [2, 2, 2], turn: null } as never;
  const of = { id: "pl_1", placement: moving };
  expect(place?.read(of)).toEqual([1, 2, 3]);
  expect(place?.args(of, [4, 2, 3], 0)).toEqual({ placement: "pl_1", p: [4, 2, 3] });
  expect(turn?.read(of)).toBeNull();
  expect(turn?.args(of, [1, 0, 0], 0)).toEqual({ placement: "pl_1", e: [1, 0, 0], alone: true });
  expect(turn?.args(of, [0, 1, 0], 1)).toEqual({ placement: "pl_1", e: [0, 1, 0] });
  expect(size?.read(of)).toEqual([2]);
  expect(size?.args(of, [3], 0)).toEqual({ placement: "pl_1", s: [3, 3, 3] });
});

test("a long list is only made when somebody opens it", () => {
  const drawn = (count: number) => {
    const all = Array.from({ length: count }, (_, n): [string, string] => [`${n}`, `Name ${n}`]);
    const about = { label: "Which", value: "7", options: all, does: "view.go", choose: () => {} };
    return [...renderToStaticMarkup(createElement(Choice, about)).matchAll(/<option/g)].length;
  };
  expect(drawn(100)).toBe(100);
  expect(drawn(5000)).toBe(1);
});
