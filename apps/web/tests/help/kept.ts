import { createHash } from "node:crypto";
import { expect, type Page } from "@playwright/test";

/** Does something by its name, and gives the answer. */
export async function call(page: Page, name: string, args: object = {}): Promise<string> {
  const all = page.locator('[data-do="all.show"]');
  if ((await all.getAttribute("aria-expanded")) !== "true") await all.click();
  await page.getByLabel("Command", { exact: true }).selectOption(name);
  // Not the answer from before.
  await expect(page.getByLabel("Answer")).toBeEmpty();
  await page.getByLabel("Arguments").fill(JSON.stringify(args));
  await page.getByRole("button", { name: "Do", exact: true }).first().click();
  await expect(page.getByLabel("Answer")).not.toBeEmpty();
  return page.getByLabel("Answer").innerText();
}

export type Disk = Record<string, string>;
/** Every file of ours inside the browser. Every letter stands for one byte. */
export async function disk(page: Page): Promise<Disk> {
  try {
    return await walked(page);
  } catch (error) {
    // One of them got another name while they were read, as it does when it is saved.
    if (!String(error).includes("NotFoundError")) throw error;
    return disk(page);
  }
}

const walked = (page: Page): Promise<Disk> =>
  page.evaluate(async () => {
    const all: Record<string, string> = {};
    const walk = async (folder: FileSystemDirectoryHandle, inside: string) => {
      for await (const [name, one] of folder.entries()) {
        if (one instanceof FileSystemFileHandle) {
          // What is saved right then cannot be read, and a moment later it can.
          const read = async (): Promise<ArrayBuffer> =>
            (await one.getFile()).arrayBuffer().catch((error: DOMException) => {
              if (error.name !== "NotReadableError") throw error;
              return read();
            });
          all[inside + name] = new TextDecoder("latin1").decode(await read());
        } else await walk(one as FileSystemDirectoryHandle, `${inside}${name}/`);
      }
    };
    const top = await navigator.storage.getDirectory();
    await walk(await top.getDirectoryHandle("kino"), "");
    return all;
  });

/** Puts these files there behind the back of the page, or takes away those without a text. */
export const write = (page: Page, all: [path: string, text: string | null][]) =>
  page.evaluate(async (all) => {
    for (const [path, text] of all) {
      const [name = "", ...names] = path.split("/").reverse();
      let folder = await navigator.storage.getDirectory();
      for (const one of ["kino", ...names.reverse()]) {
        folder = await folder.getDirectoryHandle(one, { create: true });
      }
      const file = await folder.getFileHandle(name, { create: true });
      const writer = await file.createWritable();
      await writer.write(text ?? "");
      await writer.close();
      if (text === null) await folder.removeEntry(name);
    }
  }, all);

/** Both tables of a project, the newest first. One that is being written right now is none. */
export const tables = (disk: Disk, id: string): { n: number; files: Record<string, number> }[] =>
  ["a", "b"]
    .flatMap((side) => {
      const text = disk[`projects/${id}/table.${side}`] ?? "";
      const [sum, json] = [text.slice(0, 64), text.slice(65)];
      const isWhole = createHash("sha256").update(json, "latin1").digest("hex") === sum;
      return isWhole ? [JSON.parse(json)] : [];
    })
    .sort((a, b) => b.n - a.n);

/** The files of a project, as the newest table names them. */
export function filesOf(disk: Disk, id: string): Disk {
  const parts = Object.entries(tables(disk, id)[0]?.files ?? {});
  return Object.fromEntries(
    parts.map(([path, n]) => [path, disk[`projects/${id}/parts/${n}`] ?? ""]),
  );
}
