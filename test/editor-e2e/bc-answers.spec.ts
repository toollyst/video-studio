import type { Any } from "./a-editor.ts";
import { covers, expect, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

/** Asks and gives the answer, and says in the report which question that was. */
async function ask(editor: FilmEditor, name: string, args: object = {}) {
  covers(name);
  return (await editor.command(name, args)) as Record<string, Any>;
}
const FRAME = 29_400_000;
const SECOND = FRAME * 24;

/** A box with a path, and its id. */
async function moving(editor: FilmEditor) {
  await editor.makeBox("Red", "#d01010");
  await editor.moveOver("Red", 48, [0.3, 0.8]);
  await editor.enter("move");
  await editor.chooseNamed("Red");
  const all = await ask(editor, "project.outline");
  const entity = all.entities.find((one: Any) => one.name === "Red").id;
  return { id: all.placements.find((one: Any) => one.entity === entity).id as string, all };
}

/** What nobody presses, but a machine or an artificial helper asks: the same as on the page. */
test.describe("Answers say what the page shows", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("the outline: things, shots and the name", async ({ editor }) => {
    const { all } = await moving(editor);
    expect(all.shots).toHaveLength((await editor.shots()).length);
    expect(all.films[0].size).toEqual([1920, 1080]);
    expect(await editor.name()).toContain(all.name || "Untitled");
  });

  test("what plays", async ({ editor }) => {
    await editor.goToFrame(77);
    expect(JSON.stringify(await ask(editor, "play.state"))).toContain("77");
  });

  test("a time that is typed", async ({ editor }) => {
    for (const [text, frame] of [
      ["7.5s", 180],
      ["100f", 100],
      ["00:00:01:01", 25],
    ] as const) {
      const is = await ask(editor, "time.read", { text, as: "film", now: 0 });
      expect(is.frame, text).toBe(frame);
      await editor.goToTime(text);
      expect(await editor.frame(), text).toBe(frame);
    }
    expect(
      JSON.stringify(await ask(editor, "time.read", { text: "abc", as: "film", now: 0 })),
    ).toContain("no time");
  });

  test("the path, its legs, and its layers", async ({ editor }) => {
    const { id } = await moving(editor);
    const path = await ask(editor, "motion.path", { placements: [id] });
    const points = path.paths[0].points;
    expect(points.length).toBe(await editor.countOf("Choose point"));
    expect(points.at(-1).t).toBe(48 * FRAME);
    const legs = await ask(editor, "motion.legs", { placement: id });
    expect(legs.legs).toHaveLength(points.length - 1);
    const layers = await ask(editor, "motion.layers", { placement: id, t: 0 });
    expect(layers.all).toHaveLength((await editor.layers()).length);
  });

  test("where it looks, what it follows, and how its axes overlap", async ({ editor }) => {
    const { id } = await moving(editor);
    const facing = JSON.stringify(await ask(editor, "motion.facing", { placement: id, t: 0 }));
    expect(facing).not.toContain("refused");
    await editor.chooseNamed("Red");
    await editor.pick("Follows", "Camera A");
    const follow = JSON.stringify(await ask(editor, "motion.follow", { placement: id, t: 0 }));
    expect(follow).toContain("pl_");
    const gimbal = await ask(editor, "motion.gimbal", { placement: id, t: 0 });
    expect(JSON.stringify(gimbal)).not.toContain("refused");
    const tried = await ask(editor, "motion.tryAs", { placement: id, as: "axes" });
    expect(JSON.stringify(tried)).not.toContain("null");
  });

  test("its own time is what the clock on the page says", async ({ editor }) => {
    const { id } = await moving(editor);
    await editor.type("Speed of time", "0.5");
    const is = await ask(editor, "clock.of", { placement: id, t: 2 * SECOND });
    expect(is.own).toBe(SECOND);
    expect(is.rate[0] / is.rate[1]).toBe(0.5);
  });

  test("the values over time, all fields, and why a value is what it is", async ({ editor }) => {
    const { id } = await moving(editor);
    await editor.tick("Size over time");
    const all = await ask(editor, "value.overTime", { of: id, t: 0 });
    const size = all.all.find((one: Any) => one.field === "at.s");
    expect(size.keys).toHaveLength(1);
    const fields = await ask(editor, "value.fields", { of: id, path: [] });
    expect(fields.fields.length).toBeGreaterThan(3);
    const why = JSON.stringify(await ask(editor, "value.explain", { of: id, field: "at.s", t: 0 }));
    expect(why).toContain("time");
  });

  test("the rows of the timeline", async ({ editor }) => {
    const { id, all } = await moving(editor);
    const rows = await ask(editor, "timeline.rows", { film: all.films[0].id });
    const row = rows.rows.find((one: Any) => one.placement === id);
    expect(row.marks).toHaveLength((await editor.keysOf("Red")).length);
  });

  test("what is seen in a shot", async ({ editor }) => {
    const { all } = await moving(editor);
    const seen = JSON.stringify(await ask(editor, "shot.seen", { shot: all.shots[0].id, n: 0 }));
    expect(seen).toContain("pl_");
  });

  test("the history, and how big it is", async ({ editor }) => {
    await moving(editor);
    const steps = await editor.history();
    const list = await ask(editor, "history.list", { last: 100 });
    expect(list.steps).toHaveLength(steps.length - 1);
    expect((await ask(editor, "history.size")).bytes).toBeGreaterThan(0);
  });

  test("the engine: its card, the parts of a picture, and the pictures on screen", async ({
    editor,
  }) => {
    expect((await ask(editor, "engine.card")).side).toBeGreaterThan(1000);
    expect(JSON.stringify(await ask(editor, "engine.passes"))).not.toContain("refused");
    expect(JSON.stringify(await ask(editor, "engine.views"))).not.toContain("refused");
    // #193, repaired
    const wrong = JSON.stringify(await ask(editor, "engine.views", { gone: 1 }));
    expect(wrong).toContain("gone");
    expect(wrong).not.toContain("iterable");
  });

  test("a new project has no problems, and what does nothing yet is said", async ({ editor }) => {
    expect((await ask(editor, "project.problems")).problems).toEqual([]);
    expect(JSON.stringify(await ask(editor, "project.sleeping"))).not.toContain("refused");
  });

  test("the ways of calculating, and what another one would change", async ({ editor }) => {
    const calc = await ask(editor, "project.calc");
    expect(calc.ways.length).toBeGreaterThan(0);
    for (const way of calc.ways) expect(way.is, way.name).toBe(way.newest);
    const tried = await ask(editor, "project.tryCalc", {
      name: calc.ways[0].name,
      to: calc.ways[0].newest,
    });
    expect(JSON.stringify(tried)).toMatch(/moved|refused/);
    const none = JSON.stringify(await ask(editor, "project.tryCalc", { name: "nonsense", to: 1 }));
    expect(none).toContain("cannot be");
  });

  test("a language whose texts are missing", async ({ editor }) => {
    const is = JSON.stringify(await ask(editor, "words.missing", { language: "de" }));
    expect(is).toMatch(/\d/);
  });

  test("moments go into the picture of a drag as one step, by command", async ({ editor }) => {
    const { id } = await moving(editor);
    const was = await editor.project();
    covers("drag.begin", "drag.update", "drag.commit", "drag.cancel");
    await editor.command("drag.begin", { name: "placement.move" });
    await editor.command("drag.update", { args: { placement: id, p: [1, 0.5, 0] } });
    await editor.command("drag.cancel");
    expect(await editor.project()).toBe(was);
  });

  test("the film by its name: a moment, a size, a stop", async ({ editor }) => {
    covers("play.seek", "play.stop", "export.stop", "room.enter");
    const all = await ask(editor, "project.outline");
    await editor.command("play.seek", { film: all.films[0].id, t: 50 * FRAME });
    expect(await editor.frame()).toBe(50);
    await editor.command("play.toggle", { film: all.films[0].id });
    await editor.command("play.stop");
    expect(await editor.isPlaying()).toBe(false);
    expect(JSON.stringify(await editor.command("export.stop"))).toContain(
      "nothing is being exported",
    );
    await editor.command("room.enter", { room: "sound" });
    expect(await editor.isRoom("sound")).toBe(true);
    expect(JSON.stringify(await editor.command("room.enter", { room: "kitchen" }))).toContain(
      "is not",
    );
  });
});

