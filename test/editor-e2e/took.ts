// Notes for share.ts how long the tests took, from the report of a run. What was not in it stays:
// node test/editor-e2e/took.ts report.json
import { readFileSync, writeFileSync } from "node:fs";

type Spec = {
  title: string;
  file: string;
  tests: { projectName: string; results: { duration: number }[] }[];
};
type Suite = { title: string; suites?: Suite[]; specs?: Spec[] };

/** A test that takes so many seconds stands there by itself. */
const LONG = 45;
const report: { suites: Suite[] } = JSON.parse(readFileSync(process.argv[2] ?? "", "utf8"));
const notes = new URL("seconds.json", import.meta.url);
const took: Record<string, number> = JSON.parse(readFileSync(notes, "utf8"));
const files = new Map<string, number[]>();
const walk = (suite: Suite, above: string[]) => {
  for (const one of suite.suites ?? []) walk(one, [...above, one.title]);
  for (const { file, title, tests } of suite.specs ?? [])
    for (const { projectName, results } of tests) {
      const seconds = results.reduce((sum, { duration }) => sum + duration / 1000, 0);
      const name = `[${projectName}] › ${file}`;
      if (seconds >= LONG) took[[name, ...above, title].join(" › ")] = Math.round(seconds);
      else files.set(name, [...(files.get(name) ?? []), seconds]);
    }
};
for (const suite of report.suites) walk(suite, []);
for (const [name, all] of files)
  took[name] = Number((all.reduce((a, b) => a + b) / all.length).toFixed(1));
const sorted = Object.fromEntries(Object.entries(took).toSorted(([a], [b]) => (a < b ? -1 : 1)));
writeFileSync(notes, `${JSON.stringify(sorted, null, 2)}\n`);
