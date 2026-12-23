import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";
import { type Drag, drag } from "./bridge/drag.ts";
import { Engine } from "./bridge/engine.ts";
import { readFolder } from "./bridge/folder.ts";
import type {
  Command,
  FilmLook,
  Look,
  Outline,
  Played,
  PlayState,
  Recount,
} from "./bridge/messages.ts";
import type { Past } from "./bridge/past.ts";
import { flicks, startOf } from "./bridge/time.ts";
import { Edge } from "./Edge.tsx";
import "./editor.css";
import { shortcut } from "./keys.ts";
import { Library } from "./library/Library.tsx";
import { byId, chosenIn, kindOf, quietCamera, untitled } from "./names.ts";
import { Panel } from "./Panel.tsx";
import { Plan } from "./plan/Plan.tsx";
import { type Panel as Is, ROOMS, type Room } from "./rooms.ts";
import { History } from "./scene/History.tsx";
import { Scene } from "./scene/Scene.tsx";
import { SetPicker } from "./scene/SetPicker.tsx";
import { seen as see } from "./seen.ts";
import { remembered } from "./sizes.ts";
import { FilmSettings } from "./timeline/FilmSettings.tsx";
import { Strip } from "./timeline/Strip.tsx";
import { type Time, Timeline } from "./timeline/Timeline.tsx";
import { Top, type Trouble } from "./top/Top.tsx";
import { useWatch, useWatchEach } from "./use.ts";
import { Undo } from "./values/Undo.tsx";
import { Values } from "./values/Values.tsx";
import { View } from "./view/View.tsx";

const EMPTY = new TextEncoder().encode('{"format":"project/1","name":"Untitled"}');

const NOTHING: Look = { leftOut: [], where: {} };

const BEGINNING: Time = { moment: 0, seconds: 0 };

/** Not every browser can write to a folder. */
type Picker = (how: { mode: "readwrite" }) => Promise<FileSystemDirectoryHandle>;
const picker = () => (window as { showDirectoryPicker?: Picker }).showDirectoryPicker;

const LOSE = "What you did here is not saved, and opening this project loses it. Open it?";

/**
 * The whole editor: what is chosen, the time, the room and what is looked at. Everything else
 * that is on the page is an answer of the engine, or belongs to one panel alone.
 */
