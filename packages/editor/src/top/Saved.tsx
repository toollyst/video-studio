import { memo } from "react";
import type { Store } from "../bridge/keep/store.ts";
import type { Used } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";

const STAYS = "stays in this browser. Projects opens it again.";

type Props = {
  store: Store;
  /** Whether there are folders to save in. */
  can: boolean;
  /** How much room everything takes, while that is shown. */
  used: Used | undefined;
};

/** Whether everything is saved, where, and what to do when it may not stay there. */
export const Saved = memo(function Saved({ store, can, used }: Props) {
  const saving = useValue(store.saving);
  const loose = useValue(store.loose);
  if (!saving) return null;
  const { state, why, folder, at, full, exported, left, again } = saving;
  const words = {
    none: `Not saved: this browser does not let this page keep anything (${why}).`,
    saving: "Saving…",
    saved: "Saved",
    failed: `Could not save: ${why}`,
  };
  const about = used && [
    at ? `Saved at ${new Date(at).toLocaleTimeString("en-GB")}` : "Nothing to save yet",
    folder ? `in the folder ${folder}` : "in this browser",
    `this project ${size(used.project)}`,
    `this browser uses ${size(used.browser)}`,
  ];
  const mayGo = loose && !exported && !folder && state !== "none";
  const button = <Do name="project.download">Download the project</Do>;
  return (
    <>
      <Do
        name="project.saved"
        data-saved={state}
        data-in={folder}
        aria-expanded={used !== undefined}
      >
        {words[state]}
      </Do>
      {folder && state === "failed" && (
        <Do name="project.keepInBrowser">Keep it in this browser</Do>
      )}
      {state === "none" && (
        <span data-notice="none">
          Use Download the project now and then: what was done after the last download can be lost.{" "}
          {button}
          {can && " Or open an empty folder to save in."}
        </span>
      )}
      {about && <span data-used={`${used.project} ${used.browser}`}>{about.join(" · ")}</span>}
      {again && (
        <span data-notice="again">
          Last time you worked in the folder {again.name}.{" "}
          {again.folder ? (
            <Do name="project.reopenFolder">Open it again</Do>
          ) : (
            can && "Open a folder and choose it to go on there."
          )}
        </span>
      )}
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
});

export function size(bytes: number | undefined): string {
  if (bytes === undefined) return "an unknown amount";
  return bytes < 100_000 ? `${(bytes / 1000).toFixed(1)} KB` : `${(bytes / 1e6).toFixed(1)} MB`;
}
