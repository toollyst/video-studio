import type { Page } from "@playwright/test";

/** "More or less time", at the top of the timeline. */
export class TodayTime {
  constructor(private readonly page: Page) {}

  private all = () => this.page.locator("[data-gap]");
  private addButton = () => this.all().getByRole("button", { name: "Add time here", exact: true });
  private outButton = () => this.all().getByRole("button", { name: /^Take the part/ });
  private field = () => this.all().getByLabel("Seconds", { exact: true });
  /** As long as the page needs to ask what would happen, and to show it. */
  private rest = (ms = 700) => this.page.waitForTimeout(ms);

  async open() {
    const is = await this.all().evaluate((at) => (at as HTMLDetailsElement).open);
    if (!is) await this.all().locator("summary").click();
    await this.rest();
  }
  /** Types how many seconds it adds, and says what stands there then. */
  async seconds(text: string) {
    await this.open();
    await this.field().fill(text);
    await this.field().press("Enter");
    await this.rest();
    return this.field().inputValue();
  }
  private words = async (nth: number) => {
    await this.open();
    return ((await this.all().locator("output").nth(nth).textContent()) ?? "").trim();
  };
  /** What it says before it is done. */
  saysOfAdding = () => this.words(0);
  saysOfTakingOut = () => this.words(1);
  async add() {
    await this.open();
    await this.addButton().click();
    await this.rest();
  }
  /** The words on the button that takes the part out, or nothing when it is off. */
  async canTakeOut() {
    await this.open();
    const button = this.outButton();
    return (await button.isEnabled()) ? ((await button.textContent()) ?? "").trim() : "";
  }
  /** Why it is off, as it says under the mouse. */
  whyNot = async () => (await this.outButton().getAttribute("title")) ?? "";
  async takeOut() {
    await this.open();
    await this.outButton().click();
    await this.rest();
  }
  /** Presses at once again, as a worn mouse does. */
  async takeOutTwiceAtOnce() {
    await this.open();
    await this.outButton().dblclick();
    await this.rest(1500);
  }
  /** Which shots a change is for, when several are taken with a camera that changes. */
  private question = () => this.page.locator("[data-which-shots]");
  asks = async () =>
    (await this.question().count()) ? ((await this.question().textContent()) ?? "").trim() : "";
  async answer(is: "Only this shot" | "Change all of them" | "Leave it") {
    await this.question().getByRole("button", { name: is, exact: true }).click();
    await this.rest(900);
  }
}
