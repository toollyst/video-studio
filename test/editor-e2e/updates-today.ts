import type { Page } from "@playwright/test";
import { TodayA } from "./a-today.ts";
import type { Opening, UpdatesEditor } from "./updates-editor.ts";

const TOP = "[data-panel=top] [role=status]";

export class TodayUpdates extends TodayA implements UpdatesEditor {
  constructor(private readonly here: Page) {
    super(here);
  }

  // Within the page, because a mouse from outside is too late for what these tests are about.
  async pressAtOnce(buttons: string[]) {
    await this.here.evaluate(async (buttons) => {
      for (const name of buttons) {
        const is = [...document.querySelectorAll("button")].find(
          (button) => button.textContent?.trim() === name,
        );
        if (!is) throw new Error(`no button ${name}`);
        is.click();
        await new Promise((yes) => setTimeout(yes, 30));
      }
    }, buttons);
  }
  watchOpening(button: string, after: number): Promise<Opening> {
    return this.here.evaluate(
      async ({ button, after, TOP }) => {
        const top = () => document.querySelector(TOP)?.textContent ?? "";
        const was = top();
        const isThere = () =>
          [...document.querySelectorAll("h2")].some(
            ({ textContent }) => textContent === "No scene here",
          );
        const all: { top: string; noScene: boolean }[] = [];
        [...document.querySelectorAll("button")]
          .find(({ textContent }) => textContent?.trim() === button)
          ?.click();
        const begin = performance.now();
        let there = 0;
        while (performance.now() - begin < 60_000) {
          // A machine without a graphics card draws only a few pictures in a second.
          await new Promise((yes) => setTimeout(yes, 20));
          const now = top();
          all.push({ top: now, noScene: isThere() });
          if (!there && now !== was && !now.startsWith("Opening")) there = performance.now();
          if (there && performance.now() - there > after) return all;
        }
        throw new Error("no other project came");
      },
      { button, after, TOP },
    );
  }
  shotCount = () => this.here.locator('[data-panel=timeline] button[data-do="view.frame"]').count();
  async wheelHere(steps: number) {
    // Away from the hand is nearer.
    for (let i = 0; i < Math.abs(steps); i++) {
      await this.here.mouse.wheel(0, Math.sign(steps) * -120);
      await this.here.waitForTimeout(25);
    }
  }
  async fileQualities() {
    const list = this.here.locator(".export select").last();
    if (!(await list.isVisible())) await this.press("Export");
    return {
      all: await list.locator("option").allInnerTexts(),
      chosen: (await list.locator("option:checked").innerText()).trim(),
    };
  }
}
