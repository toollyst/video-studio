import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import type { Editor, Kind, Room, Spot, Way, Where } from "./editor.ts";
import { unzip } from "./zip.ts";

const AT: Record<Where, string> = {
  picture: "[data-panel=view] canvas",
  plan: "canvas[data-what=above]",
};
/** A camera has its kind behind its name, and what is not seen says so. */
const rowOf = (name: string) => new RegExp(`^${name}( \\(.*\\))?(, hidden)?$`);
const MIDDLE: Spot = [0.5, 0.5];

/** The page as it is now, before the real editor is made. All that knows its buttons is here. */
export class Today implements Editor {
  constructor(private readonly page: Page) {}

  async open(kind: Kind) {
    await this.page.goto("");
    await this.ready();
    const traveller = this.page.getByText("Traveller", { exact: true }).first();
    // The example comes by itself, and what is pressed before it is there can go another way (#250).
    await expect(traveller).toBeVisible({ timeout: 60_000 });
    if (kind === "new") {
      await this.press("New: 3D");
      await expect(this.page.locator("[data-panel=top]").getByRole("status").first()).toContainText(
        "Untitled",
        { timeout: 30_000 },
      );
      await expect(traveller).toBeHidden({ timeout: 30_000 });
      await this.anotherPicture();
      await this.page.waitForTimeout(1000);
    }
    // It begins to play with its first pictures, however late they come, and would go on in the test.
    else await expect.poll(this.plays, { timeout: 60_000 }).toBe(true);
    await this.toStart();
    await expect.poll(this.plays).toBe(false);
    await this.untilItStands();
  }
  /** What was on its way when it stopped can still come, and a slow machine needs long for it. */
  private async untilItStands() {
    const now = async () =>
      (await this.page.screenshot({ clip: await this.shows("picture") })).toString("base64");
    let last = await now();
    for (let same = 0, i = 0; same < 3 && i < 40; i++) {
      await this.page.waitForTimeout(400);
      const is = await now();
      same = is === last ? same + 1 : 0;
      last = is;
    }
  }
  /** Whether the film or the scene plays now. */
  protected plays = () =>
    this.page.getByRole("button", { name: "Stop", exact: true }).first().isVisible();
  isPlaying = () => this.plays();
  async openExampleAgain(meanwhile = "") {
    // Within the page, because it is often there before a mouse could be anywhere.
    await this.page.evaluate(async (meanwhile) => {
      const press = (name: string) =>
        [...document.querySelectorAll("button")]
          .find((button) => button.textContent?.trim() === name)
          ?.click();
      const isOnItsWay = () =>
        document.querySelector("[data-panel=top] [role=status]")?.textContent === "Opening…";
      press("Open the example");
      if (!meanwhile) return;
      for (let i = 0; i < 1000 && !isOnItsWay(); i++) await new Promise((yes) => setTimeout(yes));
      if (!isOnItsWay()) throw new Error("it was open before anybody could press anything");
      press(meanwhile);
    }, meanwhile);
    await expect(this.page.locator("[data-panel=top]").getByRole("status").first()).toHaveText(
      "First light",
    );
  }
  async reload() {
    // It saves by itself, a moment after the last change.
    await this.page.waitForTimeout(1500);
    await this.page.reload();
    await this.ready();
    await this.page.waitForTimeout(1000);
    await this.toStart();
  }
  async shows(where: Where) {
    const box = await this.page.locator(AT[where]).first().boundingBox();
    if (!box) throw new Error(`the ${where} is not on the page`);
    return box;
  }

  lookAround = (way: Way, how: "right" | "middle" = "right", at = MIDDLE) =>
    this.pull("picture", at, way, how);
  lookNearer = (steps: number, at = MIDDLE) => this.wheel("picture", steps, at);
  lookSideways = (way: Way) => this.pull("picture", MIDDLE, way, "middle");
  lookAtAll = () => this.press("See all");
  lookThroughCamera = () => this.press("Back");

  async aim(way: Way) {
    await this.press("Aim");
    await this.pull("picture", MIDDLE, way, "left");
    await this.press("Aim");
  }
  async aimNearer(steps: number, at = MIDDLE) {
    await this.press("Aim");
    await this.wheel("picture", -steps, at);
    // One step for undo comes when the wheel rests.
    await this.page.waitForTimeout(1000);
    await this.press("Aim");
  }

  aimAround = (way: Way) => this.aimWith("Alt", way);
  aimSideways = (way: Way) => this.aimWith("Shift", way);

