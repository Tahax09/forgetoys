// SPDX-License-Identifier: MIT
// Stage 2 utility tools. Files are chosen by a drop on the window or the native file panel; the
// host keeps the paths and the page sees names and counts only. Nothing touches the clipboard.
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { Badge, ComboBox, InfoBar, ShortcutControl, ShortcutDialog, ToggleSwitch } from "./controls";
import { settingId } from "./catalog";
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
  type AwakeRequest,
  type AwakeStatus,
  type ColorFormat,
  type ColorInfo,
  type Contrast,
  type HostChord,
  type ShortcutAction,
  type Snapshot,
  capabilityStatus,
  errorCode,
  transforms,
} from "./model";
import type { Chord, Platform } from "./platform";

interface ToolProps {
  bridge: DesktopBridge;
  mac: boolean;
  /** A native file chooser is available (macOS panel or the Linux FileChooser portal). */
  filePanel: boolean;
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

function Toggle({ header, description, checked, onChange, target }: {
  header: string; description?: string; checked: boolean; onChange: (checked: boolean) => void; target?: string;
}) {
  const id = useId();
  return (
    <SettingsCard id={target} headerId={id} header={header} description={description}>
      <ToggleSwitch labelledBy={id} checked={checked} onChange={onChange} />
    </SettingsCard>
  );
}

function ChoiceCard<T extends string>({ header, description, value, options, onChange, target }: {
  header: string; description?: string; value: T; options: { value: T; label: string }[]; onChange: (value: T) => void; target?: string;
}) {
  const id = useId();
  return (
    <SettingsCard id={target} headerId={id} header={header} description={description}>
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

function FilesCard({ bridge, target, canChoose, selection, refresh, noun, busy }: {
  bridge: DesktopBridge; target: FileTarget; canChoose: boolean; selection: SelectionSummary; refresh: () => void;
  noun: string; busy: boolean;
}) {
  const id = useId();
  const count = selection.count;
  const description = count === 0
    ? `Drop ${noun} on this window${canChoose ? " or choose them" : ""}.`
    : `${count} ${count === 1 ? "item" : "items"} selected${selection.skipped ? ` · ${selection.skipped} could not be read` : ""}. Drop more to replace the selection.`;
  return (
    <SettingsGroup header="Files">
      <SettingsCard icon="folder-regular" headerId={id} header={count === 0 ? "No files selected" : "Selected files"} description={description}>
        <div className="tool-actions">
          {canChoose && <button type="button" className="btn" disabled={busy} onClick={() => void bridge.chooseFiles(target).catch(() => undefined)}>Choose…</button>}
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

export function BatchRenameTool({ bridge, filePanel, announce }: ToolProps) {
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
      <FilesCard bridge={bridge} target="batch-rename" canChoose={filePanel} selection={selection} refresh={refresh} noun="files and folders" busy={running} />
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

export function ImageResizerTool({ bridge, filePanel, announce }: ToolProps) {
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
      <FilesCard bridge={bridge} target="image-resizer" canChoose={filePanel} selection={selection} refresh={refresh} noun="JPEG and PNG pictures" busy={running} />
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

// ---------------------------------------------------------------------------------------------
// Stage 3

export interface SettingsToolProps extends ToolProps {
  snapshot: Snapshot;
  platform: Platform;
  /** Runs a settings change and adopts the returned snapshot. */
  update: (work: () => Promise<Snapshot>, message?: string) => void;
}

const shortcutErrors: Record<string, string> = {
  "shortcut:invalid": "Use at least one modifier other than Shift, plus a letter, digit, F1–F12 or Space.",
  "shortcut:reserved": "The system or most apps already use this shortcut. Choose another.",
  "shortcut:duplicate": "Another utility already uses this shortcut.",
};

function hostChord(chord: Chord): HostChord {
  return { modifiers: chord.modifiers, key: chord.key === " " ? "Space" : (chord.key ?? "") };
}

export function ShortcutCard({ snapshot, platform, bridge, update, action, header }: SettingsToolProps & { action: ShortcutAction; header: string }) {
  const target = settingId(action, "shortcut");
  const [opener, setOpener] = useState<HTMLElement>();
  const id = useId();
  const status = snapshot.shortcuts.find((s) => s.action === action);
  const setting = snapshot.settings.shortcuts[action];
  const available = capabilityStatus(snapshot, "global-shortcut").state === "available";
  const chord = status?.chord ? { modifiers: status.chord.modifiers, key: status.chord.key } : undefined;
  const stateText = !available ? capabilityStatus(snapshot, "global-shortcut").detail
    : status?.state === "conflict" ? "The system refused this shortcut; another app may be using it. Choose another."
      : status?.state === "pending" ? "Waiting for the desktop to confirm this shortcut."
      : action === "quick-accent" && status?.state === "active" ? "Opens the chooser when secure input is off."
        : status?.state === "active" ? "Works in every app while this utility is on."
          : action === "quick-accent" && !chord ? "Optional. Use Command with another modifier and choose an unused shortcut."
            : setting.mode === "off" ? "Turned off." : "Registered when the utility is on.";
  return (
    <>
      <SettingsCard id={target} icon="keyboard-regular" headerId={id} header={header} description={stateText}>
        {status?.state === "conflict" && <Badge tone="critical" icon="warning-filled">Conflict</Badge>}
        <ShortcutControl chord={chord} platform={platform} labelledBy={id} onEdit={setOpener} />
        <button type="button" className="btn" disabled={setting.mode === "off" || !status?.chord}
          onClick={() => update(() => bridge.setShortcut(action, { mode: "off" }), "Shortcut turned off.")}>Turn off</button>
        <button type="button" className="btn" disabled={setting.mode === "default"}
          onClick={() => update(() => bridge.setShortcut(action, { mode: "default" }), "Default shortcut restored.")}>Default</button>
      </SettingsCard>
      {opener && (
        <ShortcutDialog platform={platform} available={available} opener={opener} title={header}
          reason={capabilityStatus(snapshot, "global-shortcut").detail} onClose={() => setOpener(undefined)}
          onSave={async (next) => {
            try {
              const result = await bridge.setShortcut(action, { mode: "custom", chord: hostChord(next) });
              update(() => Promise.resolve(result), "Shortcut saved.");
              return undefined;
            } catch (reason) {
              return shortcutErrors[errorCode(reason)] ?? "The shortcut could not be saved.";
            }
          }} />
      )}
    </>
  );
}

export function CommandPaletteTool(props: SettingsToolProps) {
  const { bridge } = props;
  const [problem, setProblem] = useState<string>();
  return (
    <>
      <SettingsGroup header="Open">
        <SettingsCard id={settingId("command-palette", "sources")} icon="search-regular" header="Command Palette"
          description="Search applications, utilities and actions, or type a calculation such as 2*(3+4). Nothing is indexed in the background.">
          <button type="button" className="btn btn-accent"
            onClick={() => void bridge.openPalette().then(() => setProblem(undefined)).catch(() => setProblem("The palette could not open."))}>Open Command Palette</button>
        </SettingsCard>
        <ShortcutCard {...props} action="command-palette" header="Activation shortcut" />
      </SettingsGroup>
      {problem && <InfoBar tone="critical" title="Could not open" role="alert">{problem}</InfoBar>}
      <p className="t-secondary tool-note">In the palette: type to search, ↑ and ↓ to move, Return to run, Escape to close. Calculations are copied when you press Return.</p>
    </>
  );
}

function remaining(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  return h > 0 ? `${h} h ${m} min` : m > 0 ? `${m} min ${s} s` : `${s} s`;
}

export function AwakeTool({ snapshot, bridge, announce }: SettingsToolProps) {
  const [status, setStatus] = useState<AwakeStatus>();
  const [mode, setMode] = useState<"timed" | "indefinite">("timed");
  const [minutes, setMinutes] = useState(snapshot.settings.awake.minutes || 60);
  const [display, setDisplay] = useState(snapshot.settings.awake.keep_display);
  const [problem, setProblem] = useState<string>();
  const [deadline, setDeadline] = useState<number | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const adopt = useCallback((next: AwakeStatus) => {
    setStatus(next);
    setDeadline(next.active && next.remaining_seconds !== null ? Date.now() + next.remaining_seconds * 1000 : null);
  }, []);
  const refresh = useCallback(() => { void bridge.awakeStatus().then(adopt).catch(() => undefined); }, [bridge, adopt]);
  useEffect(() => {
    refresh();
    Object.assign(window, { __lduAwake: { changed: refresh } });
    return () => { Reflect.deleteProperty(window, "__lduAwake"); };
  }, [refresh]);
  // Count down locally only while a timed lease is active; the host owns the real expiry and
  // tells the page when it ends.
  useEffect(() => {
    if (deadline === null) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [deadline]);

  async function apply(request: AwakeRequest) {
    try {
      const next = await bridge.awakeSet(request);
      adopt(next);
      setProblem(undefined);
      announce(next.active ? "Awake is on." : "Awake is off.");
    } catch (reason) {
      setProblem(errorCode(reason) === "awake:unavailable" ? "The system refused to keep the computer awake. Nothing is held." : "Awake could not change.");
      refresh();
    }
  }

  const active = status?.active ?? false;
  return (
    <>
      <SettingsGroup header="Status">
        <SettingsCard icon={active ? "drinkCoffee-regular" : "timer-regular"} header={active ? "Keeping the computer awake" : "Off"}
          description={!active ? "The computer sleeps normally." : status?.indefinite ? `Until you turn it off.${status.keep_display ? " The display stays on." : ""}`
            : `${remaining(Math.max(0, Math.ceil(((deadline ?? now) - now) / 1000)))} left.${status?.keep_display ? " The display stays on." : ""}`}>
          {active && <button type="button" className="btn" onClick={() => void apply({ mode: "off" })}>Turn off</button>}
        </SettingsCard>
      </SettingsGroup>
      <SettingsGroup header="Keep awake">
        <ChoiceCard target={settingId("awake", "mode")} header="Duration" value={mode} onChange={setMode} options={[
          { value: "timed", label: "For a set time" }, { value: "indefinite", label: "Until turned off" },
        ]} />
        {mode === "timed" && <NumberField label="Minutes (1 to 1,440)" value={minutes} min={1} max={1440} onChange={setMinutes} />}
        <Toggle header="Keep the display on" description="Otherwise the display may sleep while the computer stays awake."
          checked={display} onChange={setDisplay} />
      </SettingsGroup>
      <div className="tool-actions">
        <button type="button" className="btn btn-accent"
          onClick={() => void apply(mode === "timed" ? { mode, minutes, keep_display: display } : { mode, keep_display: display })}>
          {active ? "Apply" : "Keep awake"}
        </button>
      </div>
      {problem && <InfoBar tone="critical" title="Could not change Awake" role="alert">{problem}</InfoBar>}
      <p className="t-secondary tool-note">Released when it expires, when you turn it off or disable Awake, and when the app quits. It never simulates input.</p>
    </>
  );
}

const formatNames: Record<ColorFormat, string> = { hex: "HEX", rgb: "RGB", hsl: "HSL", hsv: "HSV", cmyk: "CMYK", oklch: "OKLCH" };
const colorErrors: Record<string, string> = {
  "color:empty": "Enter a color.",
  "color:too-long": "Colors are limited to 128 characters.",
  "color:unknown-syntax": "Use HEX, rgb(), hsl(), hsv(), cmyk() or oklch().",
  "color:wrong-arity": "Check the number of values.",
  "color:invalid-number": "One of the values is not a number.",
  "color:out-of-range": "A value is out of range.",
  "contrast:translucent-background": "Contrast needs an opaque background color.",
};

export function ColorPickerTool({ snapshot, bridge, announce, update }: SettingsToolProps) {
  const [input, setInput] = useState("#6366f1");
  const [info, setInfo] = useState<ColorInfo>();
  const [problem, setProblem] = useState<string>();
  const [background, setBackground] = useState("#ffffff");
  const [contrast, setContrast] = useState<Contrast>();
  const [contrastProblem, setContrastProblem] = useState<string>();
  const sampling = capabilityStatus(snapshot, "color-sampling");
  const clipboard = capabilityStatus(snapshot, "clipboard").state === "available";
  const history = snapshot.settings.color_picker;
  const inputId = useId();
  const bgId = useId();

  useEffect(() => {
    let live = true;
    bridge.colorConvert(input).then((next) => { if (live) { setInfo(next); setProblem(undefined); } })
      .catch((reason) => { if (live) setProblem(colorErrors[errorCode(reason)] ?? "Not a color."); });
    return () => { live = false; };
  }, [bridge, input]);

  useEffect(() => {
    if (!info) return;
    let live = true;
    bridge.colorContrast(info.hex, background).then((next) => { if (live) { setContrast(next); setContrastProblem(undefined); } })
      .catch((reason) => { if (live) { setContrast(undefined); setContrastProblem(colorErrors[errorCode(reason)] ?? "Not a color."); } });
    return () => { live = false; };
  }, [bridge, info, background]);

  const pick = useCallback(async () => {
    try {
      const sample = await bridge.colorSample();
      if (!sample) return;
      setInput(sample.hex);
      announce(`Picked ${sample.hex}.`);
      if (history.history_enabled) update(() => bridge.snapshot());
    } catch {
      setProblem("Sampling is not available.");
    }
  }, [bridge, announce, history.history_enabled, update]);

  useEffect(() => {
    Object.assign(window, { __lduColor: { pick: () => void pick() } });
    return () => { Reflect.deleteProperty(window, "__lduColor"); };
  }, [pick]);

  async function copy(text: string) {
    try {
      await bridge.colorCopy(text);
      announce(`Copied ${text}.`);
      if (history.history_enabled) update(() => bridge.snapshot());
    } catch {
      setProblem("Could not copy.");
    }
  }

  return (
    <>
      <SettingsGroup header="Pick or enter">
        <SettingsCard header={<label htmlFor={inputId}>Color</label>} description="Type or paste any supported notation.">
          {info && <span className="swatch" aria-hidden="true" data-color={info.hex} ref={(el) => { el?.style.setProperty("--swatch", info.hex); }} />}
          <input id={inputId} className="field" data-mono value={input} spellCheck={false} autoComplete="off" onChange={(event) => setInput(event.target.value)} />
          {sampling.state === "available" && <button type="button" className="btn" onClick={() => void pick()}>Pick from screen</button>}
        </SettingsCard>
      </SettingsGroup>
      {problem && <InfoBar tone="critical" title="Check the color" role="alert">{problem}</InfoBar>}
      {info && !info.in_gamut && <InfoBar tone="caution" title="Outside sRGB">This color is outside sRGB. Values are shown after gamut mapping and may differ slightly from the original.</InfoBar>}
      {info && (
        <SettingsGroup header="Formats">
          {(Object.keys(formatNames) as ColorFormat[]).map((format) => (
            <SettingsCard key={format} id={format === "hex" ? settingId("color-picker", "formats") : undefined} header={formatNames[format]} description={info.formats[format]}>
              {format === "cmyk" && <span className="t-caption t-secondary">Approximation</span>}
              <button type="button" className="btn" disabled={!clipboard} aria-label={`Copy ${formatNames[format]}`}
                onClick={() => void copy(info.formats[format])}>Copy</button>
            </SettingsCard>
          ))}
        </SettingsGroup>
      )}
      <SettingsGroup header="Contrast">
        <SettingsCard id={settingId("color-picker", "contrast")} header={<label htmlFor={bgId}>Background</label>} description="WCAG 2.2 contrast of the color above on this background.">
          <input id={bgId} className="field" data-mono value={background} spellCheck={false} autoComplete="off" onChange={(event) => setBackground(event.target.value)} />
        </SettingsCard>
        {contrast && (
          <SettingsCard header={`${contrast.display.toFixed(2)} : 1`} description="Ratios are never rounded up when checked.">
            <Badge tone={contrast.aa_normal ? "success" : "critical"} icon={contrast.aa_normal ? "checkmarkCircle-filled" : "dismissCircle-filled"}>AA text {contrast.aa_normal ? "passes" : "fails"}</Badge>
            <Badge tone={contrast.aa_large ? "success" : "critical"} icon={contrast.aa_large ? "checkmarkCircle-filled" : "dismissCircle-filled"}>AA large {contrast.aa_large ? "passes" : "fails"}</Badge>
            <Badge tone={contrast.aaa_normal ? "success" : "neutral"} icon={contrast.aaa_normal ? "checkmarkCircle-filled" : "subtractCircle-filled"}>AAA text {contrast.aaa_normal ? "passes" : "fails"}</Badge>
          </SettingsCard>
        )}
      </SettingsGroup>
      {contrastProblem && <InfoBar tone="critical" title="Check the background" role="alert">{contrastProblem}</InfoBar>}
      <SettingsGroup header="History">
        <Toggle target={settingId("color-picker", "history")} header="Remember picked and copied colors" description="Off by default. Keeps up to 20 colors on this computer; turning it off deletes them."
          checked={history.history_enabled} onChange={(on) => update(() => bridge.colorHistory(on, null, false), on ? "History on." : "History off and cleared.")} />
        {history.history_enabled && history.history.length > 0 && (
          <SettingsCard header="Recent colors" description={`${history.history.length} saved`}>
            <div className="history">
              {history.history.map((hex) => (
                <button key={hex} type="button" className="history-chip" aria-label={`Use ${hex}`} onClick={() => setInput(hex)}
                  ref={(el) => { el?.style.setProperty("--swatch", hex); }}>
                  <span className="swatch" aria-hidden="true" />{hex}
                </button>
              ))}
            </div>
            <button type="button" className="btn" onClick={() => update(() => bridge.colorHistory(true, null, true), "History cleared.")}>Clear</button>
          </SettingsCard>
        )}
      </SettingsGroup>
      <SettingsGroup header="Shortcut">
        <ShortcutCard snapshot={snapshot} platform={platformOf(snapshot)} bridge={bridge} update={update} announce={announce} mac={platformOf(snapshot) === "mac"} filePanel={snapshot.file_panel}
          action="color-picker" header="Pick a color" />
      </SettingsGroup>
    </>
  );
}

function platformOf(snapshot: Snapshot): Platform {
  return snapshot.session === "mac-os" ? "mac" : "linux";
}
