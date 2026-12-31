import { expect, type Page, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";

listen();
test.use({ viewport: { width: 1600, height: 1300 } });

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true }).first();
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const behind = (page: Page) =>
  page.getByRole("combobox", { name: "Behind everything", exact: true });
const hours = (page: Page) =>
  page.getByRole("list", { name: "Hours of the scene" }).getByRole("listitem");
const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const looks = async (page: Page) =>
  hash(
    await page.locator("[data-panel=view] canvas").screenshot({
      style: "[data-panel=small], [data-arrow], [data-spin] { visibility: hidden }",
    }),
  );
/** Waits until the picture is another one than before, and stays as it is. */
async function another(page: Page, ...before: string[]) {
  let last = "";
  await expect
    .poll(async () => {
      const [old, now] = [last, await looks(page)];
      last = now;
      return now === old && !before.includes(now);
    })
    .toBe(true);
  return last;
}
async function types(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
}

test("whoever goes back to the day sees the same as in a new project", async ({ page }) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await press(page, "New: 3D");
  await expect(behind(page)).toHaveValue("day");
  // A day is not one color, so nothing offers one.
  await expect(field(page, "Color behind everything")).toHaveCount(0);
  const first = await another(page, "");
  await behind(page).selectOption("color");
  await expect(field(page, "Color behind everything")).toHaveValue("#89aacb");
  const color = await another(page, first);
  await behind(page).selectOption("hour");
  const hour = await another(page, first, color);
  await behind(page).selectOption("day");
  await expect.poll(() => looks(page)).toBe(first);
  // What was said about the hour and the color is still there.
  await behind(page).selectOption("hour");
  await expect.poll(() => looks(page)).toBe(hour);
});

test("a plain day is as somebody says it is", async ({ page }, info) => {
  await open(page);
  const plain = page.locator("[data-plain]");
  const types = async (name: string, text: string) => {
    await field(page, name).fill(text);
    await field(page, name).press("Enter");
  };
  let last = await another(page, "");
  const first = last;
  await plain.getByText("What this day is like").click();
  for (const [name, was, to] of [
    ["Its sun", "100000", "20000"],
    ["Comes from the right", "0.5", "-2"],
    ["Color of the sun, red", "1", "3"],
    ["From all around", "15000", "3000"],
    ["The sky, red", "0.25", "0.9"],
  ] as const) {
    await expect(field(page, name)).toHaveValue(was);
    await types(name, to);
    last = await another(page, last);
    await expect(field(page, name)).toHaveValue(to);
  }
  await page.screenshot({ path: info.outputPath("plain.png") });
  // Less than no light is none, and what was said stays.
  await types("The sky, red", "-1");
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(field(page, "The sky, red")).toHaveValue("0.9");
  for (let n = 0; n < 5; n++) await press(page, "Undo");
  await expect.poll(() => looks(page)).toBe(first);
  // An hour has another one.
  await behind(page).selectOption("hour");
  await expect(plain).toHaveCount(0);
});

test("the sun goes where the hour says, and on with the time", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  await behind(page).selectOption("hour");
  const sun = page.locator("p[data-sun]");
  await expect(sun).toHaveText("The sun is 75.9° high in the south.");
  const noon = await another(page, "");
  await types(page, "Hour", "18");
  await expect(sun).toContainText("in the west");
  await types(page, "Minute", "30");
  await expect(field(page, "Hour")).toHaveValue("18");
  const evening = await another(page, noon);
  await page.screenshot({ path: info.outputPath("evening.png") });

  // On the other half of the earth it is winter then.
  await types(page, "North of the equator", "-37.5");
  await expect(sun).toHaveText("It is night.");
  await another(page, noon, evening);
  await page.keyboard.press("Escape");
  await press(page, "Undo");
  await expect(sun).toContainText("high in the north-west");
  await field(page, "Date").fill("2026-12-21");
  await field(page, "Date").press("Enter");
  await expect(sun).toHaveText("It is night.");
  await press(page, "Undo");
  await expect.poll(() => looks(page)).toBe(evening);

  // It begins as it is now, and goes on to what is said later.
  await field(page, "The hour changes over time").click();
  await expect(hours(page)).toHaveCount(1);
  await types(page, "Frame", "20");
  await types(page, "Hour", "22");
  await expect(hours(page)).toHaveCount(2);
  await expect(hours(page).nth(1)).toContainText("22:30");
  await types(page, "Frame", "10");
  await expect(field(page, "Hour")).toHaveValue("20");
  await expect(field(page, "Minute")).toHaveValue("30");
  await page.screenshot({ path: info.outputPath("dusk.png") });
  await hours(page).nth(1).getByRole("button", { name: "Take out" }).click();
  await expect(field(page, "Hour")).toHaveValue("18");
  await field(page, "The hour changes over time").click();
  await expect(hours(page)).toHaveCount(0);
  await types(page, "Frame", "0");
  await expect.poll(() => looks(page)).toBe(evening);
});

