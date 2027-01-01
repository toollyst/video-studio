import type { Page } from "@playwright/test";

/** Something on the page that can be pressed, typed into or chosen from. */
export type Control = {
  /** Where it is, what it does and what stands on it. Numbers in it do not count. */
  name: string;
  kind: "press" | "choose" | "write" | "slide" | "color" | "tick" | "unfold" | "file";
};
/** What a use of it can lead to outside of the page. */
export type Beside = { errors: string[]; outside: string[] };

const ALL =
  "button, select, input, textarea, summary, [role=button], [role=menuitem], [role=tab], a[href]";

/**
 * Finds whatever can be used on a page, without knowing any of it. So what is new is used too,
 * from the first day.
 */
export class Every {
  readonly beside: Beside = { errors: [], outside: [] };
  constructor(private readonly page: Page) {
    page.on("pageerror", ({ message }) => this.beside.errors.push(message));
    page.on(
      "console",
      (said) => said.type() === "error" && this.beside.errors.push(said.text().slice(0, 300)),
    );
    page.on("download", (file) => this.beside.outside.push(`saves ${file.suggestedFilename()}`));
    page.on("filechooser", () => this.beside.outside.push("asks for a file"));
    page.on("dialog", async (asks) => {
      // Not saved yet, and it is left all the same.
      if (asks.type() === "beforeunload") return asks.accept();
      this.beside.outside.push(`asks: ${asks.message()}`);
      await asks.dismiss();
    });
    page.context().on("page", async (other) => {
      this.beside.outside.push("opens a window");
      await other.close().catch(() => {});
    });
  }
  /** Before the page is opened: windows of the system cannot be used by a test. */
  async begin() {
    await this.names();
    await this.page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
    await this.page.exposeFunction("noteOutside", (what: string) => this.beside.outside.push(what));
    await this.page.addInitScript(() => {
      const note = (window as unknown as { noteOutside: (what: string) => void }).noteOutside;
      for (const name of ["showDirectoryPicker", "showOpenFilePicker", "showSaveFilePicker"])
        Object.defineProperty(window, name, {
          configurable: true,
          value: async () => {
            note(`asks with ${name}`);
            throw new DOMException("The user aborted a request.", "AbortError");
          },
        });
    });
  }

  /** What can be used now. What is switched off is left out, because it says so itself. */
  controls(): Promise<Control[]> {
    return this.page.evaluate((all) => {
      const found = new Map<string, Control["kind"]>();
      for (const one of document.querySelectorAll<HTMLElement>(all)) {
        const name = (window as unknown as Named).nameOfControl(one);
        if (name && !found.has(name)) found.set(name, (window as unknown as Named).kindOf(one));
      }
      return [...found].map(([name, kind]) => ({ name, kind }));
    }, ALL);
  }

  /** Gives every control the same name as before, also after the page was drawn anew. */
  private async names() {
    await this.page.addInitScript(() => {
      const me = window as unknown as Named;
      me.nameOfControl = (one) => {
        if (!one.checkVisibility({ visibilityProperty: true }) || one.matches(":disabled"))
          return "";
        if (one.getAttribute("aria-disabled") === "true") return "";
        const label =
          one.getAttribute("aria-label") ||
          (one as HTMLInputElement).labels?.[0]?.textContent ||
          (one.matches("select, input, textarea") ? one.getAttribute("title") : one.textContent) ||
          one.getAttribute("title") ||
          "";
        const where = one.closest<HTMLElement>("[data-panel]")?.dataset.panel ?? "page";
        const does = one.closest<HTMLElement>("[data-do]")?.dataset.do ?? "";
        const words = label.replace(/\s+/g, " ").replace(/\d+/g, "0").trim().slice(0, 50);
        return `${where}: ${words} (${[one.tagName.toLowerCase(), does].filter(Boolean).join(" ")})`;
      };
      me.kindOf = (one) => {
        const is = (what: string) => one.matches(what);
        if (is("select")) return "choose";
        if (is("summary")) return "unfold";
        if (is("[type=file]")) return "file";
        if (is("[type=checkbox], [type=radio]")) return "tick";
        if (is("[type=range]")) return "slide";
        if (is("[type=color]")) return "color";
        if (is("input:not([type=button], [type=submit]), textarea")) return "write";
        return "press";
      };
    });
  }

