import type { Locator, Page } from "@playwright/test";

/** A hand that does one thing right after another, without looking whether the first is done. */
export class TodayAtOnce {
  constructor(private readonly page: Page) {}

  private time = () =>
    this.page.locator("[data-panel=timeline]").getByLabel("Timecode", { exact: true });
  private name = () => this.page.getByLabel("Name", { exact: true }).first();
  private inList = () =>
    this.page.getByRole("list", { name: "Entities" }).locator("[aria-pressed]").filter({
      hasText: "(prop)",
    });
  private async middle(what: ReturnType<TodayAtOnce["name"]>): Promise<[number, number]> {
    const box = await what.boundingBox();
    if (!box) throw new Error("it is not on the page");
    return [box.x + box.width / 2, box.y + box.height / 2];
  }

  /**
   * A hand holds a button for about 100 ms. What was typed is there sooner on a fast computer and
   * later on a slow one, so a test waits until the page did what it does.
   */
  private async untilItMoves(button: Locator, [, y]: [number, number]) {
    for (const end = Date.now() + 2000; Date.now() < end; ) {
      if (Math.abs((await this.middle(button))[1] - y) > 20) return;
      await this.page.waitForTimeout(20);
    }
  }

  /** Types a moment of the film, and turns the wheel over the picture at once. */
  async goAndLook(moment: string) {
    await this.time().fill(moment);
    await this.page.mouse.move(
      ...(await this.middle(this.page.locator("[data-panel=view] canvas").first())),
    );
    await this.page.keyboard.press("Enter");
    await this.page.mouse.wheel(0, -300);
  }
  /** Chooses the only prop in the list of all that there is, so that its name can be typed. */
  async chooseProp() {
    if ((await this.inList().first().getAttribute("aria-pressed")) !== "true")
      await this.inList().first().click();
    await this.name().waitFor();
  }
  /** Chooses a folder to save in, and types another name key by key without waiting for it. */
  async folderAndName(name: string) {
    const field = await this.middle(this.name());
    await this.page.mouse.click(
      ...(await this.middle(this.page.getByRole("button", { name: "Open a folder", exact: true }))),
    );
    await this.page.mouse.click(...field, { clickCount: 3 });
    await this.page.keyboard.type(name, { delay: 15 });
    await this.page.keyboard.press("Enter");
  }
  /** Two presses, the second as soon as the first one is over. */
  async twice(button: string) {
    const at = await this.middle(
      this.page
        .locator("[data-panel=timeline]")
        .getByRole("button", { name: button, exact: true })
        .first(),
    );
    for (let i = 0; i < 2; i++) await this.page.mouse.click(...at);
  }
  /** Types a number, and presses a button beside it: with Enter before that, or without. */
  async typeAndPress(field: string, text: string, button: string, enter: boolean) {
    const at = this.page.getByRole("button", { name: button, exact: true }).first();
    await this.page.getByLabel(field, { exact: true }).first().click();
    await this.page.keyboard.press("Control+a");
    // Nothing is scrolled between the last key and the press. In the middle, what is above the button
    // is seen, too: otherwise the browser scrolls by itself when that grows, and hides that it does.
    await at.evaluate((is) => is.scrollIntoView({ block: "center" }));
    const place = await this.middle(at);
    await this.page.keyboard.type(text);
    if (enter) {
      await this.page.keyboard.press("Enter");
      await at.click({ delay: 100 });
      return;
    }
    await this.page.mouse.move(...place);
    await this.page.mouse.down();
    await this.untilItMoves(at, place);
    await this.page.mouse.up();
  }
  nameInList = async () =>
    ((await this.inList().first().textContent()) ?? "").replace("(prop)", "").trim();
  nameInField = () => this.name().inputValue();
}
