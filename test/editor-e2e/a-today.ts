import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import type { EditorA, GivenFile, Handle, Moments, Place, Written } from "./a-editor.ts";
import type { Spot, Way } from "./editor.ts";
import { Today } from "./today.ts";

const PANELS = [
  "values",
  "scene",
  "grade",
  "library",
  "plan",
  "small",
  "view",
  "timeline",
  "cameras",
];

/** The page as it is now, for all that EditorA asks of it. */
export class TodayA extends Today implements EditorA {
  constructor(private readonly p: Page) {
    super(p);
  }

  drawFast = async () => {
    await this.p
      .locator('[data-panel=view] select[data-do="view.quality"]')
      .selectOption({ label: "Fast" });
  };
  async names() {
    const rows = this.panel("scene").getByRole("treeitem").and(this.p.locator("[data-row]"));
    return rows.evaluateAll((all) => all.map((row) => row.getAttribute("aria-label") ?? ""));
  }
  async chosen() {
    const rows = this.panel("scene").locator('[role=treeitem][data-row][aria-selected="true"]');
    return rows.evaluateAll((all) => all.map((row) => row.getAttribute("aria-label") ?? ""));
  }
  async chooseNamed(name: string) {
    const row = this.inList(name);
    // Pinned things are in groups that are closed at first.
    const closed = this.panel("scene").locator('[role=treeitem][aria-expanded="false"]');
    while (!(await row.isVisible()) && (await closed.count()) > 0) {
      const were = await closed.count();
      await closed.first().locator("[data-fold]").click();
      await expect(closed).toHaveCount(were - 1);
    }
    // Only the rows that are near are there: the others come with the wheel.
    const list = this.panel("scene").getByRole("tree").first();
    for (let i = 0; i < 40 && !(await row.count()); i++) {
      await list.hover();
      await this.p.mouse.wheel(0, i < 20 ? 120 : -120);
      await this.p.waitForTimeout(80);
    }
    await expect(row).toBeVisible();
    await row.click();
    await expect(row).toHaveAttribute("aria-selected", "true");
    await this.unfold();
  }
  async chooseAlso(name: string) {
    await this.inList(name).click({ modifiers: ["Control"] });
    await expect(this.inList(name)).toHaveAttribute("aria-selected", "true");
  }
  async made() {
    const all = this.panel("library").getByRole("listitem").filter({ hasText: "Put in the scene" });
    const names = all.locator('button[data-do="view.choose"]');
    return (await names.allInnerTexts()).map((name) => name.trim());
  }
  private inLibrary(name: string) {
    const all = this.panel("library").getByRole("listitem");
    const its = this.p.getByRole("button", { name: new RegExp(`^${name}\\b.* \\(\\w+\\)$`) });
    // The list of a group holds the things of the group.
    return all.filter({ has: its }).last();
  }
  async chooseMade(name: string) {
    const its = this.inLibrary(name).locator('button[data-do="view.choose"]').first();
    await its.click();
    await expect(its).toHaveAttribute("aria-pressed", "true");
    await this.settled();
  }
  async putIn(name: string) {
    await this.inLibrary(name).getByRole("button", { name: "Put in the scene" }).first().click();
    await this.settled();
  }
  async make(kind: string, name: string) {
    const library = this.panel("library");
    const were = (await this.made()).length;
    const chip = library.getByRole("button", { name: kind, exact: true });
    if (!(await chip.count())) await library.getByRole("button", { name: "+ Make" }).click();
    await chip.click();
    await this.p.keyboard.type(name);
    await this.p.keyboard.press("Enter");
    await expect.poll(async () => (await this.made()).length).toBe(were + 1);
  }

