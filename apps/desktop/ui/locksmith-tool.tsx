// SPDX-License-Identifier: MIT
import { useEffect, useRef, useState } from "react";
import { InfoBar } from "./controls";
import { SettingsCard, SettingsGroup } from "./layout";
import type { DesktopBridge, FileReference, LocksmithError, LocksmithReport, LocksmithSnapshot } from "./model";

const target = "file-locksmith";
const errors: Record<LocksmithError, string> = {
  "missing-selection": "Choose a file or folder to inspect.",
  "too-many-items": "Choose up to 32 files or folders per scan.",
  unavailable: "The desktop inspection service is unavailable.",
  "permission-denied": "This session denied process inspection.",
  cancelled: "The scan was cancelled.",
  "timed-out": "The scan exceeded its time limit.",
  busy: "The previous scan is still stopping.",
};
const references: Record<FileReference, string> = {
  "open-handle": "Open handle",
  "mapped-file": "Mapped file",
  "advisory-lock": "Confirmed advisory lock",
};

function Results({ report }: { report: LocksmithReport }) {
  const { coverage, rows } = report;
  const limits = [
    coverage.selection_limited && "Directory or selection limit reached.",
    coverage.process_limit && "Process list limit reached.",
    coverage.result_limit && "Result limit reached.",
    coverage.timed_out && "Scan time limit reached.",
    coverage.inaccessible_items > 0 && `${coverage.inaccessible_items} inaccessible or unsafe entries.`,
    coverage.skipped_items > 0 && `${coverage.skipped_items} links, special files or mount boundaries skipped.`,
    coverage.restricted_processes > 0 && `${coverage.restricted_processes} restricted processes.`,
    coverage.changed_processes > 0 && `${coverage.changed_processes} processes or references changed during inspection.`,
    coverage.incomplete_processes > 0 && `${coverage.incomplete_processes} processes had incomplete reference data.`,
  ].filter(Boolean);
  return (
    <SettingsGroup header="Observed references">
      <p className="tool-note t-secondary" role="status">
        {coverage.targets} eligible entries · {coverage.processes_checked} same-user processes checked
      </p>
      {limits.length > 0 && <InfoBar tone="caution" title="Partial results">{limits.join(" ")}</InfoBar>}
      {!coverage.lock_observation && <p className="tool-note t-secondary">Advisory lock information is unavailable on this platform.</p>}
      {rows.length > 0 ? (
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the named result region needs keyboard scrolling.
        <section className="table-scroll" aria-label="File references" tabIndex={0}>
          <table className="data-table" aria-label="Observed file references">
            <thead><tr><th scope="col">File</th><th scope="col">Process</th><th scope="col">Owner UID</th><th scope="col">Reference</th><th scope="col">Count</th></tr></thead>
            <tbody>
              {rows.map((row) => (
                <tr key={`${row.target}-${row.pid}-${row.reference}`}>
                  <td><bdi>{row.file}</bdi></td>
                  <td><bdi>{row.process}</bdi><br /><span className="mono">PID {row.pid}</span></td>
                  <td className="mono">{row.uid}</td>
                  <td>{references[row.reference]}</td>
                  <td>{row.count}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      ) : <p className="tool-note">{coverage.targets ? "No observable references found." : "No eligible files or folders to inspect."}</p>}
    </SettingsGroup>
  );
}

export default function FileLocksmithTool({ bridge, filePanel, announce }: {
  bridge: DesktopBridge;
  filePanel: boolean;
  announce: (message: string) => void;
}) {
  const [snapshot, setSnapshot] = useState<LocksmithSnapshot>({ selected: [], status: null });
  const [problem, setProblem] = useState("");
  const [starting, setStarting] = useState(false);
  const sync = useRef<() => void>(() => undefined);

  useEffect(() => {
    let mounted = true;
    let ticket = 0;
    let timer: ReturnType<typeof setTimeout>;
    const refresh = () => {
      if (!mounted) return;
      clearTimeout(timer);
      const request = ++ticket;
      void bridge.locksmithStatus().then((state) => {
        if (!mounted || request !== ticket) return;
        setSnapshot(state);
        if (state.status?.kind === "running") timer = setTimeout(refresh, 125);
      }).catch(() => {
        if (mounted && request === ticket) setProblem("Could not read scan results.");
      });
    };
    sync.current = refresh;
    Object.assign(window, { __lduFiles: { changed: () => { if (mounted) { setProblem(""); refresh(); } } } });
    void bridge.setDropTarget(target).then(refresh).catch(() => {
      if (mounted) setProblem("File inspection is unavailable in this session.");
    });
    return () => {
      mounted = false;
      clearTimeout(timer);
      Reflect.deleteProperty(window, "__lduFiles");
      void bridge.setDropTarget(null).catch(() => undefined);
    };
  }, [bridge]);

  function start() {
    setStarting(true);
    setProblem("");
    void bridge.locksmithStart().then(() => sync.current()).catch((error: unknown) => {
      const code = error && typeof error === "object" && "locksmith" in error && typeof error.locksmith === "string"
        ? error.locksmith : "";
      setProblem(Object.hasOwn(errors, code) ? errors[code as LocksmithError] : "Could not start the scan.");
    }).finally(() => setStarting(false));
  }

  function reset(cancel: boolean) {
    const action = cancel ? bridge.locksmithCancel() : bridge.clearSelection(target);
    void action.then(() => {
      setProblem("");
      if (cancel) announce("Scan cancelled");
      sync.current();
    }).catch(() => setProblem("Could not clear the scan."));
  }

  const { selected, status } = snapshot;
  const working = starting || status?.kind === "running";
  const error = problem || (status?.kind === "failed" ? errors[status.error] : "");
  return (
    <>
      <SettingsGroup header="Selection">
        <SettingsCard icon="folder-regular" header={selected.length ? `${selected.length} selected` : "Choose files or folders"}
          description="Drop up to 32 local files or folders here. Folder scans are limited to four levels.">
          <div className="tool-actions">
            {filePanel && [false, true].map((directory) => <button key={String(directory)} type="button" className="btn" onClick={() => {
              void bridge.chooseFiles(target, directory).catch(() => setProblem("The file chooser could not open."));
            }}>{directory ? "Choose folders…" : "Choose files…"}</button>)}
            <button type="button" className="btn" disabled={!selected.length || working} onClick={start}>
              {status?.kind === "ready" ? "Refresh scan" : "Scan selection"}
            </button>
            {working
              ? <button type="button" className="btn" onClick={() => reset(true)}>Cancel</button>
              : selected.length > 0 && <button type="button" className="btn" onClick={() => reset(false)}>Clear selection</button>}
          </div>
        </SettingsCard>
        {selected.length > 0 && <ul className="tool-note" aria-label="Selected items">
          {[...new Set(selected)].map((name) => <li key={name}><bdi>{name}</bdi></li>)}
        </ul>}
      </SettingsGroup>
      <p className="tool-note t-secondary">Read-only, same-user inspection. File deletion also depends on filesystem and access rules.</p>
      {working && <p role="status" className="tool-note">Scanning file references…</p>}
      {error && <InfoBar tone="caution" role="alert" title="Scan unavailable">{error}</InfoBar>}
      {!starting && status?.kind === "ready" && <Results report={status.report} />}
    </>
  );
}