export function Editor() {
  const [chosen, setChosen] = useState("");
  const [time, setTime] = useState(BEGINNING);
  const [room, setRoom] = useState<Room>("place");
  const [show, setShow] = useState({ show: "", camera: "" });
  const [playing, setPlaying] = useState(false);
  /** How many frames were left out since it began to play. */
  const [missed, setMissed] = useState(0);
  /** How often somebody went elsewhere while it plays, and the engine does not know it yet. */
  const going = useRef(0);

  const [state, setState] = useState<"starting" | "ready" | "failed">("starting");
  const [turn, setTurn] = useState(0);
  const [trouble, setTrouble] = useState<Trouble>();
  const [sizes, setSizes] = useState(remembered);
  const [look, setLook] = useState<Look | FilmLook>(NOTHING);
  /** What the last command made of the numbers of frames, when it was about them. */
  const [recount, setRecount] = useState<Recount>();
  /** The placements that came with a new project: a floor and a sun. */
  const [made, setMade] = useState<string[]>([]);
  /** What the projects are called that were open since the page was. */
  const names = useRef<string[]>([]);
  const [engine, setEngine] = useState<Engine>();
  /** The engine that runs now. A stopped one is still shown, but has nothing to say any more. */
  const running = useRef<Engine>(undefined);
  const past = useRef<Past>(undefined);
  const held = useRef<Drag>(undefined);

  const outline = useWatch(engine, "project.outline");
  const films = outline?.films.map(({ id }) => ({ film: id })) ?? [];
  const frames = useWatchEach(engine, "film.frames", films);
  const seen = see(outline, frames, show, time.moment);
  const ready = state === "ready";

  function start(canvas: HTMLCanvasElement) {
    let gone = false;
    const fail = (why: string) => {
      if (gone) return;
      running.current = undefined;
      held.current = undefined;
      setTrouble({ why, restart: true });
      setPlaying(false);
      setState("failed");
    };
    (async () => {
      const started = await Engine.start(canvas, past.current);
      if (gone) return started.close();
      running.current = started;
      started.onlost = fail;
      if (!started.past.isOpen) {
        await started.open([{ path: "project.json", bytes: EMPTY }]);
        await started.showSample(0);
      }
      past.current = started.past;
      setEngine(started);
      setTrouble(started.missed ? { why: started.missed, restart: false } : undefined);
      setState("ready");
    })().catch((error: Error) => fail(error.message));
    return () => {
      gone = true;
      running.current?.close();
      running.current = undefined;
    };
  }

  function restart() {
    setState("starting");
    setTrouble(undefined);
    setTurn(turn + 1);
  }

  // Whatever changes, the picture and the numbers follow together.
  const { film, n, scene, camera, waiting } = seen;
  const [filmId, sceneId, cameraId] = [film?.id, scene?.id, camera?.id];
  // A film that plays shows its frames by itself. Only what else is new has to be asked for.
  const still = playing ? undefined : n;
  const rate = seen.frames?.fps;
  const head = useEffectEvent(() => ({ n, t: rate ? startOf(n, rate) : 0 }));
  useEffect(() => {
    if (!ready || !engine || !outline || waiting) return;
    const placements = chosenIn(outline, chosen).placements.map(({ id }) => id);
    const at = flicks(time.seconds);
    const draw = async () => {
      if (filmId) {
        const { n, t } = head();
        // When this fails, the picture does too.
        if (still !== undefined) engine.play("play.seek", { film: filmId, t }).catch(() => {});
        return engine.lookFilm({ film: filmId, n, placements });
      }
      if (sceneId) return engine.look({ scene: sceneId, camera: cameraId, flicks: at, placements });
      await engine.showSample(at);
      return NOTHING;
    };
    const fail = (error: Error) => {
      if (running.current === engine) setTrouble({ why: error.message, restart: true });
    };
    draw().then((seen) => seen && setLook(seen), fail);
  }, [ready, engine, outline, waiting, chosen, filmId, still, sceneId, cameraId, time.seconds]);

  const hear = useEffectEvent((now: PlayState & Partial<Played>) => {
    // As long as nothing plays, the time is what somebody made it.
    if ((playing || now.playing) && now.film === filmId && rate && going.current === 0) {
      setTime((old) => ({ ...old, moment: startOf(now.at, rate) }));
    }
    setPlaying(now.playing);
    setMissed(now.missed);
    if (now.look) setLook(now.look);
    if (now.why) setTrouble({ why: now.why, restart: true });
  });
  useEffect(() => {
    if (engine) engine.onplay = (now) => hear(now);
  }, [engine]);

  const refuse = useCallback((error: unknown) => {
    // When the engine stopped, the page says so already.
    if (!running.current) return;
    const why = error instanceof Error ? error.message : String(error);
    setTrouble({ why, restart: false });
  }, []);

  function toggle() {
    if (!ready || !filmId) return;
    const said = running.current?.play("play.toggle", { film: filmId });
    said?.then((said) => "refused" in said && refuse(said.refused.say), refuse);
  }

  /** What is not looked at does not play. */
  function stop() {
    running.current?.play("play.stop").catch(() => {});
  }

  function go(to: Partial<Time>) {
    setTime((old) => ({ ...old, ...to }));
    const engine = running.current;
    if (!playing || !engine || !filmId || to.moment === undefined) return;
    going.current++;
    const there = () => {
      going.current--;
    };
    engine.play("play.seek", { film: filmId, t: to.moment }).then(there, there);
  }

  /** Opens another project. Nothing that was done is lost before somebody said so. */
  async function open(how: (engine: Engine, lose: boolean) => Promise<Outline | undefined>) {
    setTrouble(undefined);
    stop();
    try {
      if (!running.current) return;
      let opened = await how(running.current, false);
      if (!opened && window.confirm(LOSE)) opened = await how(running.current, true);
      if (!opened) return;
      const { name, placements } = opened;
      names.current.push(name);
      setRecount(undefined);
      // They are still there when the same project only moved into a folder.
      setMade((ids) => ids.filter((id) => byId(placements, id)));
      setShow({ show: "", camera: "" });
      setTime(BEGINNING);
      return opened;
    } catch (error) {
      refuse(error);
    }
  }

  async function startNew(kind: "3d" | "flat", color?: number[]) {
    const name = untitled(names.current);
    const opened = await open(async (engine, lose) =>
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
    if (folder) await open((engine, lose) => engine.openToSave(folder, lose));
  }

  /** Everything that changes the project goes through here. Says whether it was done. */
  const run = useCallback(
    async (command: Command): Promise<boolean> => {
      try {
        const said = await running.current?.run(command);
        if (!said) return false;
        if ("refused" in said) {
          const { say, fix } = said.refused;
          refuse(fix ? `${say} (${fix})` : say);
          return false;
        }
        // This one only follows a refusal, or a key that has nothing to do with one.
        if (command.name !== "drag.cancel") setTrouble(undefined);
        setRecount(said.frames);
        return true;
      } catch (error) {
        refuse(error);
        return false;
      }
    },
    [refuse],
  );

  function startDrag(name: string): Drag {
    const started = drag(run, name);
    held.current = started;
    const end = (how: () => Promise<void>) => () => {
      if (held.current === started) held.current = undefined;
      return how();
    };
    return { ...started, commit: end(started.commit), cancel: end(started.cancel) };
  }

  /** Takes back the last thing that was done to what is chosen or where it stands. */
  function undoThis() {
    const { entity, placements } = chosenIn(outline, chosen);
    const shot = byId(outline?.shots ?? [], chosen);
    const records = [entity ?? shot, ...placements].flatMap((one) => one?.id ?? []);
    if (records.length === 0) return;
    run({ name: "history.undoThis", args: { records } });
  }

  /** What a key does here. A film plays whatever was clicked last, but letters stay letters. */
  function keyOf(event: KeyboardEvent) {
    const does = shortcut(event);
    return does === "play" && !(ready && filmId) ? undefined : does;
  }

  const press = useEffectEvent((event: KeyboardEvent) => {
    if (held.current) {
      if (event.key !== "Escape") return;
      held.current.cancel();
      held.current = undefined;
      return;
    }
    const does = keyOf(event);
    if (!does) return;
    event.preventDefault();
    if (does === "play") {
      if (!event.repeat) toggle();
    } else if (does === "undoThis") undoThis();
    else run({ name: `history.${does}` });
  });
  const release = useEffectEvent((event: KeyboardEvent) => {
    // This is when a button would be pressed.
    if (keyOf(event) === "play") event.preventDefault();
  });
  const hide = useEffectEvent(() => {
    // A hidden page gets no pictures, and all of them would count as missed.
    if (document.hidden) stop();
  });
  useEffect(() => {
    const down = (event: KeyboardEvent) => press(event);
    const up = (event: KeyboardEvent) => release(event);
    const hidden = () => hide();
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    document.addEventListener("visibilitychange", hidden);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      document.removeEventListener("visibilitychange", hidden);
    };
  }, []);

  // Things in another scene than that of the shot are nowhere at this moment.
  const shot = "shot" in look ? outline?.shots.find(({ id }) => id === look.shot) : undefined;
  const near = ([id]: [string, unknown]) =>
    !shot || (outline && byId(outline.placements, id)?.scene === shot.scene);
  const where = Object.fromEntries(Object.entries(look.where).filter(near));

  const inView = sceneId ?? (shot ? (shot.scene ?? undefined) : outline?.scenes[0]?.id);
  const quiet = quietCamera(outline, inView)?.entity;
  // Also a film without any shot has a format, and shots that are all off.
  const format = Math.max(0, outline?.films.findIndex(({ id }) => id === filmId) ?? 0);
  const [settings, settled] = [outline?.films[format], frames[format]];
  const counted = settled && "shots" in settled ? settled : undefined;

  const has = (panel: Is) => (ROOMS[room].panels as readonly Is[]).includes(panel);
  const undo = <Undo engine={engine} run={run} disabled={!ready} />;
  const words = { starting: "Starting the engine…", ready: outline?.name, failed: trouble?.why };
  const [left, right] = [has("library") || has("scene"), has("values") || has("empty")];
  const choose = { chosen, choose: setChosen };
  return (
    <main data-state={state}>
      <Top
        title={words[state] ?? ""}
        room={room}
        enter={setRoom}
        engine={engine}
        make={startNew}
        open={(files) => open(async (engine, lose) => engine.open(await readFolder(files), lose))}
        openToSave={picker() && openToSave}
        disabled={!ready}
        trouble={trouble}
        restart={restart}
      >
        {!has("values") && undo}
      </Top>
      <div className="middle">
        {left && (
          <aside style={{ width: `max(180px, min(${sizes.left}px, 100% - 572px))` }}>
            {outline && has("library") && <Library outline={outline} quiet={quiet} {...choose} />}
            {outline && has("scene") && (
              <Scene
                outline={outline}
                scene={shot && film ? (shot.scene ?? "") : sceneId}
                quiet={quiet}
                run={run}
                {...choose}
              >
                {inView && ready && (
                  <SetPicker
                    outline={outline}
                    scene={inView}
                    made={made}
                    run={run}
                    refuse={refuse}
                  />
                )}
                <History engine={engine} outline={outline} run={run} />
              </Scene>
            )}
          </aside>
        )}
        {left && <Edge of="left" sizes={sizes} change={setSizes} />}
        <View
          start={start}
          turn={turn}
          engine={engine}
          outline={outline}
          seen={seen}
          look={look}
          show={(to) => {
            stop();
            setShow(to);
          }}
        />
        {right && <Edge of="right" sizes={sizes} change={setSizes} />}
        {right && (
          <aside
            style={{
              width: `max(320px, min(${sizes.right}px, 100% - ${left ? sizes.left : 0}px - 252px))`,
            }}
          >
            {has("plan") && <Plan />}
            {has("empty") && (
              <Panel is="empty" label="Empty">
                Not here yet
              </Panel>
            )}
            {outline && has("values") && (
              <Values
                outline={outline}
                {...choose}
                where={where}
                undoThis={undoThis}
                drag={startDrag}
                run={run}
              >
                {undo}
              </Values>
            )}
          </aside>
        )}
      </div>
      {has("timeline") && <Edge of="bottom" sizes={sizes} change={setSizes} />}
      {has("timeline") && (
        <div style={{ height: `min(${sizes.bottom}px, 50vh)` }}>
          {outline && (
            <Timeline
              outline={outline}
              seen={seen}
              look={look}
              seconds={time.seconds}
              go={go}
              playing={playing}
              missed={missed}
              toggle={toggle}
              disabled={!ready}
              strip={
                settings && (
                  <Strip
                    key={settings.id}
                    engine={engine}
                    outline={outline}
                    film={settings}
                    frames={counted}
                    seen={seen}
                    look={look}
                    seconds={time.seconds}
                    {...choose}
                    go={(n) => {
                      setShow({ show: settings.id, camera: "" });
                      go({ moment: startOf(n, settings.fps) });
                    }}
                    run={run}
                    disabled={!ready}
                  />
                )
              }
            >
              {settings && (
                <FilmSettings
                  film={settings}
                  shots={outline.shots}
                  frames={counted}
                  recount={recount}
                  run={run}
                />
              )}
            </Timeline>
          )}
        </div>
      )}
    </main>
  );
}
