import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";
import { type Drag, drag } from "./bridge/drag.ts";
import { Engine } from "./bridge/engine.ts";
import { readFolder } from "./bridge/folder.ts";
import type {
  Command,
  FilmFrames,
  FilmLook,
  Look,
  Outline,
  Recount,
  Saving,
} from "./bridge/messages.ts";
import { apply } from "./bridge/outline.ts";
import { flicks, nearestFrame, startOf } from "./bridge/time.ts";
import { Choice } from "./Choice.tsx";
import { FilmBar } from "./FilmBar.tsx";
import { FilmSettings } from "./FilmSettings.tsx";
import { History } from "./History.tsx";
import { shortcut } from "./keys.ts";
import { Lists } from "./Lists.tsx";
import { NewProject } from "./NewProject.tsx";
import { kindOf, quietCamera, untitled } from "./names.ts";
import { SetPicker } from "./SetPicker.tsx";

const EMPTY = new TextEncoder().encode('{"format":"project/1","name":"Untitled"}');

const NOTHING: Look = { leftOut: [], where: {} };

/** Not every browser can write to a folder. */
type Picker = (how: { mode: "readwrite" }) => Promise<FileSystemDirectoryHandle>;
const picker = () => (window as { showDirectoryPicker?: Picker }).showDirectoryPicker;

const LOSE = "What you did here is not saved, and opening this project loses it. Open it?";

/** A project, together with how the frames of its films are spread over their shots. */
type Shown = { outline: Outline; films: Map<string, FilmFrames> };

