// SPDX-License-Identifier: MIT
import type { AwakeStatus, CapabilityStatus, DesktopBridge, PaletteBridge, PaletteHit, FileTarget, LocksmithSnapshot, OcrSnapshot, QuickPreview, RenameRow, ResizeProgress, RulerStatus, SelectionSummary, Snapshot, Utility } from "../ui/model.ts";

const utilities: Utility[] = [
  { id: "command-palette", name: "Command Palette", description: "Find applications and run built-in actions.", required: ["app-catalog"], optional: ["global-shortcut"], implementation_stage: 3 },
  { id: "batch-rename", name: "Batch Rename", description: "Preview and rename a group of files.", required: ["selected-files"], optional: [], implementation_stage: 2 },
  { id: "image-resizer", name: "Image Resizer", description: "Resize selected PNG and JPEG files.", required: ["selected-files"], optional: [], implementation_stage: 2 },
  { id: "text-transformations", name: "Text Transformations", description: "Transform plain text and copy the result.", required: [], optional: ["clipboard"], implementation_stage: 2 },
  { id: "awake", name: "Awake", description: "Keep the computer awake for a set time.", required: ["idle-inhibit"], optional: [], implementation_stage: 3 },
  { id: "color-picker", name: "Color Picker", description: "Enter or sample colors and check their contrast.", required: ["manual-color-entry"], optional: ["color-sampling", "clipboard", "magnification", "overlay", "global-shortcut"], implementation_stage: 3 },
];

export interface FixtureOptions {
  session?: Snapshot["session"];
  readOnly?: boolean;
  allStates?: boolean;
  failing?: boolean;
  nativeChrome?: boolean;
  /** Turn on the ready utilities and give them sample selections. */
  tools?: boolean;
  /** Wayland desktop that offers the GlobalShortcuts portal (bindings await confirmation). */
  portal?: boolean;
  preview?: boolean;
  ocr?: boolean;
  locksmith?: boolean;
  ruler?: boolean;
  accent?: boolean;
  accentError?: boolean;
}

const sampleNames = ["IMG_0001.JPG", "IMG_0002.JPG", "holiday notes.txt", "Report (final).docx"];

