import { useState } from "react";
import type { Used } from "../bridge/messages.ts";
import type { Store } from "../bridge/store.ts";
import { useValue } from "../use.ts";

export const STAYS = "stays in this browser, but there is no list yet to open it from again.";

type Props = {
  store: Store;
  /** Whether there are folders to save in. */
  can: boolean;
  download: () => void;
};

/** Whether everything is saved, where, and what to do when it may not stay there. */
export function Saved({ store, can, download }: Props) {
  const saving = useValue(store.saving);
  const loose = useValue(store.loose);
  const [used, setUsed] = useState<Used>();
  if (!saving) return null;
  const { state, why, folder, at, full, exported, left } = saving;
  const words = {
    none: can
      ? "Not saved: open an empty folder to keep your work"
      : "Not saved: this browser cannot keep your work",
    saving: "Saving…",
    saved: "Saved",
    failed: `Could not save: ${why}`,
  };
  const about = [
    at ? `Saved at ${new Date(at).toLocaleTimeString("en-GB")}` : "Nothing to save yet",
    folder ? `in the folder ${folder}` : "in this browser",
    `this project ${size(used?.project)}`,
    `this browser uses ${size(used?.browser)}`,
  ];
  const press = async () => setUsed(used ? undefined : await store.used());
  const mayGo = loose && !exported && !folder && state !== "none";
  const button = (
    <button type="button" data-do="project.download" onClick={download}>
      Download the project
    </button>
  );
  return (
    <>
      <button
        type="button"
        data-do="project.saved"
        data-saved={state}
        data-in={folder}
        disabled={state === "none"}
        aria-expanded={used !== undefined}
        onClick={press}
      >
        {words[state]}
      </button>
      {used && <span data-used={`${used.project} ${used.browser}`}>{about.join(" · ")}</span>}
      {left === "this" && (
        <span data-notice="left">
          This project {STAYS} {button}
        </span>
      )}
      {left === "before" && <span data-notice="left">The project of another tab {STAYS}</span>}
      {full && <span data-notice="full">Not enough space. {button}</span>}
      {mayGo && <span data-notice="exported">Changes not exported yet. {button}</span>}
    </>
  );
}

function size(bytes: number | undefined): string {
  if (bytes === undefined) return "an unknown amount";
  return bytes < 100_000 ? `${(bytes / 1000).toFixed(1)} KB` : `${(bytes / 1e6).toFixed(1)} MB`;
}
