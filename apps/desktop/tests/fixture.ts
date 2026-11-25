// SPDX-License-Identifier: MIT
import type { CapabilityStatus, DesktopBridge, Snapshot, Utility } from "../ui/model.ts";

const utilities: Utility[] = [
  { id: "command-palette", name: "Command Palette", description: "Find applications and run built-in actions.", required: ["app-catalog"], optional: ["global-shortcut"], implementation_stage: 2 },
  { id: "batch-rename", name: "Batch Rename", description: "Preview and rename a group of files.", required: ["selected-files"], optional: [], implementation_stage: 2 },
  { id: "image-resizer", name: "Image Resizer", description: "Resize selected PNG and JPEG files.", required: ["selected-files"], optional: [], implementation_stage: 2 },
  { id: "text-transformations", name: "Text Transformations", description: "Transform plain text and copy the result.", required: [], optional: ["clipboard"], implementation_stage: 2 },
  { id: "awake", name: "Awake", description: "Keep the computer awake for a set time.", required: ["idle-inhibit"], optional: [], implementation_stage: 2 },
  { id: "color-picker", name: "Color Picker", description: "Enter or sample colors and check their contrast.", required: ["manual-color-entry"], optional: ["color-sampling", "clipboard", "magnification", "overlay", "global-shortcut"], implementation_stage: 3 },
];

export interface FixtureOptions {
  session?: Snapshot["session"];
  readOnly?: boolean;
  allStates?: boolean;
  failing?: boolean;
  nativeChrome?: boolean;
}

export function fixture(options: FixtureOptions = {}): Snapshot {
  const session = options.session ?? "mac-os";
  const capabilities: CapabilityStatus[] = [
    { capability: "manual-color-entry", state: "available", detail: "Portable capability. Color Picker entry form is planned for Stage 3." },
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
      utilities: { "command-palette": false, "batch-rename": false, "image-resizer": false, "text-transformations": false, awake: false, "color-picker": false },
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
  return {
    snapshot,
    setUtility: (id, enabled) => write(() => { state.settings.utilities[id] = enabled; }),
    setAppearance: (appearance) => write(() => { state.settings.appearance = appearance; }),
    setMenuBar: (enabled) => write(() => { state.settings.menu_bar = enabled; state.menu_bar_active = enabled; }),
    shellRoute: (route) => {
      routes.push(route);
      return state.presentation.native_chrome ? snapshot() : Promise.reject("unsupported");
    },
  };
}
