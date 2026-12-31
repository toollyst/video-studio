import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const part = (page: Page, name: string) => page.locator(`fieldset[data-part="${name}"]`);
const attach = async (page: Page, what: string) => {
  await page.getByRole("button", { name: "+ Attach" }).click();
  await page.getByRole("button", { name: `Attach ${what}`, exact: true }).click();
};

const make = async (page: Page, what: string, called: string) => {
  await page.getByRole("button", { name: "+ Make" }).click();
  await page.getByRole("button", { name: what, exact: true }).click();
  const name = page.getByLabel("Name of the new one");
  await name.fill(called);
  await name.press("Enter");
  await page.getByRole("button", { name: `${called} (prop)` }).click();
};

test("a torch is put together out of nothing, changed and taken apart", async ({ page }) => {
  await page.goto("/");
  await make(page, "Empty", "Torch");
  const values = page.locator("[data-panel=values]");
  await expect(values).toContainText("It is empty");
  await expect(values.getByRole("group", { name: "Surface" })).toHaveCount(0);

  await attach(page, "cylinder");
  // The only one is what the entity is, so there is nothing around it.
  await expect(values.getByLabel("Made as")).toHaveValue("cylinder");
  await expect(values.locator("[data-part]")).toHaveCount(0);
  await attach(page, "spotlight");
  await expect(values.locator("[data-part]")).toHaveCount(2);
  const [body, beam] = [part(page, "main"), part(page, "light")];
  await expect(beam.getByLabel("Shines as")).toHaveValue("spot");
  // Each has its own values, also where they are called the same.
  await body.getByLabel("radius", { exact: true }).fill("0.05");
  await body.getByLabel("radius", { exact: true }).press("Enter");
  await beam.getByLabel("Cone", { exact: true }).fill("30");
  await beam.getByLabel("Cone", { exact: true }).press("Enter");
  await expect(beam).toContainText("dark beyond 30°");

  await beam.getByText("Where it is in Torch").click();
  const up = beam.getByLabel("part y", { exact: true });
  await up.fill("0.6");
  await up.press("Enter");
  // It shines to where the front is.
  await expect(beam.getByLabel("part turn y", { exact: true })).toHaveValue(/^-?180/);
  const turn = beam.getByLabel("part turn x", { exact: true });
  await turn.fill("100");
  await turn.press("Enter");
  // Beyond a right angle it could be written in another way, and stays as it was typed.
  await expect(turn).toHaveValue(/^100/);
  await beam.getByLabel("Goes along with").selectOption("main");
  const said = async () => {
    const all = JSON.parse(await call(page, "project.outline"));
    return all.entities.find((one: { name: string }) => one.name === "Torch");
  };
  await expect
    .poll(async () => (await said()).parts[1])
    .toMatchObject({ p: [0, 0.6, 0], turn: { e: [100, -180, 0] }, parent: "main", on: true });
  await expect.poll(async () => (await said()).parts[1].body.cone).toBe(30);
  expect((await said()).parts[0].body.radius).toBe(0.05);

  await beam.getByLabel("Is there").click();
  await expect(beam.locator("legend")).toHaveText("light · light · off");
  await beam.getByRole("button", { name: "Detach light" }).click();
  await expect(values.locator("[data-part]")).toHaveCount(0);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(beam.locator("legend")).toHaveText("light · light · off");
});

test("every shape of an entity can look like something of its own", async ({ page }) => {
  await page.goto("/");
  await make(page, "Box", "Car");
  await attach(page, "ball");
  const values = page.locator("[data-panel=values]");
  const [first, own] = [
    values.getByRole("group", { name: "Surface", exact: true }),
    values.getByRole("group", { name: "Surface shape", exact: true }),
  ];
  await own.getByLabel("Metal", { exact: true }).fill("1");
  await own.getByLabel("Metal", { exact: true }).press("Enter");
  await expect(own.getByLabel("Metal", { exact: true })).toHaveValue(/^1/);
  await expect(first.getByLabel("Metal", { exact: true })).toHaveValue(/^0/);
  await expect(own.getByRole("button", { name: "Reset", exact: true })).toBeEnabled();
  await expect(first.getByRole("button", { name: "Reset", exact: true })).toBeDisabled();
  await own.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(own.getByLabel("Metal", { exact: true })).toHaveValue(/^0/);
  await expect(own.getByRole("button", { name: "Reset", exact: true })).toBeDisabled();
});
