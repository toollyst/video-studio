import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { allPanels, howMany, listen } from "./help/film.ts";

listen();
// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });

const PLACEMENTS = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
const [BALL, BOX] = ["pl_01kdvdna0be00800000000000b", "pl_01kdvdna0ae00800000000000a"];
const idOf = (n: number) => `pl_01kdvdna06e00800000001${`${n}`.padStart(4, "0")}`;

/** The two shots, with so many more small boxes far away. Every tenth has the next nine in it. */
function many(info: TestInfo, count: number): string {
  const folder = info.outputPath("project");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const file = `${folder}/${PLACEMENTS}`;
  const rows = Array.from({ length: count }, (_, n) => {
    const at = { p: [(n % 40) - 20, 0.1, -200 - n / 40], s: [0.1, 0.1, 0.1] };
    const parent = n % 10 > 0 ? { parent: { placement: idOf(n - (n % 10)) } } : {};
    const order = `c${`${n}`.padStart(4, "0")}`;
    const entity = "en_01kdvdna05e008000000000005";
    return JSON.stringify({ id: idOf(n), entity, ...parent, order, label: `Star ${n}`, at });
  });
  writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n${rows.join("\n")}\n`);
  return folder;
}

const list = (page: Page) => page.getByRole("tree", { name: "In this scene" });
const row = (page: Page, name: string) => list(page).getByRole("treeitem", { name, exact: true });
/** The line that the keys are about, as somebody hears it who sees nothing. */
const here = (page: Page) =>
  list(page).evaluate((one) => {
    const is = one.ownerDocument.getElementById(one.getAttribute("aria-activedescendant") ?? "");
    return is?.textContent;
  });
const isChosen = (page: Page) => list(page).locator("[aria-selected=true]");
const press = async (page: Page, ...keys: string[]) => {
  for (const key of keys) await page.keyboard.press(key);
};
/** What the ball goes along with, as its values say it. */
const attached = (page: Page, to: string) => page.getByText(`Attached to ${to}`);

async function open(page: Page, folder: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(folder);
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await allPanels(page);
}

test("with the keys alone one goes, chooses, folds and attaches", async ({ page }, info) => {
  await open(page, many(info, 200));
  await list(page).focus();
  await press(page, "ArrowDown", "ArrowDown");
  expect(await here(page)).toBe("Box");
  await expect(isChosen(page)).toHaveCount(0);
  await press(page, "Enter");
  await expect(isChosen(page)).toHaveText(["Box"]);
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue("Box");
  // Several, with the first one still the one that all is about.
  // The heading between them is none of them.
  await press(page, "Shift+ArrowDown", "Shift+ArrowDown", "Shift+ArrowDown");
  await expect(isChosen(page)).toHaveText(["Box", "Camera A (camera)", "Camera B (camera)"]);
  await press(page, "Shift+ArrowUp");
  await expect(isChosen(page)).toHaveText(["Box", "Camera A (camera)"]);
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue("Box");
  await press(page, "ArrowUp", "ArrowUp", "Control+Enter");
  await expect(isChosen(page)).toHaveText(["Camera A (camera)"]);

  // Very many props are folded until somebody wants to see them.
  await press(page, "End");
  expect(await here(page)).toBe("Background and props 202");
  await press(page, "ArrowRight");

  // To the very end and back, and to a name. Only what can be seen is on the page.
  await press(page, "End");
  expect(await here(page)).toBe("Star 199");
  await expect(row(page, "Star 199")).toBeInViewport();
  await expect(row(page, "Star 199")).toHaveAttribute("aria-posinset", "9");
  await expect(row(page, "Star 199")).toHaveAttribute("aria-setsize", "9");
  await expect(row(page, "Star 199")).toHaveAttribute("aria-level", "3");
  expect(await list(page).getByRole("treeitem").count()).toBeLessThan(60);
  // It goes to the one it is in, which takes them away, and gives them back.
  await press(page, "ArrowLeft");
  expect(await here(page)).toBe("Star 190");
  await press(page, "ArrowLeft", "ArrowDown");
  expect(await here(page)).toBe("Star 190");
  await expect(row(page, "Star 190")).toHaveAttribute("aria-expanded", "false");
  await press(page, "ArrowRight", "ArrowRight");
  expect(await here(page)).toBe("Star 191");
  await page.keyboard.type("star15");
  expect(await here(page)).toBe("Star 15");
  await page.waitForTimeout(1100);
  await page.keyboard.type("f");
  expect(await here(page)).toBe("Floor");
  // A number alone still cuts, and Space still plays.
  const shot = page.locator("[data-now-shot]");
  const steps = await howMany(page.getByRole("list", { name: "History" }).getByRole("listitem"));
  await page.waitForTimeout(1100);
  await press(page, "2");
  await expect(shot).toContainText("Camera B");
  await press(page, "Control+z");
  await expect(shot).toContainText("Camera A");

  // The ball goes along with the box, and out of it again.
  await page.keyboard.type("ball");
  const toBox = Array.from({ length: 6 }, () => "ArrowUp");
  await press(page, "Shift+Enter", ...toBox);
  await expect(page.getByText("Ball goes along with Box")).toBeInViewport({ ratio: 1 });
  await page.screenshot({ path: info.outputPath("picked-up.png") });
  await press(page, "Escape");
  await expect(page.getByText("Ball goes along with Box")).toHaveCount(0);
  await page.keyboard.type("ball");
  await press(page, "Enter", "Shift+Enter", ...toBox, "Enter");
  await expect(row(page, "Ball")).toHaveAttribute("aria-level", "3");
  await expect(attached(page, "Box")).toBeVisible();
  await page.keyboard.type("ball");
  await press(page, "Shift+Enter", "ArrowUp", "ArrowUp", "ArrowUp");
  await expect(page.getByText("Ball goes along with nothing")).toBeVisible();
  await press(page, "Enter");
  await expect(row(page, "Ball")).toHaveAttribute("aria-level", "2");
  await expect(attached(page, "Box")).toHaveCount(0);
  const history = page.getByRole("list", { name: "History" }).getByRole("listitem");
  await expect(history).toHaveCount(steps + 2);
});

test("after a press in the list the keys of the page count, until one goes through it", async ({
  page,
}) => {
  await open(page, "tests/projects/two-shots");
  const y = page.getByLabel("y", { exact: true }).first();
  await row(page, "Box").click();
  const was = await y.inputValue();
  await y.fill("3");
  await y.press("Enter");
  await expect(page.locator("[data-unsent]")).toHaveCount(0);
  await row(page, "Floor").click();
  await row(page, "Box").click();
  await expect(y).toHaveValue("3");
  // There are things whose names begin with the second letter.
  await press(page, "d");
  await expect(y).toHaveValue(was);
  const cut = page.locator('button[data-do="view.tool"]');
  await expect(cut).toHaveAttribute("aria-pressed", "false");
  await press(page, "b");
  await expect(cut).toHaveAttribute("aria-pressed", "true");
  expect(await here(page)).toBe("Box");
  await press(page, "ArrowUp");
  expect(await here(page)).toBe("Cast 1");
  await press(page, "b");
  expect(await here(page)).toBe("Box");
});

test("what is chosen elsewhere is shown, also when what it is in is folded", async ({ page }) => {
  await open(page, "tests/projects/two-shots");
  await row(page, "Ball").dragTo(row(page, "Box"));
  await expect(row(page, "Ball")).toHaveAttribute("aria-level", "3");
  // The sign in front folds it, and chooses nothing.
  await row(page, "Box").locator("[data-fold]").click();
  await expect(row(page, "Ball")).toHaveCount(0);
  await expect(isChosen(page)).toHaveCount(0);
  await page.getByLabel("Frame", { exact: true }).fill("24");
  const seen = await page.locator("[data-panel=view] canvas").boundingBox();
  if (!seen) throw new Error("there is no picture");
  await page.mouse.click(seen.x + seen.width * 0.92, seen.y + seen.height * 0.63);
  await expect(isChosen(page)).toHaveText(["Ball"]);
  await expect(row(page, "Box")).toHaveAttribute("aria-expanded", "true");
  await expect(list(page)).not.toBeFocused();
  // It stays folded when only the room is another one for a while.
  await row(page, "Box").locator("[data-fold]").click();
  await page.locator("[data-room=color]").click();
  await expect(list(page)).toHaveCount(0);
  await page.locator("[data-room=place]").click();
  await expect(row(page, "Box")).toBeVisible();
});

test("thousands are chosen at once, and a hand reaches one far away", async ({ page }, info) => {
  await open(page, many(info, 5000));
  await list(page).getByRole("treeitem", { name: "Background and props" }).click();
  await row(page, "Star 0").click();
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue("Box");
  // From the key until the page shows it. The picture is drawn again as after any other choice,
  // and how long that takes without a graphics card is not what counts here.
  await list(page).evaluate((all) => {
    all.addEventListener("keydown", (event) => {
      if ((event as KeyboardEvent).key !== "End") return;
      const begin = performance.now();
      const seen = new MutationObserver(() => {
        const last = all.querySelector("[aria-label='Star 4999']");
        if (last?.ariaSelected !== "true") return;
        all.setAttribute("data-took", `${performance.now() - begin}`);
        seen.disconnect();
      });
      seen.observe(all, { attributes: true, childList: true, subtree: true });
    });
  });
  await press(page, "Shift+End");
  await expect(list(page)).toHaveAttribute("data-took", /./);
  const took = Number(await list(page).getAttribute("data-took"));
  info.annotations.push({ type: "5,000 at once", description: `${took} ms` });
  expect(took).toBeLessThan(1000);
  await expect(row(page, "Star 4999")).toHaveAttribute("aria-selected", "true");
  await press(page, "Home", "ArrowDown", "Enter");
  await expect(isChosen(page)).toHaveText(["Box"]);

  // The line that is carried stays on the page while the list goes on below it.
  await row(page, "Ball").hover();
  await page.mouse.down();
  await row(page, "Box").hover();
  await list(page).evaluate((one) => {
    one.scrollTop = 100 * 24;
  });
  await expect(row(page, "Star 100")).toBeInViewport();
  await expect(row(page, "Ball")).toBeAttached();
  await row(page, "Star 100").hover();
  await row(page, "Star 100").hover();
  await page.mouse.up();
  await expect(row(page, "Ball")).toHaveAttribute("aria-level", "3");
  await row(page, "Ball").click();
  await expect(attached(page, "Star 100")).toBeVisible();
});

test("layers are put into another order with the keys alone", async ({ page }) => {
  await open(page, "tests/projects/two-shots");
  await row(page, "Ball").click();
  for (const n of [1, 2, 3]) {
    await page.getByRole("button", { name: "New layer", exact: true }).click();
    await expect(page.locator("[data-layer]")).toHaveCount(n);
  }
  const names = page.locator("[data-layer] strong");
  await expect(names).toHaveText(["Layer 3", "Layer 2", "Layer 1"]);
  await page.getByRole("button", { name: "Layer 3", exact: true }).focus();
  await press(page, "ArrowDown", "ArrowDown");
  await expect(page.getByRole("button", { name: "Layer 1", exact: true })).toBeFocused();
  await press(page, "Shift+Enter", "ArrowUp");
  await expect(page.getByText("Layer 1 goes on top of Layer 2")).toBeVisible();
  await press(page, "ArrowUp", "Enter");
  await expect(names).toHaveText(["Layer 1", "Layer 3", "Layer 2"]);
  await press(page, "Shift+Enter", "ArrowDown", "Escape");
  await press(page, "Control+z");
  await expect(names).toHaveText(["Layer 3", "Layer 2", "Layer 1"]);
});

test("the list of all commands is about what is chosen by now", async ({ page }) => {
  await open(page, "tests/projects/two-shots");
  await row(page, "Ball").click();
  await page.locator('[data-do="all.show"]').click();
  const args = page.getByLabel("Arguments");
  const answer = page.getByLabel("Answer");
  const command = page.getByLabel("Command", { exact: true });
  const does = async () => {
    await page.getByRole("button", { name: "Do", exact: true }).click();
    await expect(answer).not.toBeEmpty();
    return answer.innerText();
  };
  await command.selectOption("placement.setParent");
  await expect(args).toHaveValue(new RegExp(BALL));
  await row(page, "Box").click();
  await expect(args).toHaveValue(new RegExp(BOX));
  // What somebody wrote stays, until it is filled again.
  await args.fill(`{"placement":"${BOX}","parent":null}`);
  await row(page, "Ball").click();
  await expect(args).toHaveValue(new RegExp(BOX));
  await page.getByRole("button", { name: "Fill again" }).click();
  await expect(args).toHaveValue(new RegExp(BALL));

  // Twice the same with a new id: it is another one the second time, also in what was written.
  await command.selectOption("entity.create");
  expect(await does()).toMatch(/^Done/);
  expect(await does()).toMatch(/^Done/);
  const mine = (await args.inputValue()).replace(/"name":"[^"]*"/, '"name":"Mine"');
  await args.fill(mine);
  expect(await does()).toMatch(/^Done/);
  await expect(args).not.toHaveValue(mine);
  await expect(args).toHaveValue(/"Mine"/);
  expect(await does()).toMatch(/^Done/);
  // Something that does nothing now says why, instead of being done.
  await page.getByRole("combobox", { name: "Show" }).selectOption("Film");
  await command.selectOption("view.time");
  expect(await does()).toContain("a film is seen now");
});
