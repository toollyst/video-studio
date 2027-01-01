import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { tone } from "./bc-files.ts";

/** Something on the page that can be pressed, typed into or chosen from. */
export type Control = {
  /** Where it is, what stands on it and what it does. Numbers in it do not count. */
  name: string;
  kind:
    | "press"
    | "choose"
    | "write"
    | "slide"
    | "color"
    | "tick"
    | "unfold"
    | "file"
    /** A key that the title of a button names. */
    | "key"
    /** Something that is found by its name, without a button for it. */
    | "command";
};
/** What a use of it led to outside of the page, and what went wrong there. */
export type Beside = { errors: string[]; outside: string[] };
/** What was done with it, and what is strange about that. */
export type Used = {
  did: string;
  odd: string[];
  /** Something happened in between, also when all is as before in the end. */
  isAnswered?: boolean;
};

const ALL =
  "button, select, input, textarea, summary, [role=button], [role=menuitem], [role=tab], a[href]";
/** So long a page may need for one thing. After that it does not go on. */
const PATIENCE = 30_000;
/** More choices than that are all of the same kind. */
const CHOICES = 12;
/** A picture of 2 x 2 points, for whoever asks for one. */
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8Dwn4GBgYGJAQoAACYBAgN1Tx0YAAAAAElFTkSuQmCC",
  "base64",
);

/** Fails when it takes too long, also when the page itself hangs. */
export function soon<T>(what: string, it: Promise<T>, within = PATIENCE): Promise<T> {
  let timer: NodeJS.Timeout;
  const late = new Promise<never>((_, no) => {
    timer = setTimeout(() => no(new Error(`${what} did not end in ${within / 1000} s`)), within);
  });
  return Promise.race([it, late]).finally(() => clearTimeout(timer));
}

/**
 * Finds whatever can be used on a page, without knowing any of it. So what is new is used too,
 * from the first day.
 */
export class Every {
  readonly beside: Beside = { errors: [], outside: [] };
  constructor(private readonly page: Page) {
    const { errors, outside } = this.beside;
    page.on("pageerror", ({ message }) => errors.push(message));
    page.on("console", (said) => said.type() === "error" && errors.push(said.text().slice(0, 300)));
    page.on("download", (file) => outside.push(`saves ${file.suggestedFilename()}`));
    page.on("filechooser", async (asks) => {
      outside.push("asks for a file");
      const accept = (await asks.element().getAttribute("accept")) ?? "";
      await asks.setFiles(fileFor(accept)).catch(() => {});
    });
    page.on("dialog", async (asks) => {
      // Not saved yet, and it is left all the same.
      if (asks.type() === "beforeunload") return asks.accept();
      outside.push(`asks: ${asks.message()}`);
      await asks.dismiss();
    });
    page.context().on("page", async (other) => {
      outside.push("opens a window");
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
      for (const name of ["write", "writeText"] as const) {
        const copy = Clipboard.prototype[name] as (...all: unknown[]) => Promise<void>;
        Object.defineProperty(Clipboard.prototype, name, {
          configurable: true,
          async value(this: Clipboard, ...all: unknown[]) {
            await copy.apply(this, all);
            note("copies something");
          },
        });
      }
    });
  }

  /** Chooses something in a list as well as what is chosen already. */
  async alsoInList(name: string) {
    await this.page
      .getByRole("treeitem", { name, exact: true })
      .first()
      .click({ modifiers: ["Control"] });
  }

  /** What is drawn is not judged here, only whether it changes. */
  async drawFast() {
    const list = this.page
      .locator("select:visible")
      .filter({ has: this.page.locator("option", { hasText: /^Fast$/ }) });
    await list.first().selectOption({ label: "Fast" });
  }

  /** Opens everything in a panel that is folded, also what is in there. */
  async unfold(panel: string) {
    const press = (one: Element) => {
      const folded = [...one.querySelectorAll<HTMLElement>("details:not([open]) > summary")];
      for (const head of folded) head.click();
      return folded.length;
    };
    const its = this.page.locator(`[data-panel="${panel}"]`);
    for (let i = 0; i < 8 && (await its.evaluate(press)); i++) await this.page.waitForTimeout(100);
  }

