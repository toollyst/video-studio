import { expect, type Locator, type Page } from "@playwright/test";

/**
 * Writes down everything that this attribute of it says from now on. A look now and then would
 * miss what is only there for a moment.
 */
export async function said(of: Locator, attribute: string) {
  const all = await of.evaluateHandle((one, attribute) => {
    const all: (string | null)[] = [];
    const look = () => all.push(one.getAttribute(attribute));
    new MutationObserver(look).observe(one, { attributeFilter: [attribute] });
    return all;
  }, attribute);
  return () => all.evaluate((all) => [...all]);
}

/**
 * Does what stops the engine, and waits until the page has opened another one by itself.
 */
export async function again(page: Page, stops: () => Promise<unknown>) {
  const states = await said(page.locator("main"), "data-state");
  await stops();
  await expect.poll(states, { timeout: 10_000 }).toEqual(["reopening", "ready"]);
}

/**
 * Takes the graphics card away, and waits until every picture has a canvas of the next one. The
 * engine is still the same, and never stops for that.
 */
export async function cardBack(page: Page, stops: () => Promise<unknown>, timeout = 10_000) {
  const states = await said(page.locator("main"), "data-state");
  const canvas = page.locator("[data-panel=view] canvas[data-view=main]");
  const before = Number(await canvas.getAttribute("data-of-card"));
  await stops();
  await expect(canvas).toHaveAttribute("data-of-card", `${before + 1}`, { timeout });
  await expect(canvas).toHaveAttribute("data-stamp", /./, { timeout });
  expect(await states()).toEqual([]);
}
