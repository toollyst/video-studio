import type { FilmEditor } from "./bc-editor.ts";
import { tone } from "./bc-files.ts";

/**
 * As in actions.ts: one thing that somebody does with "Red", which is chosen before each of them.
 * These need the editor for films, so the chains take the fixture of bc-app.ts for them.
 */
export type FilmAction = { name: string; do: (editor: FilmEditor) => Promise<void> };

/** Red gets a way of its own from here to the left. */
const goes = (e: FilmEditor) => e.moveOver("Red", 48, [0.25, 0.8]);
/** The same, and Red is chosen again, with everything about its movement. */
const inMove = async (e: FilmEditor) => {
  await goes(e);
  await e.enter("move");
  await e.chooseNamed("Red");
};
const onPath = (name: string, act: (e: FilmEditor) => Promise<void>): FilmAction => ({
  name,
  do: async (e) => {
    await inMove(e);
    await act(e);
  },
});
const withLayer = (
  name: string,
  act: (e: FilmEditor, layer: string) => Promise<void>,
): FilmAction => ({
  name,
  do: async (e) => {
    await inMove(e);
    await e.press("New layer");
    const [layer = ""] = await e.layers();
    await act(e, layer);
  },
});
const onShot = (name: string, act: (e: FilmEditor) => Promise<void>): FilmAction => ({
  name,
  do: async (e) => {
    await e.enter("shoot");
    await e.chooseShot(1);
    await act(e);
  },
});
const onCamera = (name: string, act: (e: FilmEditor) => Promise<void>): FilmAction => ({
  name,
  do: async (e) => {
    await e.enter("shoot");
    await e.chooseNamed("Camera A");
    await act(e);
  },
});
const onSound = (name: string, act: (e: FilmEditor) => Promise<void>): FilmAction => ({
  name,
  do: async (e) => {
    await e.addSound(tone("tone.wav", 1, 0.25, 440), 24);
    await e.chooseSound("tone");
    await act(e);
  },
});
const rig = (part: string, field: string, value: string) =>
  onCamera(`${part}: ${field}`, async (e) => {
    if (!(await e.isTicked(`${part}: On`))) await e.tick(`${part}: On`);
    await e.type(field, value);
  });

/** Two cuts, and the film is at its beginning. */
const threeShots = async (e: FilmEditor) => {
  await e.enter("join");
  for (const frame of [48, 96]) {
    await e.goToFrame(frame);
    await e.cutHere();
  }
  await e.goToFrame(0);
};

