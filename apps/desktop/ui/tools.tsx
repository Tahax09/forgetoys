// SPDX-License-Identifier: MIT
// Stage 2 utility tools. Files are chosen by a drop on the window or the native file panel; the
// host keeps the paths and the page sees names and counts only. Nothing touches the clipboard.
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { ComboBox, InfoBar, ToggleSwitch } from "./controls";
import { SettingsCard, SettingsGroup } from "./layout";
import {
  type DesktopBridge,
  type FileTarget,
  type RenameOptions,
  type RenamePreview,
  type RenameReport,
  type RenameStatus,
  type ResizeFailure,
  type ResizeOptions,
  type ResizeProgress,
  type SelectionSummary,
  type Transform,
  errorCode,
  transforms,
} from "./model";

interface ToolProps {
  bridge: DesktopBridge;
  mac: boolean;
  announce: (message: string) => void;
}

function TextField({ label, value, onChange, description, id, mono = false }: {
  label: string; value: string; onChange: (value: string) => void; description?: string; id?: string; mono?: boolean;
}) {
  const generated = useId();
  const field = id ?? generated;
  return (
    <SettingsCard header={<label htmlFor={field}>{label}</label>} description={description}>
      <input id={field} className="field" data-mono={mono || undefined} value={value} spellCheck={false}
        autoComplete="off" onChange={(event) => onChange(event.target.value)} />
    </SettingsCard>
  );
}

function NumberField({ label, value, onChange, min, max }: {
  label: string; value: number; onChange: (value: number) => void; min: number; max: number;
}) {
  const id = useId();
  return (
    <SettingsCard header={<label htmlFor={id}>{label}</label>}>
      <input id={id} className="field field-number" type="number" inputMode="numeric" min={min} max={max} value={value}
        onChange={(event) => {
          const next = Number.parseInt(event.target.value, 10);
          onChange(Number.isFinite(next) ? Math.min(max, Math.max(min, next)) : min);
        }} />
    </SettingsCard>
  );
}

function Toggle({ header, description, checked, onChange }: {
  header: string; description?: string; checked: boolean; onChange: (checked: boolean) => void;
}) {
  const id = useId();
  return (
    <SettingsCard headerId={id} header={header} description={description}>
      <ToggleSwitch labelledBy={id} checked={checked} onChange={onChange} />
    </SettingsCard>
  );
}

function ChoiceCard<T extends string>({ header, description, value, options, onChange }: {
  header: string; description?: string; value: T; options: { value: T; label: string }[]; onChange: (value: T) => void;
}) {
  const id = useId();
  return (
    <SettingsCard headerId={id} header={header} description={description}>
      <ComboBox labelledBy={id} value={value} options={options} onChange={onChange} />
    </SettingsCard>
  );
}

// ---------------------------------------------------------------------------------------------

const textErrors: Record<string, string> = {
  "text:input-too-large": "The text is larger than 1 MB. Use a smaller piece of text.",
  "text:output-too-large": "The result would be larger than 4 MB.",
  "text:invalid-json": "This is not valid JSON. Check brackets, quotes and commas.",
  "text:json-too-deep": "The JSON is nested more than 128 levels deep.",
};

export function TextTransformationsTool({ bridge, announce }: ToolProps) {
  const [transform, setTransform] = useState<Transform>("title-case");
  const [input, setInput] = useState("");
  const [output, setOutput] = useState("");
  const [error, setError] = useState<string>();
  const inputId = useId();
  const outputId = useId();
  async function run() {
    try {
      const result = await bridge.textTransform(transform, input);
      setOutput(result.text);
      setError(undefined);
      announce("Text transformed.");
    } catch (reason) {
      setError(textErrors[errorCode(reason)] ?? "The text could not be transformed.");
    }
  }
  return (
    <>
      <SettingsGroup header="Transform">
        <ChoiceCard header="Transformation" value={transform} onChange={setTransform}
          options={transforms.map(([value, label]) => ({ value, label }))} />
      </SettingsGroup>
      <div className="tool-columns">
        <div className="tool-field">
          <label className="group-header" htmlFor={inputId}>Text</label>
          <textarea id={inputId} className="field field-area" value={input} spellCheck={false}
            onChange={(event) => setInput(event.target.value)} />
        </div>
        <div className="tool-field">
          <label className="group-header" htmlFor={outputId}>Result</label>
          <textarea id={outputId} className="field field-area" value={output} readOnly spellCheck={false} />
        </div>
      </div>
      <div className="tool-actions">
        <button type="button" className="btn btn-accent" onClick={() => void run()} disabled={!input}>Transform</button>
        <button type="button" className="btn" onClick={() => { setInput(output); setOutput(""); }} disabled={!output}>Use result as text</button>
      </div>
      {error && <InfoBar tone="critical" title="Could not transform" role="alert">{error}</InfoBar>}
      <p className="t-secondary tool-note">Runs on this computer only. Nothing is read from or written to the clipboard: paste text in, then select the result and copy it.</p>
    </>
  );
}

