import { expect, type Page, test } from "@playwright/test";

async function open(page: Page, project: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(`tests/projects/${project}`);
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
}

const films = (page: Page) => page.getByRole("combobox", { name: "Film", exact: true });
const show = (page: Page) => page.getByRole("combobox", { name: "Show", exact: true });
const shots = (page: Page) => page.locator("[data-shot]");
const undo = (page: Page) => page.locator('[data-do="history.undo"]').first();
const field = (page: Page, name: string) =>
  page.getByRole("group", { name: "All fields" }).getByLabel(name, { exact: true });
const seen = (box: ReturnType<typeof films>) => box.getByRole("option", { selected: true });
async function lookAround(page: Page) {
  await page.locator("[data-panel=view] canvas").hover();
  // Before the first picture of a project there is nothing to look around in yet.
  await expect(async () => {
    await page.mouse.wheel(0, -500);
    await expect(page.getByText("Free view")).toBeVisible({ timeout: 500 });
  }).toPass({ timeout: 10_000 });
}

test("a second film is made of its own shots", async ({ page }) => {
  await open(page, "two-shots");
  await expect(films(page).getByRole("option")).toHaveText(["Film"]);
  await expect(shots(page)).toHaveCount(2);

  await page.getByRole("button", { name: "New film" }).click();
  await expect(seen(films(page))).toHaveText("Film 2");
  await expect(films(page).getByRole("option")).toHaveText(["Film", "Film 2"]);
  await expect(page.getByRole("group", { name: "Shots" })).toContainText("No shots yet");
  // The scene stays on screen, and an empty film is nothing to look at.
  await expect(seen(show(page))).toHaveText("001 Scene 1");
  await expect(show(page).getByRole("option")).toHaveText(["Film", "001 Scene 1"]);

  await page.getByRole("button", { name: "Make a shot" }).click();
  await expect(shots(page)).toHaveCount(1);
  await expect(seen(show(page))).toHaveText("Film 2");
  await page.getByRole("button", { name: "+ Shot" }).click();
  await expect(shots(page)).toHaveCount(2);

  // Each film has its own size, and looking at a scene does not change which one it is.
  await page.getByRole("combobox", { name: "Aspect" }).selectOption("9:16");
  await show(page).selectOption("001 Scene 1");
  await expect(seen(films(page))).toHaveText("Film 2");
  await expect(page.getByRole("combobox", { name: "Aspect" })).toHaveValue("9:16");
  await show(page).selectOption("Film");
  await expect(seen(films(page))).toHaveText("Film");
  await expect(page.getByRole("combobox", { name: "Aspect" })).toHaveValue("16:9");
  await expect(shots(page)).toHaveCount(2);
});

test("the film that was made is gone when that is taken back", async ({ page }) => {
  await open(page, "two-shots");
  await page.getByRole("button", { name: "New film" }).click();
  await expect(seen(films(page))).toHaveText("Film 2");
  await undo(page).click();
  await expect(films(page).getByRole("option")).toHaveText(["Film"]);
  await expect(shots(page)).toHaveCount(2);
  // The scene was only seen because there was nothing in the other one.
  await expect(seen(show(page))).toHaveText("Film");
  await expect(page.getByRole("button", { name: "Play", exact: true })).toBeEnabled();

  // When it is there again, somebody has to choose it again.
  await shots(page).first().click();
  await page.locator('[data-do="history.redo"]').first().click();
  await expect(films(page).getByRole("option")).toHaveText(["Film", "Film 2"]);
  await expect(seen(films(page))).toHaveText("Film");
  await expect(shots(page).first()).toHaveAttribute("aria-pressed", "true");
});