export function fixture(options: FixtureOptions = {}): Snapshot {
  const session = options.session ?? "mac-os";
  const capabilities: CapabilityStatus[] = [
    { capability: "manual-color-entry", state: "available", detail: "Type or paste a color in any supported notation." },
    { capability: "selected-files", state: "available", detail: session === "mac-os" ? "Drop files on the window or choose them with the file panel." : "Drop files on the window. A native file panel is not available yet on this platform." },
    session === "mac-os"
      ? { capability: "color-sampling", state: "available", detail: "System color sampler with its own magnifier. Starts only when you ask." }
      : { capability: "color-sampling", state: "available", detail: "XDG Desktop Portal PickColor; the desktop asks for consent. Not yet verified on a Linux desktop." },
    session === "mac-os"
      ? { capability: "global-shortcut", state: "available", detail: "System hot keys; no permission needed. Other apps' shortcuts cannot be detected." }
      : options.portal
        ? { capability: "global-shortcut", state: "available", detail: "XDG GlobalShortcuts portal; the desktop confirms each shortcut. Not yet verified on a Linux desktop." }
        : { capability: "global-shortcut", state: "unsupported", detail: "Wayland needs the GlobalShortcuts portal, which is not supported yet. Use the dashboard instead." },
    { capability: "app-catalog", state: "available", detail: "Applications folders, launched with Launch Services. Listed when the palette opens; nothing is indexed in the background." },
    session === "mac-os"
      ? { capability: "menu-bar", state: "available", detail: "An optional macOS menu bar item is available." }
      : { capability: "menu-bar", state: "unsupported", detail: "Use the desktop launcher to open the dashboard." },
  ];
  if (!options.allStates) {
    capabilities.push(
      { capability: "clipboard", state: "available", detail: "Explicit copy only. Nothing is read from or monitored on the clipboard." },
      { capability: "idle-inhibit", state: "available", detail: "IOKit power assertion, released when Awake stops, expires or the app quits." },
    );
  }
  if (options.accent) capabilities.push({
    capability: "accent-chooser", state: session === "unknown" ? "unsupported" : "available",
    detail: "Foreground native chooser with explicit clipboard copy.",
  });
  if (options.ruler) capabilities.push({
    capability: "screen-geometry", state: session === "mac-os" ? "available" : "unsupported",
    detail: session === "mac-os" ? "Fixture display geometry." : "Screen Ruler is unavailable on this desktop session.",
  });
  if (options.locksmith) capabilities.push({ capability: "file-inspection", state: "available", detail: "Fixture file inspection" });
  if (options.ocr) {
    capabilities.push({
      capability: "offline-ocr", state: session === "mac-os" ? "available" : "unsupported",
      detail: session === "mac-os" ? "Local fixture engine" : "Offline OCR is unavailable on this Linux build",
    });
  }
  if (options.allStates) {
    capabilities.push(
      { capability: "clipboard", state: "denied", detail: "The desktop denied access." },
      { capability: "idle-inhibit", state: "temporarily-unavailable", detail: "The power service is not responding." },
    );
  }
  return {
    settings: {
      version: 2,
      appearance: "system",
      menu_bar: false,
      shortcuts: { "command-palette": { mode: "default" }, "color-picker": { mode: "default" }, "quick-accent": { mode: "default" } },
      awake: { minutes: 60, keep_display: false },
      color_picker: { history_enabled: false, history: [] },
      quick_accent: "all",
      utilities: { "command-palette": !!options.tools, "batch-rename": !!options.tools, "image-resizer": !!options.tools, "text-transformations": !!options.tools, awake: !!options.tools, "color-picker": !!options.tools, "quick-preview": !!options.tools && !!options.preview, "text-extractor": !!options.tools && !!options.ocr && session === "mac-os", "file-locksmith": !!options.locksmith && !!options.tools, "screen-ruler": !!options.ruler && !!options.tools && session === "mac-os", "quick-accent": !!options.accent && !!options.tools && session !== "unknown" },
    },
    storage: options.readOnly ? "read-only-future-version" : "default",
    settings_writable: !options.readOnly,
    session,
    presentation: session === "mac-os"
      ? options.nativeChrome
        ? { material: "liquid-glass", detail: "System Liquid Glass in the native sidebar, toolbar and search field. Content is opaque.", os_major: 27, native_chrome: true }
        : { material: "opaque", detail: "Opaque web chrome. The native sidebar and toolbar are unavailable.", os_major: 27, native_chrome: false }
      : { material: "opaque", detail: "Opaque surfaces. Native window materials are macOS only.", os_major: null, native_chrome: false },
    arch: "aarch64",
    version: "0.1.0",
    menu_bar_active: false,
    logging_active: true,
    file_panel: session === "mac-os" || !!options.portal,
    shortcuts: [
      { action: "command-palette", chord: session === "mac-os" ? { modifiers: ["Meta", "Shift"], key: "Space" } : { modifiers: ["Alt"], key: "Space" },
        state: session !== "mac-os" ? (options.portal && options.tools ? "pending" : "unsupported") : options.tools ? "active" : "inactive" },
      { action: "color-picker", chord: null, state: session === "mac-os" ? "inactive" : "unsupported" },
    ],
    utilities: [
      ...utilities,
      ...(options.preview ? [{ id: "quick-preview", name: "Quick Preview", description: "Preview a selected image or plain-text file.", required: ["selected-files"], optional: [], implementation_stage: 4 } as const satisfies Utility] : []),
      ...(options.ocr ? [{ id: "text-extractor", name: "Text Extractor", description: "Recognize editable text in a selected image or screen region.", required: ["offline-ocr"], optional: ["selected-files", "clipboard"], implementation_stage: 4 } as const satisfies Utility] : []),
      ...(options.locksmith ? [{ id: "file-locksmith", name: "File Locksmith", description: "See which processes have references to selected files and folders.", required: ["selected-files", "file-inspection"], optional: [], implementation_stage: 4 } as const satisfies Utility] : []),
      ...(options.accent ? [{ id: "quick-accent", name: "Quick Accent", description: "Choose accented characters and copy them for use in any editor.", required: ["accent-chooser", "clipboard"], optional: [], implementation_stage: 4 } as const satisfies Utility] : []),
      ...(options.ruler ? [{ id: "screen-ruler", name: "Screen Ruler", description: "Measure points, distances and boxes on a display.", required: ["screen-geometry"], optional: ["clipboard"], implementation_stage: 4 } as const satisfies Utility] : []),
    ],
    capabilities,
  };
}

