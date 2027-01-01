// How many pairs of actions were really done one after the other, and which could not be:
// node test/editor-e2e/pairs.ts [folder with the notes]
import { appendFileSync, readdirSync, readFileSync } from "node:fs";

type Out = { second: string; done: boolean; why: string; bad?: string };
type Note = { first: string; done: boolean; why: string; out: Out[] };

const folder = process.argv[2] ?? "test-results/editor-e2e";
let [firsts, done, bad] = [0, 0, 0];
const not = new Map<string, string[]>();
const lines: string[] = [];
for (const file of readdirSync(folder, { recursive: true, encoding: "utf8" })) {
  if (!/pairs\/[^/]+\.json$/.test(file)) continue;
  const note: Note = JSON.parse(readFileSync(`${folder}/${file}`, "utf8"));
  firsts++;
  if (!note.done) lines.push(`- **not even alone**: ${note.first}: ${note.why}`);
  for (const one of note.out) {
    if (one.done) done++;
    else not.set(one.second, [...(not.get(one.second) ?? []), note.first]);
    if (!one.bad) continue;
    bad++;
    lines.push(`- **wrong**: ${note.first}, then ${one.second}: ${one.bad}`);
  }
}
if (firsts) {
  const all = [...not.values()].flat().length;
  lines.unshift(
    `### Pairs: ${done} done after ${firsts} first actions, ${bad} wrong, ${all} not possible`,
    "",
  );
  lines.push("", "<details><summary>Not possible</summary>", "");
  for (const [second, all] of not) lines.push(`- ${second}, after: ${all.join(", ")}`);
  lines.push("", "</details>", "");
  console.log(lines.join("\n"));
  if (process.env.GITHUB_STEP_SUMMARY)
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, lines.join("\n").slice(0, 400_000));
}
