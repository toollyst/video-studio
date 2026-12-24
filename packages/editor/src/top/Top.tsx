import type { ReactNode, Ref } from "react";
import type { Point, Used } from "../bridge/messages.ts";
import type { Store } from "../bridge/store.ts";
import { Jobs } from "../jobs/Jobs.tsx";
import { Panel } from "../Panel.tsx";
import { ROOMS, type Room } from "../rooms.ts";
import { NewProject } from "./NewProject.tsx";
import { Saved } from "./Saved.tsx";

/**
 * What went wrong. Some things only get better when the engine is started again. What was
 * `refused` is said beside the values, where they are there.
 */
export type Trouble = { why: string; restart: boolean; refused?: boolean };

type Props = {
  title: string;
  room: Room;
  enter: (room: Room) => void;
  store: Store;
  /** How much room everything takes, while that is shown. */
  used: Used | undefined;
  showUsed: () => void;
  make: (kind: "3d" | "flat", color?: Point) => void;
  open: (files: File[]) => void;
  /** Opens a folder to save in it. Not every browser can write to one. */
  openToSave: (() => void) | undefined;
  /** Gives the open project as one file. */
  download: () => void;
  /** Whether the jobs are shown, and how to show or hide them. */
  jobs: boolean;
  showJobs: () => void;
  /** Where the files of a project are chosen. */
  files: Ref<HTMLInputElement>;
  disabled: boolean;
  trouble: Trouble | undefined;
  restart: () => void;
  /** What stands at the end of it. */
  end: ReactNode;
  children: ReactNode;
};

/** What stays the same in every room. */
export function Top(props: Props) {
  const { title, room, enter, store, used, showUsed, make, open, openToSave, download } = props;
  const { jobs, showJobs, files, disabled, trouble, restart, end, children } = props;
  return (
    <Panel is="top" label="Top">
      <strong role="status">{title}</strong>
      <NewProject make={make} disabled={disabled} />
      {openToSave && (
        <button type="button" data-do="project.openFolder" disabled={disabled} onClick={openToSave}>
          Open a folder
        </button>
      )}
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
      <button type="button" data-do="project.download" disabled={disabled} onClick={download}>
        Download the project
      </button>
      <nav>
        {(Object.keys(ROOMS) as Room[]).map((one) => (
          <button
            key={one}
            type="button"
            data-do="room.enter"
            data-room={one}
            aria-pressed={one === room}
            onClick={() => enter(one)}
          >
            {ROOMS[one].name}
          </button>
        ))}
      </nav>
      {children}
      <Saved
        store={store}
        can={openToSave !== undefined}
        used={used}
        show={showUsed}
        download={download}
      />
      <Jobs open={jobs} show={showJobs} />
      {end}
      {trouble && (
        <p role="alert">
          {trouble.why}
          {trouble.restart && (
            <>
              {" "}
              <button type="button" data-do="engine.restart" onClick={restart}>
                Restart
              </button>
            </>
          )}
        </p>
      )}
    </Panel>
  );
}
