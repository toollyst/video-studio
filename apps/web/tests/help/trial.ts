import { readdirSync, readFileSync } from "node:fs";
import type { Page } from "@playwright/test";

const ASSETS = "apps/web/dist/assets";
const TRIAL = "packages/editor/wasm-checks/kino_bg.wasm";

/** What the compiler named with a number of its own, by what stands before that number. */
function numbered(wasm: Buffer): Map<string, string[]> {
  const all = new Map<string, string[]>();
  for (const { name } of WebAssembly.Module.exports(new WebAssembly.Module(new Uint8Array(wasm)))) {
    const [, before = "", number] = /^(.*\D)(\d+)$/.exec(name) ?? [];
    if (number) all.set(before, [...(all.get(before) ?? []), name]);
  }
  for (const names of all.values()) names.sort((a, b) => a.length - b.length || (a < b ? -1 : 1));
  return all;
}

/**
 * The page with an engine that also knows ways of calculating that nobody gets, to try how one
 * is changed. Call it before the page is opened.
 */
export async function trial(page: Page) {
  const usual = readdirSync(ASSETS).find((name) => /^kino_bg-.*\.wasm$/.test(name));
  const [theirs, wasm] = [readFileSync(`${ASSETS}/${usual}`), readFileSync(TRIAL)];
  const others = numbered(wasm);
  const pairs = [...numbered(theirs)].flatMap(([before, names]) =>
    names.map((name, at) => [name, others.get(before)?.[at] ?? name] as const),
  );
  const names = new Map(pairs);
  await page.route(/\/kino_bg-[^/]*\.wasm$/, (route) =>
    route.fulfill({ body: wasm, contentType: "application/wasm" }),
  );
  await page.route(/\/worker-[^/]*\.js$/, async (route) => {
    const response = await route.fetch();
    const body = (await response.text()).replace(/\bwasm_bindgen\w+/g, (is) => names.get(is) ?? is);
    await route.fulfill({ response, body });
  });
}
