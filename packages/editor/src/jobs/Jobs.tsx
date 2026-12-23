import { Panel } from "../Panel.tsx";

/** What takes longer than a moment and runs beside the work. */
export function Jobs({ open, show }: { open: boolean; show: () => void }) {
  return (
    <span className="jobs">
      <button type="button" aria-expanded={open} data-do="jobs.show" onClick={show}>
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