export function fixtureBridge(options: FixtureOptions = {}): DesktopBridge {
  const state = fixture(options);
  const routes: string[] = [];
  Object.assign(globalThis, { __fixtureShellRoutes: routes });
  function snapshot() { return Promise.resolve(structuredClone(state)); }
  function write(change: () => void) {
    if (options.failing) return Promise.reject("write-failed");
    change();
    return snapshot();
  }
  const selections: Record<FileTarget, SelectionSummary> = {
    "batch-rename": { count: options.tools ? sampleNames.length : 0, skipped: 0, names: [] },
    "image-resizer": { count: options.tools ? 2 : 0, skipped: 0, names: options.tools ? sampleNames.slice(0, 2) : [] },
    "quick-preview": { count: 0, skipped: 0, names: [] },
    "text-extractor": { count: 0, skipped: 0, names: [] },
    "file-locksmith": { count: 0, skipped: 0, names: [] },
  };
  let preview: QuickPreview | null = null;
  let activeTarget: FileTarget | null = null;
  let ocr: OcrSnapshot = { selected: null, status: null };
  let ruler: RulerStatus | null = null;
  let rulerScoped = false;
  let accentOpen = false;
  let rulerCopies = 0;
  if (options.accent) Object.assign(window, { __fixtureAccentState: () => accentOpen });
  if (options.ruler) Object.assign(window, {
    __fixtureRulerResult: (value: RulerStatus) => { if (rulerScoped) ruler = value; },
    __fixtureRulerState: () => ({ scoped: rulerScoped, status: ruler, copies: rulerCopies }),
  });
  let locksmith: LocksmithSnapshot = { selected: [], status: null };
  if (options.locksmith) Object.assign(window, {
    __fixtureLocksmith: (value: LocksmithSnapshot) => {
      if (activeTarget !== "file-locksmith") return;
      locksmith = value;
      (window as unknown as { __lduFiles?: { changed: () => void } }).__lduFiles?.changed();
    },
  });
  if (options.ocr) Object.assign(window, {
    __fixtureOcr: (value: OcrSnapshot) => {
      if (activeTarget !== "text-extractor") return;
      ocr = value;
      (window as unknown as { __lduFiles?: { changed: () => void } }).__lduFiles?.changed();
    },
  });
  if (options.preview) Object.assign(window, {
    __fixturePreview: (value: QuickPreview) => {
      if (activeTarget !== "quick-preview") return;
      preview = value;
      (window as unknown as { __lduFiles?: { changed: () => void } }).__lduFiles?.changed();
    },
  });
  let progress: ResizeProgress | null = null;
  let awake: AwakeStatus = { active: false, indefinite: false, keep_display: false, remaining_seconds: null };
  const upper = (text: string) => text.toUpperCase();
  const fake: Record<string, (text: string) => string> = {
    uppercase: upper,
    lowercase: (t) => t.toLowerCase(),
    "title-case": (t) => t.replace(/\b\w/g, (c) => c.toUpperCase()),
    "sort-lines": (t) => t.split("\n").sort().join("\n"),
  };
  return {
    snapshot,
    textTransform: (transform, text) => {
      if (transform === "json-pretty" && !text.trim().startsWith("{")) return Promise.reject({ text: "invalid-json" });
      return Promise.resolve({ text: (fake[transform] ?? ((t: string) => t))(text) });
    },
    setDropTarget: (target) => {
      if (activeTarget === "quick-preview" && target !== activeTarget) preview = null;
      if (activeTarget === "text-extractor" && target !== activeTarget) ocr = { selected: null, status: null };
      if (activeTarget === "file-locksmith" && target !== activeTarget) locksmith = { selected: [], status: null };
      activeTarget = target;
      return Promise.resolve();
    },
    fileSelection: (target) => Promise.resolve(structuredClone(selections[target])),
    clearSelection: (target) => { if (target === "file-locksmith") locksmith = { selected: [], status: null }; if (target === "text-extractor") ocr = { selected: null, status: null }; if (target === "quick-preview") preview = null; selections[target] = { count: 0, skipped: 0, names: [] }; return Promise.resolve(); },
    chooseFiles: () => Promise.resolve(),
    renamePreview: (o) => {
      if (o.regex && o.search === "(") return Promise.reject({ rename: "invalid-pattern" });
      const rows: RenameRow[] = sampleNames.slice(0, selections["batch-rename"].count).map((name) => {
        const renamed = o.search ? name.split(o.search).join(o.replace) : name;
        const status = renamed === name ? "unchanged" : renamed === "" ? "invalid-empty" : "rename";
        return { folder: "/fixture", original: name, renamed, kind: "file", status };
      });
      if (o.replace === "same") rows.forEach((r) => { if (r.status === "rename") r.status = "duplicate-target"; });
      const renames = rows.filter((r) => r.status === "rename").length;
      const blocked = rows.filter((r) => !["rename", "unchanged", "excluded"].includes(r.status)).length;
      return Promise.resolve({ plan: 1, rows, total: rows.length, renames, blocked, executable: renames > 0 && blocked === 0 });
    },
    renameExecute: () => Promise.resolve({ outcome: "completed", renamed: 2, unrestored: 0 }),
    renameCancel: () => Promise.resolve(),
    renamePending: () => Promise.resolve(null),
    renameRecover: () => Promise.resolve(null),
    resizeStart: () => {
      const results = selections["image-resizer"].names.map((source, i) => (
        i === 0 ? { source, output: `${source} (Medium).jpg`, width: 1366, height: 768, failure: null }
          : { source, output: null, width: 0, height: 0, failure: "unsupported-format" as const }));
      progress = { job: 1, running: false, done: results.length, total: results.length, results };
      return Promise.resolve(1);
    },
    resizeStatus: () => Promise.resolve(progress && structuredClone(progress)),
    resizeCancel: () => Promise.resolve(),
    previewStatus: () => Promise.resolve(preview),
    ocrCapabilities: () => Promise.resolve({ languages: ["english", "italian", "arabic"], region: true, clipboard: true }),
    ocrStatus: () => Promise.resolve(ocr),
    locksmithStart: () => { locksmith = { ...locksmith, status: { kind: "running" } }; return Promise.resolve(); },
    locksmithStatus: () => Promise.resolve(locksmith),
    locksmithCancel: () => { locksmith = { ...locksmith, status: null }; return Promise.resolve(); },
    rulerScope: (active) => { rulerScoped = active; if (!active) ruler = null; return Promise.resolve(); },
    rulerStart: () => { ruler = { kind: "active" }; return Promise.resolve(); },
    rulerStatus: () => Promise.resolve(ruler),
    rulerCancel: () => { ruler = null; return Promise.resolve(); },
    rulerCopy: () => { rulerCopies += 1; return Promise.resolve(); },
    accentOpen: () => {
      if (options.accentError) return Promise.reject({ accent: "secure-input" });
      accentOpen = true;
      return Promise.resolve();
    },
    accentClose: () => { accentOpen = false; return Promise.resolve(); },
    accentGroup: (group) => {
      state.settings.quick_accent = group;
      return Promise.resolve(structuredClone(state));
    },
    ocrStart: (source) => {
      ocr = { ...ocr, status: source === "region" ? { kind: "failed", error: "permission-denied" } : { kind: "running" } };
      return Promise.resolve();
    },
    ocrCancel: () => { ocr = { ...ocr, status: null }; return Promise.resolve(); },
    ocrCopy: (text) => { Object.assign(window, { __fixtureOcrClipboard: text }); return Promise.resolve(); },
    previewPixels: () => Promise.resolve(Uint8Array.of(128, 64, 32, 255).buffer),
    setShortcut: (action, setting) => {
      if (setting.mode === "custom" && setting.chord.modifiers.length === 1 && setting.chord.modifiers[0] === "Meta" && setting.chord.key === "Space") {
        return Promise.reject({ shortcut: "reserved" });
      }
      return write(() => {
        state.settings.shortcuts[action] = setting;
        const status = state.shortcuts.find((s) => s.action === action);
        if (status) {
          status.chord = setting.mode === "custom" ? setting.chord : setting.mode === "off" ? null : status.chord;
          status.state = setting.mode === "off" ? "inactive" : "active";
        }
      });
    },
    openPalette: () => Promise.resolve(),
    takeRoute: () => Promise.resolve(null),
    awakeSet: (request) => {
      awake = request.mode === "off" ? { active: false, indefinite: false, keep_display: false, remaining_seconds: null }
        : { active: true, indefinite: request.mode === "indefinite", keep_display: request.keep_display, remaining_seconds: request.mode === "timed" ? request.minutes * 60 : null };
      return Promise.resolve({ ...awake });
    },
    awakeStatus: () => Promise.resolve({ ...awake }),
    colorConvert: (input) => {
      const match = /^#?([0-9a-f]{6})$/i.exec(input.trim());
      if (!match) return Promise.reject({ color: "unknown-syntax" });
      const hex = `#${match[1].toLowerCase()}`;
      const [r, g, b] = [0, 2, 4].map((i) => Number.parseInt(match[1].slice(i, i + 2), 16));
      return Promise.resolve({
        formats: { hex, rgb: `rgb(${r}, ${g}, ${b})`, hsl: "hsl(239, 84%, 67%)", hsv: "hsv(239, 59%, 95%)", cmyk: "cmyk(58%, 57%, 0%, 5%)", oklch: "oklch(0.58547 0.20387 277.117)" },
        hex, rgba: [r, g, b, 255], in_gamut: true, detected: "hex",
      });
    },
    colorContrast: (_, background) => background.trim() === "#ffffff"
      ? Promise.resolve({ ratio: 4.47, display: 4.47, aa_normal: false, aa_large: true, aaa_normal: false, aaa_large: false, non_text: true })
      : Promise.reject({ color: "unknown-syntax" }),
    colorSample: () => Promise.resolve(null),
    colorCopy: () => Promise.resolve(),
    colorHistory: (enabled, _remove, clear) => write(() => {
      state.settings.color_picker.history_enabled = enabled;
      if (!enabled || clear) state.settings.color_picker.history = [];
      else if (state.settings.color_picker.history.length === 0) state.settings.color_picker.history = ["#6366f1", "#14b8a6"];
    }),
    setUtility: (id, enabled) => write(() => { state.settings.utilities[id] = enabled; }),
    setAppearance: (appearance) => write(() => { state.settings.appearance = appearance; }),
    setMenuBar: (enabled) => write(() => { state.settings.menu_bar = enabled; state.menu_bar_active = enabled; }),
    shellRoute: (route) => {
      routes.push(route);
      return state.presentation.native_chrome ? snapshot() : Promise.reject("unsupported");
    },
  };
}

