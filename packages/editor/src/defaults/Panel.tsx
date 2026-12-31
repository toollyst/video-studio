import { entered } from "@kopfkino/ui";
import { type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { type App, refused } from "../all/app.ts";
import { chooseFiles, type Engine } from "../bridge/engine.ts";
import { unzip, zip } from "../bridge/keep/zip.ts";
import type { Refused } from "../bridge/messages.ts";
import { fromHex, toHex } from "../colors.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { saveAs } from "../save-as.ts";
import { useDefaults } from "../use.ts";
import {
  type Defaults as All,
  APP,
  asToday,
  at,
  canMiss,
  defaults,
  hearOthers,
  isAny,
  isGroup,
  isOpen,
  type Json,
  keepDefaults,
  likeOthers,
  withDefault,
  withNames,
  wrongDefaults,
} from "./defaults.ts";
import { titleOf } from "./projects.ts";
import { wrongWhenUsed } from "./trials.ts";

export type Mine = Extract<keyof App, `defaults.${string}`>;
type Props = {
  ref: Ref<Pick<App, Mine>>;
  engine: Engine | undefined;
};

const app = APP as unknown as Json;
const now = () => defaults.value as unknown as Json;
const written = (is: Json) => JSON.stringify(is, undefined, 2);
const same = (path: string) => JSON.stringify(at(now(), path)) === JSON.stringify(at(app, path));

/** What was asked for before this. */
let before: Promise<unknown> = Promise.resolve();

/**
 * From now on it is so, or it is said why not. One after another, because each is about what the
 * one before it left.
 */
function take(
  change: () => All | Refused | Promise<All | Refused>,
  engine: Engine | undefined,
): Promise<Refused | undefined> {
  const mine = before.then(async () => {
    await together(engine);
    return taken(await change(), engine);
  });
  before = mine.catch(() => {});
  return mine;
}

async function taken(next: All | Refused, engine: Engine | undefined) {
  if ("refused" in next) return next;
  const wrong = wrongDefaults(next) ?? (await engine?.setUsual(next));
  if (wrong) return refused("badValue", wrong);
  const later = engine && (await wrongWhenUsed(next, defaults.value, engine));
  if (later) {
    await engine.setUsual(defaults.value);
    return refused("badValue", later);
  }
  keepDefaults(next);
}

/** What was changed in another window goes on here, before anything is changed in this one. */
async function together(engine: Engine | undefined): Promise<void> {
  if (hearOthers()) await engine?.setUsual(defaults.value);
}

/** Every file in what somebody chose, also those in a zip, such as the one that is downloaded. */
async function unpacked(files: File[]): Promise<File[]> {
  const all = files.map(async (file) => {
    if (!file.name.endsWith(".zip")) return [file];
    const lastOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
    return (await unzip(file)).map(
      ({ path, bytes }) => new File([bytes as BlobPart], lastOf(path)),
    );
  });
  return (await Promise.all(all)).flat();
}

/** All with what is in these files instead. */
async function withFiles(files: File[]): Promise<All | Refused> {
  const all = { ...defaults.value, projects: { ...defaults.value.projects } };
  for (const file of files) {
    const [, name = "", ends] = file.name.match(/^(.*)\.(json|txt)$/) ?? [];
    const text = await file.text();
    if (ends === "txt") all.projects[name] = text;
    else if (ends !== "json" || name === "projects" || !Object.hasOwn(APP, name)) {
      const known = Object.keys(APP).filter((one) => one !== "projects");
      const fix = `${known.join(".json, ")}.json, or a .txt with commands for new projects`;
      return refused("badValue", `nobody knows here what "${file.name}" is`, fix);
    } else {
      try {
        const is = withNames({ [name]: JSON.parse(text) });
        Object.assign(all, { [name]: asToday(name, is[name] ?? null) });
      } catch (error) {
        return refused("badValue", `${file.name}: ${(error as Error).message}`);
      }
    }
  }
  return all;
}

async function download(): Promise<void> {
  const { projects, ...groups } = defaults.value;
  const bytes = (text: string) => new TextEncoder().encode(text);
  const files = [
    ...Object.entries(groups).map(([name, is]) => {
      return { path: `defaults/${name}.json`, bytes: bytes(`${written(is as Json)}\n`) };
    }),
    ...Object.entries(projects).map(([name, text]) => {
      return { path: `defaults/projects/${name}.txt`, bytes: bytes(text) };
    }),
  ];
  const { parts } = await zip(files);
  saveAs(new Blob(parts, { type: "application/zip" }), "defaults.zip");
}

/**
 * What is done where nobody says anything, and which numbers stand behind a name: every one of
 * them can be another one, and there can be more names.
 */
export function Defaults({ ref, engine }: Props) {
  const [open, setOpen] = useState(false);
  const [why, setWhy] = useState("");
  const all = useDefaults();
  const tell = async (coming: Promise<Refused | undefined>) => {
    const no = await coming;
    setWhy(no?.refused.say ?? "");
    return no;
  };
  const mine: Pick<App, Mine> = {
    "defaults.show": () => setOpen(!open),
    "defaults.list": () => ({ all: defaults.value }),
    "defaults.set": ({ path, value }) => {
      // Nothing can have this name in what a page keeps.
      if (path.split("/").includes("__proto__")) {
        return tell(Promise.resolve(refused("badValue", 'nothing can be called "__proto__"')));
      }
      return tell(take(() => withDefault(path, (value ?? undefined) as Json | undefined), engine));
    },
    "defaults.delete": ({ path }) => {
      const without = () =>
        at(now(), path) === undefined
          ? refused("badValue", `there is no "${path}"`)
          : withDefault(path, undefined);
      return tell(take(without, engine));
    },
    "defaults.reset": ({ path }) =>
      tell(take(() => (path ? withDefault(path, at(app, path)) : APP), engine)),
    "defaults.download": download,
    "defaults.open": async () => {
      const files = await chooseFiles(".json,.txt,.zip");
      if (files.length === 0) return;
      try {
        const all = await unpacked(files);
        return tell(take(() => withFiles(all), engine));
      } catch (error) {
        return tell(Promise.resolve(refused("badValue", (error as Error).message)));
      }
    },
  };
  useImperativeHandle(ref, () => mine);
  useEffect(() => {
    const hear = () => {
      before = before.then(() => together(engine)).catch(() => {});
    };
    window.addEventListener("storage", hear);
    return () => window.removeEventListener("storage", hear);
  }, [engine]);
  return (
    <Panel is="defaults" label="Defaults">
      <Do name="defaults.show" aria-expanded={open}>
        Defaults
      </Do>
      {open && (
        <>
          <p>
            What is done where nobody says anything, and which numbers stand behind a name. What was
            made before stays as it is.{" "}
            <Do name="defaults.reset" disabled={all === APP}>
              All as at first
            </Do>{" "}
            <Do name="defaults.download">Download</Do> <Do name="defaults.open">Open files</Do>{" "}
            <Do name="defaults.list" onClick={() => navigator.clipboard?.writeText(written(now()))}>
              Copy
            </Do>
          </p>
          {why && <p role="alert">{why}</p>}
          {Object.keys(APP).map((name) => (
            <Group key={name} path={name} set={mine["defaults.set"]} say={setWhy} />
          ))}
        </>
      )}
    </Panel>
  );
}

type Part = { path: string; set: App["defaults.set"] };
type Whole = Part & { say: (why: string) => void };

const lastOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);

