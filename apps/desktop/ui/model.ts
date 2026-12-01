export type UtilityId =
  | "command-palette"
  | "batch-rename"
  | "image-resizer"
  | "text-transformations"
  | "awake"
  | "color-picker"
  | "quick-preview"
  | "text-extractor"
  | "file-locksmith"
  | "screen-ruler"
  | "quick-accent";

export type Capability =
  | "app-catalog"
  | "selected-files"
  | "offline-ocr"
  | "file-inspection"
  | "screen-geometry"
  | "accent-chooser"
  | "clipboard"
  | "idle-inhibit"
  | "manual-color-entry"
  | "color-sampling"
  | "magnification"
  | "overlay"
  | "global-shortcut"
  | "menu-bar";

export type CapabilityState =
  | "available"
  | "unsupported"
  | "permission-required"
  | "denied"
  | "temporarily-unavailable";

export type Appearance = "system" | "light" | "dark";
export type StorageStatus = "default" | "loaded" | "migrated" | "recovered" | "read-only-future-version" | "read-only-storage-error";

export interface Utility {
  id: UtilityId;
  name: string;
  description: string;
  required: Capability[];
  optional: Capability[];
  implementation_stage: number;
}

export interface CapabilityStatus {
  capability: Capability;
  state: CapabilityState;
  detail: string;
}

export interface Snapshot {
  settings: {
    version: number;
    appearance: Appearance;
    menu_bar: boolean;
    utilities: Record<UtilityId, boolean>;
    shortcuts: Record<ShortcutAction, ShortcutSetting>;
    awake: { minutes: number; keep_display: boolean };
    color_picker: { history_enabled: boolean; history: string[] };
    quick_accent: AccentGroup;
  };
  storage: StorageStatus;
  settings_writable: boolean;
  utilities: Utility[];
  capabilities: CapabilityStatus[];
  session: "mac-os" | "x11" | "wayland" | "unknown";
  presentation: {
    material: "opaque" | "vibrancy" | "liquid-glass";
    detail: string;
    os_major: number | null;
    native_chrome: boolean;
  };
  version: string;
  arch: string;
  menu_bar_active: boolean;
  logging_active: boolean;
  shortcuts: ShortcutStatus[];
  file_panel: boolean;
}

export type AccentGroup = "all" | "czech" | "french" | "german" | "italian" | "nordic" | "polish" | "portuguese" | "romanian" | "spanish" | "turkish";

export type ShortcutAction = "command-palette" | "color-picker" | "quick-accent";
export type Modifier = "Meta" | "Control" | "Alt" | "Shift";
export interface HostChord { modifiers: Modifier[]; key: string }
export type ShortcutSetting = { mode: "default" } | { mode: "off" } | { mode: "custom"; chord: HostChord };
export interface ShortcutStatus {
  action: ShortcutAction;
  chord: HostChord | null;
  state: "active" | "inactive" | "conflict" | "unsupported" | "pending";
}

export type AwakeRequest =
  | { mode: "off" }
  | { mode: "timed"; minutes: number; keep_display: boolean }
  | { mode: "indefinite"; keep_display: boolean };
export interface AwakeStatus { active: boolean; indefinite: boolean; keep_display: boolean; remaining_seconds: number | null }

export type ColorFormat = "hex" | "rgb" | "hsl" | "hsv" | "cmyk" | "oklch";
export interface ColorInfo {
  formats: Record<ColorFormat, string>;
  hex: string;
  rgba: [number, number, number, number];
  in_gamut: boolean;
  detected: ColorFormat | null;
}
export interface Contrast {
  ratio: number;
  display: number;
  aa_normal: boolean;
  aa_large: boolean;
  aaa_normal: boolean;
  aaa_large: boolean;
  non_text: boolean;
}
export interface PaletteHit {
  entry: { id: string; title: string; subtitle: string; kind: "action" | "application" | "calculator" };
  score: number;
}