/** Palette window bridge: a tiny catalog with deterministic results and a calculator. */
export function fixturePaletteBridge(): PaletteBridge {
  const entries: PaletteHit["entry"][] = [
    { id: "open:batch-rename", title: "Batch Rename", subtitle: "Utility", kind: "action" },
    { id: "awake:60", title: "Keep awake for 1 hour", subtitle: "Awake", kind: "action" },
    { id: "app:0", title: "Safari", subtitle: "Application", kind: "application" },
    { id: "app:1", title: "System Settings", subtitle: "Application", kind: "application" },
    { id: "app:2", title: "TextEdit", subtitle: "Application", kind: "application" },
  ];
  const runs: string[] = [];
  Object.assign(globalThis, { __fixturePaletteRuns: runs });
  return {
    query: (query, seq) => {
      const q = query.trim().toLowerCase();
      const hits: PaletteHit[] = /^[\d\s+\-*/().]+$/.test(q) && /[+\-*/]/.test(q)
        ? [{ entry: { id: "calc", title: "", subtitle: "Calculator · Press Return to copy", kind: "calculator" }, score: 2000 }]
        : entries.filter((e) => !q ? e.kind === "action" : e.title.toLowerCase().includes(q)).map((entry) => ({ entry, score: 1 }));
      if (hits[0]?.entry.kind === "calculator") hits[0].entry.title = q === "2+2*3" ? "8" : "?";
      return Promise.resolve({ seq, hits });
    },
    run: (id) => { runs.push(id); return Promise.resolve(); },
    hide: () => { runs.push("hide"); return Promise.resolve(); },
  };
}
