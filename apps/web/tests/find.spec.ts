import { test as base, expect, type Page } from "@playwright/test";
import { TABLE } from "../../../packages/api/src/table.ts";
import { errors, hear } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { still } from "./help/still.ts";

const CAMERA = "pl_01kdvdna0ce00800000000000c";
const BOX = "pl_01kdvdna0ae00800000000000a";

/** Opens the page, and hears all that goes wrong there. */
async function begin(page: Page) {
  hear(page);
  page.on("dialog", (dialog) => dialog.accept());
  // Everything the engine is asked to do is kept.
  await page.addInitScript(() => {
    const asked: string[] = [];
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (ask, ...more) {
      if (ask.do === "run") asked.push(ask.command);
      return Reflect.apply(post, this, [ask, ...more]);
    };
    Object.assign(window, { asked });
  });
  await page.goto("/");
}
const test = base.extend({
  page: async ({ page }, use) => {
    await begin(page);
    await use(page);
  },
});
// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });
test.beforeEach(() => {
  errors.length = 0;
});
test.afterEach(() => expect(errors).toEqual([]));

async function open(page: Page) {
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(title(page)).toHaveText("Two shots");
  // Its first picture is there too. A new camera goes to where that is seen from.
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
}

/** Begins a new project, so that nothing on the page is about the last one any more. */
async function leave(page: Page) {
  await page.locator("[data-room=place]").click();
  // The list of all commands would still be there for whoever is next on the same page.
  const all = page.locator('button[data-do="all.show"][aria-expanded=true]');
  if ((await all.count()) > 0) await all.click();
  const last = await title(page).innerText();
  await press(page, "New: 3D");
  await expect(title(page)).not.toHaveText(last);
  await expect(title(page)).toContainText("Untitled");
  await expect(page.locator("[data-now-shot]")).toBeVisible();
}

const title = (page: Page) => page.getByRole("status").first();
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const canvas = (page: Page) => page.locator("[data-panel=view] canvas");
const tool = (page: Page) => page.locator('button[data-do="view.tool"][aria-pressed=true]');
const rate = (page: Page) => page.getByRole("combobox", { name: "Frames per second" });
const finder = (page: Page) => page.getByRole("dialog", { name: "Find something to do" });
const input = (page: Page) => finder(page).locator("input").first();
const lines = (page: Page) => finder(page).getByRole("option");
const line = (page: Page, name: string) => finder(page).locator(`[role=option][data-do="${name}"]`);
const says = (page: Page) => finder(page).getByRole("status");
const isGone = (page: Page) => expect(finder(page)).toHaveCount(0);

/** Answers one thing after the other. */
async function answer(page: Page, ...texts: string[]) {
  for (const text of texts) {
    await input(page).fill(text);
    await page.keyboard.press("Enter");
  }
}
/** Finds something and answers what it asks for. */
async function through(page: Page, ...texts: string[]) {
  await page.keyboard.press("ControlOrMeta+k");
  await answer(page, ...texts);
}

const twoLayers = async (page: Page) => {
  await box(page);
  await press(page, "New layer");
  await expect(page.locator("[data-layer]")).toHaveCount(2);
};

/** What the engine was asked to do since the last time, without who and when. */
async function asked(page: Page): Promise<string[]> {
  const all = await page.evaluate(() =>
    (window as unknown as { asked: string[] }).asked.splice(0).map((one) => {
      const { by, when, args = {}, ...rest } = JSON.parse(one);
      // In which order somebody says them makes no difference.
      const sorted = Object.keys(args)
        .sort()
        .map((name) => [name, args[name]]);
      return JSON.stringify({ ...rest, args: Object.fromEntries(sorted) });
    }),
  );
  // New ids are chance. The ones of the project stay, or a wrong one would look like the right one.
  const news: string[] = [];
  const id = (one: string) => {
    if (!news.includes(one)) news.push(one);
    return `${one.slice(0, 2)}_${news.indexOf(one)}`;
  };
  return all.map((one) => one.replace(/\b[a-z]{2}_(?!01kdvdna)[0-9a-z]{26}\b/g, id));
}

type Way = (page: Page) => Promise<unknown>;
const presses = (name: string) => (page: Page) => press(page, name);
const clicks = (css: string, text?: string) => (page: Page) =>
  page
    .locator(css, text ? { hasText: text } : {})
    .first()
    .click();
const picks = (name: string, value: string) => (page: Page) =>
  page.getByRole("combobox", { name }).selectOption(value);
const key = (keys: string) => (page: Page) => page.keyboard.press(keys);
const both = (first: Way, then: Way) => (page: Page) => first(page).then(() => then(page));
const types = (label: string, text: string) =>
  both(
    (page) => field(page, label).fill(text),
    async (page) => {
      await page.keyboard.press("Enter");
      // A number is read before it is sent.
      await expect(page.locator("[data-unsent]")).toHaveCount(0);
    },
  );
const leaves = (label: string, text: string) =>
  both(
    (page) => field(page, label).fill(text),
    (page) => field(page, label).blur(),
  );
const colors = (name: string) => (page: Page) =>
  page.locator(`main > .middle input[type=color][data-do="${name}"]`).fill("#ff0000");
