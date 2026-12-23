import type { Changed, Lists, Outline } from "./messages.ts";

/** A copy of the outline in which these rows are as they are now. */
export function apply(outline: Outline, changed: Changed[]): Outline {
  const next = { ...outline };
  for (const { list, id, row } of changed) {
    if (list === "project") Object.assign(next, row);
    else put(next, list, id, row);
  }
  return next;
}

function put(outline: Outline, list: keyof Lists, id: string, row: Changed["row"]) {
  const others = (outline[list] as Lists["films"]).filter((one) => one.id !== id);
  if (row) others.push(row as Lists["films"][number]);
  // By the code of the letters, as the engine does it. An ordinary comparison of texts in a
  // browser depends on the language.
  const before = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
  others.sort((a, b) => before(a.order, b.order) || before(a.id, b.id));
  Object.assign(outline, { [list]: others });
}
