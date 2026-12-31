import type { Args } from "@kopfkino/api";
import type { SoundFile } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import type { Sound, Track } from "./Lanes.tsx";

type Put = {
  id: string;
  film: string;
  file: SoundFile;
  /** The moment of the film, and what is seen then. */
  t: number;
  isShot: boolean;
  isScene: boolean;
  tracks: Track[];
  /** The one that is wanted, or that of the chosen sound. */
  track: string | undefined;
};

/** As many letters as a name has at most. */
const LETTERS = 200;

/** Lets a sound begin with what is heard, where it began with silence before. */
export function cutSilence({ sound: clip, at }: Sound, silence: number): Command {
  const commands: Args["batch"]["commands"] = [
    { name: "audio.trimClip", args: { clip, start: silence } },
    { name: "audio.setClip", args: { clip, at } },
  ];
  return { name: "batch", args: { name: "Cut off the silence", commands } };
}

/** Lets a file be heard from a moment on. It is all one step, also when it needs a track first. */
export function putSound({
  id,
  film,
  file,
  t,
  isShot,
  isScene,
  tracks,
  track: wanted,
}: Put): Command {
  const free = tracks.filter(({ locked }) => !locked);
  const there = tracks.find(({ track }) => track === wanted) ?? free[0];
  const track = there?.track ?? newId("tr");
  const commands: Args["batch"]["commands"] = [];
  if (!there) {
    const buses = { newBus: newId("bu"), newMaster: newId("bu") };
    const args = { id: track, film, name: "Effects", bus: "effects" as const, ...buses };
    commands.push({ name: "audio.addTrack", args });
  }
  const name = [...file.name.replace(/\.(wave?|flac|mp3|m4a|aac|og[ga]|opus)$/i, "")]
    .slice(0, LETTERS)
    .join("");
  const args = { id, film, track, asset: file.asset, name, at: t, len: file.length };
  commands.push({ name: "audio.addClip", args });
  const usual = defaults.value.editor.sounds;
  const { along, end } = usual[(there?.bus ?? "effects") as keyof typeof usual] ?? usual.effects;
  // Where no scene is seen it can still go along with the shot.
  const to = along === "scene" && !isScene ? "shot" : along;
  if (isShot && to !== "film") {
    const args = { clip: id, to, ...(end !== "goOn" && { onShotEnd: end }) };
    commands.push({ name: "audio.setClip", args: args as Args["audio.setClip"] });
  }
  return { name: "batch", args: { name: "Add a sound", commands } };
}
