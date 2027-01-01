import type { Page } from "@playwright/test";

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
  nameInList = async () =>
    ((await this.inList().first().textContent()) ?? "").replace("(prop)", "").trim();
  nameInField = () => this.name().inputValue();
}
