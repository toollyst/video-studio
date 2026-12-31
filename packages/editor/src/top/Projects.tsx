import { useEffect } from "react";
import type { Store } from "../bridge/keep/store.ts";
import type { Project } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";
import { size } from "./Saved.tsx";

/** When something was saved, it is read again after so long, in milliseconds. */
const REST = 200;

const WHEN = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short" });

/** What tells projects with the same name apart. */
export const about = ({ name, at }: Project) =>
  `${name || "No name"} · ${at ? WHEN.format(at) : "nobody knows when"}`;

type Props = {
  store: Store;
  /** What the open project is called now. Its file can still have the name before. */
  title: string | undefined;
  open: boolean;
  close: () => void;
};

/** The projects that are kept in this browser, and how to get back to them. */
export function Projects({ store, title, open, close }: Props) {
  const all = useValue(store.projects) ?? [];
  const saving = useValue(store.saving);
  useEffect(() => {
    if (!open || saving?.state !== "saved") return;
    // When it cannot be read, the list from before stays.
    const later = setTimeout(() => store.list().catch(() => {}), REST);
    return () => clearTimeout(later);
  }, [open, saving, store]);
  /** Another one can be open here since the list was read, or be called something else. */
  const now = (one: Project): Project => {
    if (one.id === saving?.project) return { ...one, name: title || one.name, open: "here" };
    return one.open === "here" ? { ...one, open: "" } : one;
  };
  return (
    <>
      <Do name="project.list" aria-expanded={open} {...(open && { onClick: close })}>
        Projects
      </Do>
      {open && all.length === 0 && <p>Nothing is kept in this browser yet</p>}
      {open && all.length > 0 && (
        <ul aria-label="Projects">
          {all.map(now).map((one) => (
            <li key={one.id} data-project={one.id} aria-current={one.open === "here" || undefined}>
              {about(one)} · {size(one.size)}{" "}
              {one.moved &&
                `· Old since ${WHEN.format(one.moved.at)}: it goes on in the folder ${one.moved.folder} `}
              <Way one={one} />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** What can be done with it, or why nothing can. */
function Way({ one: { id, open, why } }: { one: Project }) {
  if (open === "here") return "Open now";
  return (
    <>
      {open === "elsewhere" && "Open in another tab "}
      {why && `Cannot be opened: ${why} `}
      <Do name={`project.${why ? "download" : "open"}Earlier`} given={{ project: id }}>
        {why ? "Download it as it is" : "Open"}
      </Do>
    </>
  );
}
