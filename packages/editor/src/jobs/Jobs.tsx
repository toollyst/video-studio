import { useState } from "react";
import { words } from "../all/All.tsx";
import type { App } from "../all/app.ts";
import type { JobArgs, JobList } from "../bridge/job-list.ts";
import type { Job } from "../bridge/messages.ts";
import { Panel } from "../Panel.tsx";
import { useValue } from "../use.ts";

type Does = Pick<App, Extract<keyof App, `job.${string}`>>;

type Props = { open: boolean; show: () => void; list: JobList; app: Does };

/** What takes longer than a moment and runs beside the work. */
export function Jobs({ open, show, list, app }: Props) {
  const all = useValue(list) ?? [];
  const row = all.filter(({ state }) => state !== "done" && state !== "failed");
  const failed = all.some(({ state }) => state === "failed");
  return (
    <span className="jobs">
      <button type="button" aria-expanded={open} data-do="jobs.show" onClick={show}>
        Jobs{row.length > 0 && ` ● ${row.length}`}
        {failed && " !"}
      </button>
      {open && (
        <Panel is="jobs" label="Jobs">
          {row.length === 0 && <p>Nothing is running</p>}
          <ul>
            {all.map((job) => (
              <One key={job.id} job={job} row={row} list={list} app={app} />
            ))}
          </ul>
        </Panel>
      )}
    </span>
  );
}

/** One of them. `row` are those that have not ended. */
function One({ job, row, list, app }: { job: Job; row: Job[]; list: JobList; app: Does }) {
  const { id, title, done, total, state, left, why, made } = job;
  /** Why the last press did nothing. */
  const [refused, setRefused] = useState("");
  const press = (does: keyof Does, text: string, args?: Partial<JobArgs>, more?: object) => {
    const go = async () => {
      const said = await app[does]({ job: id, ...args });
      setRefused(said ? words(said) : "");
    };
    return (
      <button type="button" data-do={does} onClick={go} {...more}>
        {text}
      </button>
    );
  };
  const move = (text: string, way: string, past?: Job, before?: Job) => {
    const more = { "aria-label": `${title} ${way}`, disabled: !past };
    return press("job.reorder", text, { before: before?.id }, more);
  };
  const [at, file, asked] = [row.indexOf(job), list.file(id), list.asked(id)];
  const [up, down, after] = [row[at - 1], row[at + 1], row[at + 2]];
  const says = {
    running: left === undefined ? "measuring" : `${Math.ceil(left)} s left`,
    waiting: why ? `waiting: ${why}` : "waiting",
    paused: "paused",
  }[state as "running"];
  return (
    <li data-job={id} data-state={state}>
      <span>{title}</span>{" "}
      {at >= 0 && (
        <>
          <progress aria-label={title} value={done} max={total || 1} />{" "}
          <output>
            {done} / {total}, {says}
          </output>{" "}
          {state === "paused" ? press("job.resume", "Resume") : press("job.pause", "Pause")}{" "}
          {press("job.cancel", "Cancel")} {move("↑", "up", up, up)}
          {move("↓", "down", down, after)}
        </>
      )}
      {state === "done" && <output>{made}</output>}{" "}
      {file && (
        <a download={file.name} href={file.url}>
          Save
        </a>
      )}
      {state === "failed" && (
        <span role="alert">
          {why} {asked && press("job.retry", "Retry")}
          {asked?.as === "video" && press("job.retry", "Download the pictures", { as: "pictures" })}
        </span>
      )}
      {refused && <span role="alert"> {refused}</span>}
    </li>
  );
}
