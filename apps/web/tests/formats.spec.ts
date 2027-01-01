import { readdirSync, readFileSync, statSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";

const OLD = "tests/projects/format-1";

async function open(page: Page, project: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(`tests/projects/${project}`);
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
  await page.getByText("Inside the project").click();
}

const note = (page: Page) => page.getByRole("note");
const box = (page: Page) =>
  page.getByRole("list", { name: "Inside the project" }).getByRole("button", { name: "Box" });

/** Gives the box another label, and the field in which that was done. */
async function change(page: Page) {
  await box(page).click();
  const label = page.getByRole("group", { name: "All fields" }).getByLabel("label", {
    exact: true,
  });
  await label.fill('"Crate"');
  await label.press("Enter");
  return label;
}

/** Everything in a folder that only the browser has, also what is written nowhere on the page. */
function filesIn(page: Page, folder: string): Promise<Record<string, string>> {
  return page.evaluate(async (folder) => {
    const files: Record<string, string> = {};
    const read = async (from: FileSystemDirectoryHandle, before: string) => {
      for await (const [name, one] of from.entries()) {
        if (one.kind === "directory") await read(one, `${before}${name}/`);
        else files[before + name] = await (await one.getFile()).text();
      }
    };
    await read(await (await navigator.storage.getDirectory()).getDirectoryHandle(folder), "");
    return files;
  }, folder);
}

function write(page: Page, folder: string, files: Record<string, string>): Promise<void> {
  return page.evaluate(
    async ([folder, files]) => {
      for (const [path, text] of Object.entries(files)) {
        let at = await navigator.storage.getDirectory();
        const names = `${folder}/${path}`.split("/");
        const last = names.pop() ?? "";
        for (const name of names) at = await at.getDirectoryHandle(name, { create: true });
        const file = await (await at.getFileHandle(last, { create: true })).createWritable();
        await file.write(text);
        await file.close();
      }
    },
    [folder, files] as const,
  );
}

test("a project of an older version says so until it is saved", async ({ page }, info) => {
  await open(page, "format-1");
  await expect(note(page)).toHaveText(
    "Made with an older format (entity/1 and 7 more). What is saved here is a copy in entity/12 " +
      "and 7 more, which older versions may not open. The files it was opened from stay as they are.",
  );
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  const saved = Object.values(await filesIn(page, "kino"));
  expect(saved.filter((text) => text.includes('"format": "project/5"'))).toHaveLength(1);
  expect(saved.filter((text) => text.includes('"format": "project/1"'))).toHaveLength(0);

  await page.getByText("Ways of calculating").click();
  const ways = page.getByRole("table", { name: "Ways of calculating" }).getByRole("row");
  await expect(ways).toHaveCount(11);
  // The ones that are only for tests are not here.
  await expect(ways.getByRole("cell", { name: "newest" })).toHaveCount(9);
  const newer = ways.filter({ has: page.getByRole("button", { name: /^Use the new way/ }) });
  await expect(newer).toHaveText([
    /^Where it looks.*Use the new way \(5\)$/,
    /Use the new way \(2\)$/,
  ]);
  await page.screenshot({ path: info.outputPath("older.png"), fullPage: true });
  await page.getByRole("button", { name: "Box (prop)", exact: true }).click();
  const leans = 'Turn x and z show only in the new way of "Where it looks" (Ways of calculating)';
  await expect(page.getByText(leans)).toBeVisible();
  await page.screenshot({ path: info.outputPath("leans.png") });

  await expect(await change(page)).toHaveValue('"Crate"');
  await expect(page.locator("[data-saved]")).toHaveText(/^Saved/);
  await expect(note(page)).toHaveCount(0);
});

test("one that is saved where it was says what its first change does", async ({ page }) => {
  const paths = readdirSync(OLD, { recursive: true, encoding: "utf8" });
  const files = paths.filter((path) => statSync(`${OLD}/${path}`).isFile());
  const old = Object.fromEntries(
    files.map((path) => [path, readFileSync(`${OLD}/${path}`, "utf8")]),
  );
  await page.addInitScript(() => {
    const choose = async () =>
      (await navigator.storage.getDirectory()).getDirectoryHandle("films", { create: true });
    Object.assign(window, { showDirectoryPicker: choose });
  });
  await page.goto("/");
  await write(page, "films", old);
  await page.getByRole("button", { name: "Open a folder" }).click();
  const says = (from: string, to: string) =>
    `Made with an older format (${from}). Your first change saves it as ${to}. ` +
    "Older versions may not open it then.";
  await expect(note(page)).toHaveText(
    `${says("entity/1 and 7 more", "entity/12 and 7 more")} The old files stay in .history/old in the folder films.`,
  );
  expect(await filesIn(page, "films")).toEqual(old);
  await page.getByText("Inside the project").click();
  await change(page);
  await expect(note(page)).toHaveCount(0);
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  const now = await filesIn(page, "films");
  expect(now["project.json"]).toContain('"project/5"');
  expect(now[".history/old/project-1/project.json"]).toBe(old["project.json"]);

  // In the browser there is no folder to look for the old files in.
  await open(page, "format-1");
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  const kept = Object.entries(await filesIn(page, "kino"));
  const [path] = kept.find(([, text]) => text.includes('"format": "project/5"')) ?? [""];
  await write(page, "kino", { [path]: old["project.json"] ?? "" });
  await page.reload();
  await expect(note(page)).toHaveText(says("project/1", "project/5"));
});

test("a project of a newer version can only be looked at", async ({ page }, info) => {
  await open(page, "format-99");
  await expect(note(page)).toContainText("Read only: a newer version wrote scenes/");
  // What was typed stays there, marked as not sent, and the project stays as it is.
  await expect(await change(page)).toHaveAttribute("data-unsent");
  await expect(box(page)).toBeVisible();
  await expect(page.getByRole("alert")).toContainText("a newer version wrote");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  await page.screenshot({ path: info.outputPath("newer.png"), fullPage: true });
});