  /** Uses it as a person does. Says what was done, or nothing when it is not there any more. */
  async use({ name, kind }: Control): Promise<string> {
    const at = await this.page.evaluate(
      ([all, wanted]) => {
        const every = [...document.querySelectorAll<HTMLElement>(all)];
        return every.findIndex((one) => (window as unknown as Named).nameOfControl(one) === wanted);
      },
      [ALL, name] as const,
    );
    if (at < 0) return "";
    const one = this.page.locator(ALL).nth(at);
    const quick = { timeout: 4000 };
    if (kind === "file") return "";
    if (kind === "choose") {
      const other = await one.evaluate((list) => {
        const { options, selectedIndex } = list as HTMLSelectElement;
        return [...options].findIndex((x, i) => i !== selectedIndex && !x.disabled && x.value);
      });
      if (other < 0) return "";
      await one.selectOption({ index: other }, quick);
      return `chose ${await one.evaluate((list) => (list as HTMLSelectElement).value).catch(() => "")}`;
    }
    if (kind === "color") {
      const is = (await one.inputValue()) === "#336699" ? "#996633" : "#336699";
      await one.fill(is, quick);
      return `chose ${is}`;
    }
    if (kind === "slide") {
      await one.focus(quick);
      const end = await one.evaluate((x) => {
        const { value, max } = x as HTMLInputElement;
        return Number(value) >= Number(max || 100);
      });
      await this.page.keyboard.press(end ? "ArrowLeft" : "ArrowRight");
      return end ? "one less" : "one more";
    }
    if (kind === "write") {
      const was = await one.inputValue();
      const number = /^(-?)(\d+)(.*)$/.exec(was);
      const is = number ? `${number[1]}${Number(number[2]) + 1}${number[3]}` : `${was}1`;
      await one.click(quick);
      await one.fill(is, quick);
      await one.press("Enter");
      return `wrote ${is} over ${was || "nothing"}`;
    }
    await one.scrollIntoViewIfNeeded(quick);
    await one.click(quick);
    return "pressed";
  }

  /** What is drawn in the large picture, for what changes nothing that can be read. */
  async drawn() {
    const clip = await this.page.evaluate(() => {
      const size = (one: Element) => one.clientWidth * one.clientHeight;
      const all = [...document.querySelectorAll("canvas")].toSorted((a, b) => size(b) - size(a));
      const box = all[0]?.getBoundingClientRect();
      return box?.width && box.height
        ? { x: box.x, y: box.y, width: box.width, height: box.height }
        : undefined;
    });
    if (!clip) return "";
    return (await this.page.screenshot({ clip, timeout: 15_000 })).toString("base64");
  }

  /** All that can be read on the page. The same text is the same page. */
  async reads(): Promise<string> {
    return this.page.evaluate(() => {
      const say = (one: Element): string => {
        if (one.matches("script, style, canvas")) return "";
        const field = one as HTMLInputElement;
        const is = one.matches("input, select, textarea") ? `=${field.value}${field.checked}` : "";
        const about = [...one.attributes]
          .filter(({ name }) => !["id", "style"].includes(name))
          .map(({ name, value }) => `${name}=${value}`)
          .join(" ");
        const style = (one as HTMLElement).style?.cssText ?? "";
        const inside = [...one.childNodes].map((x) =>
          x instanceof Element ? say(x) : (x.textContent ?? ""),
        );
        return `<${one.tagName}${is} ${about} ${style}>${inside.join("")}`;
      };
      return say(document.body);
    });
  }
}
type Named = {
  nameOfControl: (one: HTMLElement) => string;
  kindOf: (one: HTMLElement) => Control["kind"];
};
