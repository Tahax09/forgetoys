// Only embedded in the opt-in measurement build.
(async () => {
  function assert(condition, description) {
    if (!condition) throw new Error(description);
  }
  async function waitFor(check) {
    for (let attempt = 0; attempt < 40; attempt += 1) {
      if (check()) return;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw new Error("dashboard did not settle");
  }
  async function rejected(call, error) {
    try {
      await call;
    } catch (received) {
      return error === undefined || (typeof error === "string" && received === error);
    }
    return false;
  }

  const invoke = window.__TAURI_INTERNALS__.invoke;
  const snapshot = await invoke("dashboard_snapshot");
  assert(snapshot.utilities.length === 6, "six native utility records");
  assert(await rejected(invoke("set_utility_enabled", { id: "unknown", enabled: true }), "invalid-input"), "unknown utility rejected");
  assert(await rejected(invoke("set_appearance", { appearance: "dark", file: "fixture" }), "invalid-input"), "extra fields rejected");
  assert(await rejected(invoke("plugin:window|close", {})), "ungranted built-in command rejected");

  const nav = () => [...document.querySelectorAll("nav button")];
  await waitFor(() => nav().some((button) => button.textContent.endsWith("Color Picker")));
  document.querySelector(".skip").click();
  assert(document.activeElement === document.querySelector("main"), "skip action moves focus");
  nav().find((button) => button.textContent.endsWith("Color Picker")).click();
  await waitFor(() => document.activeElement?.textContent === "Color Picker");
  assert(document.querySelector("main").textContent.includes("Manual color entry"), "manual fallback is visible");
  assert(document.querySelector("main").textContent.includes("Permission required"), "sampling permission is visible");

  document.querySelector("main input[role='switch']").click();
  await waitFor(() => document.querySelector("main input[role='switch']").getAttribute("aria-checked") === "true");
  assert((await invoke("dashboard_snapshot")).settings.utilities["color-picker"], "toggle persisted through real IPC");

  nav().find((button) => button.textContent.endsWith("General settings")).click();
  await waitFor(() => document.activeElement?.textContent === "General settings");
  document.querySelector('input[value="dark"]').click();
  await waitFor(() => document.documentElement.dataset.appearance === "dark");
  document.querySelector("main input[role='switch']").click();
  await waitFor(() => document.querySelector("main input[role='switch']").getAttribute("aria-checked") === "true");
  assert((await invoke("dashboard_snapshot")).menu_bar_active, "macOS menu bar item created");
  document.querySelector("main input[role='switch']").click();
  await waitFor(() => document.querySelector("main input[role='switch']").getAttribute("aria-checked") === "false");
  assert(!(await invoke("dashboard_snapshot")).menu_bar_active, "macOS menu bar item removed");

  // This allowed change leaves a durable success marker in the disposable settings store.
  await invoke("set_utility_enabled", { id: "awake", enabled: true });
})().catch((error) => {
  // Deliberately leave the success marker absent on any failure.
  console.error(error);
});