  async read(field: string, nth = 0) {
    return (await this.field(field, nth)).inputValue();
  }
  async type(field: string, value: string) {
    await this.write(field, value);
  }
  async write(field: string, text: string, end: "Enter" | "Tab" | null = "Enter", nth = 0) {
    const at = await this.field(field, nth);
    await at.click();
    await this.p.keyboard.press("Control+a");
    if (text) await this.p.keyboard.type(text);
    else await this.p.keyboard.press("Delete");
    if (end) await this.p.keyboard.press(end);
    await this.settled();
  }
  async isOn(box: string, nth = 0) {
    return (await this.field(box, nth)).isChecked();
  }
  async toggle(box: string, nth = 0) {
    await (await this.field(box, nth)).click();
    await this.settled();
  }
  async hasField(field: string) {
    await this.unfold();
    return (await this.labelled(field).count()) > 0;
  }
  async can(button: string, nth = 0) {
    await this.unfold();
    const at = this.named(button).nth(nth);
    return (await at.count()) > 0 && (await at.isEnabled());
  }
  press = (name: string) => this.pressNth(name, 0);
  async pressNth(name: string, nth: number) {
    await this.unfold();
    const at = this.named(name).nth(nth);
    await at.click();
    await this.settled();
  }
  async choices(list: string) {
    const all = (await this.field(list)).locator("option");
    return (await all.allInnerTexts()).map((text) => text.trim());
  }
  async choice(list: string) {
    const at = await this.field(list);
    return at.evaluate((one) => (one as HTMLSelectElement).selectedOptions[0]?.text.trim() ?? "");
  }
  async pick(list: string, choice: string | number) {
    const at = await this.field(list);
    const names = (await at.locator("option").allInnerTexts()).map((name) => name.trim());
    const to = typeof choice === "number" ? choice : names.indexOf(choice);
    if (to < 0 || to >= names.length) throw new Error(`"${list}" has no "${choice}": ${names}`);
    const from = await at.evaluate((select) => (select as HTMLSelectElement).selectedIndex);
    if (from === to) return;
    // As a person does: opened, and gone through with the arrows.
    await at.click();
    await this.settled();
    const arrow = to > from ? "ArrowDown" : "ArrowUp";
    for (let i = 0; i < Math.abs(to - from); i++) await this.p.keyboard.press(arrow);
    await this.p.keyboard.press("Enter");
    await this.settled();
  }
  async paint(field: string, color: string) {
    await (await this.field(field)).fill(color);
    await this.settled();
  }

