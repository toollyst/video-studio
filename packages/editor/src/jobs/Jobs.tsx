import { useState } from "react";
import { Panel } from "../Panel.tsx";

/** What takes longer than a moment and runs beside the work. */
export function Jobs() {
  const [open, setOpen] = useState(false);
  return (
    <span className="jobs">
      <button type="button" aria-expanded={open} data-do="jobs.show" onClick={() => setOpen(!open)}>
        Jobs
      </button>
      {open && (
        <Panel is="jobs" label="Jobs">
          Nothing is running
        </Panel>
      )}
    </span>
  );
}
