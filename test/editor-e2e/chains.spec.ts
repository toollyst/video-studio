import { type Action, actions } from "./actions.ts";
import { expect, picture, test } from "./app.ts";
import type { Editor } from "./editor.ts";

test.use({ viewport: { width: 1600, height: 1000 } });
test.describe.configure({ timeout: 900_000 });

async function twoBoxes(editor: Editor) {
  await editor.add("Box", "Blue");
  await editor.type("x", "-2");
  await editor.add("Box", "Red");
}
/** Does it, and says why it could not be done. The project afterwards is the one that rests. */
async function tries(editor: Editor, action: Action, before: string) {
  let why = "";
  try {
    await editor.chooseNothing();
    if (action.on) await editor.chooseNamed(action.on);
    await action.do(editor);
    await editor.answerForAllShots();
  } catch (error) {
    why = (error as Error).message.split("\n").slice(0, 3).join(" ");
  }
  let after = await editor.project();
  // On a slow machine it comes a little later. What changes nothing is waited for longest.
  for (let i = 0; i < 5; i++) {
    await new Promise((done) => setTimeout(done, after === before ? 400 : 150));
    const now = await editor.project();
    if (now === after && now !== before) break;
    after = now;
  }
  return { after, why, says: await editor.says(), done: !why && after !== before };
}
/** Back to `to`, and says how many steps that were. */
async function backTo(editor: Editor, to: string, most: number) {
  for (let steps = 0; steps <= most; steps++) {
    if ((await editor.project()) === to) return steps;
    if (!(await editor.canUndo())) return;
    await editor.undo();
  }
  return;
}

test.describe("One after another", () => {
  test.skip(({ kind }) => kind === "example", "the same in every project");
  for (const first of actions)
    test(`${first.name}, then each of the others`, async ({ editor }) => {
      await twoBoxes(editor);
      editor.isQuick();
      const begin = await editor.project();
      const { after, why, done } = await tries(editor, first, begin);
      expect(done, `${first.name} alone: ${why}`).toBe(true);
      for (const second of actions) {
        const pair = `${first.name}, ${second.name}`;
        const both = await tries(editor, second, after);
        const isGone = first.name === "take out" && second.on === "Red";
        const isPinned = first.name === "pin" && second.on === "Red";
        const isMeant = second.notAfter?.includes(first.name);
        const isSame = first === second && second.again === false;
        // Nothing is good only because it was not done.
        if (isPinned && !both.done && !both.why)
          expect.soft(both.says, `${pair}: it says why nothing happens`).not.toBe("");
        else if (!isMeant && !isGone && !isSame && !isPinned)
          expect
            .soft(both.done, `${pair}: ${both.why || "nothing happened"} / ${both.says}`)
            .toBe(true);
        const steps = await backTo(editor, after, 6);
        expect(steps, `${pair}: undo brings back what was before`).toBeDefined();
        for (let i = 0; i < (steps ?? 0); i++) await editor.redo();
        expect
          .soft((await editor.project()) === both.after, `${pair}: redo does the same again`)
          .toBe(true);
        for (let i = 0; i < (steps ?? 0); i++) await editor.undo();
      }
      await editor.reload();
      expect((await editor.project()) === after, "the same after a reload").toBe(true);
      expect(await backTo(editor, begin, 6), "undo after a reload").toBeDefined();
    });

  // Long ways that nobody thinks of. The number of the way is in its name, so it can be gone again.
  const from = Number(process.env.SEED ?? 1);
  // Both end what can be done with "Red", and are tried in all pairs.
  const all = actions.filter(({ name }) => name !== "take out" && name !== "pin");
  for (let seed = from; seed < from + Number(process.env.WAYS ?? 10); seed++)
    test(`30 things at random, way ${seed}`, async ({ editor, look }) => {
      let is = seed * 2654435761;
      const random = (n: number) => {
        is = (Math.imul(is ^ (is >>> 15), 2246822519) + 3266489917) >>> 0;
        return is % n;
      };
      await twoBoxes(editor);
      await editor.chooseNothing();
      editor.isQuick();
      const begin = await editor.project();
      const was = await look("begin");
      const did: string[] = [];
      const missed: string[] = [];
      let now = begin;
      for (let i = 0; i < 30; i++) {
        const action = all[random(all.length)] as Action;
        const { after, why, says, done } = await tries(editor, action, now);
        // The same value may be there already, and a button for something that is done goes away.
        const isThere = action.again === false && (!why || did.includes(action.name));
        did.push(action.name);
        if (!done && !isThere && !action.notAfter?.some((name) => did.includes(name)))
          missed.push(`${i + 1} ${action.name}: ${why || "nothing happened"} / ${says}`);
        now = after;
      }
      await test.info().attach("the way", { body: did.join("\n"), contentType: "text/plain" });
      await look("end");
      expect.soft(missed, "all of it can be done").toEqual([]);
      await editor.reload();
      expect((await editor.project()) === now, "the same after a reload").toBe(true);
      const steps = await backTo(editor, begin, 100);
      expect(steps, "undo goes back to the beginning").toBeDefined();
      await editor.chooseNothing();
      await editor.toStart();
      picture.isAsBefore(await look("begin again"), was);
      for (let i = 0; i < (steps ?? 0); i++) await editor.redo();
      expect((await editor.project()) === now, "redo goes to the end").toBe(true);
    });
});
