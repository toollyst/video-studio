import { type RefObject, useRef, useState } from "react";
import { type App, refused, unknownId } from "../all/app.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Store } from "../bridge/keep/store.ts";
import { pack, zip } from "../bridge/keep/zip.ts";
import type { InTheWay, Outline, Projects, Refused } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import { WHY } from "../does.ts";
import { untitled } from "../names.ts";
import { saveAs } from "../save-as.ts";
import { example } from "./fetch.ts";
import { MISSING } from "./useEngine.ts";

/** Not every browser can write to a folder. */
type Picker = (how: { mode: "readwrite" }) => Promise<FileSystemDirectoryHandle>;
export const picker = () => (window as { showDirectoryPicker?: Picker }).showDirectoryPicker;

type Asked = (how: { mode: "readwrite" }) => Promise<PermissionState>;
/** Whether the page may write there. The browser asks the visitor, when it has to. */
async function mayWrite(folder: FileSystemDirectoryHandle): Promise<boolean> {
  const asks = folder as { queryPermission?: Asked; requestPermission?: Asked };
  const how = { mode: "readwrite" } as const;
  if (((await asks.queryPermission?.(how)) ?? "granted") === "granted") return true;
  return (await asks.requestPermission?.(how).catch(() => "denied")) === "granted";
}

const QUESTIONS: Record<InTheWay, string> = {
  unsaved: "What you did here is not saved, and opening this project loses it. Open it?",
};

type Needs = {
  running: RefObject<Engine | undefined>;
  store: Store;
  /** What the project that is open is called. */
  name: string | undefined;
  refuse: (why: unknown, refused?: boolean, fix?: string) => void;
  /** Ends what plays. */
  stop: () => void;
  /** Another one is asked for, so what was said of this one is over. */
  leaves: () => void;
  /** From here on nothing is done to the one that is open, until `it` is over. */
  opens: (it: Promise<Outline | undefined>) => void;
  /** Another one is open now. */
  came: () => void;
  /** The example is open now. */
  shows: () => void;
  /** Does something after what was typed right before. */
  typedFirst: (does: () => unknown) => Promise<unknown>;
};

