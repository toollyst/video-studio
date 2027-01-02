import type { Page } from "@playwright/test";

export type Drop = "before" | "after" | "shorter";
const DROPS: Record<Drop, [key: string, code: string]> = {
  before: ["Alt+[", "BracketLeft"],
  after: ["Alt+]", "BracketRight"],
  shorter: ["Alt+\\", "Backslash"],
};

/** What a shot shows, where it stands, and what is dropped of it: with the mouse and the keys. */
export class TodaySlip {
  constructor(private readonly page: Page) {}

  rest = (ms: number) => this.page.waitForTimeout(ms);
  private blocks = () => this.page.locator("main .blocks > [data-shot]");
  /** What is said of the hand that pulls, or nothing. */
  saysOfHand = async () =>
    (await this.page.locator(".strip [data-trims]").allInnerTexts()).join().trim();
  private async boxOf(shot: number) {
    const box = await this.blocks()
      .nth(shot - 1)
      .boundingBox();
    if (!box) throw new Error(`there is no shot ${shot}`);
    return box;
  }
  /** How wide one frame is in the strip. */
  private async wide(frames: number) {
    const box = await this.page.locator("main .blocks").boundingBox();
    return (box?.width ?? 0) / frames;
  }
  /** Takes a shot in its middle, pulls it so many frames to the right, and says what is said. */
  async take(shot: number, by: number, film: number) {
    const box = await this.boxOf(shot);
    const [x, y] = [box.x + box.width / 2, box.y + box.height - 8];
    const far = by * (await this.wide(film));
    await this.page.mouse.move(x, y);
    await this.page.mouse.down();
    // A hand trembles, and counts only when it goes farther than that.
    await this.page.mouse.move(x + Math.sign(by) * 8, y);
    await this.page.mouse.move(x + far / 2, y, { steps: 3 });
    await this.page.mouse.move(x + far, y, { steps: 3 });
    await this.rest(400);
    return this.saysOfHand();
  }
  /** Back to the middle of that shot, where it was taken. */
  async pullBack(shot: number) {
    const box = await this.boxOf(shot);
    await this.page.mouse.move(box.x + box.width / 2, box.y + box.height - 8, { steps: 3 });
    await this.rest(300);
  }
  letGo = async () => {
    await this.page.mouse.up();
    await this.rest(500);
  };
  /** Pulls and lets go. With Alt it is where the shot stands, or else what it shows. */
  async pull(what: "shows" | "stands", shot: number, by: number, film: number) {
    if (what === "stands") await this.page.keyboard.down("Alt");
    const says = await this.take(shot, by, film);
    await this.letGo();
    if (what === "stands") await this.page.keyboard.up("Alt");
    return says;
  }
  alt = (down: boolean) => this.page.keyboard[down ? "down" : "up"]("Alt");

  private free = () =>
    this.page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  /** What comes before or after the frame on screen, with the key. */
  async drop(what: Drop, ms = 500) {
    await this.free();
    await this.page.keyboard.press(DROPS[what][0]);
    await this.rest(ms);
  }
  /** Keys one after another, each as soon as somebody can press it. */
  async quick(...keys: string[]) {
    await this.free();
    for (const key of keys) {
      await this.page.keyboard.press(key);
      await this.rest(60);
    }
    await this.rest(1200);
  }
  /** The same key where Alt makes another letter of it, and on a keyboard of another language. */
  async dropForeign(what: Drop, key: string) {
    await this.free();
    await this.press({ key, code: DROPS[what][1], altKey: true });
  }
  pressDrop = async (what: "before" | "after") => {
    await this.page.getByRole("button", { name: `Drop ${what}`, exact: true }).click();
    await this.rest(500);
  };
  /** Presses at once again, as a worn mouse does. */
  async pressDropTwiceAtOnce(what: "before" | "after") {
    await this.page.getByRole("button", { name: `Drop ${what}`, exact: true }).dblclick();
    await this.rest(1200);
  }
  /** The chosen cut comes to the frame on screen. */
  async cutComes(key?: string) {
    await this.free();
    if (key) await this.press({ key, code: "KeyX", shiftKey: true });
    else await this.page.keyboard.press("Shift+X");
    await this.rest(500);
  }
  private async press(how: object) {
    await this.page.evaluate((how) => {
      for (const type of ["keydown", "keyup"])
        (document.activeElement ?? document.body).dispatchEvent(
          new KeyboardEvent(type, { ...how, bubbles: true, cancelable: true }),
        );
    }, how);
    await this.rest(500);
  }
  /** Drops in the same moment in which it reads which frame is on screen, while the film plays. */
  async dropNow(what: Drop) {
    const at = await this.page.evaluate((code) => {
      const at = Number(document.querySelector<HTMLInputElement>('[aria-label="Frame"]')?.value);
      const how = { code, key: "", altKey: true, bubbles: true, cancelable: true };
      document.body.dispatchEvent(new KeyboardEvent("keydown", how));
      return at;
    }, DROPS[what][1]);
    await this.rest(600);
    return at;
  }
}
