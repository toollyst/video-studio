import type { Locator, Page } from "@playwright/test";
import type { File } from "./bc-editor.ts";

/** Where the page lets somebody choose a file that is kept with the project. */
export type Place = "a thing" | "the sky" | "a sound";

/** Gives the page files of every kind, also those that it does not ask for. */
export class TodayClips {
  constructor(private readonly page: Page) {}

  private sky = () => this.page.locator("[data-sky]").first();
  /** What lets somebody choose a file there. The room has to be open, and the thing chosen. */
  private async chooser(place: Place, press: () => Promise<unknown>) {
    const [files] = await Promise.all([
      this.page.waitForEvent("filechooser", { timeout: 15_000 }).catch(() => {
        throw new Error(`nothing asks for a file: ${place}`);
      }),
      press(),
    ]);
    return files;
  }
  private press(place: Place): Promise<unknown> {
    const click = (button: Locator) => button.first().click();
    if (place === "a thing")
      return click(this.page.getByRole("button", { name: /^Picture for base_color/ }));
    if (place === "a sound")
      return click(
        this.page.locator("[data-panel=sounds]").getByRole("button", { name: "Add a sound file" }),
      );
    return this.sky().locator("select").first().selectOption("photo");
  }
  /** Chooses this file there, and waits until the page has read it. */
  async give(place: Place, { name, bytes }: File, mimeType = "video/mp4") {
    const files = await this.chooser(place, () => this.press(place));
    await files.setFiles({ name, mimeType, buffer: bytes });
    await this.page.waitForTimeout(2500);
  }
}
