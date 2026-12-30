import { expect, type Page, test } from "@playwright/test";

const alerts = (page: Page) => page.getByRole("alert");

/** Types it, and waits until it is there or somebody was told why not. */
async function type(page: Page, [label, nth]: [string, number], text: string) {
  const field = page.locator("[data-panel=values]").getByLabel(label, { exact: true }).nth(nth);
  await field.fill(text);
  await field.press("Enter");
  let is = "";
  const ends = async () => {
    // All of it at once, or something comes in between.
    is = await field.evaluate((input: HTMLInputElement, text) => {
      const why = input.ownerDocument.querySelector("[role=alert]")?.textContent;
      if (why) return `no: ${why}`;
      const isThere = Number.parseFloat(input.value) === Number.parseFloat(text);
      return isThere && !input.hasAttribute("data-unsent") ? "yes" : "";
    }, text);
    return is;
  };
  await expect
    .poll(ends, { timeout: 5000 })
    .not.toBe("")
    .catch(() => {});
  return is;
}

for (const [project, name] of [
  ["every-field", "Box"],
  ["two-shots", "Camera A"],
  ["every-field", "Sun"],
] as const) {
  test(`${name} takes a number as it is, or says why not`, async ({ page }) => {
    test.setTimeout(240_000);
    await page.goto("/");
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
    await page.getByLabel("Open a project folder").setInputFiles(`tests/projects/${project}`);
    const list = page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
    await list.filter({ hasText: name }).first().click();
    const all = page.locator(
      "[data-panel=values] input:not([type=checkbox], [type=color], [type=range])",
    );
    await expect(
      page.locator("[data-panel=values]").getByLabel("turn x", { exact: true }),
    ).toBeVisible();
    // Some of them are only seen once somebody opens what they are in.
    await page.locator("[data-panel=values] details").evaluateAll((all) => {
      for (const is of all) (is as HTMLDetailsElement).open = true;
    });
    const fields = await all.evaluateAll((all) =>
      (all as HTMLInputElement[]).map((is) => [is.getAttribute("aria-label") ?? "", is.value]),
    );
    const silent: string[] = [];
    let numbers = 0;
    for (const [at, [label = "", value = ""]] of fields.entries()) {
      // Names and times are not numbers.
      if (!label || !/^-?[\d.]+$/.test(value)) continue;
      // Nothing changes that layer.
      if (label === "Layer 1 %") continue;
      numbers += 1;
      const field: [string, number] = [
        label,
        fields.slice(0, at).filter(([one]) => one === label).length,
      ];
      for (const typed of ["1000000000000", "-1000000000000"]) {
        const is = await type(page, field, typed);
        if (!is) silent.push(`${label}: ${typed}`);
        // Back to what it was, and with that nobody is told anything any more.
        await type(page, field, `${value} `);
        await expect(alerts(page)).toHaveCount(0);
      }
    }
    expect(silent).toEqual([]);
    expect(numbers).toBeGreaterThan(9);
  });
}

test("what does not belong to a value is said where it is typed", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  const enter = async (name: string, text: string) => {
    const field = page.getByLabel(name, { exact: true });
    await field.fill(text);
    await field.press("Enter");
    return field;
  };
  const turn = await enter("turn ± °", "181");
  await expect(alerts(page)).toContainText("0 to 180 degrees");
  await expect(turn).toHaveValue("0");
  await expect(await enter("size ± %", "95")).toHaveValue("0");
  await expect(alerts(page)).toContainText("0 to 90%");
  await expect(await enter("size ± %", "20")).toHaveValue("20");
  await expect(alerts(page)).toHaveCount(0);

  await page.locator('[data-do="export.open"]').first().click();
  await page.getByRole("combobox", { name: "What", exact: true }).selectOption("range");
  await expect(await enter("to", "2:00:00")).toHaveValue("00:00:03:23");
  await expect(alerts(page)).toContainText("the film goes from 00:00:00:00 to 00:00:03:23");
  await expect(await enter("From", "1:00")).toHaveValue("00:00:01:00");
  await expect(alerts(page)).toHaveCount(0);
});