  movePlan = (way: Way) => this.pull("plan", MIDDLE, way, "middle");
  zoomPlan = (steps: number) => this.wheel("plan", steps, MIDDLE);
  async tiltPlan(way: Way) {
    await this.press("From the side");
    await this.pull("plan", MIDDLE, way, "right");
  }
  async undo() {
    // The button is off a moment after the last step was taken back.
    await this.button("Undo")
      .click({ timeout: 3000 })
      .catch(async (error) => {
        if (await this.canUndo()) throw error;
      });
    await this.page.waitForTimeout(120);
  }
  showAllInPlan = () => this.press("All");
  // Things can have the same name, but not the same id.
  namesInPlan = () =>
    this.page
      .locator("[data-panel=plan] text[data-name]")
      .evaluateAll((all) =>
        all.map((name) => `${name.textContent} ${name.getAttribute("data-name")}`),
      );
  swapPictures = () => this.press("Swap");

  async add(kind: string, name: string) {
    const library = this.page.locator("[data-panel=library]");
    const make = library.getByRole("button", { name: kind, exact: true });
    if (!(await make.count())) await this.press("+ Make");
    await make.click();
    const field = this.page.getByLabel("Name of the new one", { exact: true });
    await field.fill(name);
    await field.press("Enter");
    await library
      .getByRole("listitem")
      .filter({ hasText: name })
      .getByRole("button", { name: "Put in the scene" })
      .first()
      .click();
    await expect(
      this.page
        .locator("[data-panel=scene]")
        .getByRole("treeitem", { name: rowOf(name) })
        .first(),
    ).toBeVisible();
  }
  async chooseNamed(name: string) {
    const row = this.page
      .locator("[data-panel=scene]")
      .getByRole("treeitem", { name: rowOf(name) })
      .first();
    // What is pinned goes into a folded set.
    if (!(await row.count())) {
      const set = this.page
        .locator("[data-panel=scene]")
        .getByRole("treeitem", { name: /^Set \d/ });
      if (await set.count()) await set.first().click();
    }
    if ((await row.getAttribute("aria-selected")) !== "true") await row.click();
    // What is folded can be pressed too.
    await this.page.waitForTimeout(150);
    await this.page
      .locator("[data-panel=values] details:not([open]) > summary")
      .evaluateAll((all) => {
        for (const one of all as HTMLElement[]) one.click();
      });
  }
  async isThereAt(name: string, timecode: string, at: Spot) {
    await this.goToMoment(timecode);
    await this.chooseNamed(name);
    await this.page
      .getByRole("button", { name: /^Be here at/ })
      .first()
      .click();
    await this.page.waitForTimeout(400);
    await this.page.mouse.click(...(await this.place("picture", at)));
    await this.page.waitForTimeout(800);
  }
  async choose(at: Spot) {
    await this.page.mouse.click(...(await this.place("picture", at)));
  }
  chooseNothing = () => this.page.keyboard.press("Escape");
  async drag(at: Spot, way: Way) {
    await this.choose(at);
    await this.pull("picture", at, way, "left");
    await this.chooseNothing();
  }
  async undoAll() {
    let steps = 0;
    while (steps < 80 && (await this.canUndo())) {
      await this.undo();
      steps++;
    }
    return steps;
  }

  play = () => this.press("Play");
  stop = () => this.press("Stop");
  toStart = () => this.press("First frame");
  async frame() {
    return Number(await this.page.getByLabel("Frame", { exact: true }).first().inputValue());
  }
  async watchFrames() {
    const all = await this.page.evaluateHandle(() => {
      const all: number[] = [];
      const look = () => {
        const field = document.querySelector<HTMLInputElement>('input[aria-label="Frame"]');
        const is = Number(field?.value ?? 0);
        if (all.at(-1) !== is) all.push(is);
        requestAnimationFrame(look);
      };
      look();
      return all;
    });
    return () => all.jsonValue();
  }

