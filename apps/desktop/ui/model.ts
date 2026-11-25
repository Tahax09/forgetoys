export type UtilityId =
  | "command-palette"
  | "batch-rename"
  | "image-resizer"
  | "text-transformations"
  | "awake"
  | "color-picker";

export type Capability =
  | "app-catalog"
  | "selected-files"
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
}

export interface DesktopBridge {
  snapshot(): Promise<Snapshot>;
  setUtility(id: UtilityId, enabled: boolean): Promise<Snapshot>;
  setAppearance(appearance: Appearance): Promise<Snapshot>;
  setMenuBar(enabled: boolean): Promise<Snapshot>;
  /** Mirrors the page route into native macOS chrome; rejected when there is none. */
  shellRoute(route: string): Promise<Snapshot>;
}

export const capabilityNames: Record<Capability, string> = {
  "app-catalog": "Application catalog",
  "selected-files": "File selection",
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
