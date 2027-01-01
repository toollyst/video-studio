// Says which functions of the editor no test has used, and fails for one that nobody has thought
// about yet. So whoever adds a function adds a test, or says in not-tested.json why there is none.
// What is used is measured in the page, and only tests that ended as they should count:
// node test/editor-e2e/coverage.ts [folder with the notes]
import { appendFileSync, readdirSync, readFileSync } from "node:fs";
import { TABLE } from "../../packages/api/src/table.ts";

type Note = { title: string; status: string; expected: string; all: [string, string, string][] };

const folder = process.argv[2] ?? "test-results/editor-e2e";
/** Why nobody tests it. */
const reasons: Record<string, string> = JSON.parse(
  readFileSync(new URL("not-tested.json", import.meta.url), "utf8"),
);
const used = new Set<string>();
let tests = 0;
for (const file of readdirSync(folder, { recursive: true, encoding: "utf8" })) {
  if (!/pressed\/[^/]+\.json$/.test(file)) continue;
  const note: Note = JSON.parse(readFileSync(`${folder}/${file}`, "utf8"));
  if (note.status === "skipped" || note.status !== note.expected) continue;
  tests++;
  for (const [name] of note.all) used.add(name);
}
const names = new Map<string, string>(TABLE.map(({ name, title }) => [name, title.en]));
const missing = [...names].filter(([name]) => !used.has(name));
const open = missing.filter(([name]) => !reasons[name]);
const gone = Object.keys(reasons).filter((name) => !names.has(name) || used.has(name));
const said = `${names.size - missing.length} of ${names.size} functions are used by ${tests} good tests`;
const list = [
  ...open.map(([name, title]) => `- **${name}** (${title}): no test, and no reason why not`),
  ...missing.flatMap(([name, title]) =>
    reasons[name] ? [`- ${name} (${title}): ${reasons[name]}`] : [],
  ),
  ...gone.map((name) => `- ${name}: is tested or gone, so its reason can go`),
].join("\n");
console.log(`${said}\n${list}`);
if (process.env.GITHUB_STEP_SUMMARY)
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, `\n### ${said}\n\n${list}\n`);
if (open.length) process.exitCode = 1;