export const filmActions: FilmAction[] = [
  // Shots
  onShot("length of a shot", (e) => e.type("How long", "72f")),
  onShot("name of a shot", (e) => e.type("Name", "Arrival")),
  onShot("number of a shot", (e) => e.type("Number", "7B")),
  { name: "note of a shot", do: (e) => e.change(1, "note", "more light") },
  onShot("speed of a shot", (e) => e.type("Speed of the shot", "50")),
  onShot("shot out of the film", (e) => e.tick("In the film")),
  onShot("duplicate a shot", (e) => e.press("Duplicate")),
  onShot("once more with a camera", (e) => e.pick("Once more with", 1)),
  onShot("take a shot out", (e) => e.press("Take out")),
  {
    name: "cut and join again",
    do: async (e) => {
      await e.goToFrame(60);
      await e.cutHere();
      await e.addShot();
      await e.joinAfter(1);
    },
  },
  {
    name: "pull a cut",
    do: async (e) => {
      await e.enter("join");
      await e.goToFrame(120);
      await e.cutHere();
      await e.dragCut(1, 80);
    },
  },
  {
    name: "change the order of the shots",
    do: async (e) => {
      await e.enter("join");
      await e.goToFrame(120);
      await e.cutHere();
      await e.dragShot(1, 700);
    },
  },
  {
    name: "a shot shows what is earlier",
    do: async (e) => {
      await threeShots(e);
      await e.key("t");
      await e.dragShot(2, 80);
      await e.key("t");
    },
  },
  {
    name: "a shot comes later between the others",
    do: async (e) => {
      await threeShots(e);
      await e.key("t");
      await e.dragShot(2, 80, true);
      await e.key("t");
    },
  },
  {
    name: "what is before is dropped",
    do: async (e) => {
      await e.goToFrame(30);
      await e.key("Alt+[");
    },
  },
  {
    name: "what is after is dropped",
    do: async (e) => {
      await e.goToFrame(30);
      await e.key("Alt+]");
    },
  },
  {
    name: "a cut comes here",
    do: async (e) => {
      await threeShots(e);
      await e.chooseCut(1);
      await e.goToFrame(70);
      await e.key("Shift+X");
    },
  },
  {
    name: "cut to another camera",
    do: async (e) => {
      await e.addCamera();
      await e.goToFrame(60);
      await e.key("2");
    },
  },
  {
    name: "another camera for a shot",
    do: async (e) => {
      await e.addCamera();
      await e.chooseShot(1);
      await e.key("Alt+2");
    },
  },
  {
    name: "a camera of its own",
    do: async (e) => {
      await e.addShot();
      await e.enter("shoot");
      await e.chooseShot(2);
      await e.press("A camera of its own");
    },
  },
  { name: "numbers like 12A", do: (e) => e.pick("New numbers", "12A") },
  { name: "last shot stays as it is", do: (e) => e.lastShotGrows(false) },
  // Films
  {
    // The page shows the scene alone after that, and undo does not lead back to the film.
    name: "new film",
    do: async (e) => {
      await e.newFilm();
      await e.chooseFilm("Film");
      if (await e.isSaid("Back to the film")) await e.press("Back to the film");
    },
  },
  { name: "size of the film", do: (e) => e.setFormat({ width: "1280" }) },
  { name: "ratio of the film", do: (e) => e.setFormat({ ratio: "2.39" }) },
  { name: "rate of the film", do: (e) => e.setFormat({ rate: "25" }) },
  { name: "start of the film", do: (e) => e.setFormat({ start: "01:00:00:00" }) },
  { name: "brightness of the film", do: (e) => e.setLook("brightness", "0.5") },
  { name: "contrast of the film", do: (e) => e.setLook("contrast", "1.3") },
  { name: "temperature of the film", do: (e) => e.setLook("temperature", "4500") },
  // A way
  { name: "be here at frame 48", do: goes },
  onPath("reverse", (e) => e.press("Reverse")),
  onPath("mirror", (e) => e.press("Mirror left and right")),
  onPath("length of a motion", (e) => e.type("Length %", "150")),
  onPath("motion later", (e) => e.type("Motion later by", "12f")),
  onPath("clear, stay here", (e) => e.press("Clear: stay here")),
  {
    // It is somewhere else first, or all would be as it was before the way.
    name: "clear, back to the start",
    do: async (e) => {
      await e.type("x", "0.5");
      await inMove(e);
      await e.press("Clear: back to the start");
    },
  },
  onPath("name of a point", (e) => e.type("Point 2", "Door")),
  onPath("how it passes a point", (e) => e.pick("How", "Gently")),
  onPath("point as a corner", async (e) => {
    await e.press("Choose point 2");
    await e.pick("Shape", "Corner");
  }),
  onPath("delete a point", async (e) => {
    await e.press("Choose point 2");
    await e.press("Delete");
  }),
  onPath("looks as placed", (e) => e.pick("Looks", "As placed")),
  onPath("backwards", (e) => e.press("Backwards")),
  onPath("each axis alone", (e) => e.press("Each axis alone")),
  // Time
  { name: "later by", do: (e) => inThing(e, () => e.type("Later by", "12f")) },
  { name: "speed of time", do: (e) => inThing(e, () => e.type("Speed of time", "0.5")) },
  { name: "moves every 2 frames", do: (e) => inThing(e, () => e.pick("Moves every", "2 frames")) },
  { name: "hold here", do: (e) => inThing(e, () => e.press("Hold here")) },
  { name: "follows the other one", do: (e) => inThing(e, () => e.pick("Follows", "Blue")) },
  {
    name: "order of turning",
    do: (e) =>
      inThing(e, async () => {
        await e.unfold("Precisely");
        await e.pick("Order of turning", 0);
      }),
  },
  { name: "size over time", do: (e) => inThing(e, () => e.tick("Size over time")) },
  { name: "not seen", do: (e) => inThing(e, () => e.tick("Visible")) },
  // Layers
  withLayer("name of a layer", (e, layer) => e.type(`${layer}: what it is called`, "Hop")),
  withLayer("layer off", (e, layer) => e.tick(`${layer}: On`)),
  withLayer("layer locked", (e, layer) => e.tick(`${layer}: Locked`)),
  withLayer("layer at 40 %", (e, layer) => e.type(`${layer} %`, "40")),
  withLayer("layer in another way", async (e, layer) =>
    e.setLayerMode(layer, (await e.layerMode(layer)) === "Adds" ? "Covers" : "Adds"),
  ),
  withLayer("delete a layer", (e) => e.press("Delete layer")),
  // Sound
  { name: "new track", do: (e) => e.addTrack("Music") },
  onSound("add a sound", async () => {}),
  onSound("gain", (e) => e.type("Gain", "-6")),
  onSound("sound begins later", (e) => e.type("Begins", "48f")),
  onSound("sound is shorter", (e) => e.type("Length", "12f")),
  onSound("sound fades in", (e) => e.type("Fade in", "12f")),
  onSound("pull a sound", (e) => e.dragSound("tone", 120)),
  onSound("delete a sound", (e) => e.press("Delete the sound")),
  onSound("track off", async (e) => {
    const [track = ""] = await e.tracks();
    await e.changeTrack(track, "on", false);
  }),
  // What carries a camera
  rig("Arm", "Arm length m", "2"),
  rig("Head", "Head pan °", "15"),
  rig("Hand", "Hand size % of the picture", "3"),
  rig("Fix", "Fix x m", "0.5"),
  onCamera("focus", (e) => e.type("Sharp at", "3")),
  onCamera("shutter", (e) => e.type("Shutter angle", "90")),
  onCamera("lens over time", (e) => e.tick("Lens over time")),
  { name: "a camera from here", do: (e) => e.addCamera() },
];

async function inThing(e: FilmEditor, act: () => Promise<void>) {
  await e.enter("move");
  await e.chooseNamed("Red");
  await act();
}