function Group({ path, set, say }: Whole) {
  const [called, setCalled] = useState("");
  const is = at(now(), path);
  const like = likeOthers(path);
  if (!isGroup(is)) return null;
  const names = isOpen(path) ? Object.keys(is) : Object.keys(like as object);
  const [first = ""] = names;
  const name = called.trim();
  const isNew = name !== "" && !name.includes("/") && !names.includes(name);
  const add = (from: string) => {
    if (name === "") return;
    if (names.includes(name)) return say(`there is a "${name}" in "${path}" already`);
    if (!isNew) return say(`"${name}" cannot be a name here: it has a "/" in it`);
    setCalled("");
    void set({ path: `${path}/${name}`, value: is[from] });
  };
  return (
    <details data-default={path}>
      <summary data-do="view.hide">{lastOf(path)}</summary>
      <Reset path={path} />
      {names.map((name) => {
        const one = `${path}/${name}`;
        const isMore = isOpen(path) && names.length > 1;
        return (
          <div key={name}>
            {isGroup(likeOthers(one)) && !isAny(one) ? (
              <Group path={one} set={set} say={say} />
            ) : (
              <Field key={JSON.stringify(is[name])} path={one} set={set} />
            )}
            {isMore && (
              <Do name="defaults.delete" given={{ path: one }} aria-label={`Delete ${name}`}>
                Delete
              </Do>
            )}
          </div>
        );
      })}
      {isOpen(path) && (
        <p>
          <input
            aria-label={`Name of one more in ${path}`}
            data-do="defaults.set"
            placeholder="One more, called"
            value={called}
            onChange={({ target }) => setCalled(target.value)}
            onKeyDown={({ nativeEvent }) => entered(nativeEvent) && add(first)}
          />{" "}
          <Do name="defaults.set" disabled={name === ""} onClick={() => add(first)}>
            Add it like {path === "projects" ? titleOf(first)[0] : first}
          </Do>
        </p>
      )}
    </details>
  );
}

