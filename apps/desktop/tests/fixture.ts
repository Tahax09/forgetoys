import type { DesktopBridge, Snapshot, Utility } from "../ui/model.ts";

const utilities: Utility[] = [
  { id: "command-palette", name: "Command Palette", description: "Find applications.", required: ["app-catalog"], optional: ["global-shortcut"], implementation_stage: 2 },
  { id: "batch-rename", name: "Batch Rename", description: "Rename selected files.", required: ["selected-files"], optional: [], implementation_stage: 2 },
  { id: "image-resizer", name: "Image Resizer", description: "Resize images.", required: ["selected-files"], optional: [], implementation_stage: 2 },
  { id: "text-transformations", name: "Text Transformations", description: "Transform plain text.", required: [], optional: ["clipboard"], implementation_stage: 2 },
  { id: "awake", name: "Awake", description: "Keep the system awake.", required: ["idle-inhibit"], optional: [], implementation_stage: 2 },
  { id: "color-picker", name: "Color Picker", description: "Sample or enter a color.", required: ["manual-color-entry"], optional: ["color-sampling", "clipboard", "magnification", "overlay", "global-shortcut"], implementation_stage: 3 },
];

export function fixture(): Snapshot {
  return {
    settings: {
      version: 1,
      appearance: "system",
      menu_bar: false,
      utilities: { "command-palette": false, "batch-rename": false, "image-resizer": false, "text-transformations": false, awake: false, "color-picker": false },
    },
    storage: "default",
    settings_writable: true,
    session: "mac-os",
    arch: "aarch64",
    version: "0.1.0",
    menu_bar_active: false,
    logging_active: true,
    utilities,
    capabilities: [
      { capability: "manual-color-entry", state: "available", detail: "Portable capability." },
      { capability: "color-sampling", state: "permission-required", detail: "User selection required." },
      { capability: "menu-bar", state: "available", detail: "Optional menu bar item." },
    ],
  };
}

export function fixtureBridge(): DesktopBridge {
  const state = fixture();
  function snapshot() { return Promise.resolve(structuredClone(state)); }
  return {
    snapshot,
    setUtility(id, enabled) {
      state.settings.utilities[id] = enabled;
      return snapshot();
    },
    setAppearance(appearance) {
      state.settings.appearance = appearance;
      return snapshot();
    },
    setMenuBar(enabled) {
      state.settings.menu_bar = enabled;
      return snapshot();
    },
  };
}
