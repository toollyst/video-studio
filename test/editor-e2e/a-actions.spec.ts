import { actionsA } from "./a-actions.ts";
import { expect, onlyIn, test } from "./a-app.ts";

onlyIn("new");
test.use({ viewport: { width: 1600, height: 1000 } });
test.describe.configure({ timeout: 1_500_000 });

// Without this the chains could be good only because nothing was done in them.
test("every action of a-actions works alone, in the same steps back and forward", async ({
  a,
  page,
}) => {
  await a.add("Box", "Blue");
  await a.chooseNamed("Blue");
  await a.write("x", "-2");
  await a.add("Box", "Red");
  page.setDefaultTimeout(7000);
  const begin = await a.project();
  for (const { name, on, do: act } of actionsA) {
    await a.chooseNothing();
    if ((await a.choice("Show")) !== "Film") await a.pick("Show", "Film");
    await a.toStart();
    await a.goTo("place");
    if (on) await a.chooseNamed(on);
    const why = await act(a).then(
      () => "",
      (error: Error) => error.message.split("\n").slice(0, 4).join(" "),
    );
    const after = await a.project();
    expect.soft(why, name).toBe("");
    expect
      .soft(after !== begin, `${name} changes the project; the page says "${await a.says()}"`)
      .toBe(true);
    let steps = 0;
    for (; steps < 9 && (await a.project()) !== begin; steps++) await a.undo();
    expect.soft(steps, `${name}: steps to undo`).toBeLessThan(9);
    for (let i = 0; i < steps; i++) await a.redo();
    expect.soft((await a.project()) === after, `${name}: redo`).toBe(true);
    for (let i = 0; i < steps; i++) await a.undo();
  }
});
