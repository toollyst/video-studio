import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { expect, test } from "./app.ts";
import { tone } from "./bc-files.ts";
import { TodayFilm } from "./bc-today.ts";
import { type Control, Every, soon } from "./every.ts";

/**
 * What is strange about a control and stays so: "what: control", or "what: control with Red" for
 * one thing that is chosen. In place of the control there can be the whole way to it. A text says
 * why it is right as it is. A number is the issue of an error that is known: when the control is
 * not strange any more the test fails, and the line goes.
 */
const KNOWN: Record<string, string | number> = JSON.parse(
  readFileSync("test/editor-e2e/quiet.json", "utf8"),
);
const ROOMS = ["make", "place", "move", "shoot", "join", "sound", "color"] as const;
/** At night also what appears because of a control is used, and that takes hours. */
const isNight = process.env.KINO_EVERY === "1";
/** What can be chosen, and how many tests share what there is to do with it: at night, by day. */
const CHOSEN = {
  nothing: [20, 5],
  Red: [28, 8],
  Lamp: [8, 3],
  "Camera A": [7, 4],
  "Red and Lamp": [13, 0],
  "a point": [1, 1],
  "a layer": [1, 1],
  "a group": [2, 1],
  "in a group": [3, 1],
  "a marker": [1, 1],
  "a shot": [3, 2],
  "a sound": [2, 1],
  "the defaults": [8, 0],
  "the export": [2, 1],
  "Find with nothing": [7, 0],
  "Find with Red": [5, 0],
} as const;
/** These appear after nearly everything, so the first part alone uses them. */
const EVERYWHERE = /\((history\.redo|jobs\.show|view\.hide)\)$/;
/** The first place where two projects are not the same. */
function differs(one: string, other: string) {
  const at = [...one].findIndex((x, i) => x !== other[i]);
  const near = (text: string) => text.slice(Math.max(at - 60, 0), at + 60).replace(/\s+/g, " ");
  return `${near(one)} became ${near(other)}`;
}
/**
 * Which part uses this one. Its place in the list cannot say that: something that is there for a
 * moment on one machine moves all others, and then some are used by nobody.
 */
function shareOf(name: string) {
  return createHash("sha256").update(name).digest().readUInt32BE(0);
}
/** The project has fewer steps than that at the beginning. */
const STEPS = 20;
type Before = { project: string; name: string; canRedo: boolean };
type Chosen = keyof typeof CHOSEN;
type Parts = readonly [night: number, day: number];
type Room = (typeof ROOMS)[number];

/**
 * Uses everything there is on the page, one after the other, whatever it is. What must always
 * hold: something happens, nothing goes wrong, and undo and redo bring back every byte. Each is
 * used once, in the first room that has it. What is there with nothing chosen is not used again
 * with something chosen. What appears because of a control is used at night.
 */
