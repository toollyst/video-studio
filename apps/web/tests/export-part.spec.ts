import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { canLook, listen, made, on, SMALL, start } from "./help/film.ts";

test.setTimeout(120_000);
listen();

const FRAME = 29_400_000;
const what = (page: Page) => page.getByRole("combobox", { name: "What", exact: true });
const shot = (page: Page, n: number) => page.locator("[data-shot]").nth(n);

/** The pictures of the next zip, by their names. */
async function next(page: Page, info: TestInfo, name: string) {
  const zip = made(info, `Two shots${name}-pictures.zip`, "film.zip");
  await on(page).pictures.click();
  const folder = mkdtempSync(info.outputPath("pictures-"));
  execFileSync("unzip", ["-q", await zip, "-d", folder]);
  const names = readdirSync(folder).sort();
  return Object.fromEntries(names.map((name) => [name, readFileSync(join(folder, name), "hex")]));
}

test("some shots, or what is between two moments, become a file", async ({ page }, info) => {
  await start(page, info, 4 * FRAME, 8 * FRAME, "", SMALL);
  const all = await next(page, info, "");
  expect(Object.keys(all)).toHaveLength(12);
  const some = (...numbers: number[]) =>
    Object.fromEntries(
      numbers.map((n) => {
        const name = `film-${`${n}`.padStart(6, "0")}.png`;
        return [name, all[name]];
      }),
    );

  // Nothing but the shots that are chosen, and they can be chosen after that.
  await what(page).selectOption("shots");
  await expect(page.locator(".export").first()).toContainText("None is chosen");
  await on(page).pictures.click();
  await expect(page.getByRole("alert")).toContainText("no shot is chosen");
  await shot(page, 1).click();
  await expect(page.locator(".export p")).toHaveText("001-0020");
  expect(await next(page, info, " 001-0020")).toEqual(some(8, 9, 10, 11));
  await shot(page, 0).click({ modifiers: ["ControlOrMeta"] });
  for (const n of [0, 1]) await expect(shot(page, n)).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator(".export p")).toHaveText("001-0010, 001-0020");
  expect(await next(page, info, " 2 shots")).toEqual(all);
  await shot(page, 1).click({ modifiers: ["ControlOrMeta"] });
  await expect(page.locator(".export p")).toHaveText("001-0010");

  // From one moment to another, also when that was typed right before.
  await what(page).selectOption("range");
  const [from, to] = ["From", "to"].map((name) => page.getByLabel(name, { exact: true }));
  if (!from || !to) throw new Error("there are two fields");
  await expect(from).toHaveValue("00:00:00:00");
  await expect(to).toHaveValue("00:00:00:11");
  await page.getByLabel("Frame", { exact: true }).fill("6");
  await page.getByRole("button", { name: "Begin now" }).click();
  await expect(from).toHaveValue("00:00:00:06");
  await to.fill("00:00:00:09");
  expect(await next(page, info, " frames 6-9")).toEqual(some(6, 7, 8, 9));
  await expect(to).toHaveValue("00:00:00:09");

  const wav = made(info, "Two shots frames 6-9.wav", "film.wav");
  await page.locator('.export [data-do="export.sound"]').first().click();
  expect(statSync(await wav).size).toBe(104 + 4 * 2000 * 6);
  const mp4 = made(info, "Two shots frames 6-9.mp4", "film.mp4");
  await on(page).make.click();
  await mp4;
  await expect(on(page).says).toContainText("4 frames, 0.167 s");
  await page.screenshot({ path: info.outputPath("export.png") });

  await to.fill("00:00:00:02");
  await on(page).make.click();
  await expect(page.getByRole("alert")).toContainText("00:00:00:06 comes after 00:00:00:02");
  await what(page).selectOption("film");
  expect(Object.keys(await next(page, info, ""))).toHaveLength(12);

  test.skip(!canLook, "there is no ffmpeg");
  const says = ["-show_entries", "stream=nb_frames:stream_tags=timecode:format_tags=title"];
  const said = execFileSync("ffprobe", ["-v", "error", ...says, "-of", "csv=p=0", await mp4]);
  expect(`${said}`.trim().split("\n")).toEqual(["4", "1,00:00:00:06", "Two shots"]);
});