  /** What can be used, what is in it, and what the page says: where somebody stands. */
  stands(): Promise<string[]> {
    return soon(
      "reading the page",
      this.page.evaluate((all) => {
        const lines = [...document.querySelectorAll<HTMLElement>(all)].map((one) => {
          const name = (window as unknown as Named).nameOfControl(one);
          const { value, checked } = one as HTMLInputElement;
          const is = ["aria-pressed", "aria-selected", "aria-expanded"].map((x) =>
            one.getAttribute(x),
          );
          return name && [name, value, checked, ...is].join(" ");
        });
        const said = document.querySelectorAll("[role=alert]").length;
        return [...lines.filter(Boolean), `says ${said} things`];
      }, ALL),
    );
  }

  /** What can be used now. What is switched off is left out, because it says so itself. */
  controls(): Promise<Control[]> {
    return this.page.evaluate((all) => {
      const found = new Map<string, Control["kind"]>();
      /** How many buttons of one list do the same thing with another entry of it. */
      const alike = new Map<Element, Map<string, number>>();
      for (const one of document.querySelectorAll<HTMLElement>(all)) {
        const name = (window as unknown as Named).nameOfControl(one);
        if (!name || found.has(name)) continue;
        const kind = (window as unknown as Named).kindOf(one);
        const list = one.closest("ul, ol, [role=list], [role=listbox], [role=tree]");
        if (list && kind === "press") {
          const its = alike.get(list) ?? new Map<string, number>();
          const does = one.closest<HTMLElement>("[data-do]")?.dataset.do ?? one.role ?? "";
          const count = (its.get(does) ?? 0) + 1;
          alike.set(list, its.set(does, count));
          if (count > 3) continue;
        }
        found.set(name, kind);
        // The title of a button begins with what it does and its key.
        const [, keys] = /^[^\n]* · ([^\n·]+)(\n|$)/.exec(one.title) ?? [];
        const does = one.closest<HTMLElement>("[data-do]")?.dataset.do;
        if (kind === "press" && keys && does) found.set(`key ${keys} (${does})`, "key");
      }
      return [...found].map(([name, kind]) => ({ name, kind }));
    }, ALL);
  }

