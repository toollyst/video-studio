import { isReplaced } from "../bridge/page.ts";

/**
 * Why the panels did not come, whatever the browser says about it. A new version of the page has
 * other files, and some browsers do not ask for a file again that did not come once.
 */
export const RELOAD = "; if it still does not come, save and reload the page";

/** The panels that come after the first picture. */
export async function fetchPanels() {
  try {
    return await import("../later.ts");
  } catch (error) {
    if (!(await isReplaced())) throw error;
    throw new Error("There is a newer version of this page");
  }
}

/** The film that comes with the program. It is only loaded when somebody is to see it. */
export async function example() {
  try {
    return await (await import("../example/example.ts")).example();
  } catch (error) {
    const why = error instanceof Error ? error.message : String(error);
    throw new Error(`The example could not be loaded: ${why}`);
  }
}
