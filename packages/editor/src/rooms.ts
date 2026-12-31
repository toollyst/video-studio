export type Panel =
  | "library"
  | "scene"
  | "plan"
  | "small"
  | "values"
  | "timeline"
  | "cameras"
  | "grade"
  | "sounds"
  | "markers";

/** Every room and what is in it. The top and the picture are in all of them. */
export const ROOMS = {
  make: { name: "Make", panels: ["library", "values"] },
  place: { name: "Place", panels: ["library", "scene", "plan", "values", "timeline"] },
  move: { name: "Move", panels: ["scene", "plan", "values", "timeline"] },
  shoot: { name: "Shoot", panels: ["scene", "cameras", "small", "values", "timeline"] },
  join: { name: "Join", panels: ["markers", "timeline"] },
  sound: { name: "Sound", panels: ["sounds", "markers", "timeline"] },
  color: { name: "Color", panels: ["grade"] },
} as const satisfies Record<string, { name: string; panels: readonly Panel[] }>;

export type Room = keyof typeof ROOMS;