const sameColor = async (page: Page) => {
  await finder(page).locator("input[type=color]").fill("#ff0000");
  await press(page, "Do");
};
const onPicture = async (page: Page) => {
  await expect(page.locator('[data-do="motion.setPointAt"][aria-pressed=true]')).toBeVisible();
  const { width = 0, height = 0 } = (await canvas(page).boundingBox()) ?? {};
  await canvas(page).click({ position: { x: width / 2, y: (height * 5) / 9 } });
};
/** Draws a way with one place. */
const goesOn = async (page: Page) => {
  await expect(page.locator('[data-do="motion.drawPath"][aria-pressed=true]')).toBeVisible();
  await canvas(page).click({ position: { x: 90, y: 150 } });
  await expect(page.locator("[data-places='1']")).toBeVisible();
  await page.keyboard.press("Enter");
};
const atHour = picks("Behind everything", "hour");
const inWorld = async (page: Page) => {
  await atHour(page);
  await page.getByText(/^Made of: /).click();
};
const inPhoto = async (page: Page) => {
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("combobox", { name: "Behind everything" }).selectOption("photo");
  await (await chooser).setFiles("tests/pictures/small/lossless.webp");
  await expect(field(page, "Turned")).toBeVisible();
};
const runsOver = (page: Page) => field(page, "The hour changes over time").click();
const ticksFog = (page: Page) => field(page, "Fog").click();
const box = presses("Box (prop)");
const inBox = both(box, (page) => page.getByText("Where it is in Box").click());
const ball = (page: Page) => row(page, "Ball").click();
const and = (name: string) => (page: Page) =>
  row(page, name).click({ modifiers: ["ControlOrMeta"] });
const two = both(ball, and("Box"));
const three = both(two, and("Floor"));
const grouped = both(both(two, presses("Make one of these")), (page) =>
  expect(page.getByRole("button", { name: "Take apart" })).toBeEnabled(),
);
const aCamera = (page: Page) => row(page, "Camera A").click();
const shot = clicks("[data-shot]");
const at10 = leaves("Frame", "10");
/** A scene is seen alone at half a second, and the film is at its frame 10. */
const alone = both(at10, async (page) => {
  const list = page.getByRole("combobox", { name: "Show", exact: true });
  await list.selectOption(await list.locator("option", { hasText: /^001/ }).getAttribute("value"));
  await page.locator('[data-do="view.time"][type=range]').fill("0.5");
});
/** The first second of it was chosen. */
const parted = both(alone, async (page) => {
  await page.locator('[data-do="view.time"][type=range]').fill("0");
  await press(page, "Scene part from here");
  await page.locator('[data-do="view.time"][type=range]').fill("1");
  await press(page, "Scene part to here");
  await expect(page.locator("[data-source]")).toContainText("24 frames");
});
/** A marker that goes along with the scene is there, and chosen. */
const marked = both(both(box, at10), async (page) => {
  await page.keyboard.press("m");
  await expect(page.locator("[data-marker]")).toHaveAttribute("aria-pressed", "true");
});
const precisely = both(box, (page) => page.getByText("Precisely", { exact: true }).click());
const point2 = both(box, presses("Choose point 2"));
/** Something at the second point. How it passes that is chosen first, when that is needed. */
const second = (page: Page) =>
  page.getByRole("list", { name: "Points" }).getByRole("listitem").nth(1);
const typesThere = (label: string, text: string) => (page: Page) =>
  second(page)
    .getByLabel(label, { exact: true })
    .fill(text)
    .then(() => page.keyboard.press("Enter"));
const how = (value: string, then: string) =>
  both(point2, async (page) => {
    await second(page).getByRole("combobox", { name: "How" }).selectOption(value);
    await expect(second(page).getByLabel(then, { exact: true })).toBeVisible();
  });
/** The size of the box has one moment, at the beginning. */
const sized = both(box, async (page) => {
  await field(page, "Size over time").click();
  await expect(field(page, "Size: take this key away")).toBeVisible();
});
const follows = (page: Page) => {
  const ids = { take: `tk_${"0".repeat(26)}`, layer: `ly_${"0".repeat(26)}` };
  return call(page, "camera.follow", { placement: CAMERA, target: BOX, t: 0, ...ids });
};
/** "On" is in the name of many others. */
const focuses = async (page: Page) => {
  await page.locator("[data-focus] select").first().selectOption(BOX);
  await expect(page.locator("[data-focus] [data-span]")).toHaveCount(1);
};
const FILM = "fi_01kdvdna01e008000000000001";
const TRACK = `tr_${"0".repeat(26)}`;
const SOUND = `au_${"0".repeat(26)}`;
/** Changes some of the arguments in the list of all commands, and does it. */
const doesWith = (args: object) => async (page: Page) => {
  const example = JSON.parse(await field(page, "Arguments").inputValue());
  await field(page, "Arguments").fill(JSON.stringify({ ...example, ...args }));
  await press(page, "Do");
};
const copied = { from: BOX, to: BOX, keys: [{ field: "at.s", at: [0] }], t: 705600000 };
/** What the finder cannot ask for it leaves to that list. */
const inList = (args: object): [Way, object, Way] => [
  "clip" in args ? aSound : aTrack,
  args,
  both((page) => isGone(page), doesWith(args)),
];
/** What `call` opened is closed again. */
const closes = clicks('button[data-do="all.show"]');
/** Two shots are taken with one camera, and the first of them is chosen. */
const shared = async (page: Page) => {
  const again = { id: `sh_${"0".repeat(26)}`, shot: "sh_01kdvdna0pe00800000000000p" };
  await call(page, "shot.again", { ...again, camera: CAMERA });
  await closes(page);
  await shot(page);
};
const addTrack = (page: Page) => {
  const buses = { newBus: `bu_${"0".repeat(26)}`, newMaster: `bu_${"0".repeat(25)}1` };
  const is = { id: TRACK, film: FILM, name: "Doors", bus: "effects", ...buses };
  return call(page, "audio.addTrack", is);
};
const aTrack = both(addTrack, closes);
const addSound = both(addTrack, (page) => {
  const asset = "9f86d081".repeat(8);
  return call(page, "audio.addClip", { id: SOUND, film: FILM, track: TRACK, asset, at: 0 });
});
const aSound = both(addSound, closes);
const row = (page: Page, name: string) =>
  page
    .getByRole("tree", { name: "In this scene" })
    .locator("[aria-selected]")
    .filter({ hasText: name });