test.use({ viewport: { width: 1600, height: 1000 } });
test.describe("Everything that can be used", () => {
  test.describe.configure({ timeout: 1_500_000 });
  for (const [chosen, [night, day]] of Object.entries(CHOSEN) as [Chosen, Parts][]) {
    const parts = isNight ? night : day;
    for (let part = 1; part <= parts; part++)
      test(`with ${chosen} chosen, part ${part} of ${parts}`, async ({ page, kind, context }) => {
        test.skip(kind === "example", "the same in every project");
        await context.addInitScript(() => localStorage.setItem("kopfkino.example", "seen"));
        const every = new Every(page);
        await every.begin();
        const editor = new TodayFilm(page);
        const say = (what: string) => console.log(`[${chosen} ${part}] ${what}`);
        let first = "";
        const hasGroup = chosen === "a group" || chosen === "in a group";

        /** A project with one of everything. */
        const make = async () => {
          await page.goto("");
          await editor.ready();
          const was = await editor.nameOfProject();
          await editor.press("New: 3D");
          await expect.poll(() => editor.nameOfProject()).not.toBe(was);
          await editor.toStart();
          await editor.makeBox("Red", "#ff0000");
          await editor.putAt("Red", "y", "1");
          await editor.add("Lamp", "Lamp");
          await editor.moveOver("Red", 48, [0.7, 0.7]);
          await editor.goToFrame(120);
          await editor.cutHere();
          await editor.addSound(tone("tone.wav", 2), 0);
          // A thing with a layer, and a marker.
          await editor.makeBox("Blue", "#0000ff");
          await editor.putAt("Blue", "x", "-2");
          await editor.press("New layer");
          await editor.goToFrame(60);
          await editor.goTo("join");
          await editor.press("Add a marker");
          // Nothing is as it is at first, so that whatever brings it back has something to do.
          await editor.goTo("place");
          await editor.type("Dark corners", "0.4");
          if (hasGroup) {
            await editor.goTo("place");
            await editor.add("Box", "Far");
            await editor.type("z", "-3");
            await editor.add("Box", "Near");
            await editor.type("z", "-2");
            await every.alsoInList("Far");
            await editor.press("Make one of these");
            await every.rests();
          }
          first = await editor.project();
        };
        /** These two have another project than the others, with something that is made of others. */
        const isOfGroup = (what: Chosen) => what === "a group" || what === "in a group";
        const isFind = (what: Chosen) => what.startsWith("Find ");
        const choose = async (wanted: Chosen, room: Room) => {
          const what = wanted.replace("Find with ", "") as Chosen;
          // There is no film inside of a group, and no frame of it.
          const wayOut = page.getByRole("navigation", { name: "What this is in" });
          if (await wayOut.count()) await wayOut.getByRole("button").first().click();
          await editor.goTo("place");
          await editor.goToFrame(30);
          await editor.chooseNothing();
          const inTimeline = (name: RegExp) =>
            page.locator("[data-panel=timeline]").getByRole("button", { name }).first().click();
          if (what === "a shot") await editor.chooseShot(1);
          else if (what === "a point") {
            await editor.chooseNamed("Red");
            await inTimeline(/^Is there at 00:00:02:00/);
          } else if (what === "a layer") await editor.chooseNamed("Blue");
          else if (isOfGroup(what)) {
            await editor.chooseNamed("Group 1");
            if (what === "in a group") {
              await editor.press("Go into it");
              await editor.chooseNamed("Near");
            }
          } else if (what === "a marker") await inTimeline(/^Marker 1$/);
          else if (what === "a sound") await editor.chooseSound("tone");
          else if (what === "Red and Lamp") {
            await editor.chooseNamed("Red");
            await every.alsoInList("Lamp");
          } else if (what !== "nothing" && !what.startsWith("the ")) await editor.chooseNamed(what);
          await editor.goTo(room);
          if (what === "the defaults") {
            await editor.press("Defaults");
            await every.unfold("defaults");
          } else if (what === "the export") await editor.press("Export");
          return every.rests();
        };
        /**
         * Goes through the history until the project is this one, back first or forward first. Says
         * how many steps forward that was in the end, and below 0 how many back.
         */
        const goTo = async (wanted: string, isForwardFirst = false) => {
          let is = await editor.project();
          let far = 0;
          for (const by of isForwardFirst ? [1, -1] : [-1, 1])
            for (let i = 0; i < 2 * STEPS && is !== wanted; i++) {
              if (!(await (by > 0 ? editor.canRedo() : editor.canUndo()))) break;
              await (by > 0 ? editor.redo() : editor.undo());
              far += by;
              is = await editor.project();
            }
          return { is, far };
        };
        /** As at the beginning, whatever was done. */
        const again = async (room: Room) => {
          // What was taken back is saved a moment later.
          const isSaved = page.getByRole("button", { name: "Saved", exact: true }).first();
          await isSaved.waitFor({ timeout: 4000 }).catch(() => {});
          await page.evaluate(() => localStorage.clear()).catch(() => {});
          await page.goto("");
          await editor.ready();
          if ((await goTo(first)).is !== first) await make();
          await editor.goTo("place");
          await every.drawFast();
          await editor.zoomPlan(-3);
          await choose(chosen, room);
          return every.stands();
        };

        const begun = Date.now();
        await make();
        /** What is there, and in which room it is used. */
        const todo: { room: Room; way: Control[] }[] = [];
        const seen = new Set<string>();
        const usual: Chosen[] = isFind(chosen) ? ["Find with nothing"] : ["nothing"];
        // A point and a layer are of a thing, and that one is chosen too.
        if (chosen === "a point" || chosen === "a layer" || hasGroup) usual.push("Red");
        if (chosen === "in a group") usual.push("a group");
        for (const what of new Set<Chosen>([...usual, chosen]))
          for (const room of /^(the|Find) /.test(what) ? (["place"] as const) : ROOMS) {
            await choose(what, room);
            for (const one of await (isFind(what) ? every.commands() : every.controls()))
              if (!seen.has(one.name)) {
                seen.add(one.name);
                if (what === chosen) todo.push({ room, way: [one] });
              }
          }
        // What appears with something else that is chosen is used by the tests of that one.
        for (const what of Object.keys(CHOSEN) as Chosen[]) {
          if (what === "nothing" || what === chosen || isFind(what) || isFind(chosen)) continue;
          if (isOfGroup(what)) continue;
          await every.leave();
          await choose(what, what === "a sound" ? "sound" : "place");
          for (const { name } of await every.controls()) seen.add(name);
        }
        const all = todo.length;
        // What appears because of a control is used with it, and not once more by another machine.
        const only = process.env.KINO_ONLY && new RegExp(process.env.KINO_ONLY);
        const isMine = ([one]: Control[]) =>
          only ? only.test(one?.name ?? "") : shareOf(one?.name ?? "") % parts === part - 1;
        todo.splice(0, all, ...todo.filter(({ way }) => isMine(way)));
        say(`${all} controls, ${todo.length} of them here, after ${Date.now() - begun} ms`);

        /** Whether the last way led to another project than at the beginning. */
        let hasChanged = false;
        /** Uses the last of these and says what is strange. */
        const judge = async (way: Control[], isSure: boolean) => {
          const last = way.at(-1) as Control;
          const odd: string[] = [];
          hasChanged = false;
          for (const before of way.slice(0, -1)) {
            await every.use(before, () => editor.project()).catch(() => {});
            await every.rests();
          }
          const name = await editor.nameOfProject();
          const isCovered = await every.isCovered();
          // What leads to it can change the project too, and is not what is judged here.
          const project = way.length === 1 ? first : isCovered ? "" : await editor.project();
          const were: Before = { project, name, canRedo: await editor.canRedo() };
          const before = await every.rests();
          const picture = isSure ? await every.drawn() : "";
          every.beside.errors.length = 0;
          every.beside.outside.length = 0;
          const used = await soon(
            "using it",
            every.use(last, () => editor.project()),
          ).catch((error: Error) => {
            const lines = error.message.split("\n");
            const why = lines.find((line) => /intercepts|is not|outside/.test(line)) ?? "";
            odd.push(`cannot be used: ${lines[0]} ${why.trim()}`);
            return undefined;
          });
          if (!used) return { odd, did: odd.length > 0, more: [] };
          odd.push(...used.odd);
          const after = await every.rests(before);
          const { errors, outside } = every.beside;
          // What changes only the picture is seen when it is tried once more.
          const isSeen = async () =>
            isSure && ((await every.drawn()) !== picture || (await every.reads()) !== before);
          if (after === before && !used.isAnswered && !outside.length && !(await isSeen()))
            odd.push(`nothing happens: ${used.did}`);
          // Another project has a life of its own, and other tests use it.
          const isSame = isCovered || (await editor.nameOfProject()) === name;
          const more =
            isNight && way.length < 3 && !isFind(chosen) && isSame && after !== before
              ? (await every.controls()).filter(({ name }) => !seen.has(name))
              : [];
          odd.push(...new Set(errors.map((error) => `error: ${error}`)));
          if (new URL(page.url()).pathname !== path) return { odd, did: true, more: [] };
          await every.leave();
          const changed = await editor.project();
          hasChanged ||= changed !== first;
          if (project && changed !== project)
            odd.push(...(await backAndForward(were, changed, last.kind === "pull")));
          return { odd, did: true, more };
        };
        /** Takes back what this one control did, and does it again. */
        const backAndForward = async (
          { project: base, name: was, canRedo }: Before,
          changed: string,
          isPull: boolean,
        ) => {
          // Somebody can go back in the history too, and then it is the other way round.
          const { is, far } = await goTo(base, !canRedo && (await editor.canRedo()));
          if (isPull && is === base && Math.abs(far) > 1)
            return [`one pull is ${Math.abs(far)} steps in the history`];
          // Another project was opened or made.
          if (is !== base && (await editor.nameOfProject()) !== was) return [];
          if (is !== base)
            return [`undo does not bring it back: ${Math.abs(far)} steps, ${differs(base, is)}`];
          for (let i = 0; i < Math.abs(far); i++) await (far < 0 ? editor.redo() : editor.undo());
          const again = await editor.project();
          return again === changed
            ? []
            : [`redo does not bring it again: ${Math.abs(far)} steps, ${differs(changed, again)}`];
        };

        const path = new URL(page.url()).pathname;
        const wrong: string[] = [];
        /** How many of what appeared do the same. */
        const alike = new Map<string, number>();
        let used = 0;
        let start = await again(todo[0]?.room ?? "place");
        let at = todo[0]?.room;
        let lastWay: Control[] = [];
        /** All that was there at the beginning is there again. More than that does not matter. */
        const isAsBefore = async () => {
          await every.rests();
          const is = new Set(await every.stands());
          return start.every((one) => is.has(one));
        };
        /** Puts back what undo does not, which is quicker than to begin anew. */
        const putBack = async () => {
          // Undo has done it for these, and once more would be another step.
          if (hasChanged) return false;
          for (const one of lastWay.toReversed()) await every.putBack(one).catch(() => {});
          if ((await editor.project().catch(() => "")) !== first) return false;
          return isAsBefore();
        };
        for (let next = todo.shift(); next; next = todo.shift()) {
          const { room, way } = next;
          const last = way.at(-1) as Control;
          const named = way.map((one) => one.name).join(" → ");
          const go = async (isSure: boolean) => {
            const isSame = at === room && (await goTo(first).catch(() => undefined))?.is === first;
            if (!isSame || !((await isAsBefore()) || (await putBack()))) start = await again(room);
            at = room;
            lastWay = way;
            return judge(way, isSure).catch((error: Error) => ({
              // The page does not go on. That is said too, and the others are tried.
              odd: [`no end: ${error.message.split("\n")[0]}`],
              did: true,
              more: [],
            }));
          };
          const time = Date.now();
          let tried = await go(false);
          if (!tried.did && !tried.odd.length) {
            // What was done before can have taken it away, so it is looked for from a new beginning.
            at = undefined;
            tried = await go(false);
            if (!tried.did && !tried.odd.length)
              say(`not there any more, or nothing else to choose: ${named}`);
          }
          const { odd, did, more } = tried;
          if (did) used++;
          for (const one of more) {
            seen.add(one.name);
            if (part > 1 && EVERYWHERE.test(one.name)) continue;
            // Some lists are long, and each line of them does the same.
            const does = `${one.kind} ${one.name.split(":")[0]} ${one.name.split("(").at(-1)}`;
            alike.set(does, (alike.get(does) ?? 0) + 1);
            // Nearly all that appears with two of them is there with one of them too.
            if ((alike.get(does) ?? 0) > (chosen === "Red and Lamp" ? 1 : 3)) continue;
            todo.push({ room, way: [...way, one] });
          }
          const is = (all: string[]) => new Set(all.map((one) => `${one.split(":")[0]}`));
          const key = (one: string) => `${one}: ${last.name} with ${chosen}`;
          // What is strange has to be so twice, from a new beginning.
          if (odd.length && process.env.KINO_SAYS) say(`first: ${odd.join(" & ")}`);
          // Alone, or with what led to it, and for everything that is chosen or for one thing.
          const names = [last.name, named].flatMap((one) => [one, `${one} with ${chosen}`]);
          const reason = (short: string) =>
            names.map((one) => KNOWN[`${short}: ${one}`]).find((why) => why !== undefined);
          const errors = Object.entries(KNOWN).filter(
            ([known, why]) =>
              typeof why === "number" &&
              names.some((one) => known === `${known.split(": ")[0]}: ${one}`),
          );
          const isThere = (known: string, all: string[]) =>
            [...is(all)].some((short) => known.startsWith(`${short}: `));
          const isAsKnown =
            [...is(odd)].every((short) => reason(short) !== undefined) &&
            errors.every(([known]) => isThere(known, odd));
          const kept = isAsKnown ? { odd } : await go(true);
          for (const one of kept.odd) {
            const short = `${one.split(":")[0]}`;
            if (!is(odd).has(short)) continue;
            if (reason(short) !== undefined) continue;
            wrong.push(`${key(short)} | ${one} | ${room}: ${named}`);
            say(`STRANGE ${wrong.at(-1)}`);
          }
          for (const short of is(odd))
            if (!is(kept.odd).has(short) && short !== "nothing happens")
              say(`only once: ${key(short)} | ${odd.find((one) => one.startsWith(short))}`);
          for (const [known, issue] of did ? errors : [])
            if (!isThere(known, kept.odd)) {
              wrong.push(`not strange any more, so confirm it on issue ${issue}: ${known}`);
              say(wrong.at(-1) as string);
            }
          if (process.env.KINO_SAYS)
            say(`${Date.now() - time} ms, ${todo.length} left, +${more.length}: ${named}`);
        }
        say(
          `${used} used in ${Math.round((Date.now() - begun) / 1000)} s, ${wrong.length} strange`,
        );
        await test.info().attach("used", { body: [...seen].join("\n"), contentType: "text/plain" });
        if (!only) expect(used, "nothing was used, so this proves nothing").toBeGreaterThan(0);
        expect(wrong).toEqual([]);
      });
  }
});