/** Bridge available to the Command Palette window only. */
export interface PaletteBridge {
  query(query: string, seq: number): Promise<{ seq: number; hits: PaletteHit[] }>;
  run(id: string, query: string): Promise<void>;
  hide(): Promise<void>;
}

export interface DesktopBridge {
  snapshot(): Promise<Snapshot>;
  setUtility(id: UtilityId, enabled: boolean): Promise<Snapshot>;
  setAppearance(appearance: Appearance): Promise<Snapshot>;
  setMenuBar(enabled: boolean): Promise<Snapshot>;
  /** Mirrors the page route into native macOS chrome; rejected when there is none. */
  shellRoute(route: string): Promise<Snapshot>;
  textTransform(transform: Transform, text: string): Promise<{ text: string }>;
  /** Which file utility page receives dropped files. Paths never reach the page. */
  setDropTarget(target: FileTarget | null): Promise<void>;
  fileSelection(target: FileTarget): Promise<SelectionSummary>;
  clearSelection(target: FileTarget): Promise<void>;
  chooseFiles(target: FileTarget, directory?: boolean): Promise<void>;
  renamePreview(options: RenameOptions): Promise<RenamePreview>;
  renameExecute(id: number): Promise<RenameReport>;
  renameCancel(): Promise<void>;
  renamePending(): Promise<{ items: number } | null>;
  renameRecover(restore: boolean): Promise<RenameReport | null>;
  resizeStart(options: ResizeOptions): Promise<number>;
  resizeStatus(): Promise<ResizeProgress | null>;
  resizeCancel(id: number): Promise<void>;
  previewStatus(): Promise<QuickPreview | null>;
  previewPixels(id: number): Promise<ArrayBuffer>;
  ocrCapabilities(): Promise<OcrCapabilities>;
  ocrStatus(): Promise<OcrSnapshot>;
  ocrStart(source: OcrSource, language: OcrLanguage): Promise<void>;
  ocrCancel(): Promise<void>;
  ocrCopy(text: string): Promise<void>;
  locksmithStart(): Promise<void>;
  locksmithStatus(): Promise<LocksmithSnapshot>;
  locksmithCancel(): Promise<void>;
  rulerScope(active: boolean): Promise<void>;
  rulerStart(mode: RulerMode): Promise<void>;
  rulerStatus(): Promise<RulerStatus | null>;
  rulerCancel(): Promise<void>;
  rulerCopy(): Promise<void>;
  accentOpen(): Promise<void>;
  accentClose(): Promise<void>;
  accentGroup(group: AccentGroup): Promise<Snapshot>;
  setShortcut(action: ShortcutAction, setting: ShortcutSetting): Promise<Snapshot>;
  openPalette(): Promise<void>;
  takeRoute(): Promise<{ route: string; pick: boolean } | null>;
  awakeSet(request: AwakeRequest): Promise<AwakeStatus>;
  awakeStatus(): Promise<AwakeStatus>;
  colorConvert(input: string): Promise<ColorInfo>;
  colorContrast(foreground: string, background: string): Promise<Contrast>;
  colorSample(): Promise<ColorInfo | null>;
  colorCopy(input: string): Promise<void>;
  colorHistory(enabled: boolean, remove: string | null, clear: boolean): Promise<Snapshot>;
}

export type FileTarget = "batch-rename" | "image-resizer" | "quick-preview" | "text-extractor" | "file-locksmith";

export type RulerMode = "horizontal" | "vertical" | "bounding-box" | "point-to-point";
export type RulerError = "unavailable" | "busy" | "invalid-display" | "display-too-large" | "display-changed" | "outside-display" | "cancelled" | "timed-out";
export interface RulerUnits { points: number; backing_pixels: number }
export interface RulerMeasurement {
  mode: RulerMode;
  value: { kind: "length"; length: RulerUnits } | { kind: "bounds"; width: RulerUnits; height: RulerUnits };
}
export type RulerStatus = { kind: "opening" | "active" } | { kind: "measured"; measurement: RulerMeasurement } |
  { kind: "failed"; error: RulerError };