const drags = (page: Page) =>
  page
    .locator("[data-shot]")
    .nth(1)
    .dragTo(page.locator("[data-shot]").first(), {
      targetPosition: { x: 4, y: 10 },
    });

/**
 * Every command: what is chosen first, how it is done by hand, and what is answered or done in
 * the finder. What has no button is done in the list of all commands, with these arguments.
 */
const COMMANDS: Record<string, [first: Way | null, hand: Way | object, find?: string[] | Way]> = {
  batch: [null, {}, both((page) => isGone(page), presses("Do"))],
  "project.rename": [null, { name: "New" }, ["New"]],
  "project.setShotNumbers": [null, picks("New numbers", "letters"), ["letters"]],
  "film.create": [null, { name: "Second" }, ["Second"]],
  "film.setFormat": [null, picks("Frames per second", "25/1"), ["25"]],
  "film.setLastShotAuto": [
    null,
    (page) => page.getByLabel("The last shot gets longer by itself").click(),
    ["Yes"],
  ],
  "film.setGrade": [clicks("[data-room=color]"), types("Brightness", "1.5"), ["bright", "1.5"]],
  "entity.create": [
    both(presses("+ Make"), clicks('[data-do="entity.create"]', "Box")),
    types("Name of the new one", "Crate"),
    ["Crate"],
  ],
  "entity.rename": [box, types("Name", "A"), ["A"]],
  "entity.setCategory": [box, picks("Category", "vehicle"), ["Vehicle"]],
  "entity.setCruise": [box, types("Usual speed", "9"), ["9"]],
  "entity.duplicate": [box, presses("Duplicate")],
  "entity.delete": [box, both(presses("Delete"), presses("Delete it"))],
  "entity.setBody": [box, types("width", "3"), ["3 1.4 4.2"]],
  "entity.setMaterial": [box, colors("entity.setMaterial"), sameColor],
  "entity.resetMaterial": [both(box, types("Roughness", "0.9")), presses("Reset")],
  "entity.attach": [box, both(presses("+ Attach"), presses("Attach ball"))],
  "entity.detach": [inBox, presses("Detach main"), ["main"]],
  "entity.setPart": [inBox, types("part x", "3"), ["main", "3 0 0"]],
  "entity.setSourceInfo": [box, types("Made by", "A"), ["by", "A"]],
  "camera.createFromView": [clicks("[data-room=shoot]"), presses("Place a camera here")],
  "camera.forkForShot": [shared, presses("A camera of its own")],
  "camera.setRig": [aCamera, (page) => field(page, "Arm: On").click(), ["arm", "No"]],
  "camera.addSpan": [
    aCamera,
    { level: "arm", t: 0, blend: undefined, values: undefined },
    ["arm", "0"],
  ],
  "camera.aim": [
    null,
    { lens: 50, p: undefined, q: undefined, byHand: undefined, t: undefined },
    ["50"],
  ],
  "camera.setExposure": [aCamera, types("Brighter by", "1"), ["1"]],
  "camera.setFocus": [aCamera, focuses, ["Box"]],
  // The button takes one of them away, and this takes all.
  "camera.deleteFocus": [both(aCamera, focuses), { span: undefined }],
  "camera.follow": [aCamera, follows, ["Box", "0"]],
  "camera.deleteSpan": [
    both(aCamera, types("Arm length m", "2")),
    (page) => page.locator("[data-level=arm] [data-do='camera.deleteSpan']").click(),
    ["arm", "0"],
  ],
  "camera.setShake": [
    aCamera,
    { size: undefined, roll: undefined, speed: undefined, waves: undefined },
  ],
  "scene.create": [null, { name: "A", sky: undefined }, ["A"]],
  "scene.setNumber": [null, types("Scene number", "7"), ["7"]],
  "scene.setSky": [null, picks("Behind everything", "hour"), ["The sky at an hour"]],
  "scene.setHour": [atHour, types("Hour", "18"), ["18"]],
  "sky.setWorld": [inWorld, presses("Mars"), ["Mars"]],
  "sky.addSun": [inWorld, presses("One more sun")],
  "sky.setSun": [inWorld, types("Lux without air", "50000"), ["sun", "50000"]],
  "sky.deleteSun": [inWorld, presses("Take out Sun"), ["sun"]],
  "scene.applyLook": [null, presses("Night of a film")],
  "scene.setCorners": [null, types("Dark corners", "2"), ["2"]],
  "scene.resetCorners": [types("Dark corners", "2"), presses("As at first"), []],
  "scene.setFog": [ticksFog, types("One sees", "100"), ["100"]],
  "scene.deleteFog": [ticksFog, ticksFog, []],
  "scene.setSkyPhoto": [inPhoto, types("Turned", "90"), ["90"]],
  "scene.setPlainDay": [clicks("[data-plain] summary"), types("Its sun", "50000"), ["50000"]],
  "scene.deleteHour": [both(atHour, runsOver), clicks('button[data-do="scene.deleteHour"]'), ["0"]],
  "location.setEarth": [atHour, types("North of the equator", "50"), ["50 0"]],
  "scene.setExposure": [null, types("Exposure of the scene", "12"), ["12"]],
  "scene.setDaylight": [null, types("Daylight", "0.5"), ["0.5"]],
  "scene.insertTime": [both(at10, clicks("[data-gap] summary")), presses("Add time here"), ["2s"]],
  "scene.removeTime": [at10, { from: 352800000, to: 705600000, part: undefined }, ["0.5s", "1s"]],
  "scene.applySet": [leave, clicks('button[data-do="scene.applySet"]'), [""]],
  "placement.drop": [null, clicks("li:has-text('Box (prop)') [data-do='placement.drop']"), ["Box"]],
  "placement.move": [box, types("x", "4"), ["4 0.7 0"]],
  "placement.rotate": [box, types("turn y", "30"), ["0 30 0"]],
  "placement.scale": [box, types("size", "2"), ["2"]],
  "placement.duplicate": [ball, presses("Duplicate here")],
  "entity.groupFrom": [two, presses("Make one of these")],
  "placement.ungroup": [grouped, presses("Take apart")],
  "placement.setInside": [grouped, presses("Hide it only here"), ["Box", "Seen", "No"]],
  "placement.align": [two, presses("Middle y"), ["y", "middle"]],
  "placement.distribute": [three, clicks("[data-do='placement.distribute']", "gaps x"), ["x"]],
  "placement.turnBy": [ball, { by: 30, axis: "y", around: undefined, t: undefined }, ["30", "y"]],
  "placement.growBy": [ball, { by: 2, t: undefined }, ["2"]],
  "placement.setLabel": [
    both(box, (page) => row(page, "Box").dblclick()),
    types("Its name in this scene", "Red"),
    ["Red"],
  ],
  "placement.setShow": [
    box,
    (page) => row(page, "Box").locator("[data-eye]").click(),
    ["No", "as before"],
  ],
  "placement.reorder": [
    (page) => row(page, "Floor").click(),
    (page) => page.keyboard.press("Alt+ArrowDown"),
    ["Ball"],
  ],
  "placement.setParent": [
    box,
    (page) => row(page, "Box").dragTo(row(page, "Camera A")),
    ["Camera A"],
  ],
  "placement.toGround": [both(box, types("y", "3")), presses("To the ground")],
  "placement.delete": [box, {}],
  "placement.pin": [box, presses("Pin this")],
  "placement.unpin": [both(both(box, presses("Pin this")), box), presses("Pinned: let go")],
  "placement.pinOthers": [box, presses("Pin all others")],
  "motion.clear": [box, { keep: undefined, t: undefined, p: undefined }],
  "motion.paste": [
    both(box, presses("Copy motion")),
    both((page) => field(page, "Onto Ball").check(), presses("Paste onto these")),
    ["Ball"],
  ],
  "motion.reverse": [box, presses("Reverse")],
  "motion.mirror": [box, presses("Mirror left and right")],
  "motion.stretch": [box, types("Length %", "50"), ["50"]],
  "motion.shift": [box, types("Motion later by", "2"), ["2"]],
  "motion.setPointAt": [box, both(clicks('[data-do="motion.setPointAt"]'), onPicture), onPicture],
  "motion.drawPath": [box, both(clicks('[data-do="motion.drawPath"]'), goesOn), goesOn],
  "motion.setPointName": [
    both(box, (page) => expect(field(page, "Point 1")).toBeVisible()),
    types("Point 1", "start"),
    ["Point 1", "start"],
  ],
  "motion.movePoints": [point2, { by: [0, 1, 0] }, ["0 1 0"]],
  "motion.setFacing": [box, picks("Looks", "stand"), ["As placed"]],
  "motion.setRotationOrder": [precisely, picks("Order of turning", "XYZ"), ["XYZ"]],
  "motion.toAxes": [precisely, presses("Each axis alone")],
  "motion.toPath": [both(precisely, presses("Each axis alone")), presses("As a path")],
  "motion.setPointShape": [point2, picks("Shape", "corner"), ["corner"]],
  "motion.insertPoint": [point2, { u: 0.5 }, ["0.5"]],
  "motion.deletePoints": [point2, key("Delete")],
  "motion.setPointTime": [point2, typesThere("Arrives", "3"), ["3"]],
  "motion.clearPointTime": [point2, presses("Take its time away")],
  "motion.setSpeed": [point2, typesThere("Speed", "50"), ["50"]],
  "motion.evenSpeed": [box, presses("Even speed")],
  "motion.setArrive": [how("own", "In"), typesThere("In", "9"), ["9"]],
  "motion.setLeave": [how("own", "Out"), typesThere("Out", "9"), ["9"]],
  "motion.setStay": [how("stops", "Stays"), typesThere("Stays", "2"), ["2"]],
  "motion.setValueKey": [box, { v: undefined }, ["Size", "1s"]],
  "motion.setKeyShape": [
    sized,
    { t: 0, shape: "line", in: undefined, out: undefined },
    ["Size", "0", "line"],
  ],
  "motion.moveKeys": [
    sized,
    { from: 0, t: 705600000, keys: undefined, by: undefined, add: undefined },
    ["0", "1s"],
  ],
  "motion.copyKeys": [sized, copied, both((page) => isGone(page), doesWith(copied))],
  "motion.deleteKeys": [sized, { t: 0 }, ["Size", "0"]],
  "clock.set": [box, types("Later by", "0.5"), ["0.5"]],
  "clock.hold": [box, { t: 0, len: 705600000 }, ["0", "1s"]],
  "layer.add": [box, presses("New layer"), [""]],
  "layer.set": [box, (page) => field(page, "Layer 1: On").click(), ["on", "No"]],
  "layer.reorder": [twoLayers, { index: 0 }, ["0"]],
  "layer.delete": [box, presses("Delete layer")],
  "layer.mergeDown": [twoLayers, presses("Merge with the one below")],
  "layer.convert": [
    twoLayers,
    (page) => page.locator("[data-layer] select").first().selectOption("over"),
    ["over"],
  ],
  "layer.fade": [box, { t: 0, len: 705600000 }, ["0", "1:00"]],
  "shot.add": [null, presses("+ Shot")],
  "shot.duplicate": [shot, presses("Duplicate")],
  "shot.delete": [shot, presses("Take out")],
  "shot.rename": [shot, types("Name", "Wide"), ["Wide"]],
  "shot.setNumber": [shot, types("Number", "9"), ["9"]],
  "shot.setNote": [shot, leaves("Note", "slow"), ["slow"]],
  "shot.setEnabled": [shot, (page) => page.getByLabel("In the film").click(), ["No"]],
  "shot.reorder": [(page) => page.locator("[data-shot]").nth(1).click(), drags, ["beginning"]],
  "shot.split": [at10, presses("Cut here")],
  "shot.cutTo": [at10, clicks("[aria-label='Cut to'] button >> nth=1"), ["2"]],
  "shot.setCalc": [shot, { name: "light", to: 1 }, ["light", "1"]],
  "shot.setCamera": [at10, key("Alt+2"), ["2"]],
  "shot.join": [clicks("[data-joint]"), key("Delete")],
  "shot.insert": [parted, presses("Insert")],
  "shot.overwrite": [parted, presses("Overwrite")],
  // The shot that is chosen gets what begins at the moment of the scene that is seen.
  "shot.replace": [both(shot, alone), presses("Replace the shot")],
  "shot.trim": [shot, types("How long", "3s"), ["end", "0.5s"]],
  "shot.trimTo": [at10, presses("Drop before"), ["before"]],
  "shot.rollTo": [both(clicks("[data-joint]"), at10), key("Shift+X")],
  "shot.slip": [shot, { shot: "sh_01kdvdna0pe00800000000000p", by: 352800000 }, ["0.5s"]],
  "shot.slide": [
    async (page) => {
      await at10(page);
      await press(page, "Cut here");
      await expect(page.locator("[data-shot]")).toHaveCount(3);
      await page.locator("[data-shot]").nth(1).click();
    },
    async (page) => {
      const shot = await page.locator("[data-shot]").nth(1).getAttribute("data-shot");
      await page.locator('button[data-do="all.show"]').click();
      await field(page, "Command").selectOption("shot.slide");
      await doesWith({ shot, by: 58800000 })(page);
    },
    ["2"],
  ],
  "shot.setTimeMap": [shot, types("Speed of the shot", "50"), ["50"]],
  "shot.again": [shot, picks("Once more with", "pl_01kdvdna0de00800000000000d"), ["2"]],
  "shot.roll": [
    clicks("[data-joint]"),
    {
      back: "sh_01kdvdna0qe00800000000000q",
      by: -705600000,
      front: "sh_01kdvdna0pe00800000000000p",
    },
    ["-1s"],
  ],
  "audio.addTrack": [null, { name: "Doors", bus: "effects" }, ["Doors", "effects"]],
  "audio.setTrack": inList({ track: TRACK, name: "Steps" }),
  "audio.addClip": inList({ track: TRACK, name: "A step" }),
  "audio.setClip": inList({ clip: SOUND, name: "A step" }),
  "audio.trimClip": inList({ clip: SOUND, len: 705600000 }),
  "audio.deleteClip": inList({ clip: SOUND }),
  "audio.deleteTrack": inList({ track: TRACK }),
  "marker.add": [at10, key("m")],
  "marker.set": [marked, types("Marker name", "Boom"), ["Name", "Boom"]],
  "marker.delete": [marked, key("Delete")],
  "motion.goWith": [
    both(marked, point2),
    (page) => page.getByRole("combobox", { name: "Goes with" }).selectOption({ label: "Marker 1" }),
    ["Marker 1"],
  ],
  "value.set": [null, {}, both((page) => isGone(page), presses("Do"))],
};

