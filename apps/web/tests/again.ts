import { expect, type Page } from "@playwright/test";

/**
 * Does what stops the engine, and waits until the page has opened another one by itself. All that
 * the page says meanwhile is written down, because it opens in half a second and a look now and
 * then would miss that.
 */
export async function again(page: Page, stops: () => Promise<unknown>) {
  const said = await page.locator("main").evaluateHandle((main) => {
    const said: (string | undefined)[] = [];
    const look = () => said.push(main.dataset.state);
    new MutationObserver(look).observe(main, { attributeFilter: ["data-state"] });
    return said;
  });
  await stops();
  await expect
    .poll(() => said.evaluate((said) => [...said]), { timeout: 10_000 })
    .toEqual(["reopening", "ready"]);
}
