import type { ReactNode } from "react";
import type { Engine } from "../bridge/engine.ts";
import { Jobs } from "../jobs/Jobs.tsx";
import { Panel } from "../Panel.tsx";
import { ROOMS, type Room } from "../rooms.ts";
import { useValue } from "../use.ts";
import { NewProject } from "./NewProject.tsx";

/**
 * What went wrong. Some things only get better when the engine is started again. What was
 * `refused` is said beside the values, where they are there.
 */
export type Trouble = { why: string; restart: boolean; refused?: boolean };

type Props = {
  title: string;
  room: Room;
  enter: (room: Room) => void;
  engine: Engine | undefined;
  make: (kind: "3d" | "flat", color?: number[]) => void;
  open: (files: File[]) => void;
  /** Opens a folder to save in it. Not every browser can write to one. */
  openToSave: (() => void) | undefined;
  /** Gives the open project as one file. */
  download: () => void;
  disabled: boolean;
  trouble: Trouble | undefined;
  restart: () => void;
  children: ReactNode;
};

/** What stays the same in every room. */
export function Top(props: Props) {
  const { title, room, enter, engine, make, open, openToSave, download } = props;
  const { disabled, trouble, restart, children } = props;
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
            data-do={`room.${one}`}
            aria-pressed={one === room}
            onClick={() => enter(one)}
          >
            {ROOMS[one].name}
          </button>
        ))}
      </nav>
      {children}
      <Saved engine={engine} can={openToSave !== undefined} />
      <Jobs />
      <button type="button" disabled title="Not here yet">
        Export
      </button>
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

function Saved({ engine, can }: { engine: Engine | undefined; can: boolean }) {
  const saving = useValue(engine?.saving) ?? { state: "none" };
  const words = {
    none: can
      ? "Not saved: open an empty folder to keep your work"
      : "Not saved: this browser cannot keep your work",
    saving: "Saving…",
    saved: "Saved",
    failed: `Could not save: ${"why" in saving ? saving.why : ""}`,
  };
  return <span data-saved={saving.state}>{words[saving.state]}</span>;
}
