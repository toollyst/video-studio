import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";

const PLACEMENTS = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
const SHOTS = "films/fi_01kdvdna01e008000000000001/shots.jsonl";

async function open(page: Page, project: string) {
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
}

test("what is wrong is listed, found and corrected", async ({ page }, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const project = info.outputPath("damaged");
  cpSync("tests/projects/two-shots", project, { recursive: true });
  const change = (name: string, old: string, to: string) => {
    const text = readFileSync(join(project, name), "utf8");
    expect(text).toContain(old);
    writeFileSync(join(project, name), text.replace(old, to));
  };
  const nowhere = '"entity":"en_00000000000000000000000009"';
  change(PLACEMENTS, '"entity":"en_01kdvdna06e008000000000006"', nowhere);
  change(PLACEMENTS, '{"format":"placements/1"}', '{"format":"placements/1"}\nwhat?');
  change(SHOTS, '"length":1764000000', '"length":1764000000,"time":[{"u":5,"t":0}]');

  await page.goto("/");
  await open(page, project);
  const heading = page.getByRole("heading", { name: /^Problems/ });
  const problems = page.getByRole("list", { name: "Problems" });
  await expect(heading).toHaveText("Problems (3)");
  await problems.getByRole("button", { name: "placements.jsonl, line 2" }).click();
  await expect(problems.locator("pre")).toHaveText("what?");
  await problems.getByRole("button", { name: "does not begin at 0" }).click();
  await expect(problems.locator("pre")).toHaveCount(0);
  await expect(problems).toContainText('set the "u" of the first piece to 0');

  // Its shot is chosen, and all that it says is there to be corrected.
  const field = (name: string) =>
    page.getByRole("group", { name: "All fields" }).getByLabel(name, { exact: true });
  await expect(field("number")).toHaveValue('"001-0010"');
  await page.screenshot({ path: info.outputPath("problems.png") });
  await field("time").fill('[{"u":0,"t":0}]');
  await field("time").press("Enter");
  await expect(heading).toHaveText("Problems (2)");

  await field("length").fill("0");
  await field("length").press("Enter");
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("has the length 0");
  await expect(alert.getByRole("group")).not.toHaveAttribute("open");
  await alert.getByText("How to fix").click();
  await expect(alert.getByRole("group")).toHaveAttribute("open");
  await expect(alert).toContainText("give it a length above 0");
  await page.screenshot({ path: info.outputPath("refused.png") });
  await expect(heading).toHaveText("Problems (2)");

  page.on("dialog", (dialog) => dialog.accept());
  await open(page, "tests/projects/two-shots");
  await expect(heading).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("a number that nothing can have is listed, corrected and not taken again", async ({
  page,
}, info) => {
  const project = info.outputPath("dark");
  cpSync("tests/projects/colors", project, { recursive: true });
  const sun = join(project, "entities/en_01kdvdna07e008000000000007.json");
  const text = readFileSync(sun, "utf8");
  expect(text).toContain('"power":900000');
  writeFileSync(sun, text.replace('"power":900000', '"power":-1'));

  await page.goto("/");
  await open(page, project);
  const heading = page.getByRole("heading", { name: /^Problems/ });
  const problems = page.getByRole("list", { name: "Problems" });
  await expect(heading).toHaveText("Problems (1)");
  await problems.getByRole("button", { name: '"power" cannot be below 0, in "Sun"' }).click();
  await expect(problems).toContainText("write 0 or more");
  const body = page.getByRole("group", { name: "All fields" }).getByLabel("body", { exact: true });
  const power = (to: number) => `{"shape":"sun","params":{"power":${to}}}`;
  await expect(body).toHaveValue(power(-1));
  await page.screenshot({ path: info.outputPath("number.png") });

  await body.fill(power(5));
  await body.press("Enter");
  await expect(heading).toHaveCount(0);
  await body.fill(power(-1));
  await body.press("Enter");
  const alert = page.getByRole("alert");
  await expect(alert).toContainText('"power" cannot be below 0, in "Sun"');
  await alert.getByText("How to fix").click();
  await expect(alert).toContainText("write 0 or more");
  await page.screenshot({ path: info.outputPath("number-refused.png") });
  await expect(heading).toHaveCount(0);
  await body.press("Escape");
  await expect(body).toHaveValue(power(5));
});