test("every command has its two ways here", () => {
  const all = TABLE.filter(({ kind }) => kind === "command").map(({ name }) => name);
  // This project is calculated in the newest ways, so there is nothing to change to. And nothing
  // on the page makes data in pieces yet, or could be asked which pieces.
  const none = ["project.setCalc", "data.create", "data.swap", "data.delete"];
  expect([...Object.keys(COMMANDS), ...none].sort()).toEqual(all.sort());
});

/**
 * All of these on one page, one after another. After one that fails the next one gets a new page.
 * The picture is small, because nothing here is about it and it is drawn again all the time.
 */
test.describe(() => {
  let page: Page;
  test.use({ viewport: { width: 1280, height: 700 } });
  test.beforeAll(async ({ browser }) => {
    page = await browser.newPage();
    await begin(page);
  });
  test.afterAll(() => page.close());

  for (const [name, [first, hand, find = []]] of Object.entries(COMMANDS)) {
    test(`${name} is the same when it is found as when it is pressed`, async () => {
      const byHand = async () => {
        if (typeof hand === "function") return hand(page);
        await page.locator('button[data-do="all.show"]').click();
        await field(page, "Command").selectOption(name);
        await doesWith(hand)(page);
      };
      const inFinder = async () => {
        const own = {
          "film.setFormat": "프레임률",
          "entity.create": "Make a box",
          "scene.applyLook": "Night of a film",
        }[name];
        const title = own ?? TABLE.find((one) => one.name === name)?.title.en ?? "";
        await through(page, title, ...(Array.isArray(find) ? find : []));
        if (typeof find === "function") await find(page);
        await isGone(page);
      };
      const said: string[][] = [];
      for (const way of [byHand, inFinder]) {
        await open(page);
        await first?.(page);
        await asked(page);
        await way();
        const sent: string[] = [];
        await expect(async () => {
          sent.push(...(await asked(page)));
          // What is dragged is begun, changed and let go of.
          expect(sent).toHaveLength(sent[0]?.includes('"drag.begin"') ? 3 : 1);
        }).toPass({ timeout: 5000 });
        said.push(sent);
        // It is done before the project goes, or it would be done to the next one.
        await expect(page.locator('[data-do="history.undo"]').first()).toBeEnabled();
        await leave(page);
      }
      expect(said[0]?.[0]).toContain(`"${name}"`);
      expect(said[1]).toEqual(said[0]);
    });
  }
});

