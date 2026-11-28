import { invoke } from "@tauri-apps/api/core";
import type { DesktopBridge, PaletteBridge, Snapshot } from "./model";

export const nativeBridge: DesktopBridge = {
  snapshot: () => invoke<Snapshot>("dashboard_snapshot"),
  setUtility: (id, enabled) => invoke<Snapshot>("set_utility_enabled", { id, enabled }),
  setAppearance: (appearance) => invoke<Snapshot>("set_appearance", { appearance }),
  setMenuBar: (enabled) => invoke<Snapshot>("set_menu_bar", { enabled }),
  shellRoute: (route) => invoke<Snapshot>("shell_route", { route }),
  textTransform: (transform, text) => invoke("text_transform", { transform, text }),
  setDropTarget: (target) => invoke("set_drop_target", { target }),
  fileSelection: (target) => invoke("file_selection", { target }),
  clearSelection: (target) => invoke("clear_selection", { target }),
  chooseFiles: (target) => invoke("choose_files", { target }),
  renamePreview: (options) => invoke("rename_preview", { options }),
  renameExecute: (id) => invoke("rename_execute", { id }),
  renameCancel: () => invoke("rename_cancel", {}),
  renamePending: () => invoke("rename_pending", {}),
  renameRecover: (restore) => invoke("rename_recover", { restore }),
  resizeStart: (options) => invoke("resize_start", { options }),
  resizeStatus: () => invoke("resize_status", {}),
  resizeCancel: (id) => invoke("resize_cancel", { id }),
  previewStatus: () => invoke("quick_preview_status", {}),
  previewPixels: (id) => invoke("quick_preview_pixels", { id }),
  setShortcut: (action, setting) => invoke<Snapshot>("set_shortcut", { action, setting }),
  openPalette: () => invoke("palette_open", {}),
  takeRoute: () => invoke("take_route", {}),
  awakeSet: (request) => invoke("awake_set", { request }),
  awakeStatus: () => invoke("awake_status", {}),
  colorConvert: (input) => invoke("color_convert", { input }),
  colorContrast: (foreground, background) => invoke("color_contrast", { foreground, background }),
  colorSample: () => invoke("color_sample", {}),
  colorCopy: (input) => invoke("color_copy", { input }),
  colorHistory: (enabled, remove, clear) => invoke<Snapshot>("color_history", { enabled, remove, clear }),
};

export const paletteBridge: PaletteBridge = {
  query: (query, seq) => invoke("palette_query", { query, seq }),
  run: (id, query) => invoke("palette_run", { id, query }),
  hide: () => invoke("palette_hide", {}),
};