test.describe("What only a command does", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("export.size: a size too small is refused", async ({ editor }) => {
    covers("export.size");
    for (const short of ["0", "-5"])
      expect(JSON.stringify(await editor.command("export.size", { short })), short).not.toContain(
        "Done",
      );
    // #204, repaired
    expect(JSON.stringify(await editor.command("export.size", { short: "1" }))).not.toContain(
      "Done",
    );
  });

  test("audio.addClip with a file that is not there is refused, and nothing changes", async ({
    editor,
  }) => {
    covers("audio.addClip");
    await editor.addTrack("Music");
    const was = await editor.project();
    const all = await ask(editor, "project.outline");
    const sounds = await editor.command("film.sounds", { film: all.films[0].id });
    const track = (sounds as Any).tracks[0].track;
    const said = await editor.command("audio.addClip", {
      id: `au_${"0".repeat(26)}`,
      film: all.films[0].id,
      track,
      asset: "00",
      at: 0,
    });
    expect(JSON.stringify(said)).toContain("should be the SHA-256");
    expect(await editor.project()).toBe(was);
  });

  test("calc.run says that it is not here yet", async ({ editor }) => {
    covers("calc.run");
    expect(JSON.stringify(await editor.command("calc.run"))).toMatch(/not here yet/i);
  });

  test("picture.save makes a file of the frame on screen", async ({ editor, page }) => {
    covers("picture.save");
    const coming = page.waitForEvent("download", { timeout: 60_000 });
    await editor.command("picture.save");
    expect((await coming).suggestedFilename()).toMatch(/\.png$/);
  });

  test("where something is, and what it stands on", async ({ editor }) => {
    await editor.makeBox("Blue", "#1010d0");
    await editor.makeBox("Red", "#d01010");
    await editor.chooseNamed("Red");
    await editor.type("x", "0.2");
    await editor.type("y", "1.5");
    const all = await ask(editor, "project.outline");
    const idOf = (name: string) => {
      const { id } = all.entities.find((one: Any) => one.name === name);
      return all.placements.find((one: Any) => one.entity === id).id as string;
    };
    const red = await ask(editor, "where", { placement: idOf("Red"), t: 0 });
    expect(red.p).toEqual([0.2, 1.5, 0]);
    expect(red.top).toBeCloseTo(2, 5);
    expect((await ask(editor, "where", { placement: idOf("Blue"), t: 0 })).top).toBeCloseTo(1, 5);
    const on = async (name: string) =>
      (await ask(editor, "under", { placement: idOf(name), t: 0 })).at;
    expect((await on("Red"))[1], "on the blue box").toBeCloseTo(1, 5);
    expect((await on("Blue"))[1], "on the ground").toBeCloseTo(0, 5);
    expect(await on("Sun"), "nothing is below the sun").toBeNull();
  });

  test("several commands are one step, and all or none of them", async ({ editor }) => {
    covers("batch");
    await editor.makeBox("Red", "#d01010");
    const was = await editor.project();
    const rename = { name: "project.rename", args: { name: "Mine" } };
    const no = await editor.command("batch", {
      name: "Both",
      commands: [rename, { name: "placement.move", args: {} }],
    });
    expect(JSON.stringify(no), "it says which one is wrong").toContain("command 2");
    expect((await editor.project()) === was, "and did none of them").toBe(true);
    const all = await ask(editor, "project.outline");
    const { id } = all.entities.find((one: Any) => one.name === "Red");
    await editor.command("batch", {
      name: "Both",
      commands: [rename, { name: "entity.rename", args: { entity: id, name: "Green" } }],
    });
    expect(await editor.name()).toBe("Mine");
    expect(await editor.things()).toContain("Green");
    await editor.undo();
    expect((await editor.project()) === was, "one step back").toBe(true);
  });
});
