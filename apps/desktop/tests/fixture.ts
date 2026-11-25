// SPDX-License-Identifier: MIT
import type { CapabilityStatus, DesktopBridge, FileTarget, RenameRow, ResizeProgress, SelectionSummary, Snapshot, Utility } from "../ui/model.ts";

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
}

const sampleNames = ["IMG_0001.JPG", "IMG_0002.JPG", "holiday notes.txt", "Report (final).docx"];

export function fixture(options: FixtureOptions = {}): Snapshot {
  const session = options.session ?? "mac-os";
  const capabilities: CapabilityStatus[] = [
    { capability: "manual-color-entry", state: "available", detail: "Portable color conversion and contrast math is implemented. The Color Picker entry form is planned for Stage 3." },
    { capability: "selected-files", state: "available", detail: session === "mac-os" ? "Drop files on the window or choose them with the file panel." : "Drop files on the window. A native file panel is not available yet on this platform." },
    { capability: "color-sampling", state: "permission-required", detail: "AppKit sampling needs a user gesture. Not requested in Stage 1." },
    session === "mac-os"
      ? { capability: "menu-bar", state: "available", detail: "An optional macOS menu bar item is available." }
      : { capability: "menu-bar", state: "unsupported", detail: "Use the desktop launcher to open the dashboard." },
  ];
  if (options.allStates) {
    capabilities.push(
      { capability: "clipboard", state: "denied", detail: "The desktop denied access." },
      { capability: "idle-inhibit", state: "temporarily-unavailable", detail: "The power service is not responding." },
    );
  }
  return {
    settings: {
      version: 1,
      appearance: "system",
      menu_bar: false,
      utilities: { "command-palette": false, "batch-rename": !!options.tools, "image-resizer": !!options.tools, "text-transformations": !!options.tools, awake: false, "color-picker": false },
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
    utilities,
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
  };
  let progress: ResizeProgress | null = null;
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
    setDropTarget: () => Promise.resolve(),
    fileSelection: (target) => Promise.resolve(structuredClone(selections[target])),
    clearSelection: (target) => { selections[target] = { count: 0, skipped: 0, names: [] }; return Promise.resolve(); },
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
    setUtility: (id, enabled) => write(() => { state.settings.utilities[id] = enabled; }),
    setAppearance: (appearance) => write(() => { state.settings.appearance = appearance; }),
    setMenuBar: (enabled) => write(() => { state.settings.menu_bar = enabled; state.menu_bar_active = enabled; }),
    shellRoute: (route) => {
      routes.push(route);
      return state.presentation.native_chrome ? snapshot() : Promise.reject("unsupported");
    },
  };
}
