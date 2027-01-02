import type { Locator, Page } from "@playwright/test";

/** Something that the page moved while a value was taken: what it is, and where its middle was. */
export type Moved = { name: string; x: number; y: number; by: number };
type Noted = { one: Element; name: string; x: number; y: number };
type Mine = { noted: Noted[]; arrived: Element[]; stopCounting?: () => void };

/** What can lose a press. A list opens as soon as the mouse goes down, so it cannot. */
const KINDS = {
  button: "button",
  box: "input[type=checkbox]",
  row: "[role=treeitem]",
} as const;
export type Kind = keyof typeof KINDS;

/** Values that are typed without Enter, and presses that come right after. */
export class TodayHeld {
  constructor(private readonly page: Page) {}

  private values = () => this.page.locator("[data-panel=values]");
  field = (name: string) => this.values().getByLabel(name, { exact: true }).first();
  box = (name: string) => this.values().getByRole("checkbox", { name, exact: true }).first();
  row = (name: string) =>
    this.page
      .getByRole("tree", { name: "In this scene" })
      .getByRole("treeitem", { name, exact: true })
      .first();
  button = (name: string) => this.page.getByRole("button", { name, exact: true }).first();

  /** How many steps there are that are not taken back. */
  private steps = () =>
    this.page
      .locator('[data-panel=scene] [data-do="history.goTo"]')
      .evaluateAll((all) => all.filter((one) => getComputedStyle(one).opacity === "1").length);
  private isRefused = async () => (await this.page.getByRole("alert").count()) > 0;

  /** Types over what is there, and leaves the field active. */
  async typeInto(field: Locator, text: string) {
    await field.evaluate((one) => {
      for (let at = one.closest("details"); at; at = at.parentElement?.closest("details") ?? null)
        at.open = true;
      one.scrollIntoView({ block: "center" });
      (one as HTMLElement).focus({ preventScroll: true });
    });
    await this.page.keyboard.press("Control+a");
    await this.page.keyboard.type(text);
  }
  /**
   * Holds the mouse until the thing has moved, at most a second, and lets go of it where it went
   * down. `tremble` is how many points a hand moves meanwhile.
   */
  async hold(what: Locator, tremble = 0) {
    const was = await what.boundingBox();
    if (!was) throw new Error("it is not on the page");
    const [x, y] = [was.x + Math.min(was.width / 2, 60), was.y + was.height / 2];
    await this.page.mouse.move(x, y);
    await this.page.mouse.down();
    for (let i = 0; i < 20; i++) {
      await this.page.waitForTimeout(50);
      const is = await what.boundingBox();
      if (!is || Math.abs(is.y - was.y) > was.height / 2) break;
    }
    if (tremble) await this.page.mouse.move(x + tremble, y);
    await this.page.mouse.up();
    await this.page.waitForTimeout(700);
  }

  /** Every field of what is chosen that can be typed into, each by a name of its own. */
  fields = () =>
    this.values().evaluate((panel) => {
      const count = new Map<string, number>();
      for (const fold of panel.querySelectorAll("details")) fold.open = true;
      const all = [...panel.querySelectorAll<HTMLInputElement>("input")].filter(
        (one) => /^(text|number)$/.test(one.type) && !one.disabled && !one.readOnly,
      );
      return all.flatMap((one) => {
        if (!one.checkVisibility()) return [];
        const words = one.getAttribute("aria-label") ?? one.labels?.[0]?.textContent ?? "";
        const label = words.trim().replace(/\s+/g, " ").slice(0, 40);
        count.set(label, (count.get(label) ?? 0) + 1);
        const name = `${label}${(count.get(label) ?? 1) > 1 ? ` ${count.get(label)}` : ""}`;
        one.dataset.held = name;
        return [name];
      });
    });
  named = (name: string) =>
    this.values()
      .locator(`[data-held=${JSON.stringify(name)}]`)
      .first();

  /** Remembers where everything is that can be pressed and is not covered. */
  private note = () =>
    this.page.evaluate((kinds) => {
      const me = window as unknown as Mine;
      me.noted = [...document.querySelectorAll(Object.values(kinds).join())].flatMap((one) => {
        const at = one.getBoundingClientRect();
        const [x, y] = [at.x + at.width / 2, at.y + at.height / 2];
        const there = document.elementFromPoint(x, y);
        // What is listed in the history moves with each step, because that is a new line in it.
        if (!there || !one.contains(there) || one.matches(":disabled, [data-do='history.goTo']"))
          return [];
        const label = one.getAttribute("aria-label") || one.textContent || "";
        return [{ one, x, y, name: label.trim().replace(/\s+/g, " ").slice(0, 40) }];
      });
    }, KINDS);
  /** What is not below the mouse any more, and how far away it is. The farthest comes first. */
  private moved = (kind: Kind) =>
    this.page.evaluate((selector) => {
      const all = (window as unknown as Mine).noted.flatMap(({ one, name, x, y }) => {
        const there = document.elementFromPoint(x, y);
        if (!one.matches(selector) || !one.isConnected || (there && one.contains(there))) return [];
        const at = one.getBoundingClientRect();
        const by = Math.hypot(at.x + at.width / 2 - x, at.y + at.height / 2 - y);
        return by > at.height / 2 ? [{ name, x, y, by: Math.round(by) }] : [];
      });
      return all.sort((a, b) => b.by - a.by);
    }, KINDS[kind]);

