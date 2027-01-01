import type { ReactNode, Ref } from "react";
import type { Store } from "../bridge/keep/store.ts";
import type { Outline, Used } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { ROOMS, type Room } from "../rooms.ts";
import { useValue } from "../use.ts";
import { NewProject } from "./NewProject.tsx";
import { Saved } from "./Saved.tsx";
import { Turn } from "./Turn.tsx";

/**
 * What went wrong. Some things only get better when the engine is started again.
 */
export type Trouble = {
  why: string;
  restart: boolean;
  /** A command was refused. That is said at the bottom of the page. */
  refused?: boolean;
  fix?: string | undefined;
  /** What is pinned and in the way. */
  at?: string | undefined;
};

type Props = {
  title: string;
  outline: Outline | undefined;
  room: Room;
  store: Store;
  /** How much room everything takes, while that is shown. */
  used: Used | undefined;
  open: (files: File[]) => void;
  /** Whether there are folders to save in. Not every browser can write to one. */
  can: boolean;
  /** The projects that are kept in the browser. */
  projects: ReactNode;
  /** Everything that takes long. */
  jobs: ReactNode;
  /** Where the files of a project are chosen. */
  files: Ref<HTMLInputElement>;
  disabled: boolean;
  trouble: Trouble | undefined;
  /** What stands at the end of it. */
  end: ReactNode;
  children: ReactNode;
};

/** What stays the same in every room. */
export function Top(props: Props) {
  const { title, outline, room, store, used, open, can, projects, jobs, files, disabled } = props;
  const { trouble, end, children } = props;
  return (
    <Panel is="top" label="Top">
      <strong role="status">{title}</strong>
      <Do name="find.open">Find</Do> <Do name="find.things">Find a thing</Do>
      <NewProject />
      <Do name="project.openExample">Open the example</Do>
      {can && <Do name="project.openFolder">Open a folder</Do>}
      <label>
        Open a project folder{" "}
        <input
          ref={files}
          type="file"
          multiple
          webkitdirectory=""
          data-do="project.open"
          disabled={disabled}
          onChange={({ target }) => {
            const files = [...(target.files ?? [])];
            // So that choosing the same folder again counts as a change.
            target.value = "";
            if (files.length > 0) open(files);
          }}
        />
      </label>
      <Do name="project.download">Download the project</Do>
      <nav>
        {(Object.keys(ROOMS) as Room[]).map((one) => (
          <Do
            key={one}
            name="room.enter"
            given={{ room: one }}
            data-room={one}
            aria-pressed={one === room}
          >
            {ROOMS[one].name}
          </Do>
        ))}
      </nav>
      {children}
      <Saved store={store} can={can} used={used} />
      <Turn store={store} />
      {projects}
      {jobs}
      {end}
      {outline && <Format {...outline} store={store} />}
      {trouble && (
        <p role="alert">
          {trouble.why}
          {trouble.restart && (
            <>
              {" "}
              <Do name="engine.restart">Restart</Do>
            </>
          )}
        </p>
      )}
    </Panel>
  );
}

type Format = Pick<Outline, "raised" | "raisedHere" | "readOnly"> & { store: Store };

/** That another version made the project, and what follows from it. */
function Format({ raised, raisedHere, readOnly, store }: Format) {
  const folder = useValue(store.saving)?.folder;
  if (readOnly) return <p role="note">Read only: {readOnly}.</p>;
  const [first, ...more] = raised;
  if (!first) return null;
  const and = more.length > 0 ? ` and ${more.length} more` : "";
  const [from, to] = [first.from + and, first.to + and];
  const next = raisedHere
    ? [`Your first change saves it as ${to}.`, "Older versions may not open it then."]
    : [
        `What is saved here is a copy in ${to}, which older versions may not open.`,
        "The files it was opened from stay as they are.",
      ];
  // Nobody can look for them inside the browser.
  if (raisedHere && folder)
    next.push(`The old files stay in .history/old in the folder ${folder}.`);
  return (
    <p role="note">
      Made with an older format ({from}). {next.join(" ")}
    </p>
  );
}
