// SPDX-License-Identifier: MIT
import assert from "node:assert/strict";
import { test } from "node:test";
import { plannedGroups, search, searchIndex } from "../ui/catalog.ts";
import { capabilityStatus, describeError, enabledCount } from "../ui/model.ts";
import { chordFromEvent, chordKeys, chordLabel, detectPlatform, validChord } from "../ui/platform.ts";
import { fixture, fixtureBridge } from "./fixture.ts";

test("unreported capabilities fail closed", () => {
  assert.equal(capabilityStatus(fixture(), "overlay").state, "unsupported");
  assert.equal(capabilityStatus(fixture(), "magnification").state, "unsupported");
  // Reported states are used as given.
  assert.equal(capabilityStatus(fixture({ session: "wayland" }), "global-shortcut").state, "unsupported");
});

test("preference count reflects enabled and disabled utility preferences", async () => {
  const bridge = fixtureBridge();
  assert.equal(enabledCount(await bridge.snapshot()), 0);
  assert.equal(enabledCount(await bridge.setUtility("color-picker", true)), 1);
  assert.equal(enabledCount(await bridge.setUtility("color-picker", false)), 0);
});

test("errors render stable messages without raw payloads", () => {
  assert.match(describeError("storage-unavailable"), /read-only/);
  assert.doesNotMatch(describeError("/private/file"), /private/);
});

const key = (key: string, code: string, mods: Partial<Record<"metaKey" | "ctrlKey" | "altKey" | "shiftKey", boolean>> = {}) =>
  ({ metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, key, code, ...mods });

test("shortcuts follow native modifier conventions", () => {
  const chord = chordFromEvent(key("π", "KeyP", { metaKey: true, altKey: true, shiftKey: true }));
  assert.deepEqual(chordKeys(chord, "mac"), ["⌥", "⇧", "⌘", "P"]);
  assert.equal(chordLabel(chord, "mac"), "Option + Shift + Command + P");
  const linux = chordFromEvent(key("P", "KeyP", { ctrlKey: true, shiftKey: true }));
  assert.deepEqual(chordKeys(linux, "linux"), ["Ctrl", "Shift", "P"]);
  assert.equal(detectPlatform("mac-os"), "mac");
  assert.equal(detectPlatform("wayland"), "linux");
});

test("shortcut validation needs a non-Shift modifier and a key", () => {
  assert.equal(validChord(chordFromEvent(key("Shift", "ShiftLeft", { shiftKey: true }))), false);
  assert.equal(validChord(chordFromEvent(key("A", "KeyA", { shiftKey: true }))), false);
  assert.equal(validChord(chordFromEvent(key("a", "KeyA", { ctrlKey: true }))), true);
});

test("search covers every utility and planned setting", () => {
  const snapshot = fixture();
  const names = Object.fromEntries(snapshot.utilities.map((u) => [u.id, u.name])) as Parameters<typeof searchIndex>[0];
  const index = searchIndex(names);
  for (const utility of snapshot.utilities) {
    assert.ok(index.some((entry) => entry.route === utility.id && !entry.target), utility.id);
    assert.ok(plannedGroups[utility.id].length > 0, `${utility.id} has a consistent planned layout`);
  }
  assert.deepEqual(search(index, "color hist").map((entry) => entry.target), ["setting-color-picker-history"]);
  assert.deepEqual(search(index, "   "), []);
});

test("host chord conversion uses the host key names", async () => {
  const bridge = fixtureBridge({ tools: true });
  await assert.rejects(bridge.setShortcut("command-palette", { mode: "custom", chord: { modifiers: ["Meta"], key: "Space" } }));
  const saved = await bridge.setShortcut("color-picker", { mode: "custom", chord: { modifiers: ["Control", "Alt"], key: "K" } });
  assert.deepEqual(saved.settings.shortcuts["color-picker"], { mode: "custom", chord: { modifiers: ["Control", "Alt"], key: "K" } });
});