/** A bare page that proves the engine runs. The real editor replaces it. */
export function Editor() {
  const place = useRef<HTMLDivElement>(null);
  const engine = useRef<Engine>(undefined);
  const [state, setState] = useState("starting");
  const [message, setMessage] = useState("Starting the engine…");
  const [seconds, setSeconds] = useState(0);
  /** What stands in the box for the time while it is typed. */
  const [typed, setTyped] = useState<string>();
  const [outline, setOutline] = useState<Outline>();
  const [refused, setRefused] = useState("");
  const [saving, setSaving] = useState<Saving>({ state: "none" });
  const [can, setCan] = useState({ undo: false, redo: false });
  const [changes, setChanges] = useState(0);
  const [chosen, setChosen] = useState("");
  const [view, setView] = useState({ show: "", camera: "" });
  /**
   * The moment of the film, in flicks. The number of its frame follows from it, because at
   * another rate the same moment has another number.
   */
  const [moment, setMoment] = useState(0);
  const [shown, setShown] = useState<Shown>();
  const [look, setLook] = useState<Look | FilmLook>(NOTHING);
  /** What the last command made of the numbers of frames, when it was about them. */
  const [recount, setRecount] = useState<Recount>();
  /** The placements that came with a new project: a floor and a sun. */
  const [made, setMade] = useState<string[]>([]);
  /** What the projects are called that were open since the page was. */
  const names = useRef<string[]>([]);
  const { films, film, frames, scene, cameras, camera } = seen(shown, view);
  const n = frames ? Math.min(nearestFrame(moment, frames.fps), frames.frames - 1) : 0;
  const held = useRef<Drag>(undefined);
  /** Which change was the last to be asked about, and to be answered. */
  const asked = useRef(0);
  const known = useRef(0);

  useEffect(() => {
    // A canvas can be handed to a worker only once, so every start gets a new one.
    const canvas = document.createElement("canvas");
    canvas.width = 960;
    canvas.height = 540;
    canvas.style.width = "960px";
    canvas.style.height = "540px";
    place.current?.append(canvas);
    let gone = false;
    const fail = (why: string) => {
      if (gone) return;
      engine.current = undefined;
      setMessage(why);
      setState("failed");
    };

    (async () => {
      const started = await Engine.start(canvas);
      if (gone) return started.close();
      engine.current = started;
      started.onlost = fail;
      started.onsaving = (now) => gone || setSaving(now);
      const empty = await started.open([{ path: "project.json", bytes: EMPTY }]);
      await started.showSample(0);
      setOutline(empty);
      setState("ready");
    })().catch((error: Error) => fail(error.message));

    return () => {
      gone = true;
      engine.current?.close();
      engine.current = undefined;
      canvas.remove();
    };
  }, []);

  const fail = useCallback((error: Error) => {
    setMessage(error.message);
    setState("failed");
  }, []);

  // Any change can move the frames of a film. What is shown waits until they are known.
  useEffect(() => {
    if (state !== "ready" || !outline) return;
    const turn = ++asked.current;
    const ask = async ({ id }: { id: string }) => [id, await engine.current?.film(id)] as const;
    Promise.all(outline.films.map(ask)).then((all) => {
      const films = new Map<string, FilmFrames>();
      for (const [id, film] of all) if (film && "shots" in film) films.set(id, film);
      // During a drag the next change is there before the answer, which still counts then.
      if (turn < known.current) return;
      known.current = turn;
      setShown({ outline, films });
    }, fail);
  }, [state, outline, fail]);

  // Whatever changes, the picture and the numbers follow together.
  useEffect(() => {
    if (state !== "ready" || !shown) return;
    const placements = shown.outline.placements.filter(({ entity }) => entity === chosen);
    const show = async () => {
      if (film) {
        return engine.current?.lookFilm({
          film: film.id,
          n,
          placements: placements.map(({ id }) => id),
        });
      }
      if (!scene) {
        await engine.current?.showSample(flicks(seconds));
        return NOTHING;
      }
      return engine.current?.look({
        scene: scene.id,
        camera: camera?.id,
        flicks: flicks(seconds),
        placements: placements.map(({ id }) => id),
      });
    };
    show().then((seen) => seen && setLook(seen), fail);
  }, [state, shown, chosen, film, n, scene, camera, seconds, fail]);

  async function openFolder(input: HTMLInputElement) {
    const chosen = [...(input.files ?? [])];
    // So that choosing the same folder again counts as a change.
    input.value = "";
    if (chosen.length === 0) return;
    await show(async (engine, lose) => engine.open(await readFolder(chosen), lose));
  }

  async function startNew(kind: "3d" | "flat", color?: number[]) {
    const name = untitled(names.current);
    const opened = await show(async (engine, lose) =>
      engine.open(await engine.create(kind, name, color), lose),
    );
    const came = opened?.placements.filter(({ entity }) => kindOf(opened, entity) !== "camera");
    if (came) setMade(came.map(({ id }) => id));
  }

  /**
   * From here on everything that is done is saved in the folder, and what was done so far as
   * well when it is empty.
   */
  async function openToSave() {
    // Nothing is said when nobody chose one.
    const folder = await picker()?.({ mode: "readwrite" }).catch(() => undefined);
    if (folder) await show((engine, lose) => engine.openToSave(folder, lose));
  }

  /** Nothing that was done is lost before somebody said so. */
  async function show(open: (engine: Engine, lose: boolean) => Promise<Outline | undefined>) {
    setRefused("");
    try {
      if (!engine.current) return;
      let opened = await open(engine.current, false);
      if (!opened && window.confirm(LOSE)) {
        opened = await open(engine.current, true);
      }
      if (!opened) return;
      const { at = 0, steps = [] } = (await engine.current?.steps(200)) ?? {};
      names.current.push(opened.name);
      setOutline(opened);
      setCan({ undo: at > 0, redo: steps.some(({ done }) => !done) });
      setRecount(undefined);
      // They are still there when the same project only moved into a folder.
      setMade((ids) => ids.filter((id) => opened.placements.some((one) => one.id === id)));
      setView({ show: "", camera: "" });
      setMoment(0);
      setChanges((count) => count + 1);
      return opened;
    } catch (error) {
      setRefused(error instanceof Error ? error.message : String(error));
    }
  }

  /** Everything that changes the project goes through here. Says whether it was done. */
  async function run(command: Command): Promise<boolean> {
    try {
      const said = await engine.current?.run(command);
      if (!said) return false;
      if ("refused" in said) {
        const { say, fix } = said.refused;
        setRefused(fix ? `${say} (${fix})` : say);
        return false;
      }
      // This one only follows a refusal, or a key that has nothing to do with one.
      if (command.name !== "drag.cancel") setRefused("");
      setOutline((old) => old && apply(old, said.changed));
      setCan(said);
      setRecount(said.frames);
      const looks = ["drag.begin", "drag.update", "drag.cancel"].includes(command.name);
      if (!looks) setChanges((count) => count + 1);
      return true;
    } catch (error) {
      setRefused(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

  const ask = useCallback(async (last: number) => {
    // When the engine is gone, the page says so already.
    return engine.current?.steps(last).catch(() => undefined);
  }, []);

  function startDrag(name: string): Drag {
    const started = drag(run, name);
    held.current = started;
    const end = (how: () => Promise<void>) => () => {
      if (held.current === started) held.current = undefined;
      return how();
    };
    return { ...started, commit: end(started.commit), cancel: end(started.cancel) };
  }

  /** Takes back the last thing that was done to the chosen entity or where it stands. */
  function undoThis() {
    if (!outline?.entities.some(({ id }) => id === chosen)) return;
    const places = outline.placements.filter(({ entity }) => entity === chosen);
    const records = [chosen, ...places.map(({ id }) => id)];
    run({ name: "history.undoThis", args: { records } });
  }

  const press = useEffectEvent((event: KeyboardEvent) => {
    if (held.current) {
      if (event.key !== "Escape") return;
      held.current.cancel();
      held.current = undefined;
      return;
    }
    const does = shortcut(event);
    if (!does) return;
    event.preventDefault();
    if (does === "undoThis") undoThis();
    else run({ name: `history.${does}` });
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => press(event);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  const ready = state === "ready";
  // Things in another scene than that of the shot are nowhere at this moment.
  const shot = "shot" in look && outline?.shots.find(({ id }) => id === look.shot);
  const near = ([id]: [string, unknown]) =>
    !shot || outline?.placements.find((one) => one.id === id)?.scene === shot.scene;
  const where = Object.fromEntries(Object.entries(look.where).filter(near));
  const inView = scene?.id ?? (shot ? shot.scene : outline?.scenes[0]?.id);
  const quiet = quietCamera(outline, inView);
  // Also a film without any shot has a format.
  const settings = outline?.films.find(({ id }) => id === film?.id) ?? outline?.films[0];
  return (
    <main data-state={state}>
      <p role="status">{ready ? outline?.name : message}</p>
      <p>
        <button
          type="button"
          data-do="history.undo"
          disabled={!ready || !can.undo}
          onClick={() => run({ name: "history.undo" })}
        >
          Undo
        </button>{" "}
        <button
          type="button"
          data-do="history.redo"
          disabled={!ready || !can.redo}
          onClick={() => run({ name: "history.redo" })}
        >
          Redo
        </button>{" "}
        <span data-saved={saving.state}>
          {saving.state === "none" &&
            (picker()
              ? "Not saved: open an empty folder to keep your work"
              : "Not saved: this browser cannot keep your work")}
          {saving.state === "saving" && "Saving…"}
          {saving.state === "saved" && "Saved"}
          {saving.state === "failed" && `Could not save: ${saving.why}`}
        </span>
      </p>
      <NewProject make={startNew} disabled={!ready} />
      <div ref={place} />
      {shown && film && frames ? (
        <FilmBar
          outline={shown.outline}
          frames={frames}
          n={n}
          look={look}
          go={(n) => setMoment(startOf(n, frames.fps))}
          disabled={!ready}
        />
      ) : (
        <>
          <label>
            Time{" "}
            <input
              type="range"
              min={0}
              max={10}
              step={0.01}
              value={seconds}
              disabled={!ready}
              onChange={(event) => setSeconds(event.target.valueAsNumber)}
            />
          </label>{" "}
          <input
            type="number"
            step={0.01}
            aria-label="Seconds"
            data-do="view.time"
            value={typed ?? seconds}
            disabled={!ready}
            onChange={({ target }) => {
              setTyped(target.value);
              if (Number.isFinite(target.valueAsNumber)) setSeconds(target.valueAsNumber);
            }}
            onBlur={() => setTyped(undefined)}
          />{" "}
          s
        </>
      )}
      {shown && (film || scene) && (
        <p>
          <Choice
            label="Show"
            does="view.scene"
            value={film?.id ?? scene?.id ?? ""}
            options={[
              ...films.map(({ id, name }): [string, string] => [id, name]),
              ...shown.outline.scenes.map(({ id, number, name }): [string, string] => [
                id,
                `${number} ${name}`,
              ]),
            ]}
            choose={(id) => setView({ show: id, camera: "" })}
          />{" "}
          {scene &&
            !quiet &&
            (camera ? (
              <Choice
                label="Camera"
                does="view.camera"
                value={camera.id}
                options={cameras.map(({ id, entity }) => [id, nameOf(outline, entity)])}
                choose={(id) => setView({ show: scene.id, camera: id })}
              />
            ) : (
              "This scene has no camera"
            ))}
        </p>
      )}
      {outline && inView && ready && (
        <SetPicker outline={outline} scene={inView} made={made} run={run} refuse={setRefused} />
      )}
      {outline && settings && (
        <FilmSettings
          film={settings}
          shots={outline.shots}
          frames={shown?.films.get(settings.id)}
          recount={recount}
          run={run}
        />
      )}
      {(film || scene) &&
        look.leftOut.map(({ placement, say }) => (
          <p key={placement + say}>
            Not shown yet:{" "}
            {nameOf(outline, outline?.placements.find(({ id }) => id === placement)?.entity)}: {say}
          </p>
        ))}
      <p>
        {picker() && (
          <button type="button" data-do="project.openFolder" disabled={!ready} onClick={openToSave}>
            Open a folder
          </button>
        )}{" "}
        <label>
          Open a project folder{" "}
          <input
            type="file"
            multiple
            webkitdirectory=""
            data-do="project.open"
            disabled={!ready}
            onChange={(event) => openFolder(event.target)}
          />
        </label>
      </p>
      {outline && (
        <Lists
          outline={outline}
          chosen={chosen}
          choose={setChosen}
          where={where}
          quiet={quiet?.entity}
          undoThis={undoThis}
          drag={startDrag}
          run={run}
        />
      )}
      {outline && <History outline={outline} changes={changes} ask={ask} run={run} />}
      {refused && <p role="alert">{refused}</p>}
    </main>
  );
}

/**
 * The film that was chosen, or the scene and its camera. When it is not there, the first film
 * that has a frame, and without any the first scene.
 */
function seen(shown: Shown | undefined, view: { show: string; camera: string }) {
  const { scenes = [], entities = [], placements = [] } = shown?.outline ?? {};
  const films = shown?.outline.films.filter(({ id }) => shown.films.get(id)?.frames) ?? [];
  let scene = scenes.find(({ id }) => id === view.show);
  const film = scene ? undefined : (films.find(({ id }) => id === view.show) ?? films[0]);
  if (!film) scene ??= scenes[0];
  const kinds = new Map(entities.map(({ id, kind }) => [id, kind]));
  const cameras = placements.filter(
    (one) => one.scene === scene?.id && kinds.get(one.entity) === "camera",
  );
  const camera = cameras.find(({ id }) => id === view.camera) ?? cameras[0];
  return { films, film, frames: film && shown?.films.get(film.id), scene, cameras, camera };
}

function nameOf(outline: Outline | undefined, entity: string | undefined): string {
  return outline?.entities.find(({ id }) => id === entity)?.name ?? "";
}
