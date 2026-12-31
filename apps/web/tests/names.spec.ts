import { expect, type Page, test } from "@playwright/test";
import { HELP } from "../../../packages/api/src/help.ts";
import { TABLE } from "../../../packages/api/src/table.ts";
import { ROOMS } from "../../../packages/editor/src/rooms.ts";
import { again, cardBack } from "./help/again.ts";
import { allPanels } from "./help/film.ts";

const NAMES = TABLE.map(({ name }) => name) as string[];
/** The text of the box that is chosen in the tests below. */
const BOX = "pl_01kdvdna0ae00800000000000a";
const SCENE = "sc_01kdvdna02e008000000000002";
const FILM = "fi_01kdvdna01e008000000000001";

async function open(page: Page) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
  // What a button says comes with them.
  await allPanels(page);
}

/** Does something with the example that stands there, or with what becomes of it. */
async function call(page: Page, name: string, change?: (example: object) => object | string) {
  const args = page.getByLabel("Arguments");
  const answer = page.getByLabel("Answer");
  await page.getByLabel("Command", { exact: true }).selectOption(name);
  const text = change?.(JSON.parse(await args.inputValue()));
  if (text !== undefined) await args.fill(typeof text === "string" ? text : JSON.stringify(text));
  await page.getByRole("button", { name: "Do", exact: true }).click();
  await expect(answer).not.toBeEmpty();
  return answer.innerText();
}

/** Everything on the page that can be pressed or dragged: what it is, its name, how it is found. */
const pressed = (page: Page) =>
  page.evaluate(() => {
    // What opens another page does nothing in this one.
    const plain =
      "button, input, select, textarea, summary, a[href]:not([target=_blank]), [role=menuitem], [role=option], [role=treeitem]";
    const handler = /^on(Click|Change|Input|Pointer|Mouse|Key|Drag|Drop|Wheel|DoubleClick)/;
    return [...document.querySelectorAll<HTMLElement>("body *")].flatMap((one) => {
      // What React keeps on an element. When it calls this something else, nothing is found.
      const key = Object.keys(one).find((name) => name.startsWith("__reactProps$"));
      const props = Object.keys((key && (one as never)[key]) || {});
      const heard = props.some((name) => handler.test(name));
      if (!heard && !one.matches(plain)) return [];
      const { title, disabled: off } = one as HTMLButtonElement;
      const says = one.matches("button") ? title : undefined;
      return [{ is: one.outerHTML.slice(0, 120), name: one.dataset.do ?? "", heard, says, off }];
    });
  });

