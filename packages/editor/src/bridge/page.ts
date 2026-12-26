/** How long the server has to say which version it has, in milliseconds. */
const PATIENCE = 5000;

/**
 * Whether the server has another version of this page by now. The files of this one can be gone
 * then. The browser keeps the page it gets here, so the next one to open is the new one.
 */
export async function isReplaced(): Promise<boolean> {
  const own = document.querySelector("script[src]")?.getAttribute("src");
  if (!own) return false;
  try {
    const signal = AbortSignal.timeout(PATIENCE);
    const page = await fetch(location.href, { cache: "no-cache", signal });
    return page.ok && !(await page.text()).includes(own);
  } catch {
    return false;
  }
}

/** Whether the page was just loaded anew, so that doing it again brings nothing. */
export function wasReloaded(): boolean {
  const [how] = performance.getEntriesByType("navigation") as PerformanceNavigationTiming[];
  return how?.type === "reload";
}
