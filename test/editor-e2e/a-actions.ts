import type { EditorA } from "./a-editor.ts";
import type { Action } from "./actions.ts";
import { expect } from "./app.ts";

/**
 * What somebody does with "Red", which is chosen before each of them, for every function
 * that changes the project and is not in actions.ts. "Blue" stands beside it. Needs TodayA, because
 * some of the fields are folded at first.
 */
export type ActionA = Omit<Action, "do"> & {
  about: string;
  do: (a: EditorA) => Promise<unknown>;
};

const hour = async (a: EditorA) => {
  await a.pick("Behind everything", "The sky at an hour");
};

export const actionsA: ActionA[] = [
  {
    name: "move z",
    about: "placement.move",
    on: "Red",
    again: false,
    do: (a) => a.write("z", "-2"),
  },
  {
    name: "arrow x pulled",
    about: "placement.move",
    on: "Red",
    do: (a) => a.grab("move x", [60, 0]),
  },
  {
    name: "ring y pulled",
    about: "placement.turnBy",
    on: "Red",
    do: (a) => a.grab("turn y", [60, 15]),
  },
  {
    name: "square x pulled",
    about: "placement.growBy",
    on: "Red",
    do: (a) => a.grab("size x", [40, 0]),
  },
  {
    name: "another name",
    about: "entity.rename",
    on: "Red",
    again: false,
    do: (a) => a.write("Name", "Redder"),
  },
  {
    name: "another category",
    about: "entity.setCategory",
    on: "Red",
    again: false,
    do: (a) => a.pick("Category", "Vehicle"),
  },
  {
    name: "usual speed",
    about: "entity.setCruise",
    on: "Red",
    again: false,
    do: (a) => a.write("Usual speed", "20"),
  },
  {
    name: "where it came from",
    about: "entity.setSourceInfo",
    on: "Red",
    again: false,
    do: (a) => a.write("Made by", "Somebody"),
  },
  {
    name: "made as a ball",
    about: "entity.setBody",
    on: "Red",
    again: false,
    do: (a) => a.pick("Made as", "Ball"),
  },
  {
    name: "wider",
    about: "entity.setBody",
    on: "Red",
    again: false,
    do: (a) => a.write("width", "2"),
  },
  {
    name: "round edges",
    about: "entity.setBody",
    on: "Red",
    again: false,
    do: (a) => a.write("round edges", "0.2"),
  },
  {
    name: "a ball attached",
    about: "entity.attach",
    on: "Red",
    do: async (a) => {
      await a.press("+ Attach");
      await a.press("Attach ball");
    },
  },
  {
    name: "part moved",
    about: "entity.setPart",
    on: "Red",
    again: false,
    do: (a) => a.write("part y", "0.5"),
  },
  { name: "part left out", about: "entity.setPart", on: "Red", do: (a) => a.toggle("Is there") },
  {
    name: "a part taken off",
    about: "entity.detach",
    on: "Red",
    do: async (a) => {
      await a.press("+ Attach");
      await a.press("Attach ball");
      await a.press("+ Attach");
      await a.press("Attach cone");
      await a.press("Detach shape");
    },
  },
  {
    name: "painted",
    about: "entity.setMaterial",
    on: "Red",
    again: false,
    do: (a) => a.paint("color", "#c02020"),
  },
  {
    name: "metal",
    about: "entity.setMaterial",
    on: "Red",
    again: false,
    do: (a) => a.write("Metal", "1"),
  },
  {
    name: "surface reset",
    about: "entity.resetMaterial",
    on: "Red",
    do: async (a) => {
      await a.write("Roughness", "0.9");
      await a.write("Coat", "1");
      await a.press("Reset");
      // Else it would be as it was.
      await a.write("Coat", "0.5");
    },
  },
  {
    name: "one made only",
    about: "entity.create",
    on: "Red",
    do: (a) => a.make("Cone", "Hat"),
  },
  {
    name: "entity doubled",
    about: "entity.duplicate",
    on: "Red",
    do: async (a) => {
      await a.chooseMade("Red");
      await a.press("Duplicate");
    },
  },
  {
    name: "entity deleted",
    about: "entity.delete",
    on: "Red",
    do: async (a) => {
      await a.chooseMade("Red");
      await a.press("Delete");
      await a.press("Delete it");
    },
  },
  { name: "put in once more", about: "placement.drop", on: "Red", do: (a) => a.putIn("Red") },
  {
    name: "a row",
    about: "placement.duplicate",
    on: "Red",
    do: async (a) => {
      await a.write("Row of", "3");
      await a.press("Make the row");
    },
  },
  {
    name: "all others pinned",
    about: "placement.pinOthers",
    on: "Red",
    do: (a) => a.press("Pin all others"),
  },
  {
    name: "pinned and let go",
    about: "placement.unpin",
    on: "Red",
    do: async (a) => {
      await a.write("x", "0.3");
      await a.press("Pin all others");
      await a.press("Let all go");
    },
  },
  {
    name: "to the ground",
    about: "placement.toGround",
    on: "Red",
    do: async (a) => {
      await a.write("y", "3");
      await a.write("x", "0.4");
      await a.press("To the ground");
    },
  },
  { name: "not visible", about: "placement.setShow", on: "Red", do: (a) => a.toggle("Visible") },
  {
    name: "no shadow",
    about: "placement.setShow",
    on: "Red",
    do: (a) => a.toggle("Throws a shadow"),
  },
  {
    name: "make one of these",
    about: "entity.groupFrom",
    on: "Red",
    again: false,
    do: async (a) => {
      await a.chooseAlso("Blue");
      await a.press("Make one of these");
    },
  },
  {
    name: "take apart",
    about: "placement.ungroup",
    on: "Red",
    do: async (a) => {
      await a.chooseAlso("Blue");
      await a.press("Make one of these");
      await a.press("Take apart");
    },
  },
  {
    name: "hidden only here",
    about: "placement.setInside",
    on: "Red",
    again: false,
    do: async (a) => {
      await a.chooseAlso("Blue");
      await a.press("Make one of these");
      await a.press("Hide it only here");
    },
  },
  {
    name: "lined up",
    about: "placement.align",
    on: "Red",
    do: async (a) => {
      await a.chooseAlso("Blue");
      await a.press("Middle x");
    },
  },
  {
    name: "follows Blue",
    about: "camera.follow",
    on: "Red",
    again: false,
    do: (a) => a.pick("Follows", "Blue"),
  },
  {
    name: "camera moved",
    about: "camera.aim",
    again: false,
    on: "Camera A",
    do: (a) => a.write("z", "9"),
  },
  {
    name: "camera sharp at",
    about: "camera.setFocus",
    again: false,
    on: "Camera A",
    do: (a) => a.pick("On", "Red"),
  },
  {
    name: "camera sharp everywhere again",
    about: "camera.setFocus",
    again: false,
    on: "Camera A",
    do: async (a) => {
      await a.pick("On", "Red");
      await a.write("Aperture f/", "4");
      await a.press("Delete");
      await a.write("Aperture f/", "8");
    },
  },
  {
    name: "camera shutter",
    about: "camera.setExposure",
    again: false,
    on: "Camera A",
    do: (a) => a.write("Shutter angle", "90"),
  },
  {
    name: "camera by hand",
    about: "camera.setShake",
    on: "Camera A",
    do: (a) => a.toggle("Hand: On"),
  },
  {
    name: "camera on an arm",
    about: "camera.setRig",
    on: "Camera A",
    do: (a) => a.toggle("Arm: On"),
  },
  {
    name: "camera, another span",
    about: "camera.addSpan",
    on: "Camera A",
    do: async (a) => {
      await a.toSecond(2);
      await a.press("Add span");
    },
  },
  {
    name: "camera, a span away",
    about: "camera.deleteSpan",
    on: "Camera A",
    do: async (a) => {
      await a.toSecond(2);
      await a.press("Add span");
      await a.toSecond(4);
      await a.press("Add span");
      await a.press("Delete span");
    },
  },
  {
    name: "a camera from this view",
    about: "camera.createFromView",
    on: "Red",
    do: async (a) => {
      await a.goTo("shoot");
      await a.press("Place a camera here");
      await a.goTo("place");
    },
  },
  {
    name: "a camera of its own",
    about: "camera.forkForShot",
    on: "Red",
    do: async (a) => {
      await a.toSecond(3);
      await a.press("Cut here");
      await a.chooseShot(2);
      await a.press("A camera of its own");
    },
  },
  { name: "another film", about: "film.create", do: (a) => a.press("New film") },
  { name: "film wide", about: "film.setFormat", again: false, do: (a) => a.pick("Aspect", "2.39") },
  {
    name: "film 25 frames",
    about: "film.setFormat",
    again: false,
    do: (a) => a.pick("Frames per second", "25"),
  },
  {
    name: "film contrast",
    about: "film.setGrade",
    again: false,
    do: async (a) => {
      await a.goTo("color" as "place");
      await a.write("Contrast", "1.3");
      await a.goTo("place");
    },
  },
  {
    name: "last shot stays as long",
    about: "film.setLastShotAuto",
    do: (a) => a.toggle("The last shot gets longer by itself"),
  },
  { name: "sky at an hour", about: "scene.setSky", do: hour },
  {
    name: "evening",
    about: "scene.setHour",
    again: false,
    do: async (a) => {
      await hour(a);
      await a.write("Hour", "18");
    },
  },
  {
    name: "far in the north",
    about: "location.setEarth",
    again: false,
    do: async (a) => {
      await hour(a);
      await a.write("North of the equator", "70");
    },
  },
  {
    name: "on Mars",
    about: "sky.setWorld",
    do: async (a) => {
      await hour(a);
      await a.press("Mars");
    },
  },
  {
    name: "one more sun",
    about: "sky.addSun",
    do: async (a) => {
      await hour(a);
      await a.press("One more sun");
    },
  },
  {
    name: "a weaker sun",
    about: "sky.setSun",
    again: false,
    do: async (a) => {
      await hour(a);
      await a.write("Lux without air", "20000");
    },
  },
  {
    name: "a sun less",
    about: "sky.deleteSun",
    do: async (a) => {
      await hour(a);
      await a.press("Two suns");
      await a.pressBeginning("Take out ");
    },
  },
  {
    name: "plain day, weaker sun",
    about: "scene.setPlainDay",
    again: false,
    do: (a) => a.write("Its sun", "20000"),
  },
  { name: "day for night", about: "scene.applyLook", do: (a) => a.press("Day for night") },
  {
    name: "fog thicker",
    about: "scene.setFog",
    do: async (a) => {
      await a.toggle("Fog");
      await a.write("One sees", "20");
    },
  },
  {
    name: "fog, one moment away",
    about: "scene.deleteFog",
    do: async (a) => {
      await a.toggle("Fog");
      await a.toggle("The fog changes over time");
      await a.toSecond(2);
      await a.write("One sees", "20");
      await a.press("Take out");
    },
  },
  {
    name: "corners as at first",
    about: "scene.resetCorners",
    do: async (a) => {
      await a.write("Dark corners", "3");
      await a.press("As at first");
      await a.write("They reach", "0.7");
    },
  },
  {
    name: "exposure fits",
    about: "scene.setExposure",
    do: async (a) => {
      await a.write("Exposure of the scene", "10");
      await a.press("Fit to this picture");
      // The picture is measured first.
      await expect.poll(() => a.read("Exposure of the scene")).not.toBe("10");
    },
  },
  {
    name: "another scene",
    about: "scene.create",
    do: async (a) => {
      await a.find("Make a scene");
      await a.answer("Attic");
    },
  },
];