test("everything that can be done is found, and what cannot be done says why", async ({ page }) => {
  await open(page);
  await press(page, "Find");
  await expect(finder(page)).toContainText(/50 of \d+/);
  for (const { name, title } of TABLE) {
    await input(page).fill(title.en);
    await expect(line(page, name).first(), name).toBeVisible();
  }
  const placed = "Choose something in a scene first";
  const reasons = Object.entries({
    "entity.rename entity.setBody entity.setMaterial": "Choose a thing first",
    "placement.delete placement.move placement.rotate placement.scale placement.turnBy": placed,
    "placement.duplicate": placed,
    "motion.clear motion.setPointAt motion.setPointName placement.toGround": placed,
    "shot.delete shot.duplicate shot.rename shot.reorder": "Choose a shot first",
    "shot.setEnabled shot.setNote shot.setNumber": "Choose a shot first",
    "shot.join": "Choose the place between two shots first",
    "history.undoThis": "Choose something first",
    "view.back": "Nobody looked around",
  }).flatMap(([names, why]) => names.split(" ").map((name) => [name, why] as const));
  expect(reasons).toHaveLength(23);
  await asked(page);
  for (const [name, why] of reasons) {
    await input(page).fill(TABLE.find((one) => one.name === name)?.title.en ?? "");
    await expect(lines(page).first()).toHaveAttribute("data-do", name);
    await expect(line(page, name)).toHaveAttribute("aria-disabled", "true");
    await expect(line(page, name)).toContainText(why);
    await page.keyboard.press("Enter");
    await expect(says(page)).toHaveText(why);
  }
  expect(await asked(page)).toEqual([]);

  // Every letter that is typed is there with the next picture.
  const times = await input(page).evaluate((input: HTMLInputElement) => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    return Array.from({ length: 20 }, (_, n) => {
      const before = performance.now();
      set?.call(input, "change a shot of it".slice(0, 1 + (n % 5)));
      input.dispatchEvent(new Event("input", { bubbles: true }));
      if (!document.querySelector("#found")?.textContent) throw new Error("nothing is found");
      return performance.now() - before;
    });
  });
  expect(times.sort((a, b) => a - b)[10]).toBeLessThanOrEqual(8);
});

