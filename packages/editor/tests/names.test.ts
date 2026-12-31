import { globSync, readFileSync } from "node:fs";
import type { AppName } from "@kopfkino/api";
import { TABLE } from "@kopfkino/api/table";
import { parseSync } from "vite";
import { expect, test } from "vitest";
import { words } from "../src/all/All.tsx";
import { about, example, wrong } from "../src/all/app.ts";
import { ROOMS } from "../src/rooms.ts";

type Node = {
  type?: string;
  start?: number;
  name?: Node | string;
  attributes?: Node[];
  value?: Node | string;
  expression?: Node;
};
const NAMES: unknown[] = TABLE.map(({ name }) => name);
const PRESSED = /^(button|input|select|textarea|summary)$/;
const HANDLER = /^on(Click|Change|Input|Pointer|Mouse|Key|Drag|Drop|Wheel|DoubleClick)/;

/**
 * Everything in this code that can be pressed or dragged, and does not say what it does: with a
 * name of the table, or with `does` or `name`, which are a `Name` wherever they come from.
 */
function nameless(file: string, code: string): { all: number; without: string[] } {
  const found = { all: 0, without: [] as string[] };
  const { program, errors } = parseSync(file, code);
  expect(errors).toEqual([]);
  const look = (node: unknown): void => {
    if (typeof node !== "object" || !node) return;
    const { type, name, attributes = [], start } = node as Node;
    if (type === "JSXOpeningElement") {
      const tag = String((name as Node).name);
      // What is handed on with `...` may or may not have a name, so it counts as none.
      const has = attributes.map((one) => String((one.name as Node | undefined)?.name));
      const says = attributes[has.indexOf("data-do")]?.value as Node | undefined;
      const its = says?.expression?.name;
      const known = NAMES.includes(says?.value) || its === "does" || its === "name";
      // Its name is a `Name`, or this code is not even built.
      if (tag === "Do") found.all++;
      else if (PRESSED.test(tag) || (/^[a-z]/.test(tag) && has.some((one) => HANDLER.test(one)))) {
        found.all++;
        const line = code.slice(0, start).split("\n").length;
        // A button also has to say why it is off, and only one file does that for all of them.
        const alone = tag === "button" && !file.endsWith("/Do.tsx");
        if (!known || alone) found.without.push(`${file}:${line} <${tag}>`);
      }
    }
    for (const part of Object.values(node)) look(part);
  };
  look(program);
  return found;
}

test("everything that can be pressed or dragged says what it does", () => {
  const files = globSync("../src/**/*.tsx", { cwd: import.meta.dirname });
  const found = files.map((file) => {
    return nameless(file, readFileSync(new URL(file, import.meta.url), "utf8"));
  });
  expect(found.flatMap(({ without }) => without)).toEqual([]);
  expect(found.reduce((sum, { all }) => sum + all, 0)).toBeGreaterThan(30);
  const bad = `<i>
    <button data-do="shot.delete" /><input data-do={does} /><p />
    <button {...props} />
    <b onClick={go} />
    <button data-do="shot.remove" />
    <input data-do={other} />
  </i>`;
  const without = [
    "a.tsx:2 <button>",
    "a.tsx:3 <button>",
    "a.tsx:4 <b>",
    "a.tsx:5 <button>",
    "a.tsx:6 <input>",
  ];
  expect(nameless("a.tsx", bad)).toEqual({ all: 6, without });
});

test("what the page does itself is refused like a command when the arguments are wrong", () => {
  const all = TABLE.filter(({ kind }) => kind === "app");
  for (const { name, example } of all) {
    expect(wrong(about(name) as never, JSON.parse(example)), name).toBeUndefined();
  }
  const why = (name: AppName, args: unknown) => words(wrong(about(name) as never, args));
  expect(why("room.enter", {})).toBe('"room" is missing');
  expect(why("room.enter", { room: "kitchen" })).toMatch(/^"room" is not "make" or "place"/);
  expect(why("room.enter", { room: "make", at: 1 })).toBe('"at" is not known here');
  expect(why("view.frame", { n: 0.5 })).toBe('"n" is not a whole number');
  expect(why("project.new", { kind: "flat", color: [1, 0] })).toBe('"color" is not known here');
  // What can be anything is looked at where it is taken.
  expect(why("defaults.set", { path: "new/eyes", value: [1, "a"] })).toBe("Done");
  expect(why("jobs.show", [])).toMatch(/^the arguments are not a group/);
  for (const room of Object.keys(ROOMS)) expect(why("room.enter", { room })).toBe("Done");
});

test("an example has new ids and those of what is chosen", () => {
  const add = about("shot.add") as never;
  const args = example(add, { sc: "sc_1" }, (kind) => `${kind}_new`);
  expect(JSON.parse(args)).toMatchObject({ id: "sh_new", film: "", scene: "sc_1" });
});

test("a long answer is cut, and says so", () => {
  expect(words({ changed: [1, 2] })).toBe("Done: 2 changed");
  expect(words({ changed: [], others: 1 })).toBe("Done: 1 changed");
  const long = words({ text: "x".repeat(30_000) });
  expect(long).toMatch(/^Only the first 20000 of 30011 characters/);
  expect(long.length).toBeLessThan(20_100);
});