test("a sun that stands in the scene says where it is", async ({ page }) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await press(page, "New: 3D");
  await behind(page).selectOption("hour");
  const sun = page.locator("p[data-sun]");
  // For a moment it can still be what was said about the day before.
  await expect(sun).toContainText(/^The sun is .* A sun stands in the scene, and that one says/);
  const said = await sun.innerText();
  await types(page, "Hour", "20");
  await expect(field(page, "Hour")).toHaveValue("20");
  await expect(sun).toHaveText(said);
  const before = await another(page, "");
  await press(page, "Take out Sun");
  await expect(sun).not.toContainText("A sun stands in the scene");
  await expect(sun).not.toHaveText(said);
  await another(page, before);
});

test("half an hour can be typed, and stands for all of it", async ({ page }) => {
  await open(page);
  await behind(page).selectOption("hour");
  await types(page, "Minute", "30");
  await expect(field(page, "Minute")).toHaveValue("30");
  // A whole one leaves the minutes as they are.
  for (const [typed, hour, minute] of [
    ["7", "7", "30"],
    ["0.5", "0", "30"],
    ["6.25", "6", "15"],
    ["+1", "7", "15"],
  ] as const) {
    await types(page, "Hour", typed);
    await expect(field(page, "Hour")).toHaveValue(hour);
    await expect(field(page, "Minute")).toHaveValue(minute);
  }
  await types(page, "Hour", "-1");
  await expect(page.getByRole("alert").filter({ hasText: "876600 hours" })).toBeVisible();
  await expect(field(page, "Hour")).toHaveValue("7");
});

test("a moment of the film can be written as the shot on screen shows it", async ({ page }) => {
  await open(page);
  await press(page, "All commands");
  await field(page, "Command").selectOption("scene.setHour");
  const scene = "sc_01kdvdna02e008000000000002";
  const second = "sh_01kdvdna0qe00800000000000q";
  const answer = page.getByRole("status", { name: "Answer" });
  const says = async (args: object) => {
    await field(page, "Arguments").fill(JSON.stringify(args));
    await press(page, "Do");
    await expect(answer).toHaveText("Done: 1 changed");
  };
  await says({ scene, time: 36000, T: 705_600_000 });
  // Whoever means another shot says so.
  await says({ scene, time: 72000, T: 3 * 705_600_000, seenShot: second });
  await behind(page).selectOption("hour");
  await expect(hours(page).filter({ hasText: "10:00" })).toHaveCount(1);
  await expect(hours(page).filter({ hasText: "20:00" })).toHaveCount(1);
  await expect(hours(page).last()).toContainText("20:00");
});

test("a scene is as bright as its sky says until somebody says it", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  const follows = page.getByLabel("The exposure follows the sky");
  const exposed = page.locator("[data-exposed]");
  const said = field(page, "Exposure of the scene");
  await expect(follows).not.toBeChecked();
  await expect(said).toHaveValue("15");
  const day = await another(page, "");
  // The first hour comes with it, so that a night can be seen.
  await behind(page).selectOption("hour");
  await expect(follows).toBeChecked();
  await expect(said).toHaveCount(0);
  await expect(exposed).toContainText("Now it is 15.");
  await types(page, "Hour", "23");
  await expect(exposed).toContainText(/Now it is 0\.\d EV\./);
  const night = await another(page, day);
  await page.screenshot({ path: info.outputPath("night.png") });

  // Without it stays as it is now, whatever the hour is then.
  await follows.click();
  await expect(said).toHaveValue(/^0\.\d+$/);
  const by = await said.inputValue();
  await another(page, day);
  await types(page, "Hour", "12");
  await expect(said).toHaveValue(by);
  const white = await another(page, day, night);
  await press(page, "Fit to this picture");
  await expect.poll(async () => Number(await said.inputValue())).toBeGreaterThan(10);
  const fitted = await another(page, white, night);

  await press(page, "Night of a film");
  await expect(follows).toBeChecked();
  await expect(field(page, "Hour")).toHaveValue("23");
  await expect(rows(page).filter({ hasText: "Moonlight" })).toHaveCount(1);
  const film = await another(page, fitted, night);
  await page.screenshot({ path: info.outputPath("film.png") });
  await press(page, "Undo");
  await expect.poll(() => looks(page)).toBe(fitted);
  await press(page, "Day for night");
  await expect(said).toHaveValue("15.5");
  await another(page, film, fitted);
  await page.screenshot({ path: info.outputPath("day-for-night.png") });
});