test("the finder asks for what is missing, and remembers what was done", async ({ page }) => {
  await open(page);
  await through(page, "프레임률");
  await expect(lines(page).filter({ hasText: "(now)" })).toHaveText("24 (now)");
  for (const rate of ["25", "30"]) {
    await expect(lines(page).getByText(rate, { exact: true })).toBeVisible();
  }
  // One step back, then out of it. Nothing was done, and the text is still there.
  await page.keyboard.press("Escape");
  await expect(input(page)).toHaveValue("프레임률");
  await page.keyboard.press("Escape");
  await isGone(page);
  expect(await asked(page)).toEqual([]);
  await through(page, "프레임률", "25");
  await expect(rate(page)).toHaveValue("25/1");
  expect(await asked(page)).toEqual([
    expect.stringMatching(/^{"name":"film.setFormat","args":{"film":"fi_\w+","fps":\[25,1]}}$/),
  ]);
  await press(page, "Undo");
  await expect(rate(page)).toHaveValue("24/1");

  await through(page, "Make a box", "");
  await expect(page.getByRole("button", { name: "Box 1 (prop)" })).toBeVisible();
  for (const again of [false, true]) {
    if (again) await page.reload();
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
    await page.keyboard.press("ControlOrMeta+k");
    await expect(lines(page).nth(0)).toContainText("Make a box");
    await expect(lines(page).nth(1)).toHaveAttribute("data-do", "history.undo");
    await page.keyboard.press("Escape");
  }
});

