// SPDX-License-Identifier: MIT
// Native keyboard modifier conventions. macOS uses symbols in Command, Option, Control, Shift
// order (Apple HIG); Linux desktops use text labels in Ctrl, Alt, Super, Shift order.
export type Platform = "mac" | "linux";

/** Presentation family: Apple HIG on macOS, Fluent 2 elsewhere (Linux now, Windows later). */
export function presentationFor(platform: Platform): "macos" | "fluent" {
  return platform === "mac" ? "macos" : "fluent";
}

export function detectPlatform(session?: string): Platform {
  if (session === "mac-os") return "mac";
  if (session) return "linux";
  return typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent) ? "mac" : "linux";
}

const order = ["Meta", "Control", "Alt", "Shift"] as const;
type Modifier = (typeof order)[number];

const labels: Record<Platform, Record<Modifier, string>> = {
  mac: { Meta: "⌘", Control: "⌃", Alt: "⌥", Shift: "⇧" },
  linux: { Meta: "Super", Control: "Ctrl", Alt: "Alt", Shift: "Shift" },
};

const spoken: Record<Platform, Record<Modifier, string>> = {
  mac: { Meta: "Command", Control: "Control", Alt: "Option", Shift: "Shift" },
  linux: { Meta: "Super", Control: "Control", Alt: "Alt", Shift: "Shift" },
};

const macOrder: Modifier[] = ["Control", "Alt", "Shift", "Meta"];
const linuxOrder: Modifier[] = ["Control", "Alt", "Meta", "Shift"];

export interface Chord {
  modifiers: Modifier[];
  key?: string;
}

export function chordFromEvent(event: Pick<KeyboardEvent, "metaKey" | "ctrlKey" | "altKey" | "shiftKey" | "key" | "code">): Chord {
  const modifiers: Modifier[] = [];
  if (event.metaKey) modifiers.push("Meta");
  if (event.ctrlKey) modifiers.push("Control");
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");
  const isModifier = (order as readonly string[]).includes(event.key) || event.key === "OS";
  let key: string | undefined;
  if (!isModifier) {
    // Prefer the physical key so Option or Shift combinations still show the key cap.
    if (/^Key[A-Z]$/.test(event.code)) key = event.code.slice(3);
    else if (/^Digit\d$/.test(event.code)) key = event.code.slice(5);
    else key = event.key.length === 1 ? event.key.toUpperCase() : event.key;
  }
  return { modifiers, key };
}

export function chordKeys(chord: Chord, platform: Platform): string[] {
  const sequence = platform === "mac" ? macOrder : linuxOrder;
  const keys = sequence.filter((modifier) => chord.modifiers.includes(modifier)).map((modifier) => labels[platform][modifier]);
  if (chord.key) keys.push(chord.key === " " ? "Space" : chord.key);
  return keys;
}

export function chordLabel(chord: Chord, platform: Platform): string {
  const sequence = platform === "mac" ? macOrder : linuxOrder;
  const words = sequence.filter((modifier) => chord.modifiers.includes(modifier)).map((modifier) => spoken[platform][modifier]);
  if (chord.key) words.push(chord.key === " " ? "Space" : chord.key);
  return words.join(" + ");
}

/** A global shortcut needs at least one non-Shift modifier and a non-modifier key. */
export function validChord(chord: Chord): boolean {
  return Boolean(chord.key) && chord.modifiers.some((modifier) => modifier !== "Shift");
}

export function primaryModifier(platform: Platform): Modifier {
  return platform === "mac" ? "Meta" : "Control";
}

export function isFindShortcut(event: KeyboardEvent, platform: Platform): boolean {
  const primary = platform === "mac" ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  return primary && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "f";
}
