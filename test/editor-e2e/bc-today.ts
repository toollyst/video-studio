import { type Dialog, expect, type FileChooser, type Locator, type Page } from "@playwright/test";
import type {
  AboutShot,
  AboutSound,
  AboutThing,
  AboutTrack,
  File,
  FilmEditor,
  FilmRoom,
  Format,
  Look,
  Part,
  Place,
  Pull,
  Second,
  Shot,
  Track,
} from "./bc-editor.ts";
import type { Kind, Spot, Way } from "./editor.ts";
import { Today } from "./today.ts";

const ROOMS: FilmRoom[] = ["make", "place", "move", "shoot", "join", "sound", "color"];
const SHOT: Record<Exclude<keyof AboutShot, "inFilm">, string> = {
  length: "How long",
  speed: "Speed of the shot",
  name: "Name",
  number: "Number",
  note: "Note",
};
const SOUND: Record<Exclude<keyof AboutSound, "track">, string> = {
  name: "Sound name",
  begins: "Begins",
  leftOut: "Left out before",
  length: "Length",
  gain: "Gain",
  fadeIn: "Fade in",
  fadeOut: "Fade out",
};
const THING: Record<keyof AboutThing, string> = {
  size: "size",
  turn: "turn y",
  later: "Later by",
  tempo: "Speed of time",
};
const FORMAT: Record<Exclude<keyof Format, "rate">, string> = {
  width: "Width",
  height: "Height",
  ratio: "Ratio of the sides",
  start: "Start",
};
const LOOK: Record<keyof Look, string> = {
  brightness: "Brightness",
  contrast: "Contrast",
  temperature: "Temperature",
};

/** The page as it is now, for films. */
export class TodayFilm extends Today implements FilmEditor {
  private readonly timeline: Locator;
  private readonly values: Locator;

  constructor(private readonly at: Page) {
    super(at);
    this.timeline = at.locator("[data-panel=timeline]");
    this.values = at.locator("[data-panel=values]");
  }

