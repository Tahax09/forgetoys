// SPDX-License-Identifier: MIT
// Only embedded in the opt-in measurement build. Drives the real dashboard in WKWebView.
(async () => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", (event) => violations.push(event.violatedDirective));
  function assert(condition, description) {
    if (!condition) throw new Error(description);
  }
  async function waitFor(check, description = "dashboard did not settle") {
    for (let attempt = 0; attempt < 60; attempt += 1) {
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
  assert(snapshot.utilities.length === 6, "six native utility records");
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

  await waitFor(() => navButton("Color Picker"), "navigation rendered");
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
  const sampling = { "mac-os": "Permission required", x11: "Temporarily unavailable", wayland: "Temporarily unavailable" }[snapshot.session] ?? "Unsupported";
  assert(text.includes(sampling), "native sampling state is visible");
  assert(text.includes("Not implemented yet"), "unimplemented state is visible");

  mainSwitch().click();
  await waitFor(() => mainSwitch().getAttribute("aria-checked") === "true", "toggle reflects saved state");
  assert((await invoke("dashboard_snapshot")).settings.utilities["color-picker"], "toggle persisted through real IPC");

  document.querySelector("button[aria-label='Edit shortcut']").click();
  await waitFor(() => document.querySelector("[role='dialog']"), "shortcut dialog opened");
  const dialog = document.querySelector("[role='dialog']");
  assert([...dialog.querySelectorAll("button")].find((b) => b.textContent === "Save").disabled, "save disabled without capability");
  dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await waitFor(() => !document.querySelector("[role='dialog']"), "dialog closed on Escape");

  navButton("General").click();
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
  await invoke("set_utility_enabled", { id: "awake", enabled: true });
})().catch((error) => {
  // Deliberately leave the success marker absent on any failure.
  console.error(error);
});
