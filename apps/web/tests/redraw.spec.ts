import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";

listen();

const BALL = "en_01kdvdna06e008000000000006";
const PLACEMENTS = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";

/** The film with two shots, but with 300 entities, 1000 times in the scene that is on screen. */
function large(folder: string) {
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const ball = JSON.parse(readFileSync(`${folder}/entities/${BALL}.json`, "utf8"));
  const idOf = (kind: string, n: number) =>
    `${kind}_01kdvdna06e00800000001${`${n}`.padStart(4, "0")}`;
  const order = (n: number) => `c${`${n}`.padStart(3, "0")}`;
  for (let n = 0; n < 295; n++) {
    const one = { ...ball, id: idOf("en", n), name: `Ball ${n}`, order: order(n) };
    writeFileSync(`${folder}/entities/${one.id}.json`, JSON.stringify(one));
  }
  const rows = Array.from({ length: 995 }, (_, n) => {
    const at = { p: [(n % 40) - 20, 0.1, -(n / 40)], s: [0.1, 0.1, 0.1] };
    return JSON.stringify({ id: idOf("pl", n), entity: idOf("en", n % 295), order: order(n), at });
  });
  const file = `${folder}/${PLACEMENTS}`;
  writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n${rows.join("\n")}\n`);
}

/** `beside` is how often anything in the columns beside the picture was drawn. */
type Drawn = { beside: number; times: Record<string, number>; last: number; wrong: string[] };
type Fiber = {
  tag: number;
  flags: number;
  stateNode: Element;
  alternate: Fiber | null;
  child: Fiber | null;
  sibling: Fiber | null;
};

/**
 * Counts which parts of the page are drawn, each by what stands first in it. React tells this
 * its own tool for looking inside, in the finished page too, and that has to be there first.
 */
function count() {
  const drawn: Drawn = { beside: 0, times: {}, last: 0, wrong: [] };
  const [FUNCTION, ELEMENT, FORWARDS, MEMO, WORKED] = [0, 5, 11, 15, 1];
  const nameOf = (one: Element) => {
    if (one.matches("[role=treeitem]")) return `line of ${one.closest("[role=tree]")?.ariaLabel}`;
    if (one.matches("li")) return `line of ${one.parentElement?.ariaLabel}`;
    if (one.matches("[data-shot]")) return "shot";
    return one.matches("input") ? `field ${one.ariaLabel}` : one.localName;
  };
  let isBeside = false;
  const look = (fiber: Fiber) => {
    if ([FUNCTION, FORWARDS, MEMO].includes(fiber.tag) && fiber.flags & WORKED) {
      let first = fiber.child;
      while (first && first.tag !== ELEMENT) first = first.child;
      const name = first ? nameOf(first.stateNode) : "nothing";
      drawn.times[name] = (drawn.times[name] ?? 0) + 1;
      isBeside ||= !!first?.stateNode.closest("aside");
    }
    // Otherwise React was not in there, and what it says is from the last time.
    if (fiber.child === fiber.alternate?.child) return;
    for (let one = fiber.child; one; one = one.sibling) look(one);
  };
  const hook = {
    supportsFiber: true,
    inject: () => 1,
    onCommitFiberUnmount: () => {},
    onCommitFiberRoot: (_: number, root: { current: Fiber }) => {
      drawn.last = performance.now();
      isBeside = false;
      try {
        look(root.current);
        if (isBeside) drawn.beside++;
      } catch (error) {
        // React would keep this to itself.
        drawn.wrong.push(`${error}`);
      }
    },
  };
  Object.assign(window, { drawn, __REACT_DEVTOOLS_GLOBAL_HOOK__: hook });
}

/** What was drawn since the last time, as soon as there is something and nothing more comes. */
const drawn = (page: Page) =>
  page.evaluate(async () => {
    const { drawn } = window as never as { drawn: Drawn };
    const isQuiet = () => Object.keys(drawn.times).length && performance.now() - drawn.last > 300;
    while (!isQuiet()) await new Promise((go) => setTimeout(go, 20));
    const { beside, times, wrong } = drawn;
    Object.assign(drawn, { beside: 0, times: {} });
    return { beside, times, wrong };
  });

test("only what shows something new is drawn again", async ({ page }, info) => {
  const project = info.outputPath("project");
  large(project);
  await page.addInitScript(count);
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
  const rows = (name: string) => page.getByRole("list", { name, exact: true }).locator("li");
  await expect(rows("Entities")).toHaveCount(300);
  const all = page.getByRole("tree", { name: "In this scene" }).locator("> div");
  await page.getByRole("treeitem", { name: "Background and props" }).click();
  const heads = await page.locator("[role=tree] [data-head]").count();
  await expect(all).toHaveCSS("height", `${(1000 + heads) * 24}px`);
  await rows("Entities").getByRole("button", { name: "Ball 2 (prop)" }).click();
  const color = page.getByLabel("color", { exact: true });
  await expect(color).toBeVisible();
  const first = await drawn(page);
  expect(first.times["line of Entities"]).toBeGreaterThanOrEqual(300);
  // Only those that can be seen are there.
  expect(first.times["line of In this scene"]).toBeGreaterThanOrEqual(20);
  expect(first.times["line of In this scene"]).toBeLessThan(500);
  const those = (times: Record<string, number>) =>
    Object.entries(times).filter(([name]) => /^(line of (Ent|In)|shot|field )/.test(name));

  // Until the engine has answered nothing is drawn that could be wrong, and it may take its time.
  await color.fill("#ff0000");
  await expect(rows("History")).toHaveCount(2);
  await drawn(page);
  await color.fill("#00ff00");
  await expect(rows("History")).toHaveCount(3);
  const { beside, times } = await drawn(page);
  expect(those(times)).toEqual([]);
  // With what was changed, with all the answers about it, and with where everything is then.
  for (const often of [beside, times.main]) {
    expect(often).toBeGreaterThanOrEqual(1);
    expect(often).toBeLessThanOrEqual(3);
  }

  const name = page.getByLabel("Name", { exact: true });
  await name.fill("Marble");
  await drawn(page);
  await name.press("Enter");
  await expect(rows("Entities").getByRole("button", { name: "Marble (prop)" })).toBeVisible();
  const renamed = await drawn(page);
  const [fields, others] = [renamed.times["field Name"], those(renamed.times)];
  expect(fields).toBeGreaterThanOrEqual(1);
  // It is in the scene four times, and one of them can be seen.
  expect(others.filter(([name]) => name !== "field Name").sort()).toEqual([
    ["line of Entities", 1],
    ["line of In this scene", 1],
  ]);
  expect(renamed.wrong).toEqual([]);
});