// ---------------------------------------------------------------------------------------------

function useSelection(bridge: DesktopBridge, target: FileTarget) {
  const [selection, setSelection] = useState<SelectionSummary>({ count: 0, skipped: 0, names: [] });
  const refresh = useCallback(() => {
    void bridge.fileSelection(target).then(setSelection).catch(() => undefined);
  }, [bridge, target]);
  useEffect(() => {
    void bridge.setDropTarget(target).catch(() => undefined);
    refresh();
    // The host calls this after a drop or a file panel choice; it carries no data.
    Object.assign(window, { __lduFiles: { changed: refresh } });
    return () => {
      Reflect.deleteProperty(window, "__lduFiles");
      void bridge.setDropTarget(null).catch(() => undefined);
    };
  }, [bridge, target, refresh]);
  return { selection, refresh };
}

function FilesCard({ bridge, target, mac, selection, refresh, noun, busy }: {
  bridge: DesktopBridge; target: FileTarget; mac: boolean; selection: SelectionSummary; refresh: () => void;
  noun: string; busy: boolean;
}) {
  const id = useId();
  const count = selection.count;
  const description = count === 0
    ? `Drop ${noun} on this window${mac ? " or choose them" : ""}.`
    : `${count} ${count === 1 ? "item" : "items"} selected${selection.skipped ? ` · ${selection.skipped} could not be read` : ""}. Drop more to replace the selection.`;
  return (
    <SettingsGroup header="Files">
      <SettingsCard icon="folder-regular" headerId={id} header={count === 0 ? "No files selected" : "Selected files"} description={description}>
        <div className="tool-actions">
          {mac && <button type="button" className="btn" disabled={busy} onClick={() => void bridge.chooseFiles(target).catch(() => undefined)}>Choose…</button>}
          <button type="button" className="btn" disabled={busy || count === 0}
            onClick={() => void bridge.clearSelection(target).then(refresh).catch(() => undefined)}>Clear</button>
        </div>
      </SettingsCard>
    </SettingsGroup>
  );
}

const statusNames: Record<RenameStatus, string> = {
  unchanged: "No change",
  rename: "Will rename",
  excluded: "Excluded",
  nested: "Inside a selected folder",
  unsupported: "Not a file or folder",
  "invalid-empty": "Name would be empty",
  "invalid-reserved": "Reserved name",
  "invalid-character": "Contains / or a null character",
  "invalid-too-long": "Name too long",
  "duplicate-target": "Same name as another item",
  "target-exists": "Name already in use",
};

function toneOf(status: RenameStatus): "muted" | "rename" | "blocked" {
  if (status === "rename") return "rename";
  return status === "unchanged" || status === "excluded" ? "muted" : "blocked";
}

const counterSyntax = "$" + "{start=1,increment=1,padding=3}";

const reportText: Record<RenameReport["outcome"], [tone: "success" | "caution" | "critical", title: string, body: string]> = {
  completed: ["success", "Renamed", "All items were renamed."],
  stale: ["caution", "Nothing was renamed", "Files changed after the preview. Review the new preview and try again."],
  cancelled: ["caution", "Cancelled", "All names were restored."],
  "rolled-back": ["caution", "Nothing was renamed", "A rename failed, so every name was restored."],
  "needs-recovery": ["critical", "Some names were not restored", "Use Restore original names below."],
  "pending-recovery": ["caution", "Finish the earlier rename first", "An interrupted rename must be restored or dismissed."],
  unsupported: ["critical", "Not supported on this drive", "This drive cannot rename without risking existing files. Nothing was changed."],
};

const defaultRename: RenameOptions = {
  search: "", replace: "", regex: false, case_sensitive: false, match_all: true, scope: "name", case: null,
  enumerate: false, include_files: true, include_folders: true,
};

