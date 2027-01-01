import { type RefObject, useEffect, useEffectEvent, useState } from "react";
import { type App, refused, unknownId } from "../all/app.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Outline, Refused } from "../bridge/messages.ts";
import type { Doing } from "../Do.tsx";
import { byId, chosenIn, insideOf } from "../names.ts";
import type { Seeking } from "./Things.tsx";

type Needs = {
  running: RefObject<Engine | undefined>;
  outline: Outline | undefined;
  /** The film that the timeline is about, and the scene on screen. */
  film: string | undefined;
  scene: string | undefined;
  /** What is chosen in that scene. */
  picked: { id: string }[];
  /** Brings what is chosen into the plan, when there is one on screen. */
  fits: (() => unknown) | undefined;
  /** Shows this moment of a film, in flicks. */
  goes: (film: string, moment: number | undefined) => void;
  choose: (id: string) => void;
  chooseSound: (id: string) => void;
  chooseMarker: (id: string) => void;
  act: Doing["act"];
};

/** What a scene is called, also one that is the inside of something. */
export function sceneText(outline: Outline, id: string): string {
  const group = outline.entities.find((entity) => insideOf(entity) === id);
  if (group) return `inside ${group.name}`;
  const scene = byId(outline.scenes, id);
  return scene ? `in ${scene.number} ${scene.name}` : "";
}

/** Everything about looking for a thing and going there. */
export function useSeeking(needs: Needs) {
  const { running, outline, film, scene, picked, fits } = needs;
  const [seeking, setSeeking] = useState<Seeking>();
  /** What has to come into the plan as soon as its scene is there. */
  const [toFit, setToFit] = useState("");
  const fit = useEffectEvent(() => void fits?.());
  const isThere = toFit !== "" && picked.some(({ id }) => id === toFit);
  useEffect(() => {
    if (!isThere) return;
    fit();
    setToFit("");
  }, [isThere]);

  /** What this says of the first film that has something, and before all others this one. */
  async function inFilms<Name extends "film.markers" | "film.sounds", Found>(
    name: Name,
    find: (said: Exclude<Answers[Name], Refused>) => Found | undefined,
  ): Promise<{ film: string; found: Found } | undefined> {
    const all = outline?.films.map(({ id }) => id) ?? [];
    for (const id of all.sort((a, b) => Number(b === film) - Number(a === film))) {
      const said = await running.current?.ask(name, { film: id });
      if (!said || "refused" in said) continue;
      const found = find(said as Exclude<Answers[Name], Refused>);
      if (found) return { film: id, found };
    }
    return undefined;
  }

  async function show(id: string, leave: boolean): Promise<Refused | undefined> {
    if (!outline) return unknownId(id);
    const placement = byId(outline.placements, id);
    if (placement) {
      if (placement.scene !== scene) {
        const where = `it is ${sceneText(outline, placement.scene)}`;
        if (!leave) return refused("badValue", where, '"leave" goes there');
        const group = outline.entities.find((entity) => insideOf(entity) === placement.scene);
        if (group) needs.act("view.inside", { entity: group.id });
        else needs.act("view.scene", { id: placement.scene });
      }
      needs.choose(id);
      setToFit(id);
      return undefined;
    }
    const shot = byId(outline.shots, id);
    if (shot) {
      const said = await running.current?.ask("film.frames", { film: shot.film });
      const its = said && "shots" in said ? said.shots.find((one) => one.shot === id) : undefined;
      needs.goes(shot.film, its?.frames ? its.start : undefined);
      needs.choose(id);
      return undefined;
    }
    if (chosenIn(outline, id).entity) {
      needs.choose(id);
      setToFit(chosenIn(outline, id).placements.find((one) => one.scene === scene)?.id ?? "");
      return undefined;
    }
    const isShown = [...outline.films, ...outline.scenes].some((one) => one.id === id);
    const at = outline.scenes.find((one) => one.location === id);
    if (isShown || at) {
      needs.act("view.scene", { id: isShown ? id : at?.id });
      return undefined;
    }
    const marker = await inFilms("film.markers", ({ markers }) =>
      markers.find((one) => one.marker === id),
    );
    if (marker) {
      needs.goes(marker.film, marker.found.at[0]);
      needs.chooseMarker(id);
      return undefined;
    }
    const sound = await inFilms("film.sounds", ({ sounds, tracks }) => {
      const on = tracks.some(({ track }) => track === id);
      return (
        sounds.find((one) => one.sound === id) ?? (on ? { start: null, sound: "" } : undefined)
      );
    });
    if (!sound) return unknownId(id);
    needs.act("room.enter", { room: "sound" });
    needs.goes(sound.film, sound.found.start ?? undefined);
    needs.chooseSound(sound.found.sound);
    return undefined;
  }

  const does = {
    "find.things": ({ text, all, on }) => {
      if (on === false) return setSeeking(undefined);
      const turn = performance.now();
      // Who comes back to it only wants to type there again.
      const isIn = document.activeElement?.closest(".things");
      setSeeking((was) => {
        const isAll = all ?? (was && isIn && text == null ? !was.all : (was?.all ?? false));
        return { text: text ?? was?.text ?? "", all: isAll, turn };
      });
    },
    "find.show": ({ id, leave }) => show(id, leave === true),
  } satisfies Partial<App>;
  const type = (text: string) => setSeeking((was) => was && { ...was, text });
  return { seeking, type, does };
}