test("the way back from looking around chooses no film", async ({ page }) => {
  await open(page, "two-shots");
  const press = (name: string) => page.getByRole("button", { name, exact: true }).click();
  // The second shot has another camera than the first, and stands still in its scene.
  await shots(page).last().click();
  await lookAround(page);
  await press("New film");
  await page.getByLabel("Timecode").fill("7s");
  await page.keyboard.press("Enter");
  await expect(page.getByLabel("Timecode")).toHaveValue("00:00:07:00");
  await press("Back");
  const camera = page.getByRole("combobox", { name: "Camera", exact: true });
  await expect(camera).toHaveValue("pl_01kdvdna0de00800000000000d");
  await expect(page.getByLabel("Timecode")).toHaveValue("00:00:02:12");
  await expect(seen(films(page))).toHaveText("Film 2");
  await press("Make a shot");
  await expect(seen(show(page))).toHaveText("Film 2");
  await expect(shots(page)).toHaveCount(1);

  // Also where nothing but a scene was seen before.
  page.once("dialog", (lose) => lose.accept());
  await press("New: 3D");
  await expect(seen(films(page))).toHaveText("Film");
  await shots(page).click();
  await page.keyboard.press("Delete");
  await press("New film");
  await lookAround(page);
  await press("Back");
  await expect(page.getByText("Free view")).toHaveCount(0);
  await expect(seen(films(page))).toHaveText("Film 2");
  await press("Make a shot");
  await expect(seen(show(page))).toHaveText("Film 2");
});

/** Lets the shots of the first film change. It has to be seen in "Inside the project". */
async function unlock(page: Page) {
  await page.getByRole("button", { name: "Film Film", exact: true }).click();
  await field(page, "lock").fill("");
  await field(page, "lock").press("Enter");
  await expect(field(page, "lock")).not.toHaveAttribute("data-unsent");
}

test("it is the first film until somebody chooses another", async ({ page }) => {
  await open(page, "every-field");
  await page.getByText("Inside the project").click();
  await unlock(page);
  await page.getByText("In the film", { exact: true }).first().click();
  for (const left of [1, 0]) {
    await page.getByRole("button", { name: `Shot 001-00${2 - left}0` }).click();
    await field(page, "off").fill("true");
    await field(page, "off").press("Enter");
    await expect(shots(page)).toHaveCount(left);
  }
  await expect(seen(show(page))).toHaveText("001 Scene 1");
  await expect(seen(films(page))).toHaveText("Film");
  // The fields of its shot go with it.
  await films(page).selectOption("Trailer");
  await expect(page.getByRole("group", { name: "All fields" })).toHaveCount(0);

  // Also when it is opened like that. A new shot goes into the film that is there.
  await expect(page.locator("[data-saved]")).toHaveText(/^Saved/);
  await page.reload();
  await expect(films(page).getByRole("option")).toHaveText(["Film", "Trailer"]);
  await expect(shots(page)).toHaveCount(0);
  await expect(seen(show(page))).toHaveText("001 Scene 1");
  await lookAround(page);
  await page.getByRole("button", { name: "+ Shot" }).click();
  await expect(shots(page)).toHaveCount(1);
  await expect(seen(films(page))).toHaveText("Film");
  await expect(seen(show(page))).toHaveText("Film");
  await films(page).selectOption("Trailer");
  await expect(shots(page)).toHaveText([/001-0010/]);
});

test("nothing happens to what was chosen in another film", async ({ page }) => {
  await open(page, "every-field");
  for (const box of [films(page), show(page)]) {
    for (const what of ["[data-shot]", "[data-joint]"]) {
      await page.locator(what).first().click();
      await expect(page.locator(what).first()).toHaveAttribute("aria-pressed", "true");
      await box.selectOption("Trailer");
      await expect(shots(page)).toHaveCount(1);
      await expect(page.getByText("Nothing is chosen")).toBeVisible();
      await page.keyboard.press("Delete");
      await box.selectOption("Film");
      await expect(shots(page)).toHaveCount(2);
      await expect(page.locator(`${what}[aria-pressed=true]`)).toHaveCount(0);
    }
  }
  await expect(undo(page)).toBeDisabled();
});

