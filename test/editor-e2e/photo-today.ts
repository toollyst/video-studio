import type { Page } from "@playwright/test";
import type { File } from "./bc-editor.ts";

/** "Photo", which makes one frame into a file. */
export class TodayPhoto {
  constructor(private readonly page: Page) {}

  private box = () => this.page.getByRole("group", { name: "Photo", exact: true });
  private opener = () => this.page.getByRole("button", { name: "Photo", exact: true });
  private list = (name: string) => this.box().getByRole("combobox", { name, exact: true });
  private field = (name: string) => this.box().getByLabel(name, { exact: true });
  private button = () => this.box().getByRole("button", { name: "Save this frame" });

  async open() {
    if (!(await this.box().isVisible())) await this.opener().click();
    await this.box().waitFor();
  }
  /** The beginning of a name is enough: some sizes say in points how large they are. */
  async choose(list: string, name: string) {
    const all = await this.list(list).locator("option").allInnerTexts();
    const index = all.findIndex((one) => one.trim().startsWith(name));
    if (index < 0) throw new Error(`${list} has no ${name}, but ${all.join()}`);
    await this.list(list).selectOption({ index });
  }
  chosen = async (list: string) =>
    ((await this.list(list).locator("option:checked").textContent()) ?? "").trim();
  async type(field: string, text: string) {
    await this.field(field).click();
    await this.page.keyboard.press("Control+a");
    await this.page.keyboard.type(text);
    await this.page.keyboard.press("Enter");
  }
  is = (field: string) => this.field(field).inputValue();
  size = async () => [Number(await this.is("Width")), Number(await this.is("Height"))];
  transparent = (is: boolean) => this.field("Transparent background").setChecked(is);
  press = () => this.button().click();
  canSave = () => this.button().isEnabled();
  says = async () =>
    (await this.box().getByRole("status", { name: "The photo" }).textContent()) ?? "";

  /** What comes after `act`, which is to press the button if nothing else is said. */
  async save(act: () => Promise<unknown> = this.press, within = 120_000): Promise<File> {
    const [got] = await Promise.all([
      this.page.waitForEvent("download", { timeout: within }),
      act(),
    ]);
    const parts: Buffer[] = [];
    for await (const part of await got.createReadStream()) parts.push(part as Buffer);
    return { name: got.suggestedFilename(), bytes: Buffer.concat(parts) };
  }

  /** Every point of a picture as the browser reads it: red, green, blue and how opaque it is. */
  async points({ name, bytes }: File) {
    const type = name.endsWith(".jpg") ? "image/jpeg" : "image/png";
    const [data, width, height] = await this.page.evaluate(
      async ([data, type]) => {
        const raw = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        const image = await createImageBitmap(new Blob([raw], { type }));
        const paper = new OffscreenCanvas(image.width, image.height).getContext("2d");
        if (!paper) throw new Error("no canvas");
        paper.drawImage(image, 0, 0);
        const { data: all } = paper.getImageData(0, 0, image.width, image.height);
        let text = "";
        for (let i = 0; i < all.length; i += 30_000)
          text += String.fromCharCode(...all.subarray(i, i + 30_000));
        return [btoa(text), image.width, image.height] as const;
      },
      [bytes.toString("base64"), type] as const,
    );
    return { all: Buffer.from(data, "base64"), width, height };
  }
}
