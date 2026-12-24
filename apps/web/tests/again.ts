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
