// SPDX-License-Identifier: MIT
// Presentation metadata for the six registered utilities. Planned settings restate the
// approved roadmap scope (docs/ROADMAP.md); none of them is executable in Stage 1.
import type { IconName } from "./icon-paths";
import type { Capability, CapabilityState, UtilityId } from "./model";

export type Category = "system-tools" | "file-management";
export type Route = "dashboard" | "general" | "diagnostics" | "search" | UtilityId;

export const categories: { id: Category; name: string; icon: IconName; utilities: UtilityId[] }[] = [
  { id: "system-tools", name: "System Tools", icon: "toolbox-regular", utilities: ["awake", "color-picker", "command-palette", "text-transformations", "quick-accent"] },
  { id: "file-management", name: "File Management", icon: "folder-regular", utilities: ["batch-rename", "image-resizer", "quick-preview", "text-extractor", "file-locksmith", "screen-ruler"] },
];

export const utilityIcons: Record<UtilityId, IconName> = {
  "command-palette": "searchSquare-regular",
  "batch-rename": "rename-regular",
  "image-resizer": "resizeImage-regular",
  "quick-preview": "search-regular",
  "text-extractor": "textChangeCase-regular",
  "file-locksmith": "document-regular",
  "screen-ruler": "resizeImage-regular",
  "quick-accent": "keyboard-regular",
  "text-transformations": "textChangeCase-regular",
  awake: "drinkCoffee-regular",
  "color-picker": "eyedropper-regular",
};

export type PlannedControl =
  | { kind: "toggle"; on: boolean }
  | { kind: "select"; value: string }
  | { kind: "shortcut"; capability: Capability }
  | { kind: "text"; value: string };

export interface PlannedSetting {
  key: string;
  header: string;
  description: string;
  icon: IconName;
  control: PlannedControl;
}

export interface PlannedGroup {
  header: string;
  settings: PlannedSetting[];
}

export const plannedGroups: Record<UtilityId, PlannedGroup[]> = {
  "quick-preview": [],
  "text-extractor": [],
  "file-locksmith": [],
  "screen-ruler": [],
  "quick-accent": [],
  "command-palette": [
    { header: "Activation", settings: [
      { key: "shortcut", header: "Activation shortcut", description: "Opens the palette when a global shortcut is supported. The dashboard stays available as a foreground entry.", icon: "keyboard-regular", control: { kind: "shortcut", capability: "global-shortcut" } },
    ] },
    { header: "Results", settings: [
      { key: "sources", header: "Search sources", description: "Installed applications and built-in actions. No filesystem indexing, shell commands or third-party code.", icon: "appsList-regular", control: { kind: "text", value: "Apps and built-in actions" } },
    ] },
  ],
  "batch-rename": [
    { header: "Behavior", settings: [
      { key: "preview", header: "Preview before renaming", description: "Every change is previewed and confirmed before any file is touched.", icon: "document-regular", control: { kind: "toggle", on: true } },
      { key: "collisions", header: "Name collisions", description: "Collisions are detected deterministically before renaming.", icon: "warning-regular", control: { kind: "select", value: "Never overwrite existing files" } },
      { key: "journal", header: "Recovery journal", description: "Records partial failures so you can recover explicitly.", icon: "arrowUndo-regular", control: { kind: "toggle", on: true } },
    ] },
  ],
  "image-resizer": [
    { header: "Output", settings: [
      { key: "formats", header: "Supported formats", description: "Common PNG and JPEG files that you select, within size and format limits.", icon: "image-regular", control: { kind: "text", value: "PNG, JPEG" } },
      { key: "metadata", header: "Remove metadata", description: "Image metadata is stripped by default.", icon: "shieldCheckmark-regular", control: { kind: "toggle", on: true } },
      { key: "overwrite", header: "Existing files", description: "Originals are never overwritten. Jobs can be cancelled.", icon: "save-regular", control: { kind: "select", value: "Never overwrite" } },
    ] },
  ],
  "text-transformations": [
    { header: "Behavior", settings: [
      { key: "input", header: "Input", description: "Works only on text you paste or copy in the foreground. No clipboard monitoring, history or injection.", icon: "clipboardPaste-regular", control: { kind: "text", value: "Foreground only" } },
      { key: "transforms", header: "Transformations", description: "Deterministic plain-text transformations. No network or AI processing.", icon: "textT-regular", control: { kind: "text", value: "Plain text" } },
    ] },
  ],
  awake: [
    { header: "Behavior", settings: [
      { key: "mode", header: "Mode", description: "Keeps the computer awake for a time you choose, with visible state and cancel.", icon: "timer-regular", control: { kind: "select", value: "Keep awake for a set time" } },
      { key: "release", header: "Release", description: "The sleep lease ends on timeout, cancel, quit or provider loss.", icon: "clock-regular", control: { kind: "text", value: "Automatic" } },
    ] },
  ],
  "color-picker": [
    { header: "Activation", settings: [
      { key: "shortcut", header: "Activation shortcut", description: "Starts native sampling where supported. Manual entry always remains available.", icon: "keyboard-regular", control: { kind: "shortcut", capability: "global-shortcut" } },
    ] },
    { header: "Color formats", settings: [
      { key: "formats", header: "Formats", description: "Manual entry, conversion and explicit clipboard copy. CMYK is an approximation without a print profile.", icon: "color-regular", control: { kind: "text", value: "HEX, RGB, HSL, HSV, CMYK, OKLCH" } },
      { key: "contrast", header: "Contrast", description: "WCAG relative luminance and contrast ratio for two colors.", icon: "checkmarkCircle-regular", control: { kind: "text", value: "WCAG 2.2" } },
    ] },
    { header: "History and sampling", settings: [
      { key: "history", header: "Color history", description: "Optional, local and bounded, with clear and delete controls.", icon: "history-regular", control: { kind: "toggle", on: false } },
      { key: "magnifier", header: "Magnification", description: "Shown only where the desktop supports it. The screen is never captured continuously.", icon: "zoomIn-regular", control: { kind: "text", value: "Where supported" } },
    ] },
  ],
};

