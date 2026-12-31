import type { Page } from "@playwright/test";

/** One of the two workers: the engine, or the one that saves. */
export function worker(page: Page, is: "worker" | "saver") {
  const found = page.workers().findLast((worker) => worker.url().includes(`/${is}-`));
  if (!found) throw new Error(`there is no ${is}`);
  return found;
}

/** Comes back when all that was on its way to the engine is done, and what comes of it is shown. */
export async function settled(page: Page) {
  for (let times = 0; times < 2; times++) {
    await worker(page, "worker").evaluate(() => new Promise((go) => setTimeout(go)));
    await page.evaluate(
      () => new Promise((next) => requestAnimationFrame(() => requestAnimationFrame(next))),
    );
  }
}

/** Runs this in every worker that saves, before anything else in there. */
export async function inSaver(page: Page, code: string) {
  await page.context().route(/\/saver-.*\.js$/, async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${code}\n${await response.text()}` });
  });
}

/** Every flush takes so many milliseconds, and it is written down for `flushed`. */
export const flushSlowly = (page: Page, ms: number) =>
  inSaver(
    page,
    `self.flushed=[];let wrote=0;const files=FileSystemSyncAccessHandle.prototype;
    const {write,flush}=files;
    files.write=function(bytes,how){
      for(const [,n] of new TextDecoder().decode(bytes).matchAll(/"n(\\d+)"/g))
        wrote=Math.max(wrote,n);
      return write.call(this,bytes,how)};
    files.flush=function(){const n=wrote;const end=performance.now()+${ms};
      while(performance.now()<end);flush.call(this);
      self.flushed.push([n,performance.timeOrigin+performance.now()])};`,
  );

/** For every flush the highest number in a name, like "n7", that was written, and its end. */
export const flushed = (page: Page): Promise<[n: number, when: number][]> =>
  worker(page, "saver").evaluate(() => Reflect.get(self, "flushed"));