const renameErrors: Record<string, string> = {
  "rename:invalid-pattern": "The regular expression is not valid.",
  "rename:pattern-too-long": "Search and replace text are limited to 1,024 characters.",
  "rename:too-many-items": "Select at most 10,000 items.",
};

export function BatchRenameTool({ bridge, mac, announce }: ToolProps) {
  const { selection, refresh } = useSelection(bridge, "batch-rename");
  const [options, setOptions] = useState(defaultRename);
  const [preview, setPreview] = useState<RenamePreview>();
  const [problem, setProblem] = useState<string>();
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<RenameReport>();
  const [pending, setPending] = useState<number | null>(null);
  const set = <K extends keyof RenameOptions>(key: K) => (value: RenameOptions[K]) => setOptions((o) => ({ ...o, [key]: value }));

  const checkPending = useCallback(() => {
    void bridge.renamePending().then((p) => setPending(p ? p.items : null)).catch(() => undefined);
  }, [bridge]);
  useEffect(checkPending, [checkPending]);

  useEffect(() => {
    if (selection.count === 0) { setPreview(undefined); return; }
    let live = true;
    const timer = setTimeout(() => {
      bridge.renamePreview(options).then((next) => {
        if (!live) return;
        setPreview(next);
        setProblem(undefined);
      }).catch((reason) => {
        if (!live) return;
        setPreview(undefined);
        setProblem(renameErrors[errorCode(reason)] ?? "The preview could not be created.");
      });
    }, 150);
    return () => { live = false; clearTimeout(timer); };
  }, [bridge, options, selection]);

  async function rename() {
    if (!preview) return;
    setRunning(true);
    try {
      const result = await bridge.renameExecute(preview.plan);
      setReport(result);
      announce(result.outcome === "completed" ? `Renamed ${result.renamed} items.` : reportText[result.outcome][1]);
    } catch {
      setReport({ outcome: "stale", renamed: 0, unrestored: 0 });
    } finally {
      setRunning(false);
      refresh();
      checkPending();
    }
  }

  async function recover(restore: boolean) {
    try {
      const result = await bridge.renameRecover(restore);
      if (result) setReport(result);
      announce(restore ? "Original names restored." : "Interrupted rename dismissed.");
    } finally {
      checkPending();
    }
  }

  const reportInfo = report && reportText[report.outcome];
  return (
    <>
      {pending !== null && (
        <InfoBar tone="caution" title="An earlier rename was interrupted" role="alert">
          {pending} {pending === 1 ? "item" : "items"} may still have temporary names.{" "}
          <span className="tool-actions inline">
            <button type="button" className="btn btn-accent" onClick={() => void recover(true)}>Restore original names</button>
            <button type="button" className="btn" onClick={() => void recover(false)}>Dismiss</button>
          </span>
        </InfoBar>
      )}
      <FilesCard bridge={bridge} target="batch-rename" mac={mac} selection={selection} refresh={refresh} noun="files and folders" busy={running} />
      <SettingsGroup header="Rename">
        <TextField label="Search for" value={options.search} onChange={set("search")} mono />
        <TextField label="Replace with" value={options.replace} onChange={set("replace")} mono
          description={options.enumerate ? `Insert a counter with ${counterSyntax}.` : undefined} />
        <Toggle header="Use regular expressions" description="Refer to groups as $1, $2 in Replace with." checked={options.regex} onChange={set("regex")} />
        <Toggle header="Match case" checked={options.case_sensitive} onChange={set("case_sensitive")} />
        <Toggle header="Match all occurrences" checked={options.match_all} onChange={set("match_all")} />
        <Toggle header="Enumerate items" checked={options.enumerate} onChange={set("enumerate")} />
        <ChoiceCard header="Apply to" value={options.scope} onChange={set("scope")} options={[
          { value: "name", label: "Name and extension" }, { value: "stem", label: "Name only" }, { value: "extension", label: "Extension only" },
        ]} />
        <ChoiceCard header="Text formatting" value={options.case ?? "none"} onChange={(value) => set("case")(value === "none" ? null : value)} options={[
          { value: "none", label: "None" }, { value: "upper", label: "UPPERCASE" }, { value: "lower", label: "lowercase" },
          { value: "title", label: "Title Case" }, { value: "capitalize", label: "Capitalize Each Word" },
        ]} />
        <Toggle header="Include files" checked={options.include_files} onChange={set("include_files")} />
        <Toggle header="Include folders" checked={options.include_folders} onChange={set("include_folders")} />
      </SettingsGroup>
      {problem && <InfoBar tone="critical" title="Check the rename options" role="alert">{problem}</InfoBar>}
      {preview && (
        <section className="group" aria-label="Preview">
          <div className="group-header-row">
            <h2 className="group-header">Preview</h2>
            <span className="t-secondary" role="status">{preview.renames} to rename · {preview.blocked} blocked · {preview.total} total</span>
          </div>
          <div className="table-scroll">
            <table className="data-table">
              <thead><tr><th scope="col">Current name</th><th scope="col">New name</th><th scope="col">Status</th></tr></thead>
              <tbody>
                {preview.rows.map((row) => (
                  <tr key={`${row.folder}/${row.original}`} data-tone={toneOf(row.status)}>
                    <td className="mono">{row.original}</td>
                    <td className="mono new">{row.status === "unchanged" || row.status === "excluded" ? "" : row.renamed}</td>
                    <td className="status">{statusNames[row.status]}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {preview.rows.length < preview.total && <p className="t-secondary tool-note">Showing the first {preview.rows.length} of {preview.total} items.</p>}
        </section>
      )}
      <div className="tool-actions">
        <button type="button" className="btn btn-accent" disabled={!preview?.executable || running} onClick={() => void rename()}>
          {preview?.renames ? `Rename ${preview.renames} ${preview.renames === 1 ? "item" : "items"}` : "Rename"}
        </button>
        {running && <button type="button" className="btn" onClick={() => void bridge.renameCancel()}>Cancel</button>}
      </div>
      {preview && !preview.executable && preview.blocked > 0 && (
        <InfoBar tone="caution" title="Renaming is blocked">Resolve the items marked in the preview. Existing files are never replaced.</InfoBar>
      )}
      {reportInfo && report && (
        <InfoBar tone={reportInfo[0]} title={reportInfo[1]} role="status">
          {report.outcome === "completed" ? `${report.renamed} ${report.renamed === 1 ? "item was" : "items were"} renamed.` : reportInfo[2]}
        </InfoBar>
      )}
    </>
  );
}

// ---------------------------------------------------------------------------------------------

const presets = [
  { value: "Small", width: 854, height: 480 },
  { value: "Medium", width: 1366, height: 768 },
  { value: "Large", width: 1920, height: 1080 },
  { value: "Phone", width: 320, height: 568 },
] as const;

type Preset = (typeof presets)[number]["value"] | "Custom";

const failureNames: Record<ResizeFailure, string> = {
  "not-regular-file": "Not a regular file",
  "too-large": "File larger than 256 MB",
  "unsupported-format": "Not a JPEG or PNG image",
  "pixel-limit": "Image larger than 120 megapixels",
  decode: "Image could not be read",
  encode: "Image could not be saved",
  output: "Could not write next to the original",
  "name-exhausted": "No free file name",
  cancelled: "Cancelled",
};

export function ImageResizerTool({ bridge, mac, announce }: ToolProps) {
  const { selection, refresh } = useSelection(bridge, "image-resizer");
  const [preset, setPreset] = useState<Preset>("Medium");
  const [options, setOptions] = useState<ResizeOptions>({
    size_name: "Medium", width: 1366, height: 768, unit: "pixels", fit: "fit", shrink_only: true,
    ignore_orientation: true, format: "same", jpeg_quality: 90, keep_color_profile: true, file_name: "%1 (%2)",
  });
  const [progress, setProgress] = useState<ResizeProgress>();
  const [problem, setProblem] = useState<string>();
  const timer = useRef<ReturnType<typeof setInterval>>(undefined);
  const set = <K extends keyof ResizeOptions>(key: K) => (value: ResizeOptions[K]) => setOptions((o) => ({ ...o, [key]: value }));

  useEffect(() => () => clearInterval(timer.current), []);

  function choosePreset(value: Preset) {
    setPreset(value);
    const match = presets.find((p) => p.value === value);
    setOptions((o) => match
      ? { ...o, size_name: match.value, width: match.width, height: match.height, unit: "pixels" }
      : { ...o, size_name: "Custom" });
  }

  async function start() {
    setProblem(undefined);
    try {
      await bridge.resizeStart(options);
      clearInterval(timer.current);
      // Poll only while a job runs; nothing polls when idle.
      timer.current = setInterval(() => {
        void bridge.resizeStatus().then((status) => {
          if (!status) return;
          setProgress(status);
          if (!status.running) {
            clearInterval(timer.current);
            const done = status.results.filter((r) => !r.failure).length;
            announce(`Resized ${done} of ${status.total} pictures.`);
          }
        });
      }, 200);
    } catch (reason) {
      const code = errorCode(reason);
      setProblem(code === "busy" ? "A resize is already running." : code.startsWith("resize:") ? "Check the size and file name settings." : "The resize could not start.");
    }
  }

  const running = progress?.running ?? false;
  const resized = progress?.results.filter((r) => !r.failure) ?? [];
  const failed = progress?.results.filter((r) => r.failure && r.failure !== "cancelled") ?? [];
  return (
    <>
      <FilesCard bridge={bridge} target="image-resizer" mac={mac} selection={selection} refresh={refresh} noun="JPEG and PNG pictures" busy={running} />
      <SettingsGroup header="Size">
        <ChoiceCard header="Size" value={preset} onChange={choosePreset} options={[
          ...presets.map((p) => ({ value: p.value, label: `${p.value} · ${p.width} × ${p.height}` })),
          { value: "Custom" as const, label: "Custom" },
        ]} />
        {preset === "Custom" && (
          <>
            <NumberField label="Width (0 keeps the aspect ratio)" value={options.width} min={0} max={options.unit === "percent" ? 1000 : 32768} onChange={set("width")} />
            <NumberField label="Height (0 keeps the aspect ratio)" value={options.height} min={0} max={options.unit === "percent" ? 1000 : 32768} onChange={set("height")} />
            <ChoiceCard header="Unit" value={options.unit} onChange={set("unit")} options={[{ value: "pixels", label: "Pixels" }, { value: "percent", label: "Percent" }]} />
          </>
        )}
        <ChoiceCard header="Fit" value={options.fit} onChange={set("fit")} options={[
          { value: "fit", label: "Fit inside the size" }, { value: "fill", label: "Fill and crop to the size" }, { value: "stretch", label: "Stretch to the size" },
        ]} />
        <Toggle header="Make pictures smaller but not larger" checked={options.shrink_only} onChange={set("shrink_only")} />
        <Toggle header="Ignore the orientation of pictures" description="Swaps width and height for portrait pictures." checked={options.ignore_orientation} onChange={set("ignore_orientation")} />
      </SettingsGroup>
      <SettingsGroup header="Output">
        <ChoiceCard header="Format" value={options.format} onChange={set("format")} options={[
          { value: "same", label: "Same as the original" }, { value: "jpeg", label: "JPEG" }, { value: "png", label: "PNG" },
        ]} />
        <NumberField label="JPEG quality" value={options.jpeg_quality} min={1} max={100} onChange={set("jpeg_quality")} />
        <Toggle header="Keep the color profile" description="Location, camera and other metadata is always removed." checked={options.keep_color_profile} onChange={set("keep_color_profile")} />
        <TextField label="File name" value={options.file_name} onChange={set("file_name")} mono
          description="%1 original name · %2 size name · %3 × %4 requested size · %5 × %6 new size. Originals are never replaced." />
      </SettingsGroup>
      <div className="tool-actions">
        <button type="button" className="btn btn-accent" disabled={selection.count === 0 || running} onClick={() => void start()}>
          {selection.count ? `Resize ${selection.count} ${selection.count === 1 ? "picture" : "pictures"}` : "Resize"}
        </button>
        {running && progress && <button type="button" className="btn" onClick={() => void bridge.resizeCancel(progress.job)}>Cancel</button>}
      </div>
      {problem && <InfoBar tone="critical" title="Could not resize" role="alert">{problem}</InfoBar>}
      {progress && (
        <div className="tool-progress" role="status">
          <progress className="progress" max={progress.total} value={progress.done} aria-label="Resize progress" />
          <span className="t-secondary">{running ? `${progress.done} of ${progress.total}` : `${resized.length} resized · ${failed.length} failed`}</span>
        </div>
      )}
      {failed.length > 0 && (
        <SettingsGroup header="Not resized">
          {failed.slice(0, 50).map((r) => (
            <SettingsCard key={r.source} header={r.source} description={r.failure ? failureNames[r.failure] : undefined} />
          ))}
        </SettingsGroup>
      )}
    </>
  );
}