/** Only where there is something to go back to. */
function Reset({ path }: { path: string }) {
  if (at(app, path) === undefined || same(path)) return null;
  return (
    <Do name="defaults.reset" given={{ path }} aria-label={`${path} as at first`}>
      As at first
    </Do>
  );
}

/** Which of them are colors. */
const HUES =
  /(^|\/)color$|\/colors\/[^/]+$|^marks\/(paths\/(chosen|others)|ghosts\/(before|after))$/;
const isHue = (path: string, is: Json | undefined): is is [number, number, number] =>
  HUES.test(path) && Array.isArray(is) && is.length === 3;

/** One value. Until somebody leaves its field it is only typed. */
function Field({ path, set }: Part) {
  const is = at(now(), path);
  const like = likeOthers(path);
  const [typed, setTyped] = useState<string>();
  /** What is looked at by the engine. Until it is done nobody sees the old one again. */
  const going = useRef<string>(undefined);
  const put = async (value: Json | undefined) => void (await set({ path, value }));
  if (typeof like === "boolean") {
    return (
      <label>
        {lastOf(path)}{" "}
        <input
          type="checkbox"
          data-do="defaults.set"
          aria-label={path}
          checked={is === true}
          onChange={({ target }) => put(target.checked)}
        />{" "}
        <Reset path={path} />
      </label>
    );
  }
  if (isHue(path, is)) {
    return (
      <label>
        {lastOf(path)}{" "}
        <input
          type="color"
          data-do="defaults.set"
          aria-label={path}
          value={toHex(is)}
          onChange={({ target }) => put(fromHex(target.value))}
        />{" "}
        <Reset path={path} />
      </label>
    );
  }
  const isText = typeof like === "string";
  const shown = is === undefined ? "" : isText ? String(is) : JSON.stringify(is);
  const read = (typed: string): Json | undefined => {
    if (typed.trim() === "" && canMiss(path)) return undefined;
    if (isText) return typed;
    try {
      return JSON.parse(typed);
    } catch {
      // Whoever checks it says what should be there.
      return typed;
    }
  };
  const leave = async () => {
    if (typed === undefined || typed === going.current) return;
    if (typed !== shown) {
      going.current = typed;
      await put(read(typed));
      going.current = undefined;
    }
    setTyped((now) => (now === typed ? undefined : now));
  };
  const field = {
    "aria-label": path,
    "data-unsent": typed === undefined ? undefined : true,
    value: typed ?? shown,
    onBlur: () => void leave(),
  };
  const type = ({ target }: { target: { value: string } }) => setTyped(target.value);
  if (path.startsWith("projects/")) {
    return (
      <label>
        {lastOf(path)}{" "}
        <textarea data-do="defaults.set" rows={14} cols={100} {...field} onChange={type} />{" "}
        <Reset path={path} />
      </label>
    );
  }
  return (
    <label>
      {lastOf(path)}{" "}
      <input
        data-do="defaults.set"
        {...field}
        size={Math.min(60, Math.max(8, shown.length))}
        onChange={type}
        onKeyDown={(event) => {
          if (entered(event.nativeEvent)) void leave();
          if (!entered(event.nativeEvent, "Escape") || typed === undefined) return;
          event.preventDefault();
          setTyped(undefined);
        }}
      />{" "}
      <Reset path={path} />
    </label>
  );
}