test("everything that can be pressed or dragged has a name that the table knows", async ({
  page,
  browser,
}) => {
  await open(page);
  await page.locator('[data-do="jobs.show"]').click();
  await page.locator('[data-do="all.show"]').click();
  const all = new Map<string, Omit<Awaited<ReturnType<typeof pressed>>[number], "is">>();
  const look = async () => {
    for (const { is, ...one } of await pressed(page)) all.set(is, one);
  };
  for (const chosen of [false, true]) {
    for (const room of Object.keys(ROOMS)) {
      await page.locator(`[data-room=${room}]`).click();
      if (chosen && room === "make") {
        await page.getByRole("button", { name: "Box (prop)" }).click();
        await page.getByRole("button", { name: "+ Make" }).click();
        await page.getByRole("button", { name: "Ball", exact: true }).click();
      }
      if (chosen && room === "sound") {
        await page.getByRole("button", { name: "+ Music" }).click();
        const track = await page.locator("[data-track]").getAttribute("data-track");
        await call(page, "audio.addClip", (example) => ({ ...example, track, at: 0 }));
        await page.locator("[data-sound] button").click();
        await expect(page.getByRole("button", { name: "Delete the sound" })).toBeVisible();
      }
      await look();
    }
  }
  // The finder: its list, where it asks, and what it says about one button.
  await page.keyboard.press("ControlOrMeta+k");
  await look();
  const field = page.getByRole("dialog").locator("input");
  for (const what of ["Explain a button", "Delete a shot"]) {
    await field.fill(what);
    await page.keyboard.press("Enter");
    await look();
  }
  await expect(page.locator("[data-panel=help]")).toBeVisible();

  await page.locator("[data-room=shoot]").click();
  await page.locator("[data-shot]").first().click();
  await expect(page.getByRole("button", { name: "Take out" })).toBeVisible();
  await look();
  // A button without a name would be seen.
  await page.evaluate(() => document.body.append(document.createElement("button")));
  expect((await pressed(page)).filter(({ name }) => !name)).toHaveLength(1);
  await page.evaluate(() => document.querySelector("body > button")?.remove());
  // It goes on without a card.
  const chromium = await browser.newBrowserCDPSession();
  await cardBack(page, () => chromium.send("Browser.crashGpuProcess"));
  // The first time it starts again by itself.
  const engine = () => page.workers().findLast((worker) => worker.url().includes("/worker-"));
  await again(page, async () => engine()?.evaluate(() => self.postMessage({ broken: "a test" })));
  await engine()?.evaluate(() => self.close());
  await expect(page.getByRole("button", { name: "Restart" })).toBeVisible();
  await expect(page.locator('[data-do="all.do"]')).toBeDisabled();
  await look();

  const found = [...all].map(([is, one]) => ({ is, ...one }));
  expect(found.filter(({ name }) => !NAMES.includes(name))).toEqual([]);
  expect(found.length).toBeGreaterThanOrEqual(30);
  expect(found.filter(({ heard }) => heard).length).toBeGreaterThanOrEqual(10);
  expect(found.map(({ name }) => name)).toContain("engine.restart");
  // A button also says what it is for, and why when it is off.
  for (const { name, says, off } of found.filter(({ says }) => says !== undefined)) {
    const is = TABLE.find((one) => one.name === name);
    expect(says).toContain(is?.title.en);
    expect(says).toContain(is && HELP[is.name].help);
    // Without an engine only what stands in the list can be off by itself.
    if (name !== "all.do") expect(says?.split("\n"), says).toHaveLength(off ? 3 : 2);
  }
});

test("anything can be done by its name", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Box (prop)" }).click();
  await page.locator('[data-do="all.show"]').click();
  // The example is about what is chosen.
  expect(await call(page, "entity.rename", (example) => ({ ...example, name: "Crate" }))).toBe(
    "Done: 1 changed",
  );
  await expect(page.getByRole("button", { name: "Crate (prop)" })).toBeVisible();
  // What was typed is taken back before the project is, also when nothing is left of it.
  const args = page.getByLabel("Arguments");
  await page.getByLabel("Command", { exact: true }).selectOption("where");
  const typed = await args.inputValue();
  for (const key of ["ControlOrMeta+a", "Backspace"]) await args.press(key);
  await expect(args).toHaveValue("");
  await args.press("ControlOrMeta+z");
  await expect(args).toHaveValue(typed);
  await expect(page.getByRole("button", { name: "Crate (prop)" })).toBeVisible();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(page.getByRole("button", { name: "Box (prop)" })).toBeVisible();
  const where = JSON.parse(await call(page, "where"));
  expect(Object.keys(where)).toEqual(["p", "middle", "top", "facing", "speed", "in"]);
  expect(await call(page, "where", (example) => ({ ...example, placement: BOX }))).toContain('"p"');

  const files = await page.getByRole("list", { name: "Entities" }).innerText();
  const gone = "en_01kdvdna0ae00800000000099z";
  expect(await call(page, "entity.rename", () => ({ entity: gone, name: "x" }))).toContain(gone);
  expect(await call(page, "entity.rename", () => "{")).toContain("This is not JSON");
  expect(await page.getByRole("list", { name: "Entities" }).innerText()).toBe(files);

  expect(await call(page, "room.enter", () => ({ room: "kitchen" }))).toContain('"room" is not');
  expect(await call(page, "view.choose", () => ({ id: gone }))).toContain(gone);
  expect(await call(page, "all.do")).toContain("without an end");
  expect(await call(page, "picture.save")).toBe("Not here yet");
  expect(await call(page, "room.enter", () => ({ room: "sound" }))).toBe("Done");
  await expect(page.locator("[data-panel=sounds]")).toBeVisible();
});

