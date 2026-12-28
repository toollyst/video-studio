import type { Args } from "@kopfkino/api";
import type { SoundFile } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command } from "../bridge/messages.ts";
import type { Sound, Track } from "./Lanes.tsx";

type Put = {
  id: string;
  film: string;
  file: SoundFile;
  /** The moment of the film, and whether there is a picture of a shot. */
  t: number;
  isShot: boolean;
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
export function putSound({ id, film, file, t, isShot, tracks, track: wanted }: Put): Command {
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
  // What is seen makes these. The others lie under several shots.
  const isOfShot = /^(effects|dialogue)$/.test(there?.bus ?? "effects");
  if (isShot && isOfShot) commands.push({ name: "audio.setClip", args: { clip: id, to: "shot" } });
  return { name: "batch", args: { name: "Add a sound", commands } };
}