  override async open(kind: Kind) {
    await super.open(kind);
    if (kind === "new") await expect(this.shot()).toHaveText([/240 f/], { timeout: 30_000 });
    else await expect(this.shot().nth(3)).toBeVisible({ timeout: 30_000 });
    await this.rest();
  }
  async enter(room: FilmRoom) {
    if (!ROOMS.includes(room)) throw new Error(room);
    await this.at.locator(`[data-room=${room}]`).first().click();
    await this.rest();
  }
  async message() {
    // Some fields say it in a status beside them, and not at the bottom of the page.
    const all = await this.at
      .locator(
        "[role=alert]:visible, :is([data-panel=timeline], [data-panel=values], [data-panel=sounds], [data-panel=grade], .export) [role=status]:visible",
      )
      .allInnerTexts();
    return all
      .join(" ")
      .replace(/\s+/g, " ")
      .replace(/How to fix$/, "")
      .trim();
  }
  async undo() {
    await this.letGo();
    await this.at.keyboard.press("Control+z");
    await this.rest();
  }
  async redo() {
    await this.letGo();
    await this.at.keyboard.press("Control+Shift+z");
    await this.rest();
  }
  canUndo = () => this.on("Undo").isEnabled();
  /** "2: Arrives" is the field of the second point, "Arrives" the first one of that name. */
  private ofPoint(label: string): [Locator | undefined, string] {
    const [, point, name] = label.match(/^(\d+): (.*)$/) ?? [];
    if (!point || !name) return [undefined, label];
    const row = this.at
      .locator("li")
      .filter({ has: this.at.getByRole("button", { name: `Choose point ${point}`, exact: true }) });
    return [row.last(), name];
  }
  private labelled = (label: string) => {
    const [row, name] = this.ofPoint(label);
    if (row)
      return row
        .getByLabel(name, { exact: true })
        .and(this.at.locator("input, select, textarea"))
        .first();
    const panels = [
      "values",
      "sounds",
      "grade",
      "timeline",
      "scene",
      "beside",
      "library",
      "markers",
    ];
    const at = panels.map((is) => `[data-panel=${is}]`).join(", ");
    return this.at
      .locator(at)
      .getByLabel(label, { exact: true })
      .and(this.at.locator("input, select, textarea"))
      .and(this.at.locator(":visible"))
      .first();
  };
  shown = (label: string) => this.labelled(label).inputValue();
  /** By its role, because the words of its choices count as a part of its label otherwise. */
  private list = (label: string) => {
    const [row, name] = this.ofPoint(label);
    if (row) return row.getByRole("combobox", { name, exact: true }).first();
    const panels = [
      "values",
      "sounds",
      "grade",
      "timeline",
      "scene",
      "beside",
      "library",
      "markers",
    ];
    const at = panels.map((is) => `[data-panel=${is}]`).join(", ");
    return this.at.locator(at).getByRole("combobox", { name, exact: true }).first();
  };
  choices = (list: string) => this.list(list).locator("option").allInnerTexts();
  chosen = async (list: string) =>
    ((await this.list(list).locator("option:checked").textContent()) ?? "").trim();
  isTicked = (box: string) =>
    this.at.getByRole("checkbox", { name: box, exact: true }).first().isChecked();
  isPressed = async (button: string) =>
    (await this.on(button).getAttribute("aria-pressed")) === "true";
  canPress = (button: string) => this.on(button).isEnabled();
  /** The name of a number, which a hand can pull. */
  private name_ = (label: string) =>
    this.labelled(label).locator("xpath=..").locator("span").first();
  private async pulling(label: string, right: number, before?: () => Promise<void>) {
    const name = this.name_(label);
    await name.scrollIntoViewIfNeeded();
    // A name of several words can go on in the next line, and between its parts there is nothing.
    const box = await name.evaluate((is) => {
      const [first] = is.getClientRects();
      const { x = 0, y = 0, width = 0, height = 0 } = first ?? {};
      return { x, y, width, height };
    });
    const { mouse } = this.at;
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + right, y, { steps: 10 });
    await this.rest(300);
    await before?.();
    await mouse.up();
    await this.rest();
  }
  pullNumber = (label: string, right: number) => this.pulling(label, right);
  pullNumberAndEscape = (label: string, right: number) =>
    this.pulling(label, right, async () => {
      await this.at.keyboard.press("Escape");
      await this.rest(200);
    });
  async slide(label: string, to: number) {
    const slider = this.at.getByRole("slider", { name: label, exact: true }).first();
    await slider.scrollIntoViewIfNeeded();
    const box = await this.boxOf(slider);
    const y = box.y + box.height / 2;
    await this.at.mouse.move(box.x + box.width / 2, y);
    await this.at.mouse.down();
    await this.at.mouse.move(box.x + 8 + (box.width - 16) * to, y, { steps: 8 });
    await this.at.mouse.up();
    await this.rest();
  }
  async unfold(words: string) {
    const fold = this.at.locator("summary:visible").filter({ hasText: words }).first();
    if (!(await fold.evaluate((is) => (is.parentElement as HTMLDetailsElement).open)))
      await fold.click();
    await this.rest();
  }
  /** As a person does it, and not only where the base looks for fields. */
  override async type(field: string, value: string) {
    await this.write(this.labelled(field), value);
  }
  override async pick(list: string, choice: string | number) {
    const at = this.list(list);
    await at.selectOption(typeof choice === "number" ? { index: choice } : { label: choice });
    await this.rest();
  }
  override async tick(box: string) {
    await super.tick(box);
    await this.rest();
  }
  override async press(name: string) {
    await this.on(name).click();
    await this.rest();
  }

  async dragFrom([x, y]: Spot, [right, down]: Way) {
    const box = await this.shows("picture");
    const [a, b] = [box.x + box.width * x, box.y + box.height * y];
    await this.at.mouse.move(a, b);
    await this.rest(200);
    await this.at.mouse.down();
    await this.at.mouse.move(a + right, b + down, { steps: 10 });
    await this.at.mouse.up();
    await this.rest(700);
  }
  async openExample() {
    await this.on("Open the example").click();
    await expect(this.at.getByText("Traveller", { exact: true }).first()).toBeVisible();
    await this.rest(1000);
    await this.stopIfPlaying();
  }
  async addPhoto(button: string, name: string) {
    const data = await this.at.evaluate(async () => {
      const paper = new OffscreenCanvas(64, 64);
      const pen = paper.getContext("2d");
      if (!pen) throw new Error("no canvas");
      for (let i = 0; i < 8; i++) {
        pen.fillStyle = i % 2 ? "#ffffff" : "#000000";
        pen.fillRect(i * 8, 0, 8, 64);
      }
      const bytes = new Uint8Array(await (await paper.convertToBlob()).arrayBuffer());
      return btoa(String.fromCharCode(...bytes));
    });
    await this.choosing(this.on(button), (files) =>
      files.setFiles({ name, mimeType: "image/png", buffer: Buffer.from(data, "base64") }),
    );
    await this.rest(2500);
  }
  countOf = (button: string) =>
    this.at.getByRole("button", { name: new RegExp(`^${button}`) }).count();
  async dragEdge(edge: "left" | "right" | "bottom", by: number) {
    const box = await this.boxOf(this.at.locator(`[data-edge=${edge}]`));
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const [right, down] = { left: [by, 0], right: [-by, 0], bottom: [0, -by] }[edge] as [
      number,
      number,
    ];
    await this.at.mouse.move(x, y);
    await this.at.mouse.down();
    await this.at.mouse.move(x + right, y + down, { steps: 10 });
    await this.at.mouse.up();
    await this.rest(600);
  }
  isSaid = (words: string) => this.at.getByText(words).first().isVisible();

  // Layers and keys of what is chosen
  private layerRow = (layer: string) =>
    this.values
      .locator("li[data-layer]")
      .filter({ has: this.at.getByRole("button", { name: layer, exact: true }) })
      .first();
  layers = async () =>
    (await this.values.locator("li[data-layer] strong button").allInnerTexts()).map((is) =>
      is.trim(),
    );
  private mode = (layer: string) =>
    this.layerRow(layer).locator('select[data-do="layer.convert"]').first();
  layerMode = async (layer: string) =>
    ((await this.mode(layer).locator("option:checked").textContent()) ?? "").trim();
  async setLayerMode(layer: string, to: string) {
    await this.mode(layer).selectOption({ label: to });
    await this.rest(700);
  }
  async dragLayer(layer: string, to: string) {
    await this.layerRow(layer).scrollIntoViewIfNeeded();
    const from = await this.boxOf(this.layerRow(layer).locator("strong"));
    const there = await this.boxOf(this.layerRow(to));
    const { mouse } = this.at;
    const [x, y] = [from.x + from.width / 2, from.y + from.height / 2];
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + 6, y + 6, { steps: 4 });
    await this.rest(150);
    await mouse.move(there.x + 60, there.y + 14, { steps: 12 });
    await this.rest(200);
    await mouse.up();
    await this.rest(700);
  }
  async layerKeys(layer: string, keys: string[]) {
    await this.layerRow(layer).locator("strong button").focus();
    for (const key of keys) await this.at.keyboard.press(key);
    await this.rest(700);
  }
  private marks = (thing: string) =>
    this.timeline
      .locator("li[data-moves]")
      .filter({
        has: this.at.getByRole("button", { name: `Choose what moves in this row, ${thing}` }),
      })
      .locator("button[aria-label*=' at ']");
  keysOf = (thing: string) =>
    this.marks(thing).evaluateAll((all) =>
      all
        .sort((a, b) => a.getBoundingClientRect().x - b.getBoundingClientRect().x)
        .map((one) => one.getAttribute("aria-label") ?? ""),
    );
  private async mark(thing: string, key: number) {
    const [label = ""] = (await this.keysOf(thing)).slice(key - 1);
    return this.timeline.getByRole("button", { name: label, exact: true }).first();
  }
  async chooseKey(thing: string, key: number) {
    await this.pressHere(await this.mark(thing, key));
  }
  async dragKey(thing: string, key: number, right: number) {
    await this.move(await this.mark(thing, key), right, 0.5);
  }

  // Moments
  private lineOf = (thing: string) =>
    this.timeline.locator("li[data-moves]").filter({
      has: this.at.getByRole("button", {
        name: `Choose what moves in this row, ${thing}`,
        exact: true,
      }),
    });
  async framesOf(thing: string) {
    return (await this.keysOf(thing)).map((label) => {
      const [h = 0, m = 0, s = 0, f = 0] = (label.match(/(\d+):(\d+):(\d+):(\d+)/) ?? [])
        .slice(1)
        .map(Number);
      return ((h * 60 + m) * 60 + s) * 24 + f;
    });
  }
  private async pullTime(what: Locator, thing: string, frames: number, at: number, how: Pull = {}) {
    const line = this.lineOf(thing);
    await line.scrollIntoViewIfNeeded();
    const [box, row] = [await this.boxOf(what), await this.boxOf(line)];
    const wide = row.width / (await this.wholeFrames());
    const [x, y, by] = [box.x + box.width * at, box.y + box.height / 2, frames * wide];
    const { mouse, keyboard } = this.at;
    await mouse.move(x, y);
    for (const key of how.held ?? []) await keyboard.down(key);
    await mouse.down();
    await mouse.move(x + 5 * Math.sign(by), y);
    await mouse.move(x + by, y, { steps: 8 });
    await this.rest(500);
    if (how.escape) await keyboard.press("Escape");
    await mouse.up();
    for (const key of how.held ?? []) await keyboard.up(key);
    await this.rest(600);
  }
  /** How many frames the rows are wide: the last moment of the film. */
  private wholeFrames = async () =>
    (await this.shots()).reduce((all, { frames }) => all + frames, 0);
  pullBar = (thing: string, frames: number, how?: Pull) =>
    this.pullTime(this.lineOf(thing).locator("[data-bar]").first(), thing, frames, 0.2, how);
  pullEnd = (thing: string, end: "start" | "end", frames: number, how?: Pull) =>
    this.pullTime(this.lineOf(thing).locator(`[data-end="${end}"]`), thing, frames, 0.5, how);
  pullStay = (thing: string, frames: number, how?: Pull) =>
    this.pullTime(
      this.lineOf(thing).locator('[data-do="motion.setStay"]').first(),
      thing,
      frames,
      0.5,
      how,
    );
  pullPoint = async (thing: string, point: number, frames: number, how?: Pull) =>
    this.pullTime(await this.mark(thing, point), thing, frames, 0.5, how);
  chosenRows = () =>
    this.timeline
      .locator("li[data-moves][data-chosen] [aria-label^='Choose what moves in this row, ']")
      .evaluateAll((all) =>
        all.map((one) =>
          (one.getAttribute("aria-label") ?? "").replace("Choose what moves in this row, ", ""),
        ),
      );
  async pressBar(thing: string, more = false) {
    const bar = this.lineOf(thing).locator("[data-bar]").first();
    await bar.scrollIntoViewIfNeeded();
    const box = await this.boxOf(bar);
    if (more) await this.at.keyboard.down("Control");
    await this.at.mouse.click(box.x + box.width * 0.3, box.y + box.height / 2);
    if (more) await this.at.keyboard.up("Control");
    await this.rest();
  }
  pressRow = (thing: string, more = false) =>
    this.lineOf(thing)
      .getByRole("button", { name: `Choose what moves in this row, ${thing}`, exact: true })
      .click({ modifiers: more ? ["Control"] : [] })
      .then(() => this.rest());
  async boxOverRows(from: number, to: number, atTheEdge = false) {
    const list = this.timeline.getByRole("list", { name: "What moves" });
    const block: ScrollLogicalPosition = atTheEdge ? "end" : "center";
    await list.evaluate((is, block) => is.scrollIntoView({ block }), block);
    await this.rest();
    const box = await this.boxOf(list);
    const wide = box.width / (await this.wholeFrames());
    const { mouse, keyboard } = this.at;
    await mouse.move(box.x + from * wide, box.y + box.height - 2);
    await keyboard.down("Shift");
    await mouse.down();
    await keyboard.up("Shift");
    await mouse.move(box.x + to * wide, box.y + 2, { steps: 6 });
    await mouse.up();
    await this.rest();
  }

  private lane = (line: string) =>
    this.timeline
      .locator("[data-lane]")
      .filter({ has: this.at.locator("b", { hasText: new RegExp(`^${line} `) }) });
  lines = () => this.timeline.locator("[data-lane] > b").allInnerTexts();
  rangeOf = (line: string) => this.lane(line).locator("small").innerText();
  private labelsOf = (what: Locator) =>
    what.evaluateAll((all) =>
      all
        .sort((a, b) => a.getBoundingClientRect().x - b.getBoundingClientRect().x)
        .map((one) => one.getAttribute("aria-label") ?? ""),
    );
  keysIn = (line: string) => this.labelsOf(this.lane(line).locator("button[data-key]"));
  chosenKeys = (line: string) =>
    this.labelsOf(this.lane(line).locator('button[data-key][aria-pressed="true"]'));
  private keyOf = (key: string) =>
    this.timeline.locator("[data-lane]").getByRole("button", { name: key, exact: true }).first();
  private async pullBoth(
    what: Locator,
    right: number,
    down: number,
    how: { during?: string; escape?: boolean } = {},
  ) {
    await what.scrollIntoViewIfNeeded();
    const box = await this.boxOf(what);
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const { mouse, keyboard } = this.at;
    await mouse.move(x, y);
    await mouse.down();
    if (how.during) await keyboard.down(how.during);
    await mouse.move(x + 5 * Math.sign(right), y + 5 * Math.sign(down));
    await mouse.move(x + right, y + down, { steps: 8 });
    await this.rest(500);
    if (how.escape) await keyboard.press("Escape");
    await mouse.up();
    if (how.during) await keyboard.up(how.during);
    await this.rest(600);
  }
  async pullKey(
    key: string,
    frames: number,
    up: number,
    how?: { during?: string; escape?: boolean },
  ) {
    const wide = (await this.boxOf(this.timeline.locator("[data-lane]").first())).width;
    await this.pullBoth(this.keyOf(key), (frames * wide) / (await this.wholeFrames()), -up, how);
  }
  async pressKey(key: string, more = false) {
    await this.keyOf(key).click({ modifiers: more ? ["Control"] : [] });
    await this.rest();
  }
  pullHandle = (side: "in" | "out", right: number, up: number) =>
    this.pullBoth(this.timeline.locator(`[data-grip="${side}"]`), right, -up);
  async keyInLines(key: string) {
    await this.at.keyboard.press(key);
    await this.rest();
  }
  async focusLines() {
    await this.timeline.locator("li[data-lanes]").first().focus();
  }
  async boxInLine(line: string, from: number, to: number) {
    const lane = this.lane(line);
    await lane.scrollIntoViewIfNeeded();
    const box = await this.boxOf(lane);
    const wide = box.width / (await this.wholeFrames());
    await this.at.mouse.move(box.x + from * wide, box.y + 2);
    await this.at.mouse.down();
    await this.at.mouse.move(box.x + to * wide, box.y + box.height - 1, { steps: 6 });
    await this.at.mouse.up();
    await this.rest();
  }
  async boxOverLines(from: number, to: number) {
    const all = this.timeline.locator("[data-lane]");
    await all.last().scrollIntoViewIfNeeded();
    const [first, last] = [await this.boxOf(all.first()), await this.boxOf(all.last())];
    const wide = first.width / (await this.wholeFrames());
    await this.at.mouse.move(first.x + from * wide, first.y + 2);
    await this.at.mouse.down();
    await this.at.mouse.move(first.x + to * wide, last.y + last.height - 1, { steps: 8 });
    await this.at.mouse.up();
    await this.rest();
  }
  async wheelInLine(line: string, steps: number) {
    const lane = this.lane(line);
    await lane.scrollIntoViewIfNeeded();
    const box = await this.boxOf(lane);
    await this.at.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await this.at.keyboard.down("Alt");
    for (let i = 0; i < Math.abs(steps); i++) await this.at.mouse.wheel(0, 100 * Math.sign(steps));
    await this.at.keyboard.up("Alt");
    await this.rest();
  }

  async drawBest() {
    await this.at.locator('select[data-do="view.quality"]').first().selectOption({ label: "Best" });
    await this.rest(1000);
  }

  // Things
  async makeBox(name: string, color: string) {
    await this.enter("place");
    await this.on("+ Make").click();
    await this.on("Box").click();
    const field = this.at.getByLabel("Name of the new one", { exact: true });
    await field.fill(name);
    await field.press("Enter");
    const row = this.at.getByRole("listitem").filter({ hasText: name });
    await row.getByText("Put in the scene").first().click();
    await this.rest();
    await this.chooseThing(name);
    await this.values
      .locator('input[type=color][data-do="entity.setMaterial"]')
      .first()
      .fill(color);
    await this.rest();
    await this.chooseNothing();
  }
  private inList(name: string) {
    return (
      this.at
        .locator("[data-panel=scene]")
        .getByRole("treeitem", { name, exact: true })
        // What is not seen says so behind its name.
        .or(
          this.at
            .locator("[data-panel=scene]")
            .getByRole("treeitem", { name: `${name}, hidden`, exact: true }),
        )
        .first()
    );
  }
  async chooseThing(name: string) {
    if ((await this.inList(name).getAttribute("aria-selected")) !== "true")
      await this.inList(name).click();
    await this.rest();
  }
  async things() {
    const all = await this.at.locator("[data-panel=scene] [role=treeitem]").allInnerTexts();
    return all
      .map((text) => text.trim().split("\n")[0] ?? "")
      .filter((name) => !/ \d+$/.test(name));
  }
  async where(name: string): Promise<Place> {
    await this.chooseThing(name);
    const [x, y, z] = await Promise.all(["x", "y", "z"].map((axis) => this.valueIn(axis)));
    return { x: Number(x), y: Number(y), z: Number(z) };
  }
  private valueIn = (label: string) =>
    this.values.getByLabel(label, { exact: true }).first().inputValue();
  async putAt(name: string, axis: "x" | "y" | "z", value: string) {
    await this.chooseThing(name);
    await this.write(this.values.getByLabel(axis, { exact: true }).first(), value);
  }
  async moveOver(name: string, frame: number, [x, y]: [number, number]) {
    await this.goToFrame(frame);
    await this.chooseThing(name);
    await this.values.locator('[data-do="motion.setPointAt"]').click();
    await this.rest();
    const box = await this.shows("picture");
    await this.at.mouse.click(box.x + box.width * x, box.y + box.height * y);
    await this.rest(700);
    await this.chooseNothing();
  }
  private thingField = (what: keyof AboutThing) =>
    this.values.getByLabel(THING[what], { exact: true }).first();
  async setOf(name: string, what: keyof AboutThing, to: string) {
    await this.chooseThing(name);
    await this.write(this.thingField(what), to);
  }
  async of(name: string, what: keyof AboutThing) {
    await this.chooseThing(name);
    return this.thingField(what).inputValue();
  }
  async addCamera() {
    await this.enter("shoot");
    await this.at.locator('[data-do="camera.createFromView"]').first().click();
    await this.rest();
  }

  // The timeline
  async shots(): Promise<Shot[]> {
    await this.rest(300);
    const all = await this.shot().evaluateAll((buttons) =>
      buttons.map((one) => {
        const number = one.querySelector("small")?.textContent?.trim() ?? "";
        const jump = one.querySelector("[data-jump]")?.textContent ?? "";
        const last = [...one.childNodes].filter((is) => is.nodeName === "#text").slice(-3);
        const line = last
          .map((is) => is.textContent)
          .join(" ")
          .replace(jump, "");
        return { number, line: line.replace(/\s+/g, " ").trim(), text: one.textContent ?? "" };
      }),
    );
    return all.map(({ number, line, text }) => {
      const time = /(\d\d:\d\d:\d\d[:;]\d\d)/.exec(text)?.[1] ?? "";
      const frames = Number(/(\d+) f\b/.exec(text)?.[1] ?? Number.NaN);
      const camera = line.slice(0, Math.max(0, line.indexOf(time))).trim();
      return { number, camera, from: time, frames };
    });
  }
  private shot = () => this.timeline.locator('button[data-do="view.frame"]');
  private cut = (after: number) =>
    this.timeline.locator("button[aria-label^=Between]").nth(after - 1);
  /** An empty film has another button for its first one. */
  addShot = () =>
    this.pressHere(this.timeline.getByRole("button", { name: /^(\+ Shot|Make a shot)$/ }));
  cutHere = () => this.pressHere(this.timeline.getByRole("button", { name: "Cut here" }));
  async cutAt(shot: number, part: number) {
    const tool = this.timeline.getByRole("button", { name: "Cut tool" });
    const box = await this.boxOf(this.shot().nth(shot - 1));
    await tool.click();
    await this.at.mouse.click(box.x + box.width * part, box.y + box.height / 2);
    await this.rest();
    if ((await tool.getAttribute("aria-pressed")) === "true") await tool.click();
  }
  async joinAfter(shot: number) {
    await this.cut(shot).click();
    await this.at.keyboard.press("Delete");
    await this.rest();
  }
  chooseShot = (shot: number) => this.pressHere(this.shot().nth(shot - 1));
  private shotField = (what: keyof typeof SHOT) =>
    this.values.getByLabel(SHOT[what], { exact: true }).first();
  private shotOn = () => this.values.locator('input[data-do="shot.setEnabled"]');
  async about(shot: number): Promise<AboutShot> {
    await this.enter("shoot");
    await this.chooseShot(shot);
    const is = (what: keyof typeof SHOT) => this.shotField(what).inputValue();
    return {
      length: await is("length"),
      speed: await is("speed"),
      name: await is("name"),
      number: await is("number"),
      note: await is("note"),
      inFilm: await this.shotOn().isChecked(),
    };
  }
  async change<K extends keyof AboutShot>(shot: number, what: K, to: AboutShot[K]) {
    await this.enter("shoot");
    await this.chooseShot(shot);
    if (what === "inFilm") {
      if ((await this.shotOn().isChecked()) !== to) await this.shotOn().click();
      await this.rest();
    } else await this.write(this.shotField(what as keyof typeof SHOT), String(to), what === "note");
  }
  private async withShot(shot: number, command: string) {
    await this.enter("shoot");
    await this.chooseShot(shot);
    await this.pressHere(this.values.locator(`button[data-do="${command}"]`));
  }
  takeOut = (shot: number) => this.withShot(shot, "shot.delete");
  double = (shot: number) => this.withShot(shot, "shot.duplicate");
  async dragShot(shot: number, right: number, alt = false) {
    if (alt) await this.at.keyboard.down("Alt");
    await this.move(this.shot().nth(shot - 1), right, 0.5);
    if (alt) await this.at.keyboard.up("Alt");
  }
  async dragEnd(shot: number, right: number) {
    const box = await this.boxOf(this.shot().nth(shot - 1));
    await this.move(this.shot().nth(shot - 1), right, 1 - 4 / box.width);
  }
  dragCut = (after: number, right: number) => this.move(this.cut(after), right, 0.5);
  async chooseCut(after: number) {
    await this.cut(after).click();
    await this.rest();
  }
  async zoomTimeline(steps: number) {
    const window = await this.boxOf(this.timeline);
    const box = await this.boxOf(this.timeline.locator(".ruler").first());
    await this.at.mouse.move(window.x + window.width / 2, box.y + box.height + 30);
    await this.at.keyboard.down("Control");
    for (let i = 0; i < Math.abs(steps); i++) {
      await this.at.mouse.wheel(0, Math.sign(steps) * 120);
      await this.at.waitForTimeout(25);
    }
    await this.at.keyboard.up("Control");
    await this.rest();
  }
  private async strip() {
    const first = await this.boxOf(this.shot().first());
    const last = await this.boxOf(this.shot().last());
    return { left: first.x, width: last.x + last.width - first.x };
  }
  async timelineWidth() {
    return (await this.strip()).width / (this.at.viewportSize()?.width ?? 1);
  }
  async isHeadSeen() {
    const { left, width } = await this.strip();
    const frames = (await this.shots()).reduce((sum, shot) => sum + shot.frames, 0);
    const x = left + (width * (await this.frame())) / frames;
    return x >= -2 && x <= (this.at.viewportSize()?.width ?? 0) + 2;
  }
  async pressRuler(part: number) {
    const box = await this.boxOf(this.timeline.locator(".ruler").first());
    await this.at.mouse.click(box.x + box.width * part, box.y + box.height / 2);
    await this.rest();
  }
  async lastShotGrows(is: boolean) {
    const box = this.timeline.locator('input[data-do="film.setLastShotAuto"]');
    if ((await box.isChecked()) !== is) await box.click();
    await this.rest();
  }
  private formatField = (what: keyof Format) =>
    what === "rate"
      ? this.timeline.getByLabel("Frames per second").first()
      : this.timeline.getByLabel(FORMAT[what], { exact: true }).first();
  async setFormat(is: Partial<Format>) {
    await this.enter("join");
    for (const what of ["width", "height", "ratio", "start"] as const) {
      const to = is[what];
      if (to !== undefined) await this.write(this.formatField(what), to);
    }
    if (is.rate) await this.formatField("rate").selectOption({ label: is.rate });
    await this.rest();
  }
  async format(): Promise<Format> {
    await this.enter("join");
    const rate = this.formatField("rate").locator("option:checked");
    return {
      width: await this.formatField("width").inputValue(),
      height: await this.formatField("height").inputValue(),
      ratio: await this.formatField("ratio").inputValue(),
      rate: (await rate.textContent()) ?? "",
      start: await this.formatField("start").inputValue(),
    };
  }
  private filmList = () => this.timeline.locator('select[data-do="film.choose"]');
  films = () => this.filmList().locator("option").allInnerTexts();
  newFilm = () => this.pressHere(this.timeline.getByRole("button", { name: "New film" }));
  async chooseFilm(name: string) {
    await this.filmList().selectOption({ label: name });
    await this.rest();
  }
  isFilmShown = () => this.timeline.getByLabel("Frame", { exact: true }).isVisible();

  private showing = () => this.at.locator('select[data-do="view.scene"]').first();
  async showScene(name: string) {
    await this.showing().selectOption({ label: name });
    await this.rest(700);
  }
  async showFilm() {
    await this.showing().selectOption({ index: 0 });
    await this.rest(700);
  }
  async pressCamera(camera: number) {
    await this.enter("shoot");
    const all = this.at.locator('[data-panel=cameras] button[data-do="view.camera"]');
    await this.pressHere(all.nth(camera - 1));
  }
  async typeWithoutEnter(shot: number, what: "name" | "number", text: string) {
    await this.enter("shoot");
    await this.chooseShot(shot);
    await this.shotField(what).click();
    await this.at.keyboard.press("Control+a");
    if (text === "") await this.at.keyboard.press("Escape");
    else await this.at.keyboard.type(text, { delay: 30 });
    await this.rest();
  }

  async cutTo(camera: number) {
    await this.pressHere(this.at.locator('button[data-do="shot.cutTo"]').nth(camera - 1));
  }

  // Playing
  async key(name: string) {
    await this.letGo();
    await this.at.keyboard.press(name);
    await this.rest();
  }
  canRedo = () => this.on("Redo").isEnabled();
  async part() {
    const band = this.timeline.locator("[data-part]");
    if (!(await band.count())) return undefined;
    const [from = 0, to = 0] = ((await band.getAttribute("data-part")) ?? "")
      .split("-")
      .map(Number);
    return { from, to };
  }
  isAgain = async () =>
    (await this.inBar("Again and again").getAttribute("aria-pressed")) === "true";
  async slideTime(to: number) {
    const box = await this.boxOf(this.timeline.getByLabel("Time", { exact: true }));
    await this.at.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await this.at.mouse.down();
    await this.at.mouse.move(box.x + 1 + (box.width - 2) * to, box.y + box.height / 2, {
      steps: 8,
    });
    await this.at.mouse.up();
    await this.rest();
  }
  private frameIn = () =>
    this.timeline.getByLabel("Frame", { exact: true }).and(this.at.locator("input")).first();
  async goToFrame(frame: number | string) {
    await this.write(this.frameIn(), String(frame));
  }
  async comeBack() {
    await this.rest(1500);
    await this.at.reload();
    await this.isReady();
  }
  frameField = () => this.frameIn().inputValue();
  goToTime = (time: string) => this.write(this.at.getByLabel("Timecode", { exact: true }), time);
  time = () => this.at.getByLabel("Timecode", { exact: true }).inputValue();
  private inBar = (name: string) =>
    this.timeline.getByRole("button", { name, exact: true }).first();
  step = (by: 1 | -1) => this.pressHere(this.inBar(by > 0 ? "+ 1" : "− 1"));
  toShot = (to: "next" | "previous") =>
    this.pressHere(this.inBar(to === "next" ? "Shot →" : "Shot ←"));
  toEnd = () => this.pressHere(this.inBar("Last frame"));
  isPlaying = () => this.inBar("Stop").isVisible();
  playFaster = () => this.inBar("Faster").click();
  playBackwards = () => this.inBar("Rewind").click();
  partFromHere = () => this.pressHere(this.inBar("Part from here"));
  partToHere = () => this.pressHere(this.inBar("Part to here"));
  wholeFilm = () => this.pressHere(this.inBar("Whole film"));
  async again(is: boolean) {
    const button = this.inBar("Again and again");
    if (((await button.getAttribute("aria-pressed")) === "true") !== is) await button.click();
  }

  // Sound
  private sound = this.panel("sounds");
  private panel(name: string) {
    return () => this.at.locator(`[data-panel=${name}]`);
  }
  async addSound({ name, bytes }: File, frame: number) {
    await this.enter("sound");
    await this.goToFrame(frame);
    const before = (await this.sounds()).length;
    await this.choosing(this.sound().getByRole("button", { name: "Add a sound file" }), (files) =>
      files.setFiles({ name, mimeType: "audio/wav", buffer: bytes }),
    );
    for (let i = 0; i < 40 && (await this.sounds()).length === before; i++)
      await this.at.waitForTimeout(250);
    await this.rest();
  }
  private soundBlock = (name: string) =>
    this.timeline.locator("[data-sound]").getByRole("button", { name, exact: true }).first();
  sounds = async () =>
    (await this.timeline.locator("[data-sound] button").allInnerTexts()).map((text) => text.trim());
  async chooseSound(name: string) {
    await this.enter("sound");
    if ((await this.soundBlock(name).getAttribute("aria-pressed")) !== "true")
      await this.soundBlock(name).click();
    await this.rest();
  }
  private soundField = (what: keyof typeof SOUND) =>
    this.sound().getByLabel(SOUND[what], { exact: true }).first();
  private trackOfSound = () =>
    this.sound().getByLabel("Track").and(this.at.locator("select")).first();
  async aboutSound(name: string): Promise<AboutSound> {
    await this.chooseSound(name);
    const is = (what: keyof typeof SOUND) => this.soundField(what).inputValue();
    return {
      name: await is("name"),
      track: (await this.trackOfSound().locator("option:checked").textContent()) ?? "",
      begins: await is("begins"),
      leftOut: await is("leftOut"),
      length: await is("length"),
      gain: await is("gain"),
      fadeIn: await is("fadeIn"),
      fadeOut: await is("fadeOut"),
    };
  }
  async changeSound(name: string, what: keyof AboutSound, to: string) {
    await this.chooseSound(name);
    if (what === "track") await this.trackOfSound().selectOption({ label: to });
    else await this.write(this.soundField(what), to);
    await this.rest();
  }
  async dragSound(name: string, right: number) {
    await this.enter("sound");
    await this.move(this.soundBlock(name), right, 0.5);
  }
  async dragSoundEnd(name: string, end: "start" | "end", right: number) {
    await this.enter("sound");
    const button = this.at.getByRole("button", { name, exact: true });
    const block = this.timeline.locator("[data-sound]").filter({ has: button }).first();
    await this.move(block.locator(`i[data-end=${end}]`), right, 0.5);
  }
  async renameTrack(name: string, to: string) {
    await this.enter("sound");
    const at = (await this.tracks()).indexOf(name);
    await this.write(this.timeline.getByLabel("Track name", { exact: true }).nth(at), to);
  }
  async deleteTrack(name: string) {
    await this.enter("sound");
    await this.pressHere(
      this.timeline.getByRole("button", { name: `Delete ${name}`, exact: true }),
    );
  }
  async deleteSound(name: string) {
    await this.chooseSound(name);
    await this.pressHere(this.sound().getByRole("button", { name: "Delete the sound" }));
  }
  async addTrack(track: Track) {
    await this.enter("sound");
    await this.pressHere(this.sound().getByRole("button", { name: `+ ${track}`, exact: true }));
  }
  tracks = () =>
    this.timeline
      .getByLabel("Track name", { exact: true })
      .evaluateAll((all) => all.map((one) => (one as HTMLInputElement).value));
  async changeTrack(name: string, what: keyof AboutTrack, to: boolean) {
    await this.enter("sound");
    const label = { on: "On", alone: "Only this", locked: "Locked" }[what];
    const box = this.timeline.getByLabel(`${name}: ${label}`, { exact: true });
    // It is ticked when the engine has done it, and not at the press.
    if ((await box.isChecked()) !== to) await box.click();
    await expect(box).toBeChecked({ checked: to });
  }
  async listen() {
    await this.enter("sound");
    const player = this.sound().locator("audio");
    const old = (await player.count()) ? await player.getAttribute("src") : "";
    await this.sound().getByRole("button", { name: "Listen", exact: true }).click();
    for (let i = 0; i < 100; i++) {
      if ((await player.count()) && (await player.getAttribute("src")) !== old) break;
      await this.at.waitForTimeout(200);
    }
    const data = await player.evaluate(async (is) => {
      const bytes = new Uint8Array(await (await fetch((is as HTMLAudioElement).src)).arrayBuffer());
      let text = "";
      for (let i = 0; i < bytes.length; i += 32768)
        text += String.fromCharCode(...bytes.subarray(i, i + 32768));
      return btoa(text);
    });
    return Buffer.from(data, "base64");
  }

  // The look of the film
  async setLook(what: keyof Look, to: string) {
    await this.enter("color");
    await this.write(this.panel("grade")().getByLabel(LOOK[what], { exact: true }).first(), to);
  }
  async lookOf(what: keyof Look) {
    await this.enter("color");
    return this.panel("grade")().getByLabel(LOOK[what], { exact: true }).first().inputValue();
  }

  // Files
  /** "Photo" beside it is another window of the same kind. */
  private box = () =>
    this.at
      .locator(".export")
      .filter({ has: this.at.getByRole("button", { name: "Export", exact: true }) });
  private async openExport(is = true) {
    const shown = await this.box().locator('button[data-do="export.pictures"]').first().isVisible();
    if (shown !== is) await this.box().getByRole("button", { name: "Export", exact: true }).click();
    await this.rest();
  }
  private async file(button: Locator, within = 240_000): Promise<File> {
    const [got] = await Promise.all([
      this.at.waitForEvent("download", { timeout: within }),
      button.click(),
    ]);
    const from = await got.createReadStream();
    const parts: Buffer[] = [];
    for await (const part of from) parts.push(part as Buffer);
    return { name: got.suggestedFilename(), bytes: Buffer.concat(parts) };
  }
  private async export(command: string) {
    await this.openExport();
    const made = await this.file(this.box().locator(`button[data-do="${command}"]`).first());
    await this.openExport(false);
    return made;
  }
  async exportPictures(only?: { from: number; to: number }) {
    await this.openExport();
    const what = this.box().locator('select[data-do="export.part"]');
    await what.selectOption({ label: only ? "From … to …" : "All of the film" });
    if (only) {
      const fields = this.box().locator('input[data-do="export.part"]');
      await this.write(fields.nth(0), `${only.from}f`);
      await this.write(fields.nth(1), `${only.to}f`);
    }
    const { unzip } = await import("./bc-files");
    return unzip(await this.export("export.pictures"));
  }
  async exportChosen() {
    await this.openExport();
    await this.box()
      .locator('select[data-do="export.part"]')
      .selectOption({ label: "The chosen shots" });
    const { unzip } = await import("./bc-files");
    return unzip(await this.export("export.pictures"));
  }
  private exportList = (list: string) =>
    this.box().getByRole("combobox", { name: list, exact: true }).first();
  async exportChoices(list: string) {
    await this.openExport();
    // Which codecs there are takes a moment to find out.
    await this.rest(1500);
    return this.exportList(list)
      .locator("option")
      .evaluateAll((all) =>
        (all as HTMLOptionElement[]).map((one) => ({ name: one.label.trim(), off: one.disabled })),
      );
  }
  async exportHow(list: string, choice: number) {
    await this.openExport();
    await this.exportList(list).selectOption({ index: choice });
    await this.rest(700);
  }
  async exportSize(name: string) {
    for (const list of ["Size", "Size of the pictures"]) {
      await this.openExport();
      if (!(await this.exportList(list).isVisible())) continue;
      const all = await this.exportChoices(list);
      await this.exportHow(
        list,
        all.findIndex((one) => one.name.startsWith(name)),
      );
    }
    await this.openExport(false);
  }
  async exportChosenOf(list: string) {
    await this.openExport();
    return ((await this.exportList(list).locator("option:checked").textContent()) ?? "").trim();
  }
  async refusedPart(from: string, to: string) {
    await this.openExport();
    await this.box()
      .locator('select[data-do="export.part"]')
      .selectOption({ label: "From … to …" });
    const fields = this.box().locator('input[data-do="export.part"]');
    await this.write(fields.nth(0), from);
    const first = await this.message();
    await this.write(fields.nth(1), to);
    const second = await this.message();
    if (first || second) return first || second;
    await this.box().locator('button[data-do="export.pictures"]').first().click();
    await this.rest(700);
    return this.message();
  }
  async beginExport(what: "pictures" | "video" | "sound") {
    await this.openExport();
    await this.box().locator(`button[data-do="export.${what}"]`).first().click();
    await this.rest(700);
    await this.openExport(false);
  }
  private jobBox = () => this.at.locator(".jobs");
  private async openJobs() {
    const button = this.jobBox().locator('button[data-do="jobs.show"]');
    if ((await button.getAttribute("aria-expanded")) !== "true") await button.click();
    await this.rest(300);
  }
  private jobRow = (name: string) =>
    this.jobBox().locator("li[data-job]").filter({ hasText: name }).first();
  async jobs() {
    await this.openJobs();
    return this.jobBox().locator("li[data-job]:has(progress) > span:first-child").allInnerTexts();
  }
  async job(name: string, does: string) {
    await this.openJobs();
    await this.jobRow(name).locator("button").filter({ hasText: does }).first().click();
    await this.rest(700);
  }
  async jobState(name: string) {
    await this.openJobs();
    return (await this.jobRow(name).getAttribute("data-state")) ?? "";
  }
  async jobDone(name: string) {
    await this.openJobs();
    return Number(await this.jobRow(name).locator("progress").getAttribute("value"));
  }
  async asksBeforeLeaving() {
    let asked = false;
    const stay = (box: Dialog) => {
      asked = true;
      return box.dismiss();
    };
    this.at.once("dialog", stay);
    await this.at.evaluate(() => {
      const event = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(event);
      (window as unknown as { asks: boolean }).asks = event.defaultPrevented;
    });
    asked ||= await this.at.evaluate(() => (window as unknown as { asks: boolean }).asks);
    this.at.off("dialog", stay);
    return asked;
  }
  exportFlac = async () => {
    await this.openExport();
    return this.file(this.box().getByRole("button", { name: "Make a FLAC file" }));
  };
  exportVideo = () => this.export("export.video");
  exportSound = async () => (await this.export("export.sound")).bytes;
  private exportField = (what: string) =>
    this.box().getByRole("textbox", { name: what, exact: true }).first();
  async typeForExport(what: string, text: string) {
    await this.openExport();
    await this.write(this.exportField(what), text);
    return this.exportNumber(what);
  }
  /** The part of a camera, which has its own switch. */
  private level = (name: string) =>
    this.at.locator("[data-panel=values] div[data-level]").filter({
      has: this.at.getByRole("checkbox", { name: `${name}: On`, exact: true }),
    });
  spans = (level: string) => this.level(level).locator("ol > li").allInnerTexts();
  async addSpan(level: string, within: string) {
    const field = this.level(level).getByLabel(`${level}: how long the new one comes in`);
    await field.fill(within);
    await this.pressHere(this.level(level).getByRole("button", { name: "Add span" }));
  }
  chooseSpan = (level: string, span: number) =>
    this.pressHere(
      this.level(level)
        .locator("ol > li")
        .nth(span - 1)
        .getByRole("button"),
    );
  deleteSpan = (level: string) =>
    this.pressHere(this.level(level).getByRole("button", { name: "Delete span" }));
  async pickOf(level: string, list: string, choice: string) {
    await this.level(level)
      .getByRole("combobox", { name: list, exact: true })
      .selectOption({ label: choice });
    await this.rest();
  }
  async fileOfSound(name: string) {
    const { films } = (await this.command("project.outline")) as { films: { id: string }[] };
    const { sounds } = (await this.command("film.sounds", { film: films[0]?.id })) as {
      sounds: { name: string; asset: string }[];
    };
    return sounds.find((one) => one.name.startsWith(name))?.asset ?? "";
  }
  wideShot = async (shot: number) =>
    (await this.boxOf(this.timeline.locator('button[data-do="view.frame"]').nth(shot - 1))).width;
  async clickAt([x, y]: Spot) {
    const box = await this.shows("picture");
    await this.at.mouse.click(box.x + box.width * x, box.y + box.height * y);
    await this.rest();
  }
  cutPlan = (height: string) =>
    this.write(this.at.locator('input[data-do="plan.cut"]:visible').first(), height);
  private small = () => this.at.locator('select[data-do="view.small"]:visible').first();
  smallPictures = async () =>
    (await this.small().locator("option").allInnerTexts()).map((one) => one.trim());
  async showSmall(what: string) {
    await this.small().selectOption({ label: what });
    await this.rest(700);
    return ((await this.small().locator("option:checked").textContent()) ?? "").trim();
  }
  async typeAndGiveUp(field: string, text: string) {
    const at = this.labelled(field);
    await at.click();
    await at.press("Control+a");
    await at.pressSequentially(text);
    await at.press("Escape");
    await this.rest();
    return at.inputValue();
  }
  async typeAndEscape(what: string, text: string) {
    await this.openExport();
    await this.exportField(what).click();
    await this.at.keyboard.press("Control+a");
    await this.at.keyboard.type(text);
    await this.at.keyboard.press("Escape");
    await this.rest();
    return this.exportNumber(what);
  }
  async exportNumber(what: string) {
    await this.openExport();
    return this.exportField(what).inputValue();
  }
  download = () => this.file(this.on("Download the project"));
  async openFolder(files: File[]) {
    const { mkdirSync, mkdtempSync, writeFileSync } = await import("node:fs");
    const { tmpdir } = await import("node:os");
    const { dirname, join } = await import("node:path");
    const folder = mkdtempSync(join(tmpdir(), "project-"));
    for (const { name, bytes } of files) {
      mkdirSync(dirname(join(folder, name)), { recursive: true });
      writeFileSync(join(folder, name), bytes);
    }
    await this.at.getByLabel("Open a project folder").setInputFiles(folder);
    await this.rest(2000);
  }
  async name() {
    const text = await this.at.locator("[data-panel=top]").innerText();
    return text.split("\n")[0]?.trim() ?? "";
  }
  async newProject() {
    await this.on("New: 3D").click();
    await this.rest(1200);
  }
  private async openProjects(is: boolean) {
    const list = this.at.locator("[data-project]").first();
    if ((await list.isVisible()) !== is) await this.on("Projects").click();
    await this.rest(500);
  }
  async projects() {
    await this.openProjects(true);
    const all = await this.at.locator("[data-project]").allInnerTexts();
    await this.openProjects(false);
    return all.map((text) => text.split(" · ")[0]?.trim() ?? "");
  }
  async openEarlier(name: string) {
    await this.openProjects(true);
    const row = this.at
      .locator("[data-project]")
      .filter({ hasText: `${name} · ` })
      .first();
    await row.locator('button[data-do="project.openEarlier"]').click();
    await this.rest(1500);
    await this.isReady();
    if (await this.at.locator("[data-project]").first().isVisible()) await this.openProjects(false);
  }
  async newPhotos(color: string) {
    await this.at.getByLabel("New: Photos and text, color", { exact: true }).fill(color);
    await this.on("New: Photos and text").click();
    await this.rest(2000);
  }
  async waitUntilSaved() {
    await this.at.locator("[data-saved=saved]").waitFor({ timeout: 20_000 });
    await this.rest(1500);
  }
  async canOpen({ name, bytes }: File) {
    const fields = this.at.locator("input[type=file]:not([webkitdirectory])");
    for (const field of await fields.all()) {
      if (!/zip/.test((await field.getAttribute("accept")) ?? "")) continue;
      await field.setInputFiles({ name, mimeType: "application/zip", buffer: bytes });
      return true;
    }
    return false;
  }
  isTrouble = async () => {
    await this.rest(1500);
    const said = await this.at.locator("[role=alert]:visible, [role=note]:visible").allInnerTexts();
    const problems = await this.at.locator("[data-panel=scene]").getByText("Problems").count();
    return said.some((is) => is.trim() !== "") || problems > 0;
  };
  isRoom = async (room: FilmRoom) =>
    (await this.at.locator(`[data-room=${room}]`).first().getAttribute("aria-pressed")) === "true";
  private steps = () => this.at.getByRole("list", { name: "History" }).getByRole("button");
  history = async () => (await this.steps().allInnerTexts()).map((is) => is.trim());
  goToStep = (step: number) => this.pressHere(this.steps().nth(step));
  canShowOlder = () => this.on("Show older").isVisible();
  async stopIfPlaying() {
    if (await this.isPlaying()) await this.stop();
    await this.rest(1000);
  }

  // What goes wrong seldom, or needs a file system
  canRestart = () => this.at.locator('button[data-do="engine.restart"]').first().isVisible();
  async crash() {
    const all = this.at.workers().filter((one) => /\/worker/.test(one.url()));
    await all.at(-1)?.evaluate(() => {
      setTimeout(() => {
        throw new Error("a crash for a test");
      }, 10);
    });
    await this.rest(2500);
  }
  async cutOffVideos() {
    const context = this.at.context();
    await context.route(/media_bg/, (one) => one.abort());
    return () => context.unroute(/media_bg/);
  }
  openJobList = () => this.openJobs();
  saveBy = (button: string, within?: number) => this.file(this.on(button), within);
  async idInBrowser() {
    await this.openProjects(true);
    const id = await this.at
      .locator("[data-project][aria-current]")
      .first()
      .getAttribute("data-project");
    await this.openProjects(false);
    return id ?? "";
  }
  async damage(id: string) {
    await this.at.evaluate(async (id) => {
      type Folder = FileSystemDirectoryHandle & {
        entries(): AsyncIterable<[string, FileSystemHandle]>;
      };
      const go = async (folder: Folder, way: string) => {
        for await (const [name, one] of folder.entries()) {
          if (one.kind === "directory") await go(one as Folder, `${way}${name}/`);
          else if (`${way}${name}`.includes(id)) {
            const file = one as FileSystemFileHandle;
            const text = await (await file.getFile()).arrayBuffer();
            const to = await file.createWritable();
            await to.write(text.slice(0, text.byteLength >> 1));
            await to.close();
          }
        }
      };
      await go((await navigator.storage.getDirectory()) as Folder, "");
    }, id);
  }
  async aboutProject(name: string) {
    await this.openProjects(true);
    return this.at.locator("[data-project]").filter({ hasText: name }).first().innerText();
  }
  private problemList = () => this.at.getByRole("list", { name: "Problems" }).getByRole("listitem");
  problems = () => this.problemList().allInnerTexts();
  openProblem = (problem: number) =>
    this.pressHere(
      this.problemList()
        .nth(problem - 1)
        .getByRole("button"),
    );
  async standInFolder(name?: string) {
    await this.at.evaluate((name) => {
      const choose = async () => {
        if (name === undefined) throw new DOMException("nobody chose one", "AbortError");
        return (await navigator.storage.getDirectory()).getDirectoryHandle(name, { create: true });
      };
      (window as unknown as { showDirectoryPicker: unknown }).showDirectoryPicker = choose;
    }, name);
  }
  takeFolderAway = (name: string) =>
    this.at.evaluate(async (name) => {
      await (await navigator.storage.getDirectory()).removeEntry(name, { recursive: true });
    }, name);
  savedIn = async () =>
    (await this.at.locator("[data-saved]").first().getAttribute("data-in")) ?? "";
  async hangs(ms: number) {
    const saver = this.at.workers().find((one) => /saver/.test(one.url()));
    if (!saver) throw new Error("nothing saves here");
    await saver.evaluate((ms) => {
      setTimeout(() => {
        for (const end = performance.now() + ms; performance.now() < end; );
      });
    }, ms);
  }
  async howLong() {
    await this.openExport();
    const said = this.box().getByLabel("How long", { exact: true });
    // The answer of the time before stays until a new one comes.
    const before = (await said.count()) ? await said.innerText() : "";
    await this.box().getByRole("button", { name: "How long does it take?" }).click();
    const now = async () => {
      const text = await said.innerText();
      return text !== before && text.startsWith("About") ? text : "";
    };
    await expect.poll(now, { message: "another answer", timeout: 120_000 }).not.toBe("");
    return said.innerText();
  }
  private markerRows = (list: string) =>
    this.at.locator("[data-panel=markers]").getByRole("list", { name: list }).getByRole("listitem");
  async markers() {
    return this.markerRows("All markers").evaluateAll((all) =>
      all.map((row) => {
        const [name, when] = [...row.querySelectorAll("button")].map((is) => is.textContent ?? "");
        return { name: (name ?? "").trim(), when: (when ?? "").trim() };
      }),
    );
  }
  lostMarkers = async () =>
    (await this.markerRows("Lost markers").locator("button").allInnerTexts()).map((is) =>
      is.trim(),
    );
  private flag = (name: string) =>
    this.at.locator(".flags").getByRole("button", { name, exact: true }).first();
  flags = async () =>
    await this.at
      .locator(".flags [data-marker]")
      .evaluateAll((all) =>
        all
          .sort((a, b) => a.getBoundingClientRect().x - b.getBoundingClientRect().x)
          .map((is) => is.getAttribute("aria-label") ?? ""),
      );
  pressFlag = (name: string) => this.pressHere(this.flag(name));
  async pullFlag(name: string, frames: number, how: Pull = {}) {
    await this.flag(name).scrollIntoViewIfNeeded();
    const [flag, all] = [
      await this.boxOf(this.flag(name)),
      await this.boxOf(this.at.locator(".flags").first()),
    ];
    const by = (frames * all.width) / (await this.wholeFrames());
    const [x, y] = [flag.x + Math.min(8, flag.width / 2), flag.y + flag.height / 2];
    await this.at.mouse.move(x, y);
    for (const key of how.held ?? []) await this.at.keyboard.down(key);
    await this.at.mouse.down();
    await this.at.mouse.move(x + 5 * Math.sign(by), y);
    await this.at.mouse.move(x + by, y, { steps: 8 });
    await this.rest(500);
    if (how.escape) await this.at.keyboard.press("Escape");
    await this.at.mouse.up();
    for (const key of how.held ?? []) await this.at.keyboard.up(key);
    await this.rest(600);
  }
  async pullMark(point: number, [right, down]: Way) {
    const mark = this.at.locator("[data-panel=view] [data-point]").nth(point - 1);
    const box = await this.boxOf(mark.locator("rect, circle").last());
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const { mouse } = this.at;
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + right, y + down, { steps: 10 });
    await mouse.up();
    await this.rest();
  }
  async comeTo() {
    await this.at.goto("");
    await this.isReady();
  }

  async command(name: string, args: unknown = {}) {
    const panel = this.at.locator("[data-panel=all]");
    const show = panel.locator('[data-do="all.show"]');
    if ((await show.getAttribute("aria-expanded")) !== "true") await show.click();
    const list = panel.locator("select").first();
    // Choosing another one first empties the last answer.
    await list.selectOption("all.show");
    await list.selectOption(name);
    await panel.locator("textarea").fill(JSON.stringify(args));
    await panel.locator('[data-do="all.do"]').click();
    const answer = panel.getByRole("status").last();
    await expect(answer).not.toBeEmpty();
    const text = await answer.innerText();
    try {
      return JSON.parse(text);
    } catch {
      return text;
    }
  }
  async second(part: Part): Promise<Second> {
    const fold = this.at.locator("summary").filter({ hasText: "Second window" });
    const name = { picture: "Picture", timeline: "Timeline", library: "Library" }[part];
    const button = this.at.locator('button[data-do="window.second"]').filter({ hasText: name });
    if (!(await button.isVisible())) await fold.click();
    const [there] = await Promise.all([this.at.context().waitForEvent("page"), button.click()]);
    const find = {
      picture: "canvas",
      timeline: "[data-panel=timeline]",
      library: "[data-panel=library]",
    };
    await there.locator(find[part]).first().waitFor();
    await there.waitForTimeout(500);
    const pressThere = async (label: string) => {
      await there.getByRole("button", { name: label, exact: true }).first().click();
      await there.waitForTimeout(600);
    };
    return {
      has: (which) => there.locator(find[which]).first().isVisible(),
      goToFrame: async (frame) => {
        const field = there
          .getByLabel("Frame", { exact: true })
          .and(there.locator("input"))
          .first();
        await field.click();
        await field.press("Control+a");
        await there.keyboard.type(String(frame));
        await there.keyboard.press("Enter");
        await there.waitForTimeout(500);
      },
      addShot: () => pressThere("+ Shot"),
      undo: async () => {
        await there.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
        await there.keyboard.press("Control+z");
        await there.waitForTimeout(600);
      },
      press: pressThere,
      isOpen: async () => {
        await this.rest(1000);
        return !there.isClosed();
      },
      close: async () => {
        await there.close();
        await this.rest(1200);
      },
    };
  }

  // Hands
  private on = (name: string) => this.at.getByRole("button", { name, exact: true }).first();
  private rest = (ms = 400) => this.at.waitForTimeout(ms);
  private async pressHere(what: Locator) {
    await what.first().click();
    await this.rest();
  }
  private letGo = () =>
    this.at.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  /** As a person does it: press into the field, choose all of it, type, and Enter. */
  private async write(field: Locator, text: string, isLong = false) {
    // A color is chosen in a window of the system, where no test can press anything.
    if ((await field.getAttribute("type")) === "color") {
      await field.fill(text);
      return this.rest();
    }
    await field.click();
    await this.at.keyboard.press("Control+a");
    if (text === "") await this.at.keyboard.press("Delete");
    else await this.at.keyboard.type(text);
    if (isLong) await this.letGo();
    else await this.at.keyboard.press("Enter");
    await this.rest();
  }
  private async boxOf(what: Locator) {
    const box = await what.boundingBox();
    if (!box) throw new Error("it is not on the page");
    return box;
  }
  private async move(what: Locator, right: number, from: number) {
    await what.scrollIntoViewIfNeeded();
    const box = await this.boxOf(what);
    const { mouse } = this.at;
    const [x, y] = [box.x + box.width * from, box.y + box.height / 2];
    await mouse.move(x, y);
    await mouse.down();
    await mouse.move(x + right, y, { steps: 10 });
    await this.rest(100);
    await mouse.up();
    await this.rest();
  }
  private async choosing(button: Locator, give: (files: FileChooser) => Promise<void>) {
    const [files] = await Promise.all([this.at.waitForEvent("filechooser"), button.click()]);
    await give(files);
  }
  private async isReady() {
    await this.rest(1000);
    await this.at.waitForFunction(
      () => document.querySelector("main")?.dataset.state === "ready",
      null,
      { timeout: 60_000 },
    );
    await this.rest(1000);
  }
}
