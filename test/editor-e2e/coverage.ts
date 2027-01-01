// Says which functions of the editor no test has used. It is measured in the page, and only tests
// that ended as they should count: node test/editor-e2e/coverage.ts [folder with the notes]
import { appendFileSync, readdirSync, readFileSync } from "node:fs";

type Name = { name: string; kind: string; title: string };
type Note = { title: string; status: string; expected: string; all: [string, string, string][] };

const folder = process.argv[2] ?? "test-results/editor-e2e";
const names: Name[] = JSON.parse(readFileSync(new URL("names.json", import.meta.url), "utf8"));
const used = new Set<string>();
let tests = 0;
for (const file of readdirSync(folder, { recursive: true, encoding: "utf8" })) {
  if (!/pressed\/[^/]+\.json$/.test(file)) continue;
  const note: Note = JSON.parse(readFileSync(`${folder}/${file}`, "utf8"));
  if (note.status === "skipped" || note.status !== note.expected) continue;
  tests++;
  for (const [name] of note.all) used.add(name);
}
const missing = names.filter(({ name }) => !used.has(name));
const said = `${names.length - missing.length} of ${names.length} functions are used by ${tests} good tests`;
console.log(said);
for (const { name, title } of missing) console.log(`  not used: ${name} (${title})`);
const summary = process.env.GITHUB_STEP_SUMMARY;
if (summary) {
  const list = missing.map(({ name, title }) => `- \`${name}\` ${title}`).join("\n");
  appendFileSync(
    summary,
    `\n### ${said}\n\n<details><summary>Not used by any</summary>\n\n${list}\n\n</details>\n`,
  );
}