export type Tone = "success" | "caution" | "critical" | "neutral" | "attention";

export const capabilityTone: Record<CapabilityState, { tone: Tone; icon: IconName }> = {
  available: { tone: "success", icon: "checkmarkCircle-filled" },
  unsupported: { tone: "neutral", icon: "subtractCircle-filled" },
  "permission-required": { tone: "caution", icon: "lockClosed-filled" },
  denied: { tone: "critical", icon: "dismissCircle-filled" },
  "temporarily-unavailable": { tone: "caution", icon: "clock-filled" },
};

export interface SearchEntry {
  route: Route;
  target?: string;
  header: string;
  subtitle: string;
  icon: IconName;
}

export function settingId(route: Route, key: string): string {
  return `setting-${route}-${key}`;
}

const pageEntries: SearchEntry[] = [
  { route: "dashboard", header: "Dashboard", subtitle: "Utilities and quick access", icon: "home-regular" },
  { route: "general", header: "General", subtitle: "Appearance, menu bar and storage", icon: "settings-regular" },
  { route: "general", target: settingId("general", "theme"), header: "App theme", subtitle: "General", icon: "paintBrush-regular" },
  { route: "general", target: settingId("general", "menu-bar"), header: "Show menu bar item", subtitle: "General", icon: "window-regular" },
  { route: "general", target: settingId("general", "storage"), header: "Settings storage", subtitle: "General", icon: "save-regular" },
  { route: "diagnostics", header: "Diagnostics", subtitle: "Host, session and capabilities", icon: "pulse-regular" },
];

/** Settings that ready utilities render with matching element IDs (search targets). */
const readyTargets: Record<UtilityId, string[]> = {
  "quick-preview": [],
  "text-extractor": [],
  "file-locksmith": [],
  "screen-ruler": [],
  "quick-accent": [],
  "command-palette": ["shortcut", "sources"],
  "batch-rename": [],
  "image-resizer": [],
  "text-transformations": [],
  awake: ["mode"],
  "color-picker": ["shortcut", "formats", "contrast", "history"],
};

export function searchIndex(names: Partial<Record<UtilityId, string>>): SearchEntry[] {
  const entries = [...pageEntries];
  for (const id of Object.keys(plannedGroups) as UtilityId[]) {
    const name = names[id];
    if (!name) continue;
    entries.push({ route: id, header: name, subtitle: "Utility", icon: utilityIcons[id] });
    for (const group of plannedGroups[id]) {
      for (const setting of group.settings) {
        if (!readyTargets[id].includes(setting.key)) continue;
        entries.push({ route: id, target: settingId(id, setting.key), header: setting.header, subtitle: name, icon: setting.icon });
      }
    }
  }
  return entries;
}

export function search(entries: SearchEntry[], query: string): SearchEntry[] {
  const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return [];
  return entries.filter((entry) => {
    const text = `${entry.header} ${entry.subtitle}`.toLowerCase();
    return terms.every((term) => text.includes(term));
  });
}
