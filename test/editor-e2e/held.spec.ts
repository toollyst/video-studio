// What was typed is taken when the mouse goes down for the next thing. The page can grow meanwhile.
import { expect, known, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { type Kind, TodayHeld } from "./held-today.ts";

test.use({ viewport: { width: 1600, height: 1000 } });

/** One step more of a number, something else than words, and nothing for what has no end. */
function another(is: string) {
  if (/^-?[\d.]+$/.test(is)) return String(Number(is) + 1);
  if (/^\d\d:\d\d:\d\d:\d\d$/.test(is)) return "00:00:01:00";
  return is === "" ? "1" : `${is}x`;
}
async function camera(editor: FilmEditor) {
  await editor.enter("shoot");
  await editor.chooseNamed("Camera A");
}

test.describe("A press right after a value", () => {
  onlyInNew();
  test.describe.configure({ timeout: 900_000 });

  test("a box to tick changes, though it moves away while it is held", async ({ editor, page }) => {
    const hand = new TodayHeld(page);
    await camera(editor);
    const box = hand.box("Dolly: On");
    const was = await box.isChecked();
    await box.evaluate((one) => one.scrollIntoView({ block: "center" }));
    await hand.hold(box);
    expect(await box.isChecked(), "the control: nothing was typed").toBe(!was);
    await editor.newProject();
    await camera(editor);
    await hand.typeInto(hand.field("Arm length m"), "1");
    await hand.hold(box);
    expect(await editor.layers(), "the value is taken").not.toEqual([]);
    if ((await box.isChecked()) === was) known(332);
    expect(await box.isChecked()).toBe(!was);
  });

  test("a thing in the list is chosen after a value that is refused", async ({ editor, page }) => {
    const hand = new TodayHeld(page);
    await editor.makeBox("Red", "#d01010");
    await editor.enter("place");
    await editor.chooseNamed("Red");
    const sun = hand.row("Sun");
    await hand.typeInto(hand.field("Roughness"), "1.3");
    await hand.hold(sun);
    await expect(page.getByRole("alert").first()).toBeVisible();
    if ((await sun.getAttribute("aria-selected")) !== "true") known(332);
    await expect(sun).toHaveAttribute("aria-selected", "true");
  });

  for (const tremble of [0, 6])
    test(`a button is pressed when the mouse moves by ${tremble} points`, async ({
      editor,
      page,
    }) => {
      const hand = new TodayHeld(page);
      await camera(editor);
      const button = hand.button("New layer");
      await button.evaluate((one) => one.scrollIntoView({ block: "center" }));
      await hand.hold(button, tremble);
      expect(await editor.layers(), "the control: nothing was typed").toEqual(["Layer 1"]);
      await editor.newProject();
      await camera(editor);
      await hand.typeInto(hand.field("Arm length m"), "1");
      await hand.hold(button, tremble);
      const is = await editor.layers();
      if (tremble && is.length === 1) known(332);
      expect(is).toEqual(["Layer 2", "Layer 1"]);
    });

  for (const [who, part, parts] of [
    ["Camera A", 1, 2],
    ["Camera A", 2, 2],
    ["Red", 1, 2],
    ["Red", 2, 2],
  ] as const)
    test(`whatever moves after any field of ${who} can be pressed, part ${part} of ${parts}`, async ({
      editor,
      page,
    }) => {
      const hand = new TodayHeld(page);
      if (who === "Red") {
        await editor.makeBox("Red", "#d01010");
        await editor.enter("place");
        await editor.chooseNamed("Red");
      } else await camera(editor);
      const lost: Record<Kind, string[]> = { button: [], box: [], row: [] };
      let tried = 0;
      const all = await hand.fields();
      expect(all.length, "the control: there are fields").toBeGreaterThan(20);
      for (const [i, name] of all.entries()) {
        if (i % parts !== part - 1 || !(await hand.named(name).count())) continue;
        const value = another(await hand.named(name).inputValue());
        for (const kind of ["button", "box", "row"] as const) {
          const [worst] = await hand.moves(name, value, kind);
          if (!worst) continue;
          tried++;
          if ((await hand.arrives(name, value, worst)) === false)
            lost[kind].push(`${name}: ${worst.name} moved by ${worst.by}`);
        }
      }
      expect(tried, "the control: something moves").toBeGreaterThan(0);
      expect(lost.button, "buttons that lose a press").toEqual([]);
      if (lost.box.length + lost.row.length) known(332);
      expect([...lost.box, ...lost.row], "boxes and rows that lose a press").toEqual([]);
    });

  test("one press of a button arrives once", async ({ editor, page }) => {
    const hand = new TodayHeld(page);
    await editor.makeBox("Red", "#d01010");
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.toStart();
    await editor.unfold("All that can change");
    await editor.tick("Size over time");
    await editor.goToFrame(24);
    await editor.type("size", "2");
    await editor.goToFrame(30);
    await editor.cutHere();
    await editor.press("+ Marker");
    await editor.enter("place");
    await editor.chooseNamed("Red");
    await editor.press("Lines of Red");
    expect(await editor.keysIn("Size"), "the control: a key can be pulled, too").toHaveLength(2);
    const done = new Set<string>();
    const twice = await hand.pressedTwice(done);
    for (const room of ["shoot", "join", "sound", "move"] as const) {
      await editor.enter(room);
      twice.push(...(await hand.pressedTwice(done)));
    }
    expect(done.size, "the control: there are buttons").toBeGreaterThan(100);
    if (twice.length && twice.every((one) => one.includes("(motion.moveKeys)"))) known(331);
    expect(twice, "buttons that are pressed twice by one press").toEqual([]);
  });
});
