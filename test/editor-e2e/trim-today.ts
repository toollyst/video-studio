import type { Page } from "@playwright/test";

export type Side = "end" | "beginning" | "both";
const SIDES: Record<Side, [key: string, place: string]> = {
  end: ["[", "front"],
  beginning: ["]", "back"],
  both: ["\\", "both"],
};

/** Trimming with the keys: where one shot ends and the next one begins. */
export class TodayTrim {
  constructor(private readonly page: Page) {}

  private all = () => this.page.locator("[data-trimming]");
  private button = (name: string, text: string) =>
    this.all().locator(`[data-do="${name}"]`).getByText(text, { exact: true });
  rest = (ms: number) => this.page.waitForTimeout(ms);

  /** Keys as they are written on a keyboard, one after another, with nothing else active. */
  async keys(...all: string[]) {
    await this.free();
    for (const key of all) {
      await this.page.keyboard.press(key);
      await this.rest(120);
    }
  }
  /** As fast as they can come. */
  async quick(...all: string[]) {
    await this.free();
    for (const key of all) await this.page.keyboard.press(key);
    await this.rest(300);
  }
  /** Keeps a key down until it has repeated so many times. */
  async hold(key: string, times: number) {
    await this.free();
    for (let i = 0; i <= times; i++) {
      await this.page.keyboard.down(key);
      await this.rest(25);
    }
    await this.page.keyboard.up(key);
  }
  private free = () =>
    this.page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  /** A key of another keyboard: what it writes, and where it is. */
  async foreign(key: string, code: string, shift = false) {
    await this.free();
    await this.page.evaluate(
      ([key, code, shiftKey]) => {
        for (const type of ["keydown", "keyup"])
          (document.activeElement ?? document.body).dispatchEvent(
            new KeyboardEvent(type, { key, code, shiftKey, bubbles: true, cancelable: true }),
          );
      },
      [key, code, shift] as const,
    );
    await this.rest(200);
  }

  isOn = async () => (await this.all().count()) > 0;
  /** Begins, or is done. */
  async start() {
    await this.keys("t");
    await this.rest(400);
  }
  /** At which place it trims, from 1, and how many there are. */
  async cut() {
    const text = (await this.all().innerText()).replace(/\s+/g, " ");
    const [, at, of] = /Cut (\d+) of (\d+)/.exec(text) ?? [];
    return [Number(at), Number(of)];
  }
  /** Goes there by its number, with the arrows. */
  async goTo(cut: number) {
    const [at = 0] = await this.cut();
    await this.keys(...Array(Math.abs(cut - at)).fill(cut > at ? "ArrowDown" : "ArrowUp"));
  }
  take = (side: Side) => this.keys(SIDES[side][0]);
  async side(): Promise<Side> {
    const on = this.all().locator('[data-do="trim.side"][aria-pressed=true]');
    const text = (await on.innerText()).trim();
    return text === "Both" ? "both" : text.startsWith("End") ? "end" : "beginning";
  }
  /** Presses as often as it takes, ten at once where that is fewer. */
  async by(frames: number) {
    const [one, ten] = frames > 0 ? [".", "Shift+Period"] : [",", "Shift+Comma"];
    const count = Math.abs(frames);
    await this.keys(...Array(Math.floor(count / 10)).fill(ten), ...Array(count % 10).fill(one));
  }
  /** Until what was pressed is a step of its own. */
  settles = () => this.rest(1500);
  /** What it says became of it. */
  says = async () => ((await this.all().locator("output").last().textContent()) ?? "").trim();
  /** Types how much, as it is written with its sign, and says what the field shows then. */
  async type(text: string) {
    await this.keys(text.slice(0, 1));
    await this.page.keyboard.type(text.slice(1));
    await this.page.keyboard.press("Enter");
    await this.rest(500);
  }
  /** Esc while it is typed. */
  giveUp = async () => {
    await this.page.keyboard.press("Escape");
    await this.rest(200);
  };
  isTyping = () =>
    this.page.evaluate(() => document.activeElement?.closest("[data-trimming]") !== null);
  /** The film plays on beyond the cut, or back, and the cut goes along. */
  plays = async (way: "on" | "back", ms: number) => {
    await this.keys(way === "on" ? "l" : "j");
    await this.rest(ms);
  };
  stops = async () => {
    await this.keys("k");
    await this.rest(400);
  };
  around = async () => {
    await this.keys("/");
    await this.rest(500);
  };
  escape = () => this.keys("Escape");
  /** Out of it, whatever it did. */
  async end() {
    for (let i = 0; i < 4 && (await this.isOn()); i++) await this.escape();
  }

  // The same with the mouse
  pressStart = () =>
    this.page.getByRole("button", { name: "Trim with the keys", exact: true }).click();
  pressDone = () => this.button("trim.start", "Done").click();
  pressCut = (way: "before" | "after") =>
    this.all()
      .getByRole("button", { name: `Cut ${way}`, exact: true })
      .click();
  pressBy = (text: string) => this.button("trim.by", text).click();
  pressSide = (text: string) => this.button("trim.side", text).click();
  pressAround = () => this.button("trim.around", "Play around it").click();
  /** The place between two shots in the strip, from 1. */
  pressJoint = (at: number) =>
    this.page
      .locator("[data-joint]")
      .nth(at - 1)
      .click();
  pressShot = (at: number) =>
    this.page
      .locator("main .blocks > [data-shot]")
      .nth(at - 1)
      .click();
  /** What a shot in the strip says of its length, in frames. */
  async lengths() {
    const all = await this.page.locator("main .blocks > [data-shot]").allInnerTexts();
    return all.map((text) => Number(/(\d+) f\b/.exec(text)?.[1]));
  }
}