test("the exposure says when there is no light to fit it to", async ({ page }) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await press(page, "New: 3D");
  await expect(behind(page)).toHaveValue("day");
  const why = page.locator("[data-exposed] [role=status]");
  await press(page, "Fit to this picture");
  await expect(page.getByLabel("Exposure of the scene")).not.toHaveValue("15");
  await expect(why).toHaveCount(0);
  await behind(page).selectOption("color");
  await field(page, "Color behind everything").fill("#000000");
  await types(page, "Daylight", "0");
  await rows(page).filter({ hasText: "Sun" }).click();
  await press(page, "All commands");
  await field(page, "Command").selectOption("placement.delete");
  await press(page, "Do");
  await expect(rows(page).filter({ hasText: "Sun" })).toHaveCount(0);
  // As soon as the picture is that dark.
  await expect(async () => {
    await press(page, "Fit to this picture");
    await expect(why).toHaveCount(1, { timeout: 500 });
  }).toPass();
  await expect(why).toHaveText("There is no light to measure in this picture.");
  // With light again it is not true any more.
  await types(page, "Daylight", "1");
  await expect(why).toHaveCount(0);
});

test("a sky is made of any suns, any air and any day", async ({ page }, info) => {
  test.setTimeout(100_000);
  await open(page);
  await behind(page).selectOption("hour");
  const made = page.getByText(/^Made of: /);
  await made.click();
  await expect(made).toHaveText("Made of: Earth, 1 sun");
  const earth = await another(page, "");
  await press(page, "Two suns");
  await expect(made).toHaveText("Made of: Two suns, 2 suns");
  const two = await another(page, earth);
  await page.screenshot({ path: info.outputPath("two.png") });

  // Each has its own way, which is said in the words of a day.
  const white = page.getByRole("group", { name: "White sun" });
  await expect(white).toContainText("55° high now");
  await expect(white).toContainText("down at ");
  const every = white.getByLabel("Once around in");
  await every.fill("40");
  await every.press("Enter");
  await expect(white).not.toContainText("55° high now, down at 18");
  await white.getByRole("button", { name: "Take out White sun" }).click();
  await expect(made).toHaveText("Made of: Two suns, 1 sun");
  await another(page, earth, two);

  // One more, which goes up while the scene runs.
  await press(page, "One more sun");
  const mine = page.getByRole("group", { name: "sun", exact: true });
  await mine.getByLabel("High", { exact: true }).fill("10");
  await mine.getByLabel("High", { exact: true }).press("Enter");
  await expect(mine).toContainText("10° high now");
  await mine.getByLabel("It changes over time").click();
  await expect(mine.getByRole("list")).toContainText("10° high");
  await mine.getByRole("button", { name: "Take out", exact: true }).click();
  await expect(mine.getByRole("list")).toHaveCount(0);

  // Without air there is nothing that is bright beside the suns.
  const air = page.getByLabel("There is air");
  await air.click();
  await expect(page.getByLabel("Air gets thinner every")).toHaveCount(0);
  const black = await another(page, earth, two);
  await page.screenshot({ path: info.outputPath("no-air.png") });
  await air.click();
  await another(page, black);

  // It can be kept, and taken in any other scene.
  await field(page, "What to call this sky").fill("Mine");
  await press(page, "Keep as one to take");
  await press(page, "Earth");
  await expect(made).toHaveText("Made of: Earth, 1 sun");
  await expect.poll(() => looks(page)).toBe(earth);
  await press(page, "Mine");
  await expect(made).toHaveText("Made of: Mine, 2 suns");

  // Whoever takes a name that is there is told what happens to that.
  const name = field(page, "What to call this sky");
  const keep = page.getByRole("button", { name: "Keep as one to take" });
  await name.fill("earth");
  await expect(keep).toBeDisabled();
  await expect(page.getByText('"Earth" comes with the app')).toBeVisible();
  await name.fill("TWO Suns");
  await expect(keep).toBeDisabled();
  // What the app calls it inside is no name that anybody sees, and takes nothing away.
  await name.fill("moon");
  await press(page, "Keep as one to take");
  await expect(page.getByRole("button", { name: "moon", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "No air", exact: true })).toBeVisible();
  await name.fill("a/b");
  await expect(keep).toBeDisabled();
  await expect(page.getByText('it has a "/" in it')).toBeVisible();
  await press(page, "Earth");
  await name.fill("mine");
  await press(page, 'Put it in the place of "Mine"');
  await press(page, "Mars");
  await expect(made).toHaveText("Made of: Mars, 1 sun");
  await page.getByRole("button", { name: "mine", exact: true }).click();
  await expect.poll(() => looks(page)).toBe(earth);

  // What cannot be is gone from the field again.
  const rounds = page.getByLabel("Each time as strong").first();
  await rounds.evaluate((field) => field.setAttribute("data-before", ""));
  await rounds.fill("1, 0.35");
  await rounds.press("Enter");
  // It is another field once that is so.
  await expect(page.locator("[data-before]")).toHaveCount(0);
  for (const typed of ["-1", "abc"]) {
    await rounds.fill(typed);
    await rounds.press("Enter");
    await expect(rounds).toHaveValue("1, 0.35");
    await expect(page.getByRole("alert")).toHaveCount(1);
  }
});