export type FileReference = "open-handle" | "mapped-file" | "advisory-lock";
export type LocksmithError = "missing-selection" | "too-many-items" | "unavailable" | "permission-denied" | "cancelled" | "timed-out" | "busy";
export interface LocksmithReport {
  rows: { target: number; file: string; pid: number; process: string; uid: number; reference: FileReference; count: number }[];
  coverage: {
    targets: number; skipped_items: number; inaccessible_items: number; selection_limited: boolean;
    processes_checked: number; restricted_processes: number; changed_processes: number; incomplete_processes: number;
    process_limit: boolean; result_limit: boolean; timed_out: boolean; lock_observation: boolean;
  };
}
export interface LocksmithSnapshot {
  selected: string[];
  status: { kind: "running" } | { kind: "ready"; report: LocksmithReport } | { kind: "failed"; error: LocksmithError } | null;
}

export type OcrLanguage = "english" | "italian" | "arabic";
export type OcrSource = "image" | "region";
export type OcrError = "choose-one" | "missing-image" | "unsupported-format" | "unsafe-file" | "invalid-image" |
  "too-large" | "read-failed" | "language-unavailable" | "permission-denied" | "capture-unavailable" |
  "engine-unavailable" | "engine-failed" | "cancelled" | "timed-out";
export type OcrStatus = { kind: "region" | "running" } | { kind: "result"; text: string } | { kind: "failed"; error: OcrError };
export interface OcrCapabilities { languages: OcrLanguage[]; region: boolean; clipboard: boolean }
export interface OcrSnapshot { selected: string | null; status: OcrStatus | null }

export type PreviewError = "choose-one" | "unsupported-format" | "unsafe-file" | "read-failed" | "too-large" | "invalid-text" | "invalid-image" | "cancelled";
export type QuickPreview = { id: number; name: string } & (
  | { kind: "loading" }
  | { kind: "text"; text: string; encoding: "utf8" | "utf16-le" | "utf16-be" }
  | { kind: "image"; width: number; height: number }
  | { kind: "failed"; error: PreviewError }
);

export const transforms = [
  ["uppercase", "UPPERCASE"],
  ["lowercase", "lowercase"],
  ["title-case", "Title Case"],
  ["sentence-case", "Sentence case"],
  ["capitalize-words", "Capitalize Each Word"],
  ["camel-case", "camelCase"],
  ["pascal-case", "PascalCase"],
  ["snake-case", "snake_case"],
  ["kebab-case", "kebab-case"],
  ["constant-case", "CONSTANT_CASE"],
  ["trim-lines", "Trim spaces on each line"],
  ["collapse-whitespace", "Collapse repeated spaces"],
  ["remove-empty-lines", "Remove empty lines"],
  ["sort-lines", "Sort lines (A–Z)"],
  ["sort-lines-descending", "Sort lines (Z–A)"],
  ["sort-lines-case-insensitive", "Sort lines, ignoring case"],
  ["unique-lines", "Remove duplicate lines"],
  ["reverse-lines", "Reverse line order"],
  ["normalize-line-endings", "Use Unix line endings"],
  ["json-pretty", "Format JSON"],
  ["json-minify", "Minify JSON"],
] as const;

export type Transform = (typeof transforms)[number][0];

export interface SelectionSummary {
  count: number;
  skipped: number;
  names: string[];
}

export interface RenameOptions {
  search: string;
  replace: string;
  regex: boolean;
  case_sensitive: boolean;
  match_all: boolean;
  scope: "name" | "stem" | "extension";
  case: "upper" | "lower" | "title" | "capitalize" | null;
  enumerate: boolean;
  include_files: boolean;
  include_folders: boolean;
}

