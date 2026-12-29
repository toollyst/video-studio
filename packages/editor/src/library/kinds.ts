/** What can be made, with the usual measures. */
export const KINDS = {
  Box: { kind: "shape", body: { shape: "box" } },
  Ball: { kind: "shape", body: { shape: "ball" } },
  Cylinder: { kind: "shape", body: { shape: "cylinder" } },
  Cone: { kind: "shape", body: { shape: "cone" } },
  Plane: { kind: "shape", body: { shape: "plane" } },
  Capsule: { kind: "shape", body: { shape: "capsule" } },
  Stairs: { kind: "shape", body: { shape: "stairs" } },
  Ramp: { kind: "shape", body: { shape: "ramp" } },
  Point: { kind: "point" },
  Sun: { kind: "light" },
  Lamp: { kind: "light", body: { shape: "point" } },
  Spotlight: { kind: "light", body: { shape: "spot" } },
  Camera: { kind: "camera" },
} as const;
export type Kind = keyof typeof KINDS;

type Category = {
  is:
    | "person"
    | "vehicle"
    | "background"
    | "prop"
    | "light"
    | "camera"
    | "sound"
    | "title"
    | "point";
  one: string;
  /** What the group in the library is called. */
  many: string;
  ko: string;
  /** What stands for one of them until there is something better, and how large that is. */
  as?: Kind;
  body?: object;
};

/** What something is for whoever makes the film, in the order of the library. */
export const CATEGORIES: Category[] = [
  {
    is: "person",
    one: "Person",
    many: "People",
    ko: "사람",
    as: "Capsule",
    body: { shape: "capsule", params: { radius: 0.25, length: 1.2 } },
  },
  {
    is: "vehicle",
    one: "Vehicle",
    many: "Vehicles",
    ko: "탈것",
    as: "Box",
    body: { shape: "box", origin: "floor", params: { size: [1.8, 1.5, 4.2] } },
  },
  {
    is: "background",
    one: "Background",
    many: "Background",
    ko: "배경",
    as: "Plane",
    body: { shape: "plane", params: { size: [20, 20] } },
  },
  { is: "prop", one: "Prop", many: "Props", ko: "소품", as: "Box" },
  { is: "light", one: "Light", many: "Lights", ko: "빛" },
  { is: "camera", one: "Camera", many: "Cameras", ko: "카메라" },
  { is: "sound", one: "Sound", many: "Sounds", ko: "소리" },
  { is: "title", one: "Title", many: "Titles", ko: "타이틀" },
  { is: "point", one: "Point", many: "Points", ko: "표시점" },
];

/** What is given to make one of these out of that, which can be the usual thing for it. */
export function madeOf(kind: Kind, of?: Category): object {
  if (!of) return KINDS[kind];
  const usual = kind === of.as && of.body;
  return { ...KINDS[kind], ...(usual && { body: usual }), category: of.is };
}

/** What something can count as, and what it does, if only a newer version knows that. */
export function categories(is?: string): [is: string, name: string][] {
  const all = CATEGORIES.map(({ is, one }): [string, string] => [is, one]);
  return !is || all.some(([one]) => one === is) ? all : [...all, [is, is]];
}
