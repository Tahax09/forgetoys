// SPDX-License-Identifier: MIT
// Only embedded in the opt-in measurement build. Drives the real dashboard in WKWebView.
(async () => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", (event) => violations.push(event.violatedDirective));
  function assert(condition, description) {
    if (!condition) throw new Error(description);
  }
  async function waitFor(check, description = "dashboard did not settle", attempts = 60) {
    for (let attempt = 0; attempt < attempts; attempt += 1) {
      if (check()) return;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw new Error(description);
  }
  async function rejected(call, error) {
    try {
      await call;
    } catch (received) {
      return error === undefined || (typeof error === "string" && received === error);
    }
    return false;
  }
  const navButton = (name) => [...document.querySelectorAll("nav button")].find((button) => button.textContent.trim() === name);
  const heading = (name) => document.activeElement?.tagName === "H1" && document.activeElement.textContent === name;
  const mainSwitch = () => document.querySelector("main button[role='switch']");

  const invoke = window.__TAURI_INTERNALS__.invoke;
  const snapshot = await invoke("dashboard_snapshot");
  assert(snapshot.utilities.length === 11, "eleven native utility records");
  const mac = snapshot.session === "mac-os";
  const expected = mac ? "macos" : "fluent";
  if (mac) {
    assert(snapshot.presentation.native_chrome, "native macOS chrome installed");
    const glass = (snapshot.presentation.os_major ?? 0) >= 26;
    assert(snapshot.presentation.material === (glass ? "liquid-glass" : "vibrancy"), "system material reported");
    assert(await rejected(invoke("shell_route", { route: "javascript:alert(1)" }), "invalid-input"), "unknown route rejected");
  } else {
    assert(snapshot.presentation.material === "opaque", "opaque without native chrome");
    assert(await rejected(invoke("shell_route", { route: "general" }), "unsupported"), "no native chrome on Linux");
  }
  assert(await rejected(invoke("set_utility_enabled", { id: "unknown", enabled: true }), "invalid-input"), "unknown utility rejected");
  assert(await rejected(invoke("set_appearance", { appearance: "dark", file: "fixture" }), "invalid-input"), "extra fields rejected");
  assert(await rejected(invoke("plugin:window|close", {})), "ungranted built-in command rejected");

  async function verifyQuickAccent() {
    navButton("Quick Accent").click();
    await waitFor(() => heading("Quick Accent") && mainSwitch(), "Quick Accent navigation");
    assert(mainSwitch().getAttribute("aria-checked") === "false", "Quick Accent starts disabled");
    assert(await fails(invoke("accent_open", { text: "é" }), "invalid-input"), "accent rejects renderer text");
    assert(await fails(invoke("accent_open", {}), "unavailable"), "disabled accent refuses activation");
    if (mac) {
      mainSwitch().click();
      await waitFor(() => mainSwitch().getAttribute("aria-checked") === "true", "Quick Accent enabled");
      assert(await fails(invoke("set_shortcut", {
        action: "quick-accent",
        setting: { mode: "custom", chord: { modifiers: ["Meta", "Shift"], key: "Space" } },
      }), { shortcut: "duplicate" }), "Quick Accent rejects another utility’s chord");
      await invoke("set_shortcut", {
        action: "quick-accent",
        setting: { mode: "custom", chord: { modifiers: ["Meta", "Shift"], key: "F11" } },
      });
      assert((await invoke("dashboard_snapshot")).shortcuts.find((s) => s.action === "quick-accent").state === "active",
        "Quick Accent chord registered");
      assert((await invoke("accent_group", { group: "french" })).settings.quick_accent === "french", "language persisted");
      await invoke("accent_open", {});
      await invoke("accent_close", {});
      await invoke("accent_open", {});
      mainSwitch().click();
      await waitFor(() => mainSwitch().getAttribute("aria-checked") === "false", "Quick Accent disabled");
      assert(await fails(invoke("accent_open", {}), "unavailable"), "disabled Quick Accent refuses to reopen");
      assert((await invoke("dashboard_snapshot")).shortcuts.find((s) => s.action === "quick-accent").state === "inactive",
        "Quick Accent unregisters on disable");
    }
  }

  await waitFor(() => navButton("Color Picker"), "navigation rendered");
  if (window.__lduSmokeAccentOnly) {
    assert(mac, "isolated Quick Accent smoke requires native macOS");
    await verifyQuickAccent();
    assert(violations.length === 0, "CSP held in the isolated Quick Accent smoke");
    await invoke("set_appearance", { appearance: "light" });
    return;
  }
  assert(document.documentElement.dataset.platform === expected, "platform presentation selected");
  if (mac) {
    await waitFor(() => document.documentElement.dataset.shell === "native", "page switched to native chrome");
    // Simulate the native sidebar and search field (host-validated messages).
    window.__lduShell.navigate("awake");
    await waitFor(() => document.querySelector("h1")?.textContent === "Awake", "native sidebar navigation");
    window.__lduShell.search("history");
    await waitFor(() => document.querySelector("h1")?.textContent.includes("history"), "native search results");
    assert(document.activeElement?.tagName !== "H1", "native search keeps focus in the search field");
  }
  document.querySelector(".skip").click();
  assert(document.activeElement === document.querySelector("main"), "skip action moves focus");
  navButton("Color Picker").click();
  await waitFor(() => heading("Color Picker"), "heading focus after navigation");
  const text = document.querySelector("main").textContent;
  assert(text.includes("Manual color entry") && text.includes("Available"), "manual fallback is visible");
  const sampling = { "mac-os": "Available", x11: "Unsupported", wayland: "Available" }[snapshot.session] ?? "Unsupported";
  assert(text.includes(sampling), "native sampling state is visible");
  assert(text.includes("Turn on Color Picker to use it"), "disabled tool explains how to use it");
  assert(text.includes("Color math ready"), "portable color math state is visible");

  mainSwitch().click();
  await waitFor(() => mainSwitch().getAttribute("aria-checked") === "true", "toggle reflects saved state");
  assert((await invoke("dashboard_snapshot")).settings.utilities["color-picker"], "toggle persisted through real IPC");

  // Stage 2 commands through real IPC: gated by the runtime, strict inputs, no paths accepted.
  async function fails(call, expected) {
    try {
      await call;
    } catch (received) {
      return JSON.stringify(received) === JSON.stringify(expected);
    }
    return false;
  }
  assert(await fails(invoke("text_transform", { transform: "uppercase", text: "x" }), "unavailable"), "disabled utility refuses work");
  await invoke("set_utility_enabled", { id: "text-transformations", enabled: true });
  assert((await invoke("text_transform", { transform: "uppercase", text: "straße" })).text === "STRASSE", "text transform via host");
  assert(await fails(invoke("text_transform", { transform: "json-pretty", text: "{" }), { text: "invalid-json" }), "invalid JSON reported");
  assert(await fails(invoke("text_transform", { transform: "uppercase", text: "x", path: "/etc" }), "invalid-input"), "extra field rejected");
  await invoke("set_utility_enabled", { id: "batch-rename", enabled: true });
  await invoke("set_utility_enabled", { id: "image-resizer", enabled: true });
  assert((await invoke("file_selection", { target: "batch-rename" })).count === 0, "empty selection");
  assert(await fails(invoke("file_selection", { target: "batch-rename", paths: ["/"] }), "invalid-input"), "paths never accepted");
  assert(await fails(invoke("rename_preview", { options: { search: "a", replace: "b", regex: false, case_sensitive: false, match_all: true, scope: "name", case: null, enumerate: false, include_files: true, include_folders: true } }), { rename: "empty-selection" }), "preview needs a selection");
  assert(await fails(invoke("rename_execute", { id: 999 }), "stale"), "unknown plan refused");
  assert((await invoke("rename_pending", {})) === null, "no interrupted rename");
  assert(await fails(invoke("resize_start", { options: { size_name: "S", width: 10, height: 10, unit: "pixels", fit: "fit", shrink_only: true, ignore_orientation: true, format: "same", jpeg_quality: 90, keep_color_profile: true, file_name: "%1 (%2)" } }), "invalid-input"), "resize needs a selection");
  assert(await fails(invoke("resize_cancel", { id: 5 }), "stale"), "unknown job refused");
  // With FORGETOYS_MEASURE_DROP_* set, the host simulates a drop once a page becomes the target;
  // the files are then renamed and resized for real through the same commands the UI uses.
  async function dropped(target) {
    await invoke("set_drop_target", { target });
    for (let attempt = 0; attempt < 30; attempt += 1) {
      const selection = await invoke("file_selection", { target });
      if (selection.count > 0) return selection;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    return null;
  }
  const renameSelection = await dropped("batch-rename");
  if (renameSelection) {
    const plan = await invoke("rename_preview", { options: { search: "photo", replace: "image", regex: false, case_sensitive: false, match_all: true, scope: "stem", case: "title", enumerate: false, include_files: true, include_folders: true } });
    assert(plan.executable && plan.renames === renameSelection.count, "dropped files previewed");
    const report = await invoke("rename_execute", { id: plan.plan });
    assert(report.outcome === "completed" && report.renamed === plan.renames, "real rename completed");
    assert(await fails(invoke("rename_execute", { id: plan.plan }), "stale"), "a plan executes once");
  }
  const resizeSelection = await dropped("image-resizer");
  if (resizeSelection) {
    const job = await invoke("resize_start", { options: { size_name: "Thumb", width: 8, height: 8, unit: "pixels", fit: "fit", shrink_only: true, ignore_orientation: true, format: "same", jpeg_quality: 90, keep_color_profile: true, file_name: "%1 (%2)" } });
    let status;
    for (let attempt = 0; attempt < 100; attempt += 1) {
      status = await invoke("resize_status", {});
      if (status && status.job === job && !status.running) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    assert(status && !status.running && status.results.some((r) => r.output), "real resize completed");
  }
  await invoke("set_drop_target", { target: null });
  for (const id of ["text-transformations", "batch-rename", "image-resizer"]) {
    await invoke("set_utility_enabled", { id, enabled: false });
  }

  // Stage 3 through real IPC.
  assert(await rejected(invoke("palette_query", { query: "a", seq: 1 })), "palette commands are not granted to the dashboard (ACL)");
  assert(await fails(invoke("awake_set", { request: { mode: "indefinite", keep_display: false } }), "unavailable"), "disabled Awake holds nothing");
  await invoke("set_utility_enabled", { id: "command-palette", enabled: true });
  let shortcuts = (await invoke("dashboard_snapshot")).shortcuts;
  const paletteShortcut = shortcuts.find((s) => s.action === "command-palette");
  if (mac) assert(paletteShortcut.state === "active", `palette shortcut registered: ${JSON.stringify(paletteShortcut)}`);
  assert(await fails(invoke("set_shortcut", { action: "command-palette", setting: { mode: "custom", chord: { modifiers: ["Meta"], key: "Space" } } }), { shortcut: "reserved" }), "reserved chord refused");
  await invoke("set_shortcut", { action: "command-palette", setting: { mode: "custom", chord: { modifiers: ["Control", "Alt", "Shift"], key: "F12" } } });
  shortcuts = (await invoke("dashboard_snapshot")).shortcuts;
  if (mac) assert(shortcuts.find((s) => s.action === "command-palette").state === "active", "custom shortcut registered");
  await invoke("palette_open", {});
  await invoke("set_shortcut", { action: "command-palette", setting: { mode: "default" } });
  await invoke("set_utility_enabled", { id: "command-palette", enabled: false });
  shortcuts = (await invoke("dashboard_snapshot")).shortcuts;
  assert(shortcuts.every((s) => s.state !== "active"), "disabling unregisters shortcuts");

  await invoke("set_utility_enabled", { id: "color-picker", enabled: true });
  const converted = await invoke("color_convert", { input: "oklch(0.62796 0.25768 29.234)" });
  assert(converted.hex === "#ff0000" && converted.formats.cmyk === "cmyk(0%, 100%, 100%, 0%)", "color engine through IPC");
  assert((await invoke("color_contrast", { foreground: "#767676", background: "#ffffff" })).aa_normal, "contrast through IPC");
  assert(await fails(invoke("color_copy", { input: "rm -rf /" }), { color: "unknown-syntax" }), "only colors can be copied");
  const available = (name) => snapshot.capabilities.some((c) => c.capability === name && c.state === "available");
  await invoke("color_history", { enabled: true, remove: null, clear: false });
  if (available("clipboard")) {
    await invoke("color_copy", { input: "#336699" });
    await invoke("color_copy", { input: "rgb(1, 2, 3)" });
    assert((await invoke("dashboard_snapshot")).settings.color_picker.history[0] === "#010203", "history remembers when on");
  } else {
    assert(await fails(invoke("color_copy", { input: "#336699" }), "unsupported"), "copy refused without a clipboard");
  }
  await invoke("color_history", { enabled: false, remove: null, clear: false });
  assert((await invoke("dashboard_snapshot")).settings.color_picker.history.length === 0, "turning history off clears it");

  // Awake stays on until the host exits, so the driver can see the assertion and its release.
  await invoke("set_utility_enabled", { id: "awake", enabled: true });
  if (available("idle-inhibit")) {
    const timed = await invoke("awake_set", { request: { mode: "timed", minutes: 5, keep_display: false } });
    assert(timed.active && timed.remaining_seconds === 300, "timed Awake");
    assert(await fails(invoke("awake_set", { request: { mode: "timed", minutes: 0, keep_display: false } }), { awake: "invalid-duration" }), "invalid duration refused");
    assert(!(await invoke("awake_status", {})).active, "a refused request leaves nothing held");
    await invoke("awake_set", { request: { mode: "indefinite", keep_display: true } });
  } else {
    // No sleep-inhibition interface: Awake fails closed and holds nothing.
    assert(await fails(invoke("awake_set", { request: { mode: "indefinite", keep_display: true } }), "unavailable"), "Awake fails closed");
  }
  assert(await fails(invoke("file_selection", { target: "image-resizer" }), "unavailable"), "disabling stops the utility");

  document.querySelector("button[aria-label='Edit shortcut']").click();
  await waitFor(() => document.querySelector("[role='dialog']"), "shortcut dialog opened");
  const dialog = document.querySelector("[role='dialog']");
  assert([...dialog.querySelectorAll("button")].find((b) => b.textContent === "Save").disabled, "save disabled without capability");
  dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await waitFor(() => !document.querySelector("[role='dialog']"), "dialog closed on Escape");

  navButton("Quick Preview").click();
  await waitFor(() => heading("Quick Preview") && mainSwitch(), "Quick Preview navigation");
  mainSwitch().click();
  await waitFor(() => {
    const canvas = document.querySelector("canvas.preview-raster");
    const pixel = canvas?.getContext("2d")?.getImageData(0, 0, 1, 1).data;
    return canvas?.width === 16 && canvas.height === 16 && pixel?.[0] === 128
      && pixel[1] === 64 && pixel[2] === 32 && pixel[3] === 255;
  }, "Quick Preview draws its selected PNG through raw IPC");
  document.querySelector("canvas").closest("main").querySelector("button[role=switch]").click();
  await waitFor(() => !document.querySelector("canvas.preview-raster"), "Quick Preview releases its raster on disable");

  navButton("Text Extractor").click();
  await waitFor(() => heading("Text Extractor") && mainSwitch(), "Text Extractor navigation");
  if (mac) {
    assert(mainSwitch().getAttribute("aria-checked") === "false", "OCR starts disabled");
    mainSwitch().click();
    const button = (name) => [...document.querySelectorAll("main button")].find((entry) => entry.textContent === name);
    await waitFor(() => button("Recognize text") && !button("Recognize text").disabled, "OCR has a selected PNG");
    assert(await fails(invoke("ocr_start", { source: "image", language: "english", path: "/tmp/invalid.png" }), "invalid-input"), "OCR refuses caller paths");
    button("Recognize text").click();
    const result = () => document.querySelector(".ocr-result textarea");
    await waitFor(() => result()?.value.startsWith("Local text recognition works offline."), "Vision result reaches the editable field");
    await invoke("ocr_copy", { text: "Edited OCR — مرحبا" });
    mainSwitch().click();
    await waitFor(() => !result(), "OCR editor released on disable");
    assert(await fails(invoke("ocr_status", {}), "unavailable"), "OCR IPC disabled off route");
  } else {
    assert(mainSwitch().disabled && document.querySelector("main").textContent.includes("Offline OCR is unavailable"), "Linux OCR capability remains unavailable");
  }

  navButton("File Locksmith").click();
  await waitFor(() => heading("File Locksmith") && mainSwitch(), "File Locksmith navigation");
  assert(mainSwitch().getAttribute("aria-checked") === "false", "File Locksmith starts disabled");
  mainSwitch().click();
  const scan = () => [...document.querySelectorAll("main button")].find((entry) => entry.textContent === "Scan selection");
  await waitFor(() => scan() && !scan().disabled, "File Locksmith receives its selected fixture");
  assert(await fails(invoke("locksmith_start", { pid: 1 }), "invalid-input"), "File Locksmith rejects PID requests");
  scan().click();
  const references = () => document.querySelector('table[aria-label="Observed file references"]');
  await waitFor(() => [...(references()?.querySelectorAll("tr") ?? [])].some((row) => {
    const cols = [...row.querySelectorAll("td")].map((cell) => cell.textContent);
    return cols[0] === "held.txt" && cols[3] === "Open handle" && cols[4] === "2";
  }), "native scan finds two handles for the fixture", 100);
  mainSwitch().click();
  await waitFor(() => !references(), "File Locksmith releases results on disable");
  assert(await fails(invoke("locksmith_status", {}), "unavailable"), "File Locksmith refuses disabled IPC");

  navButton("Screen Ruler").click();
  await waitFor(() => heading("Screen Ruler") && mainSwitch(), "Screen Ruler navigation");
  assert(mainSwitch().getAttribute("aria-checked") === "false", "Screen Ruler starts disabled");
  assert(await fails(invoke("ruler_start", { mode: "horizontal", x: 12 }), "invalid-input"), "ruler rejects caller coordinates");
  if (mac) {
    mainSwitch().click();
    const measure = () => [...document.querySelectorAll("main button")].find((entry) => entry.textContent === "Start measurement");
    await waitFor(() => measure() && !measure().disabled, "ruler controls ready");
    assert(await fails(invoke("ruler_copy", {}), "unavailable"), "nothing can be copied before a result");
    for (let cycle = 0; cycle < 2; cycle += 1) {
      measure().click();
      let status;
      for (let attempt = 0; attempt < 40; attempt += 1) {
        status = await invoke("ruler_status", {});
        if (status?.kind === "active") break;
        await new Promise((resolve) => setTimeout(resolve, 50));
      }
      assert(status?.kind === "active", "native AppKit ruler is active");
      if (cycle === 0) {
        await invoke("ruler_cancel", {});
        assert((await invoke("ruler_status", {})) === null, "cancel clears active overlay");
        await waitFor(() => !measure()?.disabled, "ruler ready to reopen");
      }
    }
    mainSwitch().click();
    await waitFor(() => !measure(), "ruler controls removed on disable");
    assert(await fails(invoke("ruler_status", {}), "unavailable"), "ruler IPC unavailable after disable");
  } else {
    assert(mainSwitch().disabled && await fails(invoke("ruler_scope", { active: true }), "unavailable"),
      "unsupported Linux session refuses activation");
  }

  await verifyQuickAccent();

  navButton("General").click();
  await waitFor(() => document.querySelector("img.about-mark")?.naturalWidth > 0, "bundled ForgeToys image loaded under CSP");
  assert(document.querySelector("main").textContent.includes("ForgeToys"), "branded About card");

  await waitFor(() => heading("General"), "general heading focus");
  document.querySelector("main .select-button").click();
  await waitFor(() => document.querySelector("[role='listbox']"), "theme list opened");
  [...document.querySelectorAll("[role='option']")].find((option) => option.textContent === "Dark").click();
  await waitFor(() => document.documentElement.dataset.appearance === "dark", "dark theme applied");
  if (snapshot.session === "mac-os") {
    mainSwitch().click();
    await waitFor(() => mainSwitch().getAttribute("aria-checked") === "true", "menu bar on");
    assert((await invoke("dashboard_snapshot")).menu_bar_active, "macOS menu bar item created");
    mainSwitch().click();
    await waitFor(() => mainSwitch().getAttribute("aria-checked") === "false", "menu bar off");
    assert(!(await invoke("dashboard_snapshot")).menu_bar_active, "macOS menu bar item removed");
  } else {
    assert(!mainSwitch() && document.querySelector("main").textContent.includes("Menu bar item"), "menu bar shown as unavailable");
  }
  assert(violations.length === 0, `CSP violations: ${violations.join(",")}`);

  // This allowed change leaves a durable success marker in the disposable settings store.
  await invoke("set_appearance", { appearance: "light" });
})().catch((error) => {
  // Deliberately leave the success marker absent on any failure.
  console.error(error);
});
