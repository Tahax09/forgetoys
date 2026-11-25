import { invoke } from "@tauri-apps/api/core";
import type { DesktopBridge, Snapshot } from "./model";

export const nativeBridge: DesktopBridge = {
  snapshot: () => invoke<Snapshot>("dashboard_snapshot"),
  setUtility: (id, enabled) => invoke<Snapshot>("set_utility_enabled", { id, enabled }),
  setAppearance: (appearance) => invoke<Snapshot>("set_appearance", { appearance }),
  setMenuBar: (enabled) => invoke<Snapshot>("set_menu_bar", { enabled }),
  shellRoute: (route) => invoke<Snapshot>("shell_route", { route }),
};
