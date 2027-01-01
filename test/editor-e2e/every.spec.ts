import { readFileSync } from "node:fs";
import { expect, test } from "./app.ts";
import { type Control, Every } from "./every.ts";
import { Today } from "./today.ts";

/** Where it is right that nothing is seen to happen, and why. */
const quiet: Record<string, string> = JSON.parse(
  readFileSync("test/editor-e2e/quiet.json", "utf8"),
);
const ROOMS = ["make", "place", "move", "shoot", "join", "sound", "color"] as const;
const CHOSEN = ["nothing", "Red", "Lamp", "Floor", "Camera A"] as const;

/** So many machines can share what there is in a room. */
const PARTS = 4;
const range = (to: number) => Array.from({ length: to }, (_, i) => i);

/**
 * Uses everything there is on the page, one after the other, whatever it is. What must always
 * hold: something happens, nothing goes wrong, and undo brings back every byte. What appears
 * because of it is used too.
 */
test.use({ viewport: { width: 1600, height: 1000 } });
test.describe("Everything that can be used", () => {
  test.describe.configure({ timeout: 1_500_000 });
  for (const room of ROOMS)
    for (const [chosen, part] of CHOSEN.flatMap((x) => range(PARTS).map((i) => [x, i] as const)))
      test(`in "${room}", with ${chosen} chosen, part ${part + 1}`, async ({
        page,
        kind,
        context,
      }) => {
        test.skip(kind === "example", "the same in every project");
        await context.addInitScript(() => localStorage.setItem("kopfkino.example", "seen"));
        const every = new Every(page);
        await every.begin();
        const editor = new Today(page);
        let first = "";
        const make = async () => {
          await page.goto("");
          await editor.ready();
          const was = await editor.nameOfProject();
          await editor.press("New: 3D");
          await expect.poll(() => editor.nameOfProject()).not.toBe(was);
          await editor.toStart();
          await editor.add("Box", "Red");
          await editor.add("Lamp", "Lamp");
          first = await editor.project();
        };
        /** As at the beginning, whatever was done. */
        const again = async () => {
          await page.evaluate(() => localStorage.clear());
          await page.goto("");
          await editor.ready();
          if ((await editor.project()) !== first) await make();
          await editor.goTo("place");
          if (chosen === "nothing") await editor.chooseNothing();
          else await editor.chooseNamed(chosen);
          await editor.goTo(room);
        };
        /** Takes back what was done. Says what is wrong with it. */
        const takeBack = async () => {
          const name = () => editor.nameOfProject();
          const was = await name();
          for (let i = 0; i < 12; i++) {
            if ((await editor.project()) === first) return "";
            if (!(await editor.canUndo())) break;
            await editor.undo();
          }
          // Another project was opened or made, or it has another name.
          return (await name()) === was && was.startsWith("Untitled")
            ? "undo does not bring it back"
            : "";
        };
        const rests = async () => {
          let is = await every.reads();
          for (let i = 0; i < 12; i++) {
            await page.waitForTimeout(120);
            const now = await every.reads();
            if (now === is) break;
            is = now;
          }
          return is;
        };
        await make();
        await again();
        let start = await rests();
        const known = new Set<string>();
        /** What leads to it, and then it. */
        const todo: Control[][] = [];
        const look = async (way: Control[]) => {
          for (const one of await every.controls())
            if (!known.has(one.name)) {
              known.add(one.name);
              todo.push([...way, one]);
            }
        };
        await look([]);
        // What appears because of a control is used with it, and not once more by another machine.
        const mine = todo.filter((_, i) => i % PARTS === part);
        todo.splice(0, todo.length, ...mine);
        const wrong: string[] = [];
        let used = 0;
        const one = async (way: Control[], named: string) => {
          const last = way.at(-1) as Control;
          for (const before of way.slice(0, -1)) {
            await every.use(before).catch(() => "");
            await rests();
          }
          const [before, seen] = [await rests(), await every.drawn()];
          every.beside.errors.length = 0;
          every.beside.outside.length = 0;
          const did = await every.use(last).catch((error: Error) => {
            wrong.push(`cannot be used: ${named}: ${error.message.split("\n")[0]}`);
            return "";
          });
          if (!did) return;
          used++;
          let after = await rests();
          for (let i = 0; i < 8 && after === before && !every.beside.outside.length; i++) {
            await page.waitForTimeout(150);
            after = await rests();
          }
          const same = after === before && !every.beside.outside.length;
          if (same && (await every.drawn()) === seen && !quiet[last.name])
            wrong.push(`nothing happens: ${named}: ${did}`);
          for (const error of every.beside.errors) wrong.push(`error: ${named}: ${error}`);
          if (way.length < 3 && after !== before) await look(way);
        };
        for (let way = todo.shift(); way; way = todo.shift()) {
          const named = way.map(({ name }) => name).join(" → ");
          try {
            await one(way, named);
            // Most of it can be taken back at once. Everything else begins anew.
            await page.keyboard.press("Escape");
            if ((await rests()) === start) continue;
            const bad = await takeBack().catch(() => "");
            if (bad) wrong.push(`${bad}: ${named}`);
          } catch (error) {
            // The page does not go on, or not soon. That is said too, and the others are tried.
            wrong.push(`no end: ${named}: ${(error as Error).message.split("\n")[0]}`);
          }
          await again();
          start = await rests();
        }
        await test
          .info()
          .attach("used", { body: [...known].join("\n"), contentType: "text/plain" });
        expect(used, "almost nothing was used, so this proves nothing").toBeGreaterThan(5);
        expect(wrong).toEqual([]);
      });
});