/** Everything about whole projects: which one is open, and where they are kept. */
export function useProject(needs: Needs) {
  const { running, store, name, refuse, stop, leaves, opens, came, shows, typedFirst } = needs;
  /** Whether the projects of this browser are shown. */
  const [kept, setKept] = useState(false);
  /** What the projects are called that were open since the page was. */
  const names = useRef<string[]>([]);
  /** The one that was asked for last. It is open in the end, whatever takes longer. */
  const before = useRef<Promise<unknown>>(undefined);

  /**
   * Opens another project. Nothing that was done is lost before somebody said so. What was
   * pressed meanwhile is done after `then`.
   */
  async function open(
    how: (engine: Engine, lose: boolean) => Promise<Outline | InTheWay>,
    then?: () => void,
  ) {
    leaves();
    stop();
    const engine = running.current;
    try {
      if (!engine) return;
      // What was typed right before still belongs to the one that is open.
      await typedFirst(() => {});
      // It can stop meanwhile, and then this was not done.
      if (!running.current) return void refuse(MISSING);
      const last = before.current;
      const coming = (async (engine) => {
        await last?.catch(() => {});
        let opened = await how(engine, false);
        if (typeof opened === "string") {
          if (!window.confirm(QUESTIONS[opened])) return;
          opened = await how(engine, true);
        }
        if (typeof opened === "string") return;
        // The one before can have been called something else since it was opened.
        names.current.push(name ?? "", opened.name);
        came();
        then?.();
        return opened;
      })(running.current);
      before.current = coming;
      opens(coming);
      return await coming;
    } catch (error) {
      refuse(running.current === engine ? error : MISSING);
    }
  }

  async function startNew(commands: string, given: unknown) {
    const make = async (engine: Engine) => {
      // Those in the browser count too. When nobody can read them, or it takes long, they do not.
      const read = engine.keeps ? Promise.resolve(store.known()).catch(() => []) : [];
      const soon = new Promise<[]>((resolve) => setTimeout(() => resolve([]), 1000));
      const kept = (await Promise.race([read, soon])).map(({ name }) => name);
      return engine.create(commands, untitled([...names.current, ...kept]), given);
    };
    return open(async (engine, lose) => engine.open(await make(engine), lose));
  }

  const openExample = () =>
    open(async (engine, lose) => {
      const { files, assets } = await example();
      return engine.open(files, lose, assets, true);
    }, shows);

  /** Opens one that is kept in this browser, or says why not. */
  async function openEarlier(id: string) {
    let no = refused("badValue", "no project was opened");
    const ask = async (lose: boolean) => {
      try {
        const said = await running.current?.openEarlier(id, lose);
        if (said) return said;
        no = unknownId(id);
      } catch (error) {
        no = refused("badValue", (error as Error).message);
      }
      throw new Error(no.refused.say);
    };
    // The one that is open stays as it is, also what is looked at and whether it plays.
    const first = ask(false);
    if ((await first.catch(() => {})) === "here") return;
    const opened = await open(
      (_, lose) => (lose ? ask(true) : first) as Promise<Outline | InTheWay>,
    );
    // Now more can be known about it.
    if (kept) store.list().catch(() => {});
    return opened ? undefined : no;
  }

  /** With what is not in it, and what is another file than it was. */
  function saveZip(parts: BlobPart[], name: string, left: string[], other: string[] = []) {
    saveAs(new Blob(parts, { type: "application/zip" }), `${name}.zip`);
    const lacks = left.length > 0 ? [`Not everything is in the zip. ${left.join(". ")}`] : [];
    if (other.length > 0) lacks.push(`Something in it is not what it was. ${other.join(". ")}`);
    if (lacks.length > 0) refuse(lacks.join(". "));
  }

  async function download() {
    try {
      const engine = running.current;
      const files = await engine?.files();
      if (!engine || !files) return;
      const { parts, left, has } = await pack(files, await store.assets());
      const { problems } = await engine.ask("project.problems", {});
      // Only what was looked at by now is known.
      const wrong = problems.filter(({ rule, file }) => rule === "V-09" && has(file));
      const other = wrong.map(({ say }) => say);
      saveZip(parts, name || "project", left, other);
      if (left.length + other.length === 0) await engine.exported();
    } catch (error) {
      refuse(error);
    }
  }

  /**
   * From here on everything that is done is saved in the folder, and what was done so far as
   * well when it is empty. Where it was before it stays as it is now.
   */
  async function openToSave() {
    // Nothing is said when nobody chose one.
    const folder = await picker()?.({ mode: "readwrite" }).catch(() => undefined);
    if (folder) return open((engine, lose) => engine.openToSave(folder, lose));
  }

  /** The folder of the last visit. The browser asks first, and only right after a press. */
  async function reopenFolder() {
    const { name, folder } = store.saving.value?.again ?? {};
    if (!folder) return refused("badValue", WHY.again, "use project.openFolder");
    if (!(await mayWrite(folder))) {
      const no = refused("badValue", `the browser does not let this page into the folder ${name}`);
      refuse(no.refused.say);
      return no;
    }
    return opened(open((engine, lose) => engine.openToSave(folder, lose, true)));
  }

  // When something went wrong, the top of the page says what.
  const opened = async (how: Promise<Outline | undefined>) =>
    (await how) ? undefined : refused("badValue", "no project was opened");
  /** Says so when the other tab does not give the project away. */
  const turning = async (coming: Promise<Refused | undefined>) => {
    const no = await coming.catch(({ message }: Error) => refused("badValue", message));
    if (no) refuse(no.refused.say, true, no.refused.fix);
    return no;
  };
  /** Nobody else says why something with the projects of this browser cannot be done. */
  const saying = async (does: () => Promise<Projects | Refused | undefined>) => {
    const said = await does().catch(({ message }: Error) => refused("badValue", message));
    if (said && "refused" in said) refuse(said.refused.say);
    return said;
  };

  const does = {
    "project.new": ({ kind, with: given }) => {
      const { projects } = defaults.value;
      const commands = Object.hasOwn(projects, kind) ? projects[kind] : undefined;
      if (commands !== undefined) return opened(startNew(commands, given));
      return refused("badValue", `there is no "${kind}", only ${Object.keys(projects).join(", ")}`);
    },
    "project.openExample": () => opened(openExample()),
    "project.openFolder": () =>
      picker()
        ? opened(openToSave())
        : refused("badValue", "this browser cannot write to a folder"),
    "project.reopenFolder": reopenFolder,
    "project.list": () =>
      saying(async () => {
        const all = await store.list();
        setKept(true);
        return { all };
      }),
    "project.openEarlier": ({ project }) => openEarlier(project),
    "project.downloadEarlier": ({ project }) =>
      saying(async () => {
        const its = await store.raw(project);
        if (!its) return unknownId(project);
        const { parts, lost } = await zip(its.files);
        const left = lost.map(({ path, why }) => `${path}: ${why}`);
        saveZip(parts, its.name || project, left);
      }),
    "project.keepInBrowser": async () => {
      stop();
      const said = await running.current?.keepInBrowser();
      if (!said || !("refused" in said)) return;
      refuse(said.refused.say, true);
      return said;
    },
    "project.editHere": () => turning(store.editHere()),
    "project.followOther": () => turning(store.followOther()),
    "project.download": download,
  } satisfies Partial<App>;

  return { open, kept, close: () => setKept(false), does };
}
