// Writes what all machines found together into the summary of the run on GitHub, and fails when a
// test did not end as it should: node test/editor-e2e/summary.ts report.json
import { appendFileSync, readFileSync } from "node:fs";

type Result = { status: string; duration: number; error?: { message?: string } };
type Spec = {
  title: string;
  file: string;
  line: number;
  tests: { projectName: string; status: string; expectedStatus: string; results: Result[] }[];
};
type Suite = { title: string; suites?: Suite[]; specs?: Spec[] };

const report: { suites: Suite[]; errors: { message?: string }[] } = JSON.parse(
  readFileSync(process.argv[2] ?? "report.json", "utf8"),
);
const plain = (text = "") =>
  // biome-ignore lint/suspicious/noControlCharactersInRegex: that is how colors begin
  text.replace(/\u001b\[\d+m/g, "");
const count = { good: 0, known: 0, repaired: 0, failed: 0, skipped: 0 };
const files = new Map<string, number>();
const [wrong, repaired]: [string[], string[]] = [[], []];
const walk = (suite: Suite, above: string[]) => {
  for (const one of suite.suites ?? []) walk(one, [...above, one.title]);
  for (const spec of suite.specs ?? [])
    for (const { projectName, status, expectedStatus, results } of spec.tests) {
      const last = results.at(-1);
      const name = `${spec.file}:${spec.line} [${projectName}] ${[...above.slice(1), spec.title].join(" › ")}`;
      files.set(spec.file, (files.get(spec.file) ?? 0) + (last?.duration ?? 0) / 1000);
      if (status === "skipped") count.skipped++;
      else if (status === "expected") count[expectedStatus === "failed" ? "known" : "good"]++;
      else if (expectedStatus === "failed" && last?.status === "passed") {
        count.repaired++;
        repaired.push(name);
      } else {
        count.failed++;
        const why = plain(last?.error?.message).split("\n").filter(Boolean).slice(0, 2).join(" ");
        wrong.push(`${name}\n  ${last?.status}: ${why.slice(0, 300)}`);
      }
    }
};
for (const suite of report.suites) walk(suite, [suite.title]);

const lines = [
  "## Editor",
  "",
  `**${count.good} good**, ${count.failed} failed, ${count.known} known errors that are still there, ${count.repaired} known ones that seem repaired, ${count.skipped} skipped`,
  ...(wrong.length ? ["", "### Failed", "", "```", ...wrong, "```"] : []),
  ...(repaired.length
    ? ["", "### Seem repaired: take `known()` away", "", ...repaired.map((name) => `- ${name}`)]
    : []),
  ...(report.errors.length
    ? [
        "",
        "### Errors",
        "",
        ...report.errors.map(({ message }) => `- ${plain(message).slice(0, 300)}`),
      ]
    : []),
  "",
  "<details><summary>Seconds of each file</summary>",
  "",
  ...[...files]
    .toSorted(([, a], [, b]) => b - a)
    .map(([file, seconds]) => `- ${file}: ${seconds.toFixed(0)}`),
  "",
  "</details>",
  "",
];
console.log(lines.join("\n"));
// GitHub takes a megabyte at most.
if (process.env.GITHUB_STEP_SUMMARY)
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, lines.join("\n").slice(0, 900_000));
if (count.failed || count.repaired || report.errors.length) process.exitCode = 1;
