import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { JobList } from "../src/bridge/job-list.ts";
import { Jobs, type Work } from "../src/bridge/jobs.ts";
import type { Ask, Job } from "../src/bridge/messages.ts";
import { Channel } from "./line.ts";

let told: Job[][] = [];
let took: number[] = [];
beforeEach(() => {
  [told, took] = [[], []];
  vi.stubGlobal("MessageChannel", Channel);
});
afterEach(() => {
  // Where a test fails, its jobs would go on without an end.
  for (const jobs of rows.splice(0)) jobs.busy = true;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const rows: Jobs[] = [];
function row(): Jobs {
  const jobs = new Jobs({
    tell: (jobs) => told.push(structuredClone(jobs)),
    made: () => {},
    broke: () => false,
    pace: () => ({ took: (ms) => took.push(ms), left: () => undefined, free: () => {} }),
  });
  rows.push(jobs);
  return jobs;
}
const about = (id: string) => ({ id, kind: "calc", title: id, total: 0 }) as const;
const tick = () => new Promise((done) => setImmediate(done));
const states = () => told.at(-1)?.map(({ state }) => state);
/** Chance that is the same every time. */
let seed = 1;
const dice = (sides: number) => {
  seed = (seed * 48_271) % 0x7fffffff;
  return seed % sides;
};

test("a job never goes on for long, and whoever asks waits for one piece at most", async () => {
  const jobs = row();
  const [pieces, given, late]: [number[], number[], number[]] = [[], [], []];
  const step: Work["step"] = async (until) => {
    let [last, used] = [performance.now(), 0];
    given.push(until - last);
    if (dice(3) === 0) {
      const piece = pieces.length;
      setImmediate(() => late.push(pieces.length - piece));
    }
    do {
      for (const end = last + 1; last < end; ) {
        const now = performance.now();
        // When the clock jumps, this computer did something else in between.
        if (now - last < 0.1) used += now - last;
        last = now;
      }
    } while (last < until);
    pieces.push(used);
    return "more";
  };
  jobs.add(about("a"), () => ({ step, free: () => {} }));
  await vi.waitFor(() => expect(pieces.length).toBeGreaterThan(200), 5000);
  // While somebody waits for an answer nothing begins.
  jobs.busy = true;
  await tick();
  const { length } = pieces;
  for (let n = 0; n < 5; n++) await tick();
  expect(pieces).toHaveLength(length);
  jobs.busy = false;
  await vi.waitFor(() => expect(pieces.length).toBeGreaterThan(length));
  jobs.drop("a");
  expect(Math.max(...given)).toBeLessThanOrEqual(5);
  const late95 = pieces.toSorted((a, b) => a - b)[Math.floor(pieces.length * 0.95)];
  expect(late95).toBeLessThanOrEqual(6);
  expect(late.length).toBeGreaterThan(20);
  expect(Math.max(...late)).toBe(1);
});

test("jobs end in the order that they were put into last", async () => {
  for (let round = 0; round < 50; round++) {
    const jobs = row();
    const order = ["a", "b", "c", "d", "e"];
    for (const id of order) {
      let steps = 2 + dice(6);
      const step = async () => (--steps > 0 ? "more" : "done") as "more" | "done";
      jobs.add(about(id), () => ({ step, free: () => expect(order.shift()).toBe(id) }));
    }
    while (order.length > 0) {
      await tick();
      const [job = "", before] = [order[dice(5)], order[dice(7)]];
      if (dice(3) > 0 || !job) continue;
      if (job !== before) {
        order.splice(order.indexOf(job), 1);
        order.splice(before ? order.indexOf(before) : order.length, 0, job);
      }
      const args = before ? { job, before } : { job };
      expect(jobs.do({ name: "job.reorder", args })).toBeUndefined();
    }
    const ended = told.splice(0).flatMap((jobs) => jobs.filter(({ state }) => state === "done"));
    expect(ended).toHaveLength(5);
    expect(jobs.do({ name: "job.pause", args: { job: "a" } })).toHaveProperty("refused");
  }
});

test("nothing begins while a film plays, and time that others need does not count", async () => {
  let clock = 0;
  vi.spyOn(performance, "now").mockImplementation(() => clock);
  const jobs = row();
  let [steps, count] = [0, 0];
  const rests: boolean[] = [];
  let finish = () => {};
  jobs.add(about("a"), (says) => ({
    step: async (_, rested) => {
      steps++;
      rests.push(rested);
      await new Promise<void>((done) => {
        finish = done;
      });
      says.done(++count, 9);
      return "more";
    },
    free: () => {},
  }));
  jobs.add(about("b"), () => ({ step: async () => "done", free: () => {} }));
  const settle = async () => {
    for (let n = 0; n < 5; n++) await tick();
  };
  await settle();
  clock += 100;
  jobs.waits = "the film is playing";
  expect(told.at(-1)?.[0]).toMatchObject({ state: "waiting", why: "the film is playing" });
  clock += 60_000;
  finish();
  await settle();
  expect([steps, states()]).toEqual([1, ["waiting", "waiting"]]);
  jobs.waits = undefined;
  await settle();
  clock += 40;
  jobs.do({ name: "job.pause", args: { job: "a" } });
  clock += 60_000;
  expect(states()).toEqual(["paused", "running"]);
  jobs.do({ name: "job.resume", args: { job: "a" } });
  clock += 60;
  finish();
  await settle();
  expect([steps, rests, took]).toEqual([3, [false, true, true], [100, 100]]);
});

test("the page keeps twenty that ended, and what failed can be done again", async () => {
  const [asks, saved]: [Ask[], string[]] = [[], []];
  const list = new JobList((_, name) => saved.push(name));
  const older = list.use(async () => "");
  const lose = list.use(async (ask) => {
    asks.push(ask);
    return "";
  });
  const film = {
    film: "fi_1",
    width: 64,
    height: 36,
    as: "video",
    draws: { samples: 1, ways: 0 },
  } as const;
  const ids: string[] = [];
  const job = (id: string, state: Job["state"]): Job => {
    const canCancel = state === "running";
    return { id, kind: "export", title: id, done: 0, total: 1, state, canCancel };
  };
  for (let n = 0; n < 25; n++) {
    await list.add(film, `Film ${n}`);
    const { id = "" } = asks.at(-1) as { id?: string };
    ids.push(id);
    if (n % 2) list.made(id, new Blob());
    list.heard([job(id, n % 2 ? "done" : "failed"), job("jb_other", "waiting")]);
  }
  expect(asks.at(-1)).toMatchObject({ do: "addJob", ...film });
  expect((asks.at(-1) as { title?: string }).title).toMatch(/^Film 24\.mp4, as of \d\d:\d\d$/);
  expect(saved).toHaveLength(12);
  expect(list.value.map(({ id }) => id)).toEqual(["jb_other", ...ids.toReversed().slice(0, 20)]);
  expect(list.file(ids[1] ?? "")).toBeUndefined();
  expect(list.file(ids[23] ?? "")).toMatchObject({ name: "Film 23.mp4" });

  const [failed = "", done = ""] = [ids[24], ids[23]];
  expect(await list.do("job.retry", { job: done })).toHaveProperty("refused");
  expect(await list.do("job.pause", { job: failed })).toHaveProperty("refused");
  expect(await list.do("job.retry", { job: "jb_no" })).toMatchObject({
    refused: { code: "unknownId" },
  });
  expect(await list.do("job.retry", { job: failed }, "New name")).toBeUndefined();
  expect(list.value.some(({ id }) => id === failed)).toBe(false);
  const again = asks.at(-1) as unknown as Job;
  expect(again).toMatchObject({ title: expect.stringMatching(/^New name\.mp4/), ...film });
  // Its pictures instead are those of the same film at the same size.
  await list.do("job.retry", { job: ids[22] ?? "", as: "pictures" }, "New name");
  const title = expect.stringMatching(/^New name-pictures\.zip/);
  expect(asks.at(-1)).toMatchObject({ ...film, title, as: "pictures" });

  // Nothing comes of one that is cancelled, also when the engine does not know that yet.
  await list.do("job.cancel", { job: "jb_other" });
  list.heard([job("jb_other", "done"), job(again.id, "running")]);
  expect(list.value[0]?.id).toBe(again.id);
  older("one that nobody uses any more");
  expect(list.value[0]?.state).toBe("running");
  list.heard([job("jb_small", "failed"), job(again.id, "running")]);
  expect(await list.do("job.retry", { job: "jb_small" })).toMatchObject({
    refused: { say: expect.stringContaining("by itself") },
  });
  lose("the engine stopped: no luck");
  expect(list.value[0]).toMatchObject({ state: "failed", why: "the engine stopped: no luck" });
  expect(await list.do("job.retry", { job: again.id })).toHaveProperty("refused");
  expect(list.value[0]?.id).toBe(again.id);
});
