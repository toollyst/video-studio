import type { Page } from "@playwright/test";

/** "Ways of calculating", inside the project. */
export class TodayWays {
  constructor(private readonly page: Page) {}

  private row = (what: string) =>
    this.page.getByRole("table", { name: "Ways of calculating" }).getByRole("row", { name: what });
  private list = () => this.page.locator("ul[aria-label^='What changes with']");

  /** What it says about one thing that is calculated. */
  says = async (what: string) => (await this.row(what).innerText()).replace(/\s+/g, " ").trim();
  lookAtEveryShot = (what: string) =>
    this.row(what)
      .getByRole("button", { name: /^Look at every shot/ })
      .click();
  /** How many were looked at, and how many of them change. */
  count = async () =>
    (await this.list().locator("xpath=preceding-sibling::output[1]").textContent()) ?? "";
  /** The shots that are listed, and how different each is. */
  async listed() {
    const all = await this.list().locator(":scope > li").allInnerTexts();
    return all.map((text) => {
      const [, number, percent] =
        /^(\S+)\s+([\d.]+) %/.exec(text.replace(/\s+/g, " ").trim()) ?? [];
      return { number, percent: Number(percent) };
    });
  }
  /** Both pictures of the first one in the list, as they are drawn. */
  async pictures() {
    const both = this.list().locator("figure").locator("img, canvas");
    await both.nth(1).waitFor();
    return Promise.all([0, 1].map((n) => both.nth(n).screenshot()));
  }
  asTheProject = () => this.list().getByRole("button", { name: "As the project" }).first().click();
  /** Why nothing can be changed, or nothing. */
  whyReadOnly = async () => {
    const note = this.page.getByRole("note").filter({ hasText: "Read only" });
    return (await note.count()) ? ((await note.first().textContent()) ?? "") : "";
  };
}