  /** What the page moves when this value is taken. Nothing is chosen or changed after that. */
  async moves(name: string, value: string, kind: Kind): Promise<Moved[]> {
    const [was, before] = [await this.named(name).inputValue(), await this.steps()];
    await this.typeInto(this.named(name), value);
    await this.page.waitForTimeout(200);
    await this.note();
    await this.named(name).evaluate((one) => (one as HTMLElement).blur());
    await this.page.waitForTimeout(400);
    const all = await this.moved(kind);
    await this.takeBack(name, was, before);
    return all;
  }
  private async takeBack(name: string, was: string, before: number) {
    if (await this.isRefused()) {
      await this.typeInto(this.named(name), was);
      await this.page.keyboard.press("Enter");
      await this.page.waitForTimeout(300);
    }
    for (let i = 0; i < 6 && (await this.steps()) > before; i++) {
      await this.button("Undo").click();
      await this.page.waitForTimeout(250);
    }
    await this.fields();
  }

  /** Counts from now on which presses arrive, and lets none of them do anything. */
  private count = () =>
    this.page.evaluate(() => {
      const me = window as unknown as Mine;
      me.arrived = [];
      const note = (event: Event) => {
        me.arrived.push(event.target as Element);
        event.stopImmediatePropagation();
        event.preventDefault();
      };
      window.addEventListener("click", note, true);
      me.stopCounting = () => window.removeEventListener("click", note, true);
    });
  private stopCounting = () =>
    this.page.evaluate(() => (window as unknown as Mine).stopCounting?.());

  /** Whether a press of it arrives when that value was typed just before. */
  async arrives(name: string, value: string, { name: what, x, y }: Moved) {
    const [was, before] = [await this.named(name).inputValue(), await this.steps()];
    await this.typeInto(this.named(name), value);
    await this.page.waitForTimeout(200);
    await this.note();
    await this.count();
    await this.page.mouse.move(x, y);
    await this.page.mouse.down();
    await this.page.waitForTimeout(400);
    await this.page.mouse.up();
    await this.page.waitForTimeout(100);
    const is = await this.page.evaluate(
      ([what, x, y]) => {
        const me = window as unknown as Mine;
        const its = me.noted.find(
          (one) => one.name === what && Math.hypot(one.x - x, one.y - y) < 2,
        );
        return its ? me.arrived.some((one) => its.one.contains(one)) : undefined;
      },
      [what, x, y] as const,
    );
    await this.stopCounting();
    await this.takeBack(name, was, before);
    return is;
  }

  /** Presses each button that was not pressed yet, and says for which the press arrives twice. */
  async pressedTwice(done: Set<string>) {
    const twice: string[] = [];
    const all = await this.page.locator("button:visible:enabled").elementHandles();
    await this.count();
    for (const one of all) {
      // Some are only there as long as the mouse is over something.
      if (!(await one.isVisible())) continue;
      const name = await one.evaluate((node) => {
        const is = node as HTMLElement;
        const where = is.closest<HTMLElement>("[data-panel]")?.dataset.panel ?? "page";
        const label = is.getAttribute("aria-label") || is.textContent || "";
        const does = is.dataset.do ?? "";
        return `${where}: ${label.trim().replace(/\s+/g, " ").slice(0, 40)} (${does})`;
      });
      if (done.has(name)) continue;
      done.add(name);
      await one.scrollIntoViewIfNeeded({ timeout: 1000 }).catch(() => {});
      const at = await one.boundingBox();
      if (!at) continue;
      await this.page.evaluate(() => {
        (window as unknown as Mine).arrived = [];
      });
      await this.page.mouse.click(at.x + at.width / 2, at.y + at.height / 2, { delay: 20 });
      await this.page.waitForTimeout(30);
      const count = await one.evaluate((is) => {
        const { arrived } = window as unknown as Mine;
        return arrived.some((x) => is.contains(x)) ? arrived.length : 0;
      });
      if (count > 1) twice.push(name);
    }
    await this.stopCounting();
    return twice;
  }
}