export type RenameStatus =
  | "unchanged" | "rename" | "excluded" | "nested" | "unsupported" | "invalid-empty" | "invalid-reserved"
  | "invalid-character" | "invalid-too-long" | "duplicate-target" | "target-exists";

export interface RenameRow {
  folder: string;
  original: string;
  renamed: string;
  kind: "file" | "folder" | "symlink" | "other";
  status: RenameStatus;
}

export interface RenamePreview {
  plan: number;
  rows: RenameRow[];
  total: number;
  renames: number;
  blocked: number;
  executable: boolean;
}

export type RenameOutcome =
  | "completed" | "stale" | "cancelled" | "rolled-back" | "needs-recovery" | "pending-recovery" | "unsupported";

export interface RenameReport {
  outcome: RenameOutcome;
  renamed: number;
  unrestored: number;
}

export interface ResizeOptions {
  size_name: string;
  width: number;
  height: number;
  unit: "pixels" | "percent";
  fit: "fit" | "fill" | "stretch";
  shrink_only: boolean;
  ignore_orientation: boolean;
  format: "same" | "jpeg" | "png";
  jpeg_quality: number;
  keep_color_profile: boolean;
  file_name: string;
}

export type ResizeFailure =
  | "not-regular-file" | "too-large" | "unsupported-format" | "pixel-limit" | "decode" | "encode" | "output"
  | "name-exhausted" | "cancelled";

export interface ResizeResult {
  source: string;
  output: string | null;
  width: number;
  height: number;
  failure: ResizeFailure | null;
}

export interface ResizeProgress {
  job: number;
  running: boolean;
  done: number;
  total: number;
  results: ResizeResult[];
}

/** Host error codes as plain strings, e.g. "unavailable" or {"rename":"invalid-pattern"}. */
export function errorCode(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object") {
    const [key, value] = Object.entries(error)[0] ?? [];
    if (key) return typeof value === "string" ? `${key}:${value}` : key;
  }
  return "unknown";
}

export const capabilityNames: Record<Capability, string> = {
  "app-catalog": "Application catalog",
  "selected-files": "File selection",
  "offline-ocr": "Offline text recognition",
  "file-inspection": "File reference inspection",
  "accent-chooser": "Native character chooser",
  "screen-geometry": "Display geometry",
  clipboard: "Clipboard",
  "idle-inhibit": "Sleep inhibition",
  "manual-color-entry": "Manual color entry",
  "color-sampling": "Native sampling",
  magnification: "Magnification",
  overlay: "Screen overlay",
  "global-shortcut": "Global shortcut",
  "menu-bar": "Menu bar item",
};

export const stateNames: Record<CapabilityState, string> = {
  available: "Available",
  unsupported: "Unsupported",
  "permission-required": "Permission required",
  denied: "Denied",
  "temporarily-unavailable": "Temporarily unavailable",
};

export const storageNames: Record<StorageStatus, string> = {
  default: "Using defaults",
  loaded: "Loaded",
  migrated: "Migrated to the current format",
  recovered: "Recovered from an invalid file",
  "read-only-future-version": "Read-only · newer settings format",
  "read-only-storage-error": "Read-only · storage unavailable",
};

export function capabilityStatus(snapshot: Snapshot, capability: Capability): CapabilityStatus {
  return snapshot.capabilities.find((item) => item.capability === capability) ?? {
    capability,
    state: "unsupported",
    detail: "No capability status was reported.",
  };
}

export function describeError(error: unknown): string {
  switch (error) {
    case "storage-unavailable": return "Settings storage is unavailable or read-only.";
    case "write-failed": return "The change could not be saved. Your previous settings are still in use.";
    case "unsupported": return "This action is unavailable on your desktop.";
    case "untrusted-source":
    case "invalid-input": return "The desktop host rejected this request.";
    default: return "The desktop host could not complete the request.";
  }
}

export function enabledCount(snapshot: Snapshot): number {
  return snapshot.utilities.filter((utility) => snapshot.settings.utilities[utility.id]).length;
}