test("everything of a film can be found and written", async ({ page }) => {
  await open(page, "every-field");
  await expect(films(page).getByRole("option")).toHaveText(["Film", "Trailer"]);
  await films(page).selectOption("Trailer");
  await expect(shots(page)).toHaveCount(1);

  await page.getByText("Inside the project").click();
  const all = page.getByRole("list", { name: "Films", exact: true });
  const fold = (name: string) => all.getByText(name, { exact: true });
  await fold("In the film").first().click();
  const list = (name: string) => page.getByRole("list", { name, exact: true });
  for (const [name, count] of [
    ["Sections", 2],
    ["Lines on top", 4],
    ["Transitions", 2],
    // Not the sound that says nothing but what is heard.
    ["Sound", 4],
  ] as const) {
    await fold(name).click();
    await expect(list(name).getByRole("listitem")).toHaveCount(count);
  }
  // Markers have a list of their own, in which all of them can be changed.
  await expect(fold("Markers")).toHaveCount(0);
  await list("Shots of the film").getByText("In the shot").nth(1).click();
  for (const name of ["Layers", "Notes", "Alternates", "Sources"]) await fold(name).click();
  await expect(list("Layers").getByRole("listitem")).toHaveText(["1", "Glow"]);
  await expect(list("Notes").getByRole("button")).toHaveText(["too dark"]);
  await expect(list("Alternates").getByRole("listitem")).toHaveText(["Wide"]);
  for (const name of ["Lines", "Scores", "Editions", "Approvals", "Tasks"]) {
    await expect(page.locator("summary", { hasText: new RegExp(`^${name}$`) })).toHaveCount(1);
  }

  // What a note says is written, and taken back.
  await list("Notes").getByRole("button").click();
  const text = field(page, "text");
  await expect(text).toHaveValue('"too dark"');
  await text.fill('"much too dark"');
  await text.press("Enter");
  await expect(list("Notes").getByRole("button")).toHaveText(["much too dark"]);
  await undo(page).click();
  await expect(text).toHaveValue('"too dark"');
  await expect(list("Notes").getByRole("button")).toHaveText(["too dark"]);

  await page.getByRole("button", { name: "Count missing words" }).click();
  await expect(page.getByText("2 of 12 missing, 3 in one language only")).toBeVisible();
  await page.getByLabel("Language").fill("");
  await page.getByRole("button", { name: "Count missing words" }).click();
  await expect(page.getByText('"language" is empty')).toBeVisible();
});

test("nothing but somebody's hand chooses another film", async ({ page }) => {
  await open(page, "every-field");
  // Nobody has chosen one so far, and now it is not the first one any more.
  await page.getByText("Inside the project").click();
  await unlock(page);
  await field(page, "order").fill('"a5"');
  await field(page, "order").press("Enter");
  await expect(films(page).getByRole("option")).toHaveText(["Trailer", "Film"]);
  await expect(seen(films(page))).toHaveText("Film");
  // Whoever wants to see nothing in particular sees the film that is chosen.
  await page.locator('[data-do="all.show"]').click();
  await page.getByLabel("Command", { exact: true }).selectOption("view.scene");
  await page.getByLabel("Arguments").fill('{"id":""}');
  await page.getByRole("button", { name: "Do", exact: true }).click();
  await expect(page.getByLabel("Answer")).not.toBeEmpty();
  await page.getByRole("button", { name: "+ Shot" }).click();
  await expect(shots(page)).toHaveCount(3);
  await expect(seen(films(page))).toHaveText("Film");

  // Another one is chosen before the next shot is there.
  await page.evaluate(() => {
    document.querySelector<HTMLElement>("[data-do='shot.add']")?.click();
    const box = document.querySelector<HTMLSelectElement>("[data-do='film.choose']");
    if (box) box.value = "fi_01kdvdna02e008000000000002";
    box?.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await page.getByText("In the film", { exact: true }).last().click();
  // One of them is off, and stands in no line.
  const inside = page.getByRole("list", { name: "Shots of the film" });
  await expect(inside.getByRole("button", { name: /^Shot / })).toHaveCount(5);
  await expect(page.getByText("Nothing is chosen")).toBeVisible();
  await expect(seen(films(page))).toHaveText("Trailer");

  // The same project once more begins with its first film again.
  page.once("dialog", (lose) => lose.accept());
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/every-field");
  await expect(films(page).getByRole("option")).toHaveText(["Film", "Trailer"]);
  await expect(seen(films(page))).toHaveText("Film");
});
