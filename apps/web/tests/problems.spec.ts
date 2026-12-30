import { cpSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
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
  change(PLACEMENTS, '{"format":"placements/6"}', '{"format":"placements/1"}\nwhat?');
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

  // Whoever chooses something else sees the fields of that.
  await page.getByRole("button", { name: "Ball (prop)" }).click();
  await expect(page.getByRole("group", { name: "All fields of Ball" })).toBeVisible();
  await expect(field("number")).toHaveCount(0);
  await expect(field("name")).toHaveValue('"Ball"');

  page.on("dialog", (dialog) => dialog.accept());
  await open(page, "tests/projects/two-shots");
  await expect(heading).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("a file that is gone is named, and not taken for an empty one", async ({ page }, info) => {
  const project = info.outputPath("lost");
  cpSync("tests/projects/two-shots", project, { recursive: true });
  const motion = "scenes/sc_01kdvdna02e008000000000002/motion/pl_01kdvdna0ae00800000000000a.json";
  for (const path of [SHOTS, motion]) unlinkSync(join(project, path));
  await page.goto("/");
  await open(page, project);
  await expect(page.getByRole("heading", { name: /^Problems/ })).toHaveText("Problems (2)");
  const problems = page.getByRole("list", { name: "Problems" });
  await expect(problems).toContainText(
    `"shots" of "Film" (fi_01kdvdna01e008000000000001) is not there: ${SHOTS} is missing`,
  );
  await expect(problems).toContainText(
    `(pl_01kdvdna0ae00800000000000a) is not there: ${motion} is missing`,
  );
  await page.screenshot({ path: info.outputPath("lost.png") });
});

test("only what was chosen is open, also when others are corrected or come back", async ({
  page,
}, info) => {
  const project = info.outputPath("late");
  cpSync("tests/projects/two-shots", project, { recursive: true });
  const shots = readFileSync(join(project, SHOTS), "utf8");
  const late = shots
    .replace('"u":0', '"u":5')
    .replace('"length":1764000000', '"length":1764000000,"time":[{"u":5,"t":0}]');
  expect(late.match(/"u":5/g)).toHaveLength(2);
  writeFileSync(join(project, SHOTS), late);

  await page.goto("/");
  await open(page, project);
  const heading = page.getByRole("heading", { name: /^Problems/ });
  const problems = page.getByRole("list", { name: "Problems" });
  const each = problems.getByRole("button");
  const opened = problems.locator('button[aria-expanded="true"]');
  const fixes = problems.locator("li p");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  const field = (name: string) =>
    page.getByRole("group", { name: "All fields" }).getByLabel(name, { exact: true });
  const correct = async () => {
    await field("time").fill('[{"u":0,"t":0}]');
    await field("time").press("Enter");
    await expect(heading).toHaveText("Problems (1)");
  };

  // Correcting one does not open the next one, and what was corrected is still shown.
  await expect(heading).toHaveText("Problems (2)");
  await each.first().click();
  await expect(field("number")).toHaveValue('"001-0010"');
  await expect(opened).toHaveCount(1);
  await correct();
  await expect(opened).toHaveCount(0);
  await expect(fixes).toHaveCount(0);
  await expect(field("number")).toHaveValue('"001-0010"');
  await page.screenshot({ path: info.outputPath("corrected.png") });

  // One press goes to the next one, which stays open when it has another place in the list.
  await each.click();
  await expect(field("number")).toHaveValue('"001-0020"');
  await expect(opened).toHaveCount(1);
  await undo.click();
  await expect(heading).toHaveText("Problems (2)");
  await expect(opened).toHaveCount(1);
  await expect(each.last()).toHaveAttribute("aria-expanded", "true");
  await expect(field("number")).toHaveValue('"001-0020"');

  // So does one press on the one that came back. Another one hides what to do.
  await each.first().click();
  await expect(field("number")).toHaveValue('"001-0010"');
  await expect(opened).toHaveCount(1);
  await expect(each.first()).toHaveAttribute("aria-expanded", "true");
  await each.first().click();
  await expect(opened).toHaveCount(0);
  await expect(field("number")).toHaveValue('"001-0010"');

  // One that was corrected while it was open is not open when it comes back.
  await each.first().click();
  await expect(opened).toHaveCount(1);
  await correct();
  await expect(opened).toHaveCount(0);
  await undo.click();
  await expect(heading).toHaveText("Problems (2)");
  await expect(opened).toHaveCount(0);
  await each.first().click();
  await expect(opened).toHaveCount(1);
  await expect(fixes).toHaveCount(1);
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
  const parts = page
    .getByRole("group", { name: "All fields" })
    .getByLabel("parts", { exact: true });
  const power = (to: number) =>
    `{"main":{"kind":"light","body":{"shape":"sun","params":{"power":${to}}}}}`;
  await expect(parts).toHaveValue(power(-1));
  await page.screenshot({ path: info.outputPath("number.png") });

  await parts.fill(power(5));
  await parts.press("Enter");
  await expect(heading).toHaveCount(0);
  await parts.fill(power(-1));
  await parts.press("Enter");
  const alert = page.getByRole("alert");
  await expect(alert).toContainText('"power" cannot be below 0, in "Sun"');
  await alert.getByText("How to fix").click();
  await expect(alert).toContainText("write 0 or more");
  await page.screenshot({ path: info.outputPath("number-refused.png") });
  await expect(heading).toHaveCount(0);
  await parts.press("Escape");
  await expect(parts).toHaveValue(power(5));
});