test("only a film that is seen plays, and the page goes where it goes", async ({ page }) => {
  await open(page);
  await page.locator('[data-do="all.show"]').click();
  const show = page.getByRole("combobox", { name: "Show", exact: true });
  const frame = page.getByLabel("Frame", { exact: true });
  await call(page, "view.scene", () => ({ id: SCENE }));
  await expect(show).toHaveValue(SCENE);
  for (const name of ["play.toggle", "play.seek"]) {
    // The film in the example is there, but it is the scene that is seen.
    expect(await call(page, name)).toBe("this film is not seen now (view.scene shows it)");
    expect(JSON.parse(await call(page, "play.state"))).toMatchObject({ at: 0, playing: false });
    await expect(show).toHaveValue(SCENE);
  }
  await call(page, "view.scene", () => ({ id: FILM }));
  await expect(frame).toHaveValue("0");
  expect(JSON.parse(await call(page, "play.seek"))).toMatchObject({ at: 24, playing: false });
  await expect(frame).toHaveValue("24");
  expect(JSON.parse(await call(page, "play.toggle"))).toMatchObject({ film: FILM, playing: true });
  const { at } = JSON.parse(await call(page, "play.stop"));
  expect(at).toBeGreaterThanOrEqual(24);
  await expect(frame).toHaveValue(String(at));
});

test("every name does something or says why not", async ({ page }) => {
  // There are more than two hundred of them.
  test.setTimeout(240_000);
  await open(page);
  await page.locator('[data-do="all.show"]').click();
  page.on("dialog", (dialog) => dialog.accept());
  // Somebody looks for a picture and takes none.
  page.on("filechooser", async (chooser) => {
    if (await chooser.element().getAttribute("accept")) await chooser.setFiles([]);
  });
  // Nobody is there to choose a folder, and the last three end what is tested here.
  const apart = ["project.openFolder", "project.new", "engine.restart", "all.show"];
  const all = [...NAMES.filter((name) => !apart.includes(name)), ...apart.slice(1)];
  // What is being made for a file would keep the card busy for all that comes after it.
  const makes = ["export.look", "export.video"];
  const order = all.flatMap((name) => (makes.includes(name) ? [name, "export.stop"] : name));
  for (const name of order) {
    // In the page itself: two hundred times by hand, most of it is waiting for the next picture.
    const said = await page.evaluate(async (name) => {
      const one = <T extends HTMLElement>(css: string) => document.querySelector<T>(css);
      const answer = () => one("[aria-label=Answer]")?.textContent;
      const until = async (is: () => boolean) => {
        // Without a graphics card a picture takes a second, and a slow machine is slower.
        for (const end = performance.now() + 60_000; !is(); ) {
          if (performance.now() > end) return;
          await new Promise((later) => setTimeout(later));
        }
      };
      const choose = one<HTMLSelectElement>("[aria-label=Command]");
      if (choose) choose.value = name;
      choose?.dispatchEvent(new Event("change", { bubbles: true }));
      // Not the answer of the one before it.
      await until(() => answer() === "");
      if (choose?.value !== name || answer() !== "") return "it cannot be chosen";
      const button = one<HTMLButtonElement>("[data-do='all.do']");
      // Another engine takes a moment.
      await until(() => !button?.disabled);
      button?.click();
      await until(() => answer() !== "");
      return answer() ?? null;
    }, name);
    if (name === "all.show") {
      expect(said).toBeNull();
      continue;
    }
    // Nothing else can be pressed while one is asked.
    if (name === "find.open") await page.keyboard.press("Escape");
    expect(said, name).toBeTruthy();
    expect(said, name).not.toMatch(
      /there is no (command|question)|is not a function|cannot be chosen/,
    );
  }
  await expect(page.getByLabel("Answer")).toHaveCount(0);
});