  async where(): Promise<Place> {
    await this.unfold();
    const values = this.panel("values");
    const now = /now: (-?[\d.]+), (-?[\d.]+), (-?[\d.]+) m/;
    await expect(values).toContainText(now);
    const at = now.exec(await values.innerText());
    if (!at) throw new Error("the page does not say where this is");
    return [Number(at[1]), Number(at[2]), Number(at[3])];
  }
  async hasHandle(handle: Handle) {
    return (await this.handle(handle).count()) > 0;
  }
  async grab(handle: Handle, [right, down]: Way) {
    const arrows = this.named("Arrows");
    if ((await arrows.getAttribute("aria-pressed")) !== "true") await arrows.click();
    await expect(this.handle(handle)).toHaveCount(1);
    // Handles lie close together: where the others are farthest away, nothing else is taken.
    const [x, y] = await this.handle(handle).evaluate((one) => {
      const spots = (from: Element) => {
        const line = (
          from.tagName === "g" ? from.querySelector("path") : from
        ) as SVGGraphicsElement;
        const { x, y, width, height } = line.getBoundingClientRect();
        const to = line.getScreenCTM();
        const isLine = from.tagName === "g" && line instanceof SVGPathElement;
        if (!isLine || !to) return [[x + width / 2, y + height / 2] as const];
        const all = line.getTotalLength();
        const shares = Array.from({ length: 33 }, (_, i) => 0.02 + i * 0.03);
        return shares.map((share) => {
          const spot = line.getPointAtLength(all * share).matrixTransform(to);
          return [spot.x, spot.y] as const;
        });
      };
      const svg = one.closest("svg") as SVGSVGElement;
      const picture = svg.getBoundingClientRect();
      const others = [...svg.querySelectorAll("[data-arrow], [data-spin]")]
        .filter((other) => other !== one)
        .flatMap(spots);
      const free = ([x, y]: readonly [number, number]) =>
        x < picture.left + 4 ||
        x > picture.right - 4 ||
        y < picture.top + 4 ||
        y > picture.bottom - 4
          ? -1
          : Math.min(...others.map(([a, b]) => Math.hypot(a - x, b - y)));
      return spots(one).reduce((best, spot) => (free(spot) > free(best) ? spot : best));
    });
    const { mouse } = this.p;
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + right, y + down, { steps: 10 });
    await mouse.up();
    await this.settled();
  }

  async toSecond(second: number) {
    const time = this.panel("timeline").getByLabel("Timecode", { exact: true });
    const whole = Math.floor(second);
    const frames = Math.round((second - whole) * 24);
    const two = (of: number) => String(of).padStart(2, "0");
    await time.fill(`00:00:${two(whole)}:${two(frames)}`);
    await time.press("Enter");
    await this.settled();
  }
  async keyInField(keys: string) {
    await this.p.keyboard.press(keys);
    await this.settled();
  }
  async attach(name: string, to: string) {
    const [from, onto] = [this.inList(name), this.inList(to)];
    // Groups that neither of them is in are closed, so that both can be seen in the short list.
    for (const group of ["Cameras", "Lights"]) {
      const head = this.panel("scene")
        .locator('[role=treeitem][aria-expanded="true"]')
        .filter({ hasText: new RegExp(`${group} \\d+$`) });
      if (![name, to].some((one) => one.startsWith(group.slice(0, -1))) && (await head.count()))
        await head.first().locator("[data-fold]").click();
    }
    // The list is short: only while both can be seen, one can be pulled to the other.
    // Near its edges the list goes on by itself, so both come as far into its middle as they can.
    const [y1 = 0, y2 = 0] = [(await from.boundingBox())?.y, (await onto.boundingBox())?.y];
    await from.evaluate(
      (row, half) => {
        let box: Element | null = row.parentElement;
        while (
          box &&
          !(
            box.scrollHeight > box.clientHeight + 1 &&
            /auto|scroll/.test(getComputedStyle(box).overflowY)
          )
        )
          box = box.parentElement;
        if (!box) return;
        const { top, height } = box.getBoundingClientRect();
        box.scrollTop += row.getBoundingClientRect().top + half + 12 - (top + height / 2);
      },
      (y2 - y1) / 2,
    );
    await this.p.waitForTimeout(200);
    const list = await this.panel("scene").boundingBox();
    const [start, end] = [await from.boundingBox(), await onto.boundingBox()];
    if (
      !start ||
      !end ||
      !list ||
      start.y < list.y ||
      start.y + start.height > list.y + list.height
    )
      throw new Error(`"${name}" and "${to}" are too far apart in the list`);
    const { mouse } = this.p;
    await mouse.move(start.x + 40, start.y + start.height / 2);
    await mouse.down();
    await mouse.move(end.x + 40, end.y + end.height / 2, { steps: 12 });
    await this.p.waitForTimeout(150);
    await mouse.up();
    // A camera stays in its group in the list, so the list does not always tell.
    const carrier = async () => {
      const { placements, entities } = await this.outline();
      const called = (id: string) => entities.find((one: { id: string }) => one.id === id)?.name;
      const its = placements.find((one: { entity: string }) => called(one.entity) === name);
      const by = placements.find((one: { id: string }) => one.id === its?.parent?.placement);
      return by && called(by.entity);
    };
    await expect.poll(carrier, `what carries "${name}"`).toBe(to);
    await this.settled();
  }
  async chooseShot(shot: number) {
    await this.goTo("shoot");
    await this.panel("timeline")
      .locator('button[data-do="view.frame"]')
      .nth(shot - 1)
      .click();
    await this.settled();
  }
  async answer(text: string) {
    await this.p.keyboard.type(text);
    await this.p.keyboard.press("Enter");
    await this.settled();
  }
  outline = () => this.ask("project.outline");
  async steps() {
    const all = this.panel("scene").locator('[data-do="history.goTo"]');
    const text = await all.evaluateAll((rows) =>
      rows.map((row) => {
        const isUndone = getComputedStyle(row).opacity !== "1";
        return isUndone ? "" : ((row as HTMLElement).textContent ?? "").split(" · ")[0]?.trim();
      }),
    );
    return text.filter((name): name is string => Boolean(name)).slice(1);
  }
  async ask(name: string, about: object = {}) {
    const show = this.named("All commands").last();
    if ((await show.getAttribute("aria-expanded")) !== "true") await show.click();
    const all = this.panel("all");
    await all.locator("select").first().selectOption("jobs.show");
    await all.locator("select").first().selectOption(name);
    await all.locator("textarea").first().fill(JSON.stringify(about));
    await all.locator('[data-do="all.do"]').click();
    const answer = all.getByRole("status").first();
    await expect(answer).not.toBeEmpty();
    const text = await answer.innerText();
    // Open it takes the room of the picture, which would be compared with a larger one.
    await show.click();
    await expect(all.locator("textarea")).toHaveCount(0);
    try {
      return JSON.parse(text);
    } catch {
      return text;
    }
  }

  words(of: Written) {
    if (of === "page") return this.p.locator("body").innerText();
    const panels = { chosen: "values", scene: "scene", library: "library", film: "timeline" };
    return this.panel(panels[of]).innerText();
  }
  projectName = () => this.panel("top").getByRole("status").first().innerText();
  async isPressed(button: string) {
    return (await this.named(button).first().getAttribute("aria-pressed")) === "true";
  }
  async saysOf(button: string) {
    return (await this.named(button).first().getAttribute("title")) ?? "";
  }
  async pressFast(buttons: string[]) {
    for (const name of buttons) await this.named(name).first().click();
  }
  async goInto(field: string) {
    await (await this.field(field)).click();
  }

  async giveFile({ name, bytes }: GivenFile, how: () => Promise<void>) {
    const asks = this.p.waitForEvent("filechooser");
    await how();
    await (await asks).setFiles({ name, mimeType: "application/octet-stream", buffer: bytes });
    await this.settled();
  }
  async takeSetFrom({ name, bytes }: GivenFile) {
    const file = this.p.locator('input[type=file][data-do="scene.applySet"]');
    await file.setInputFiles({ name, mimeType: "application/json", buffer: bytes });
  }
  async fileOf(button: string) {
    const download = this.p.waitForEvent("download");
    await this.named(button).first().click();
    return readFileSync(await (await download).path());
  }

  async pullIntoPicture(name: string, [x, y]: Spot) {
    const to = await this.shows("picture");
    const from = this.inLibrary(name).locator('button[data-do="view.choose"]').first();
    await from.dragTo(this.panel("view").locator("canvas").first(), {
      targetPosition: { x: to.width * x, y: to.height * y },
    });
  }
  async pullCameraIntoPlan(end: "let go" | "give up") {
    const from = await this.named("Place a camera here").first().boundingBox();
    const plan = await this.shows("plan");
    if (!from) throw new Error("no camera can be placed");
    const { mouse, keyboard } = this.p;
    await mouse.move(from.x + 5, from.y + 5);
    await mouse.down();
    await mouse.move(plan.x + plan.width / 2, plan.y + plan.height / 2, { steps: 8 });
    if (end === "give up") await keyboard.press("Escape");
    await mouse.up();
  }
  async pullBefore(name: string, other: string) {
    await this.inList(name).dragTo(this.inList(other), { targetPosition: { x: 40, y: 2 } });
  }
  async startNaming(name: string, how: "two presses" | "F2") {
    if (how === "two presses") return this.inList(name).dblclick();
    await this.inList(name).click();
    await this.p.keyboard.press("F2");
  }
  async pressEye(name: string) {
    // What is hidden says so behind its name.
    await this.panel("scene")
      .getByRole("treeitem", { name: new RegExp(`^${name}(, hidden)?$`) })
      .first()
      .locator("[data-eye]")
      .click();
  }
  async inPlan(name: string): Promise<[number, number]> {
    const at = await this.panel("plan").locator("svg text", { hasText: name }).boundingBox();
    if (!at) throw new Error(`"${name}" is not in the plan`);
    // Its name is right below it.
    return [at.x + at.width / 2, at.y - 6];
  }

  async hasCamera(camera: string | number) {
    return (await this.cameraButton(camera).count()) > 0;
  }
  async lookThrough(camera: string | number) {
    await this.cameraButton(camera).click();
  }
  async looksThrough(camera: string | number) {
    return (await this.cameraButton(camera).getAttribute("aria-pressed")) === "true";
  }
  async addSpan(carrier: string, within: string) {
    const field = `${carrier}: how long the new one comes in`;
    await this.write(field, within, "Tab");
    await (await this.field(field))
      .locator("xpath=../..")
      .getByRole("button", { name: "Add span" })
      .click();
    await this.settled();
  }
  async askedAboutShots() {
    return (await this.p.locator("[data-which-shots]").allInnerTexts()).join();
  }

  private its(what: Moments) {
    return what === "the sun"
      ? this.p.getByRole("list", { name: /^Moments of/ }).getByRole("listitem")
      : this.panel("values").getByRole("group", { name: "Follow" }).getByRole("listitem");
  }
  listed = (what: Moments) => this.its(what).allInnerTexts();
  async takeOut(what: Moments, nth: number) {
    const button = what === "the sun" ? "Take out" : "Delete";
    await this.its(what).nth(nth).getByRole("button", { name: button }).click();
    await this.settled();
  }
  async goToStep(nth: number) {
    await this.panel("scene").locator('[data-do="history.goTo"]').nth(nth).click();
  }
  async typeDate(month: number, day: number, year: number) {
    const date = await this.field("Date");
    const { height, width } = (await date.boundingBox()) ?? { height: 0, width: 0 };
    // The month comes first.
    await date.click({ position: { x: width * 0.12, y: height / 2 } });
    const two = (of: number) => String(of).padStart(2, "0");
    await this.p.keyboard.type(`${two(month)}${two(day)}${year}`);
    await this.p.keyboard.press("Tab");
  }
  async pressRuler(at: number) {
    const ruler = await this.panel("timeline").locator(".ruler").first().boundingBox();
    if (!ruler) throw new Error("there is no ruler");
    await this.p.mouse.click(ruler.x + ruler.width * at, ruler.y + ruler.height / 2);
  }

  /** The head of a part that is folded. */
  private head(part: string) {
    const panels = ["scene", "view", "values"].map((name) => `[data-panel=${name}] summary`);
    return this.p
      .locator(panels.join(", "))
      .filter({ hasText: new RegExp(`^\\s*${part}`) })
      .first();
  }
  fold = (part: string) => this.head(part).click();
  isOpen = (part: string) =>
    this.head(part).evaluate((head) => (head.parentElement as HTMLDetailsElement).open);
  async inside(part: string) {
    const all = this.head(part).locator("xpath=following-sibling::*");
    const texts: string[] = [];
    for (const one of await all.all()) if (await one.isVisible()) texts.push(await one.innerText());
    return texts.join("\n").trim();
  }
  async chooseInProject(name: string) {
    await this.panel("scene")
      .getByRole("list", { name: "Entities inside" })
      .getByRole("button", { name, exact: true })
      .click();
  }
  async missingWords(language: string) {
    await this.write("Language", language, null);
    await this.press("Count missing words");
    const said = this.panel("scene")
      .locator("output")
      .filter({ hasText: /missing|language/i });
    await expect(said).toBeVisible();
    return said.innerText();
  }

  async swapWith(small: "plan" | "small picture") {
    const panel = this.panel(small === "plan" ? "plan" : "small");
    await panel.locator('button[data-do="view.swap"]').first().click();
  }
  showsSmallPicture = () => this.panel("small").locator("canvas").first().isVisible();

  showsCommands = async () => (await this.panel("all").locator("textarea").count()) > 0;
  async doCommand(name: string, about: string) {
    const all = this.panel("all");
    await all.locator("select").first().selectOption(name);
    await all.locator("textarea").first().fill(about);
    await all.locator('[data-do="all.do"]').click();
    await this.settled();
  }

  private finder = () => this.p.getByRole("combobox", { name: "What to do" });
  isFinding = async () => (await this.finder().count()) > 0;
  async offered(words: string) {
    await this.finder().fill(words);
    await this.settled();
    const id = await this.finder().getAttribute("aria-controls");
    if (!id) return [];
    return this.p.locator(`[id="${id}"]`).getByRole("option").allInnerTexts();
  }
  async askAbout(button: string) {
    await this.named(button).first().hover();
    await this.p.keyboard.press("F1");
  }
  help = async () => (await this.panel("help").allInnerTexts()).join().trim();

  async openDefaults(group: string) {
    await this.press("Defaults");
    for (const path of group.split("/").map((_, i, all) => all.slice(0, i + 1).join("/")))
      await this.panel("defaults").locator(`details[data-default="${path}"] > summary`).click();
  }
  async setDefault(path: string, value: string) {
    const field = this.panel("defaults").getByLabel(path, { exact: true });
    await field.fill(value);
    await field.press("Enter");
    await this.settled();
  }
  async saysOfDefaults() {
    return (await this.panel("defaults").getByRole("alert").allInnerTexts()).join();
  }
  async addDefault(group: string, name: string, like: string) {
    const panel = this.panel("defaults");
    await panel.getByLabel(`Name of one more in ${group}`, { exact: true }).fill(name);
    await panel.getByRole("button", { name: `Add it like ${like}`, exact: true }).click();
  }
  async deleteDefault(name: string) {
    await this.panel("defaults")
      .getByRole("button", { name: `Delete ${name}`, exact: true })
      .click();
  }
  private reset(path?: string) {
    const name = path ? `${path} as at first` : "All as at first";
    return this.panel("defaults").getByRole("button", { name, exact: true });
  }
  async canResetDefaults(path?: string) {
    const button = this.reset(path);
    return (await button.count()) > 0 && (await button.isEnabled());
  }
  resetDefaults = (path?: string) => this.reset(path).click();

  private cameraButton(camera: string | number) {
    const words = typeof camera === "number" ? new RegExp(`^${camera}\\b`) : camera;
    return this.panel("cameras").getByRole("button").filter({ hasText: words }).first();
  }
  private panel(name: string) {
    return this.p.locator(`[data-panel=${name}]`);
  }
  private inList(name: string) {
    const words = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    // Cameras have what they are behind their name, and what is not seen says so.
    return this.panel("scene")
      .getByRole("treeitem", { name: new RegExp(`^${words}( \\(.*\\))?(, hidden)?$`) })
      .first();
  }
  private anywhere() {
    return this.p.locator(PANELS.map((name) => `[data-panel=${name}]`).join(", "));
  }
  private labelled(name: string) {
    // The label of a list has the words of all its choices in it, but its name has not.
    const lists = this.anywhere().getByRole("combobox", { name, exact: true });
    return this.anywhere().getByLabel(name, { exact: true }).or(lists).filter({ visible: true });
  }
  private named(name: string) {
    return this.p.getByRole("button", { name, exact: true }).filter({ visible: true });
  }
  private async field(name: string, nth = 0) {
    const at = this.labelled(name).nth(nth);
    // A part that is folded comes a moment after what it belongs to.
    const isThere = async () => {
      await this.unfold();
      return at.isVisible();
    };
    await expect.poll(isThere, `there is no field "${name}"`).toBe(true);
    return at;
  }
  private handle(name: Handle) {
    const [how, axis] = name.split(" ");
    const at = how === "move" ? `[data-arrow="${axis}"]` : `[data-spin="${name}"]`;
    return this.panel("view").locator(`svg ${at}`);
  }
  async makeOne([first = "", ...others]: string[]) {
    await this.chooseNothing();
    await this.chooseNamed(first);
    for (const name of others) await this.chooseAlso(name);
    await this.named("Make one of these").first().click();
    await this.settled();
    const [name] = await this.chosen();
    if (!name || name === first) throw new Error(`nothing was made: ${await this.notes()}`);
    return name;
  }
  async takeApart(name: string) {
    await this.chooseNothing();
    await this.chooseNamed(name);
    await this.named("Take apart").first().click();
    await this.settled();
  }
  async goInside(name: string, at?: Spot) {
    const were = await this.isInside();
    if (at) {
      const { x, y, width, height } = await this.shows("picture");
      await this.p.mouse.dblclick(x + at[0] * width, y + at[1] * height);
    } else {
      await this.chooseNamed(name);
      await this.named("Go into it").first().click();
    }
    await expect
      .poll(() => this.isInside(), `inside ${name}`)
      .toEqual([...were, name.replace(", hidden", "")]);
    await this.settled();
  }
  async goOutside(steps = 1) {
    const were = await this.isInside();
    await this.wayOut()
      .getByRole("button")
      .nth(were.length - steps)
      .click();
    await expect.poll(() => this.isInside(), "outside").toEqual(were.slice(0, -steps));
    await this.settled();
  }
  private wayOut = () => this.p.getByRole("navigation", { name: "What this is in" });
  async isInside() {
    if (!(await this.wayOut().count())) return [];
    const all = (await this.wayOut().innerText()).split("\u25b8");
    return all.slice(1).map((name) => name.trim());
  }
  async madeOf(name: string) {
    await this.chooseNamed(name);
    return this.choices("Different only here");
  }
  async notes() {
    const all = [
      this.p.getByRole("alert"),
      this.p.getByRole("status"),
      this.panel("view").locator("p"),
    ];
    const texts = await Promise.all(all.map((some) => some.allInnerTexts()));
    return texts.flat().filter(Boolean).join(" / ");
  }

  /** Some of the fields are in parts that are folded at first. */
  private async unfold() {
    for (let i = 0; i < 4; i++) {
      const opened = await this.p.evaluate(() => {
        const folded = "details:not([open])";
        const all = document.querySelectorAll<HTMLDetailsElement>(
          `[data-panel=values] ${folded}, [data-panel=scene] ${folded}, [data-panel=timeline] ${folded}`,
        );
        for (const one of all) one.open = true;
        return all.length;
      });
      if (!opened) return;
    }
  }
  /** The page answers a moment later. */
  /** The page has shown what was done. On a busy machine it draws late, and so this takes longer. */
  private async settled() {
    await this.p.waitForTimeout(300);
    await this.p.evaluate(
      () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
    );
  }
}