test("what does not fit is said where it was typed, and does nothing", async ({ page }) => {
  await open(page);
  await at10(page);
  await through(page, "Go to a frame", "");
  await expect(says(page)).toHaveText('"n" is not a whole number');
  await answer(page, "1.5");
  await expect(says(page)).toHaveText('"n" is not a whole number');
  await answer(page, "12");
  await isGone(page);
  await expect(field(page, "Frame")).toHaveValue("12");

  await through(page, "Look around", "x", "");
  await expect(says(page)).toHaveText('"x" is not a number');
  for (let n = 0; n < 3; n++) await page.keyboard.press("Escape");
  const back = page.locator('[data-panel=view] [data-do="view.back"]');
  await expect(back).toHaveCount(0);
  const before = await still(canvas(page));
  await through(page, "Look around", "x", "40");
  await expect(back).toBeEnabled();
  await expect.poll(async () => (await canvas(page).screenshot()).equals(before)).toBe(false);

  // It is a scene that is seen now.
  await types("Timecode", "1s")(page);
  await through(page, "Go to a moment", "");
  await expect(says(page)).toHaveText('"seconds" is not a number');
  await answer(page, "2");
  await expect(field(page, "Timecode")).toHaveValue("00:00:02:00");
  await expect(page.getByRole("button", { name: "Restart" })).toHaveCount(0);
});