  async showMoments() {
    await this.press("All of the scene");
    // The rows come a moment after the button.
    await expect(
      this.page.locator('[data-panel=timeline] [aria-label*="00:"]').first(),
    ).toBeVisible();
    await this.page.waitForTimeout(1500);
  }
  async moments(name: string) {
    const labels = await this.row(name)
      .locator("button")
      .evaluateAll((marks) => marks.map((mark) => mark.getAttribute("aria-label") ?? ""));
    // The same count for every project, so a film of 24 has gaps.
    const rate = 60;
    return labels
      .map((label) => /(-?)(\d\d):(\d\d):(\d\d)[:;](\d\d)/.exec(label))
      .filter((found) => found !== null)
      .map(([, minus, h, m, s, f]) => {
        const frames = ((Number(h) * 60 + Number(m)) * 60 + Number(s)) * rate + Number(f);
        return minus ? -frames : frames;
      })
      .sort((a, b) => a - b);
  }
  async pullMoments(name: string, right: number) {
    const { mouse } = this.page;
    const before = String(await this.moments(name));
    const [x, y] = await this.bar(name);
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + right, y, { steps: 8 });
    await mouse.up();
    // It is drawn when the picture is ready, and that can last without a graphics card.
    for (let i = 0; i < 24 && String(await this.moments(name)) === before; i++)
      await this.page.waitForTimeout(500);
  }
  async chooseMoments(first: string, last: string) {
    const { mouse, keyboard } = this.page;
    // Near the edge the panel scrolls by itself, and rows are left out (#242).
    await this.row(last).evaluate((at) => at.scrollIntoView({ block: "center" }));
    const [x, y] = await this.bar(first);
    const [, to] = await this.bar(last);
    await keyboard.down("Shift");
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + 60, to, { steps: 8 });
    await mouse.up();
    await keyboard.up("Shift");
    await this.page.waitForTimeout(500);
  }
  async chooseSeveral(names: string[]) {
    for (const [i, name] of names.entries())
      await this.row(name)
        .getByRole("button", { name: `in this row, ${name}` })
        .click({ modifiers: i ? ["Control"] : [] });
    await this.page.waitForTimeout(500);
  }
  markedWords = () => this.page.evaluate(() => getSelection()?.toString() ?? "");
  async looksAheadFrom(name: string, timecode: string) {
    await this.goToMoment(timecode);
    await this.row(name)
      .getByRole("button", { name: `in this row, ${name}` })
      .click();
    await this.press("Looks there from here on");
    await this.page.waitForTimeout(1000);
  }

  async frameOfFile(quality: string) {
    const make = this.button("See this frame");
    if (!(await make.isVisible())) await this.press("Export");
    await this.page
      .locator(".export select")
      .filter({ hasText: "720p" })
      .first()
      .selectOption({ label: "720p (1280 × 720)" });
    await this.page.locator(".export select").last().selectOption({ label: quality });
    const picture = this.page.locator(".export img").last();
    const src = async () => ((await picture.count()) ? await picture.getAttribute("src") : null);
    const before = await src();
    await make.click();
    await expect.poll(src, { timeout: 240_000, intervals: [500] }).not.toBe(before);
    return picture.evaluate(async (img: HTMLImageElement) => {
      const bytes = new Uint8Array(await (await fetch(img.src)).arrayBuffer());
      let text = "";
      for (const byte of bytes) text += String.fromCharCode(byte);
      return btoa(text);
    });
  }

  goTo = (room: Room) => this.page.locator(`[data-room=${room}]`).first().click();
  async eachQuality(look: (name: string) => Promise<void>) {
    const choice = this.page.locator('[data-panel=view] select[data-do="view.quality"]');
    const first = await choice.inputValue();
    for (const name of await choice.locator("option").allInnerTexts()) {
      if (/own/i.test(name)) continue;
      await choice.selectOption({ label: name });
      await look(name);
    }
    await choice.selectOption(first);
  }

  /** The old picture can stay a moment longer than the old name. When the new one is already there, nothing changes. */
  private async anotherPicture() {
    const now = async () =>
      (await this.page.screenshot({ clip: await this.shows("picture") })).toString("base64");
    const first = await now();
    for (let i = 0; i < 12 && (await now()) === first; i++) await this.page.waitForTimeout(300);
  }
  async ready() {
    await this.page.waitForFunction(
      () => document.querySelector("main")?.dataset.state === "ready",
      null,
      { timeout: 60_000 },
    );
  }
  private async goToMoment(timecode: string) {
    const time = this.page.locator("[data-panel=timeline]").getByLabel("Timecode").last();
    await time.fill(timecode);
    await time.press("Enter");
    await this.page.waitForTimeout(1000);
  }
  private async aimWith(key: "Alt" | "Shift", way: Way) {
    await this.press("Aim");
    await this.page.keyboard.down(key);
    await this.pull("picture", [0.5, 0.7], way, "left");
    await this.page.keyboard.up(key);
    await this.press("Aim");
  }
  private row(name: string) {
    return this.page
      .locator('[data-panel=timeline] li[data-do="motion.shift"]')
      .filter({ has: this.page.getByRole("button", { name: `in this row, ${name}` }) })
      .first();
  }
  /** A place on the bar of a row that is free of marks. */
  private async bar(name: string): Promise<[number, number]> {
    const row = this.row(name);
    await row.evaluate((at) => at.scrollIntoView({ block: "nearest" }));
    const bar = await row.locator("i").first().boundingBox();
    if (!bar) throw new Error(`${name} has no bar`);
    return [bar.x + bar.width * 0.62, bar.y + bar.height / 2];
  }
  private button(name: string) {
    return this.page.getByRole("button", { name, exact: true }).first();
  }
  press(name: string) {
    return this.button(name).click();
  }
  private async place(where: Where, [x, y]: Spot): Promise<[number, number]> {
    const box = await this.shows(where);
    return [box.x + box.width * x, box.y + box.height * y];
  }
  private async pull(
    where: Where,
    at: Spot,
    [right, down]: Way,
    button: "left" | "right" | "middle",
  ) {
    const { mouse } = this.page;
    const [x, y] = await this.place(where, at);
    await mouse.move(x, y);
    // The page asks what is below the mouse.
    await this.page.waitForTimeout(500);
    await mouse.down({ button });
    await mouse.move(x + right, y + down, { steps: 8 });
    await mouse.up({ button });
  }
  private async wheel(where: Where, steps: number, at: Spot) {
    await this.page.mouse.move(...(await this.place(where, at)));
    for (let i = 0; i < Math.abs(steps); i++) {
      await this.page.mouse.wheel(0, Math.sign(steps) * 120);
      await this.page.waitForTimeout(30);
    }
  }
  /** Pulls what is chosen, wherever it is in the picture. */
  async dragChosen(way: Way) {
    const isSeen = (at: Spot) => at.every((x) => x > 0.03 && x < 0.97);
    let at = await this.bodyOfChosen();
    // What a camera does not show is looked for first, and that changes nothing of the project.
    const isAway = !at || !isSeen(at);
    if (isAway) {
      // The button is only there for who has looked around.
      await this.lookAround([40, 0]);
      await this.press("See the chosen");
      await this.page.waitForTimeout(700);
      at = await this.bodyOfChosen();
    }
    if (!at) throw new Error("nothing is chosen that can be pulled");
    await this.pull("picture", at, way, "left");
    await this.chooseNothing();
    if (isAway) await this.lookThroughCamera();
  }
  /** Where a hand takes what is chosen: below its arrow up and the ring that turns it. */
  private async bodyOfChosen(): Promise<Spot | undefined> {
    const ring = this.page.locator('[data-panel=view] svg [data-spin="turn y"]').first();
    const [box, is] = [
      await this.shows("picture"),
      (await ring.count()) && (await ring.boundingBox()),
    ];
    if (!is) return undefined;
    const down = is.height / 2 + Math.max(is.width * 0.35, 22);
    return [
      (is.x + is.width / 2 - box.x) / box.width,
      (is.y + is.height / 2 + down - box.y) / box.height,
    ];
  }
  async type(field: string, value: string) {
    const at = this.page
      .locator("[data-panel=values], [data-panel=scene], [data-panel=grade], [data-panel=timeline]")
      .getByLabel(field, { exact: true })
      .first();
    await at.fill(value);
    await at.press("Enter");
    await this.page.waitForTimeout(150);
  }
  async tick(box: string) {
    await this.page.getByRole("checkbox", { name: box, exact: true }).first().click();
  }
  async pick(list: string, choice: string | number) {
    const at = this.page.getByLabel(list, { exact: true }).first();
    await at.selectOption(typeof choice === "number" ? { index: choice } : { label: choice });
  }
  async pressBeginning(words: string) {
    await this.page
      .getByRole("button", { name: new RegExp(`^${words}`) })
      .first()
      .click();
  }
  async key(name: string) {
    await this.page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    await this.page.keyboard.press(name);
    await this.page.waitForTimeout(150);
  }
  async find(command: string) {
    await this.press("Find");
    const field = this.page.getByRole("combobox", { name: "What to do" });
    await field.fill(command);
    await field.press("Enter");
    await this.page.waitForTimeout(200);
  }
  /** What cannot be pressed should not take long from now on. */
  isQuick() {
    this.page.setDefaultTimeout(7000);
  }
  async answerForAllShots() {
    const all = this.button("Change all of them");
    // The question comes a moment after the value.
    await this.page.waitForTimeout(200);
    if (await all.count()) await all.click();
  }
  async redo() {
    await this.press("Redo");
    await this.page.waitForTimeout(120);
  }
  nameOfProject = () =>
    this.page.locator("[data-panel=top]").getByRole("status").first().innerText();
  canUndo = () => this.button("Undo").isEnabled();
  async project() {
    // Both are waited for together, or a button that cannot be pressed fails the test at another place.
    // What was exported can be ready at the same moment, and is another file.
    const [download] = await Promise.all([
      this.page.waitForEvent("download", (file) =>
        /(?<!-pictures|^defaults)\.zip$/.test(file.suggestedFilename()),
      ),
      this.press("Download the project"),
    ]);
    const files = unzip(readFileSync(await download.path()));
    // The way there is no part of what is there: undo leaves steps to do again.
    const all = [...files].filter(([name]) => name && !name.endsWith("/") && !/history/.test(name));
    return all
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(
        ([name, data]) =>
          `${name}\n${/\.jsonl?$/.test(name) ? data : data.toString("base64").slice(0, 200)}`,
      )
      .join("\n");
  }
  async says() {
    const all = await this.page.getByRole("alert").allInnerTexts();
    return all
      .map((x) => x.trim())
      .filter(Boolean)
      .join(" / ");
  }
}
