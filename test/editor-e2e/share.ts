// Gives every machine as much to do as the others, by how long each test took the last time. Says
// the tests of one of them: node test/editor-e2e/share.ts 2/10 [what "playwright test --list" said]
import { readFileSync } from "node:fs";

const [part = 1, parts = 1] = (process.argv[2] ?? "1/1").split("/").map(Number);
const list = readFileSync(process.argv[3] ?? 0, "utf8");
/** The seconds of an average test of each file, and of the long ones by themselves. */
const took: Record<string, number> = JSON.parse(
  readFileSync(new URL("seconds.json", import.meta.url), "utf8"),
);
/** What counts for a test of a file that nobody measured yet. */
const USUAL = 15;

const tests = list.split("\n").flatMap((line) => {
  const [project, place, ...title] = line.trim().split(" › ");
  const file = place?.split(":")[0];
  if (!project?.startsWith("[") || !file) return [];
  const seconds = took[[project, file, ...title].join(" › ")] ?? took[`${project} › ${file}`];
  return [{ line: line.trim(), seconds: seconds ?? USUAL }];
});
if (!tests.length) throw new Error(`no tests in the list: ${list.slice(0, 1000)}`);
const machines = Array.from({ length: parts }, () => ({ lines: [] as string[], seconds: 0 }));
// Whoever has the least so far gets the next one, the longest first.
for (const { line, seconds } of tests.toSorted((a, b) => b.seconds - a.seconds)) {
  const least = machines.reduce((least, one) => (one.seconds < least.seconds ? one : least));
  least.lines.push(line);
  // Even a test that is skipped takes a moment.
  least.seconds += Math.max(seconds, 0.05);
}
console.error(machines.map(({ lines, seconds }) => `${lines.length}: ${seconds.toFixed(0)} s`));
console.log(machines[part - 1]?.lines.join("\n"));