test("what only has things that can be left out asks for them too", async ({ page }) => {
  await open(page);
  const begins = async (name: string) => {
    await page.keyboard.press("ControlOrMeta+k");
    await input(page).fill(name);
    await page.keyboard.press("Enter");
  };
  await begins("Choose the part to repeat");
  await answer(page, "1s", "2s");
  await isGone(page);
  await expect(page.getByRole("button", { name: "Whole film", exact: true })).toBeVisible();
  await begins("Choose the quality on screen");
  await answer(page, "fast");
  await isGone(page);
  await begins("Make each one differ");
  await answer(page, "size", "0.07");
  await isGone(page);
  await page.locator("[data-room=place]").click();
  await expect(page.locator('input[data-do="placement.vary"]').nth(1)).toHaveValue("7");

  // A color is as ready as a text.
  await row(page, "Box").click();
  await begins("Change the material of an entity");
  await expect(input(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await isGone(page);
  await begins("Change the material of an entity");
  await input(page).fill("#336699");
  await page.keyboard.press("Enter");
  await isGone(page);
  await begins("Go along with a marker");
  await expect(says(page)).toHaveText("Which marker? There is none yet");
});

test("what was refused is not told any more when it is done right", async ({ page }) => {
  await open(page);
  const alert = page.locator("main > [role=alert]");
  const large = async (word: string) => {
    await through(page, "Choose the kind of video file", "", word);
    await isGone(page);
  };
  await large("nonsense");
  await expect(alert).toContainText('"nonsense" is no size of a file');
  // Something else that goes well says nothing about it.
  await through(page, "Again and again");
  await expect(alert).toHaveCount(1);
  await large("small");
  await expect(alert).toHaveCount(0);
});

test("a time that is none is asked for again, also when the next thing is asked", async ({
  page,
}) => {
  await open(page);
  await box(page);
  await through(page, "Hold still here", "7:61:05");
  await expect(says(page)).toHaveText("seconds go to 59");
  await expect(finder(page)).toContainText("From when on");
  await expect(input(page)).toHaveValue("7:61:05");
  expect(await asked(page)).toEqual([]);
  await answer(page, "7:05", "2:00");
  await isGone(page);
  const [sent = ""] = await asked(page);
  expect(JSON.parse(sent).args).toMatchObject({ t: 173 * 29_400_000, len: 48 * 29_400_000 });
});

test("what is asked stays when something is chosen in the meantime", async ({ page }) => {
  await open(page);
  await through(page, "씬에 떨구기");
  await expect(lines(page).first()).toBeVisible();
  const chosen = page.locator("button", { hasText: "Ball (prop)" });
  await chosen.evaluate((button: HTMLElement) => button.click());
  await expect(field(page, "Name")).toHaveValue("Ball");
  await expect(finder(page)).toContainText(": What");
  await answer(page, "Box");
  await isGone(page);
  await expect.poll(() => asked(page)).toEqual([expect.stringContaining("placement.drop")]);
});

test("the finder is in the window where its key was pressed", async ({ page }) => {
  await open(page);
  await at10(page);
  await page.getByText("Second window", { exact: true }).click();
  const [there] = await Promise.all([page.waitForEvent("popup"), press(page, "Library")]);
  there.on("pageerror", (error) => errors.push(error.message));
  await box(there);
  await asked(page);
  await there.keyboard.press("ControlOrMeta+k");
  await there.keyboard.type("b2");
  await expect(input(there)).toHaveValue("b2");
  await isGone(page);
  await expect(tool(page)).toHaveCount(0);
  expect(await asked(page)).toEqual([]);
  // There everything is asked and done as well.
  await answer(there, "프레임률", "25");
  await isGone(there);
  await expect(rate(page)).toHaveValue("25/1");
  expect(await asked(page)).toHaveLength(1);
  // The same key in the other window brings it there, and it does not go with a window.
  await there.keyboard.press("ControlOrMeta+k");
  await expect(input(there)).toBeFocused();
  await page.keyboard.press("ControlOrMeta+k");
  await expect(input(page)).toBeFocused();
  await isGone(there);
  await page.keyboard.press("Escape");
  await there.keyboard.press("ControlOrMeta+k");
  await expect(input(there)).toBeFocused();
  await there.close();
  await expect(page.getByText("Second window", { exact: true })).toBeVisible();
  await press(page, "Find");
  await expect(input(page)).toBeFocused();
});

test("with the finder alone a box is made, put there, and seen by another camera", async ({
  page,
}, info) => {
  await open(page);
  const now = page.locator("[data-now-shot]");
  await expect(now).toContainText("Camera A");
  const before = await still(canvas(page));
  await through(page, "make box", "Crate");
  await expect(page.getByRole("button", { name: "Crate (prop)" })).toBeVisible();
  await through(page, "씬에 떨구기");
  await expect(page.getByRole("tree", { name: "In this scene" })).toContainText("Crate");
  await expect.poll(async () => (await canvas(page).screenshot()).equals(before)).toBe(false);
  const crate = await still(canvas(page));
  await through(page, "camera of a shot", "2");
  await expect(now).toContainText("Camera B");
  await expect.poll(async () => (await canvas(page).screenshot()).equals(crate)).toBe(false);
  await page.keyboard.press("ControlOrMeta+k");
  await input(page).fill("ㅅㅈ");
  await page.screenshot({ path: info.outputPath("found.png") });
});

test("F1 tells about the button below the mouse, or about the field one writes in", async ({
  page,
}) => {
  await open(page);
  const undo = page.locator('button[data-do="history.undo"]');
  await expect(undo).toHaveAttribute("title", /^Undo · Ctrl\+Z\n.*\nNothing was done yet$/);
  // It is off, so it hears nothing of the mouse.
  await undo.hover({ force: true });
  await page.keyboard.press("F1");
  const help = page.getByRole("region", { name: "Help" });
  await expect(help).toContainText(/Undo.*Ctrl\+Z.*Not now: Nothing was done yet/s);
  await field(page, "Scene number").focus();
  await page.keyboard.press("F1");
  await expect(help).toContainText("Change the number of a scene");
  await help.getByRole("button", { name: "Close" }).click();
  await expect(help).toHaveCount(0);
  await undo.hover({ force: true });
  await page.keyboard.press("F1");
  await expect(help).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(help).toHaveCount(0);
});

test("what is typed into the finder is only text, also while a letter is put together", async ({
  page,
}) => {
  await open(page);
  await box(page);
  await field(page, "Name").focus();
  await page.keyboard.press("ControlOrMeta+k");
  await expect(input(page)).toBeFocused();
  await asked(page);
  await page.keyboard.type("b 1");
  await page.keyboard.press("Delete");
  await expect(input(page)).toHaveValue("b 1");
  await input(page).fill("상자");
  for (const more of [{ isComposing: true }, { keyCode: 229 }]) {
    await input(page).dispatchEvent("keydown", { key: "Enter", bubbles: true, ...more });
  }
  await expect(input(page)).toHaveValue("상자");
  expect(await asked(page)).toEqual([]);
  await expect(tool(page)).toHaveCount(0);
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
  // It goes away with its own key, and the focus is where it was.
  await page.keyboard.press("ControlOrMeta+k");
  await isGone(page);
  await expect(field(page, "Name")).toBeFocused();
});