  /** Gives every control the same name as before, also after the page was drawn anew. */
  private async names() {
    await this.page.addInitScript(() => {
      const me = window as unknown as Named;
      /** The words of a label without those of the field that is in it. */
      const words = (one?: Element | null) => {
        const copy = one?.cloneNode(true) as Element | undefined;
        for (const inside of copy?.querySelectorAll("select, input, textarea, button") ?? [])
          inside.remove();
        return copy?.textContent?.trim();
      };
      me.nameOfControl = (one) => {
        if (!one.checkVisibility({ visibilityProperty: true }) || one.matches(":disabled"))
          return "";
        if (one.getAttribute("aria-disabled") === "true") return "";
        const isField = one.matches("select, input, textarea");
        const label =
          one.getAttribute("aria-label") ||
          words((one as HTMLInputElement).labels?.[0]) ||
          (isField ? one.getAttribute("title") : one.textContent) ||
          one.getAttribute("title") ||
          "";
        const where = one.closest<HTMLElement>("[data-panel]")?.dataset.panel ?? "page";
        const does = one.closest<HTMLElement>("[data-do]")?.dataset.do ?? "";
        const said = label
          .split("\n")[0]
          // A title in two languages is the same one.
          ?.split(/ · (?=\p{Script=Hangul})/u)[0]
          ?.replace(/\s+/g, " ")
          .replace(/\d+/g, "0")
          // When something was done changes from day to day.
          .replace(/0:0(:0)?( [AP]M)?/g, "0:0")
          .trim()
          .slice(0, 50);
        return `${where}: ${said} (${[one.tagName.toLowerCase(), does].filter(Boolean).join(" ")})`;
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

  /** The thing itself and not its place, because others can come before it in the meantime. */
  private async find(name: string) {
    const found = await this.page.evaluateHandle(
      ([all, wanted]) =>
        [...document.querySelectorAll<HTMLElement>(all)].find(
          (one) => (window as unknown as Named).nameOfControl(one) === wanted,
        ),
      [ALL, name] as const,
    );
    return found.asElement() ?? undefined;
  }

  /** All that Find offers and that can be done now. */
  async commands(): Promise<Control[]> {
    await this.openFind();
    const list = this.page.getByRole("dialog").getByRole("listbox");
    const count = () => list.getByRole("option").count();
    // The list grows while one goes through it.
    for (let was = 0; was !== (await count()); ) {
      was = await count();
      await list.evaluate((one) => one.scrollTo(0, one.scrollHeight));
      await this.page.waitForTimeout(150);
    }
    const all = await list.getByRole("option").evaluateAll((lines) =>
      lines.flatMap((line) => {
        const title = line.firstChild?.textContent?.split(/ · (?=\p{Script=Hangul})/u)[0];
        const isOff = line.getAttribute("aria-disabled") === "true";
        return isOff ? [] : [`find ${title} (${(line as HTMLElement).dataset.do})`];
      }),
    );
    await this.leave();
    return all.map((name) => ({ name, kind: "command" }));
  }
  private async openFind() {
    await this.page.keyboard.press("Control+k");
    await this.page.getByRole("dialog").waitFor({ timeout: 5000 });
  }
  /** Finds it by its name and answers whatever is asked with what is offered first. */
  private async command(name: string): Promise<Used | undefined> {
    const [, title = "", does = ""] = /^find (.*) \((.*)\)$/.exec(name) ?? [];
    await this.openFind();
    const dialog = this.page.getByRole("dialog");
    await dialog.getByRole("combobox").fill(title);
    const line = dialog.getByRole("option").and(this.page.locator(`[data-do="${does}"]`));
    if (!(await line.count())) {
      await this.leave();
      return { did: "looked for it", odd: ["is not found by its own name"] };
    }
    await line.first().click({ timeout: 5000 });
    const answers: string[] = [];
    for (let i = 0; i < 12; i++) {
      await this.rests();
      if (!(await this.isCovered())) return { did: `answered ${answers.join(", ")}`, odd: [] };
      const asks = (await dialog.locator("p").first().innerText()).replace(/\s+/g, " ");
      const before = await this.reads();
      const field = dialog.locator("input, textarea").first();
      const isText = !(await dialog.getByRole("listbox").count());
      if (isText && !(await field.inputValue())) await field.fill("1");
      await this.page.keyboard.press("Enter");
      answers.push(asks.split(":").at(-1)?.trim() ?? "");
      if ((await this.rests(before)) === before)
        return { did: `got stuck at ${asks}`, odd: [`no answer to what Find asks: ${asks}`] };
    }
    return { did: "answered 12 times", odd: ["Find does not end"] };
  }
  /** Presses it, or the first one of several that do the same the other way round. */
  private async key(name: string): Promise<Used | undefined> {
    const [, keys = ""] = /^key (.*) \(.*\)$/.exec(name) ?? [];
    const key = (keys.split(" ")[0] ?? "")
      .replace("←", "ArrowLeft")
      .replace("↑", "ArrowUp")
      .replace("Ctrl", "Control")
      .replace(/(\d)–\d$/, "$1")
      .replace(/(^|\+)([A-Z])$/, (_, before, letter) => `${before}${letter.toLowerCase()}`);
    await this.page.keyboard.press(key);
    return { did: `pressed ${key}`, odd: [] };
  }

  /** What was there before each use, to put it back. */
  private readonly were = new Map<string, string>();
  /** The same control once more, so that it is as it was. Says nothing when that cannot be done. */
  async putBack({ name, kind }: Control) {
    if (kind === "command") return;
    if (kind === "key") return void (await this.key(name));
    const [one, was] = [await this.find(name), this.were.get(name) ?? ""];
    const quick = { timeout: 1000 };
    if (!one) return;
    if (kind === "choose") await one.selectOption({ index: Number(was) }, quick);
    else if (kind === "color") await one.fill(was, quick);
    else if (kind === "write") {
      await one.fill(was, quick);
      await one.press("Enter");
    } else if (kind === "slide") {
      await one.focus();
      const isMore = Number(await one.inputValue()) > Number(was);
      await this.page.keyboard.press(isMore ? "ArrowLeft" : "ArrowRight");
    } else if (kind !== "file") await one.click(quick);
  }

  /** Uses it as a person does. Nothing when it is not there any more. */
  async use({ name, kind }: Control): Promise<Used | undefined> {
    if (kind === "command") return this.command(name);
    if (kind === "key") return this.key(name);
    const one = await this.find(name);
    if (!one) return;
    this.were.set(
      name,
      await one.evaluate((x) =>
        x instanceof HTMLSelectElement
          ? String(x.selectedIndex)
          : ((x as HTMLInputElement).value ?? ""),
      ),
    );
    const odd: string[] = [];
    const quick = { timeout: 5000 };
    await one.scrollIntoViewIfNeeded(quick);
    if (kind === "choose") {
      const others = await one.evaluate((list) => {
        const { options, selectedIndex } = list as HTMLSelectElement;
        return [...options].flatMap((x, i) => (i === selectedIndex || x.disabled ? [] : [i]));
      });
      const done: string[] = [];
      let isAnswered = false;
      for (const index of others.slice(0, CHOICES)) {
        // What is chosen can take the list away, or take choices out of it.
        const list = await this.find(name);
        const isThere = await list?.evaluate((x, i) => {
          const choice = (x as HTMLSelectElement).options[i];
          return !!choice && !choice.disabled;
        }, index);
        if (!list || !isThere) break;
        const before = await this.reads();
        await list.selectOption({ index }, quick);
        done.push(String(index));
        const changed = (await this.rests(before)) !== before;
        if (changed) isAnswered = true;
        else if (isAnswered) odd.push(`nothing happens with choice ${index + 1}`);
        // The page asks something first, and the list waits for the answer.
        const now = await (await this.find(name))?.evaluate(
          (x) => (x as HTMLSelectElement).selectedIndex,
        );
        if (now !== index) break;
      }
      return done.length ? { did: `chose ${done.join(", ")}`, odd, isAnswered } : undefined;
    }
    if (kind === "color") {
      const is = (await one.inputValue()) === "#336699" ? "#996633" : "#336699";
      await one.fill(is, quick);
      return { did: `chose ${is}`, odd };
    }
    if (kind === "slide") {
      await one.focus();
      const end = await one.evaluate((x) => {
        const { value, max } = x as HTMLInputElement;
        return Number(value) >= Number(max || 100);
      });
      await this.page.keyboard.press(end ? "ArrowLeft" : "ArrowRight");
      return { did: end ? "one less" : "one more", odd };
    }
    if (kind === "file") {
      const accept = (await one.getAttribute("accept")) ?? "";
      const isFolder = (await one.getAttribute("webkitdirectory")) !== null;
      await one.setInputFiles(isFolder ? folder() : fileFor(accept), quick);
      return { did: "gave it a file", odd };
    }
    if (kind === "write") return this.write(name, odd);
    await one.click(quick);
    return { did: "pressed", odd };
  }

  /** Types something else. Before that: is it let go with Escape, and is nonsense refused? */
  private async write(name: string, odd: string[]): Promise<Used | undefined> {
    const quick = { timeout: 5000 };
    const one = await this.find(name);
    if (!one) return;
    const type = (await one.getAttribute("type")) ?? "text";
    const was = await one.inputValue();
    const isNumber = /^[-+]?[\d.,:;]+\s*\S{0,5}$/.test(was) && ["text", "number"].includes(type);
    const last = /(\d+)(\D*)$/.exec(was);
    const more = (by: number) => {
      if (!last) return `${was}${by}`;
      // The last digit of a long number is less than a computer can tell.
      if (/\.\d{5,}$/.test(was)) return String(Math.round((Number(was) + by / 50) * 1e4) / 1e4);
      const [, digits = "", end = ""] = last;
      return `${was.slice(0, last.index)}${String(Number(digits) + by).padStart(digits.length, "0")}${end}`;
    };
    if (isNumber) {
      const before = await this.reads();
      await one.click(quick);
      await one.fill(more(2), quick);
      await this.page.keyboard.press("Escape");
      await this.page.waitForTimeout(200);
      await this.rests();
      const back = await (await this.find(name))?.inputValue();
      if (back !== undefined && back !== was) odd.push(`Escape leaves ${back} in place of ${was}`);
      const again = back === undefined ? undefined : await this.find(name);
      if (again && type === "text") {
        await again.click(quick);
        await again.fill("abc", quick);
        await again.press("Enter");
        await this.rests(before);
        const is = await (await this.find(name))?.inputValue();
        if (!(await this.page.locator("[role=alert]:visible, [role=status]:visible").count()))
          odd.push(`"abc" is refused without a word, and the field shows ${is}`);
        else if (is === "abc") odd.push('"abc" stays in the field');
      }
    }
    const field = await this.find(name);
    if (!field) return { did: "was gone after Escape", odd };
    const is = type === "date" ? "2026-03-04" : type === "time" ? "10:20" : more(1);
    await field.click(quick);
    await field.fill(is, quick);
    await field.press("Enter");
    return { did: `wrote ${is} over ${was || "nothing"}`, odd };
  }

  private readonly over = "dialog:visible, [role=dialog]:visible";
  /** Whether something lies over the page, so that the rest of it cannot be used. */
  isCovered = async () => (await this.page.locator(this.over).count()) > 0;
  /** Closes whatever lies over the page. Each Escape can be one step back in it. */
  async leave() {
    for (let i = 0; i < 5; i++) {
      await this.page.keyboard.press("Escape");
      if (!(await this.isCovered())) break;
    }
  }

  /** What is drawn in the large picture, for what changes nothing that can be read. */
  async drawn(): Promise<string> {
    const clip = await this.page.evaluate(() => {
      const size = (one: Element) => one.clientWidth * one.clientHeight;
      const all = [...document.querySelectorAll("canvas")].toSorted((a, b) => size(b) - size(a));
      const box = all[0]?.getBoundingClientRect();
      return box?.width && box.height
        ? { x: box.x, y: box.y, width: box.width, height: box.height }
        : undefined;
    });
    if (!clip) return "";
    const take = async () =>
      (await this.page.screenshot({ clip, timeout: 15_000 })).toString("base64");
    // It becomes better for a while, and that is no answer to anything.
    let is = await take();
    for (let i = 0; i < 12; i++) {
      await this.page.waitForTimeout(200);
      const now = await take();
      if (now === is) break;
      is = now;
    }
    return is;
  }

  /** All that can be read on the page as soon as it rests. What was there before gets more time. */
  async rests(before?: string): Promise<string> {
    let is = await this.reads();
    for (let i = 0; i < 25; i++) {
      await this.page.waitForTimeout(100);
      const now = await this.reads();
      if (now === is && (now !== before || i > 15)) break;
      is = now;
    }
    return is;
  }
  /** All that can be read on the page. The same text is the same page. */
  reads(): Promise<string> {
    return soon(
      "reading the page",
      this.page.evaluate(() => {
        const say = (one: Element): string => {
          if (one.matches("script, style, canvas")) return "";
          const field = one as HTMLInputElement;
          const is = one.matches("input, select, textarea")
            ? `=${field.value}${field.checked}`
            : "";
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
      }),
    );
  }
}

/** A folder with a picture in it, which is no project. */
function folder() {
  const at = mkdtempSync(join(tmpdir(), "folder-"));
  writeFileSync(join(at, "dot.png"), PNG);
  return at;
}
/** A good file of the kind that is asked for. */
function fileFor(accept: string) {
  if (/audio|wav/.test(accept) && !/image/.test(accept))
    return { name: "tone.wav", mimeType: "audio/wav", buffer: tone("tone.wav", 1).bytes };
  if (/json/.test(accept))
    return { name: "a.json", mimeType: "application/json", buffer: Buffer.from("{}") };
  return { name: "dot.png", mimeType: "image/png", buffer: PNG };
}
type Named = {
  nameOfControl: (one: HTMLElement) => string;
  kindOf: (one: HTMLElement) => Control["kind"];
};
