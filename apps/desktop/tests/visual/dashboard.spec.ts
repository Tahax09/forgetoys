// SPDX-License-Identifier: MIT
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { type Page, expect, test } from "@playwright/test";

const axeSource = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const routes = ["dashboard", "general", "diagnostics", "command-palette", "batch-rename", "image-resizer", "text-transformations", "awake", "color-picker"];
const schemes = ["light", "dark"] as const;
// Presentation follows the reported session: macOS uses Apple HIG, Linux uses Fluent 2.
const presentations = [["macos", "session=mac-os"], ["fluent", "session=wayland"]] as const;

async function open(page: Page, query: string) {
  await page.goto(`/tests/browser.html?${query}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.evaluate(() => document.fonts.ready);
}

async function axe(page: Page) {
  await page.addScriptTag({ content: axeSource });
  const result = await page.evaluate(() =>
    (window as unknown as { axe: { run: (c: unknown, o: unknown) => Promise<{ violations: { id: string; nodes: unknown[] }[] }> } })
      .axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } }));
  return result.violations.map((v) => `${v.id} (${v.nodes.length})`);
}

// WebKit follows the macOS keyboard-navigation preference: plain Tab skips buttons unless
// Keyboard Navigation is enabled, and Option+Tab reaches every control.
function tabKey(browserName: string) {
  return browserName === "webkit" ? "Alt+Tab" : "Tab";
}

async function noHorizontalOverflow(page: Page) {
  const overflow = await page.evaluate(() => [...document.querySelectorAll("main, .titlebar")].some((el) => el.scrollWidth > el.clientWidth + 1));
  expect(overflow).toBe(false);
}

test("records the rendering environment and verifies the macOS Chromium screenshot gutter", async ({ page, browser, browserName }, testInfo) => {
  await open(page, "session=mac-os&route=dashboard");
  const content = page.locator("main.content");
  const rendering = await content.evaluate((element) => ({
    viewport: { width: innerWidth, height: innerHeight },
    devicePixelRatio,
    locale: navigator.language,
    dark: matchMedia("(prefers-color-scheme: dark)").matches,
    forcedColors: matchMedia("(forced-colors: active)").matches,
    reducedTransparency: matchMedia("(prefers-reduced-transparency: reduce)").matches,
    fontFamily: getComputedStyle(element).fontFamily,
    scrollbarGutter: element.offsetWidth - element.clientWidth,
  }));
  const normalizeGutter = process.platform === "darwin" && browserName === "chromium";
  let screenshotGutter: number | undefined;
  if (normalizeGutter) {
    const css = readFileSync(new URL("./chromium-macos-screenshot.css", import.meta.url), "utf8");
    await page.addStyleTag({ content: css });
    screenshotGutter = await content.evaluate((element) => element.offsetWidth - element.clientWidth);
  }
  const environment = { browserName, browserVersion: browser.version(), ...rendering, screenshotGutter };
  writeFileSync(testInfo.outputPath("rendering-environment.json"), JSON.stringify(environment, null, 2));
  if (normalizeGutter) expect(screenshotGutter).toBe(0);
});

for (const [presentation, session] of presentations) for (const scheme of schemes) {
  test.describe(`${presentation} ${scheme}`, () => {
    test.use({ colorScheme: scheme });
    for (const route of routes) {
      test(`${route} matches baseline and passes axe`, async ({ page }) => {
        await open(page, `${session}&route=${route}${route === "diagnostics" ? "&states" : ""}`);
        // The page scrolls inside <main>; grow the viewport so the baseline covers every card.
        const height = await page.evaluate(() => (document.querySelector("main")?.scrollHeight ?? 752) + 48);
        await page.setViewportSize({ width: 1280, height: Math.max(800, height) });
        await expect(page.locator("html")).toHaveAttribute("data-platform", presentation);
        await expect(page).toHaveScreenshot(`${presentation}-${route}-${scheme}.png`);
        expect(await axe(page)).toEqual([]);
      });
    }
  });
}

// Stage 2 tools with sample selections (fixture bridge; real filesystem work is covered by Rust tests).
const toolRoutes = ["batch-rename", "image-resizer", "text-transformations", "command-palette", "awake", "color-picker"] as const;
for (const [presentation, session] of presentations) {
  for (const scheme of schemes) {
    test.describe(`${presentation} tools ${scheme}`, () => {
      test.use({ colorScheme: scheme });
      for (const route of toolRoutes) {
        test(`${route} tool matches baseline and passes axe`, async ({ page }) => {
          await open(page, `${session}&tools&route=${route}`);
          if (route === "batch-rename") {
            await page.getByLabel("Search for").fill("IMG");
            await page.getByLabel("Replace with").fill("Photo");
            await expect(page.getByRole("button", { name: "Rename 2 items" })).toBeEnabled();
          }
          if (route === "text-transformations") {
            await page.getByLabel("Text", { exact: true }).fill("the lord of the rings");
            await page.getByRole("button", { name: "Transform", exact: true }).click();
            await expect(page.getByLabel("Result")).toHaveValue("The Lord Of The Rings");
          }
          if (route === "color-picker") {
            await expect(page.getByText("oklch(0.58547 0.20387 277.117)")).toBeVisible();
            await expect(page.getByText("4.47 : 1")).toBeVisible();
          }
          if (route === "awake") {
            await expect(page.getByText("The computer sleeps normally.")).toBeVisible();
          }
          if (route === "image-resizer") {
            await page.getByRole("button", { name: "Resize 2 pictures" }).click();
            await expect(page.getByText("1 resized · 1 failed")).toBeVisible();
          }
          const height = await page.evaluate(() => (document.querySelector("main")?.scrollHeight ?? 752) + 48);
          await page.setViewportSize({ width: 1280, height: Math.max(800, height) });
          await expect(page).toHaveScreenshot(`${presentation}-tool-${route}-${scheme}.png`);
          expect(await axe(page)).toEqual([]);
        });
      }
    });
  }
}

test("batch rename blocks collisions and reports invalid patterns", async ({ page }) => {
  await open(page, "session=wayland&tools&route=batch-rename");
  await page.getByLabel("Search for").fill("IMG");
  await page.getByLabel("Replace with").fill("same");
  await expect(page.getByText("Renaming is blocked")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Rename/ })).toBeDisabled();
  await expect(page.getByRole("cell", { name: "Same name as another item" }).first()).toBeVisible();
  await page.getByRole("switch", { name: "Use regular expressions" }).click();
  await page.getByLabel("Search for").fill("(");
  await expect(page.getByRole("alert")).toContainText("The regular expression is not valid.");
  // Without a FileChooser portal Linux offers drops only; macOS adds the native file panel.
  await expect(page.getByRole("button", { name: "Choose…" })).toHaveCount(0);
});

test("batch rename runs and reports the outcome", async ({ page }) => {
  await open(page, "session=mac-os&tools&route=batch-rename");
  await expect(page.getByRole("button", { name: "Choose…" })).toBeVisible();
  await page.getByLabel("Search for").fill("IMG");
  await page.getByRole("button", { name: "Rename 2 items" }).click();
  await expect(page.getByText("2 items were renamed.")).toBeVisible();
});

test("text transformations report invalid JSON without touching the clipboard", async ({ page }) => {
  await open(page, "session=wayland&tools&route=text-transformations");
  await page.evaluate(() => { Object.defineProperty(navigator, "clipboard", { get() { throw new Error("clipboard touched"); } }); });
  await page.getByLabel("Text", { exact: true }).fill("not json");
  // Pick "Format JSON" through the combo box by keyboard.
  const combo = page.locator(".select-button").first();
  await combo.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name: "Format JSON" }).click();
  await page.getByRole("button", { name: "Transform", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("This is not valid JSON.");
});

test("disabled tools show how to turn them on and run nothing", async ({ page }) => {
  await open(page, "session=mac-os&route=batch-rename");
  await expect(page.getByText("Turn on Batch Rename to use it")).toBeVisible();
  await expect(page.getByLabel("Search for")).toHaveCount(0);
});

for (const [presentation, session] of presentations) {
  for (const scheme of schemes) {
    test(`${presentation} palette window ${scheme} matches baseline and passes axe`, async ({ page }) => {
      test.info().annotations.push({ type: "scheme", description: scheme });
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize({ width: 640, height: 420 });
      await page.goto(`/tests/browser.html?${session}&palette`);
      await expect(page.getByRole("combobox", { name: "Search" })).toBeFocused();
      await expect(page.getByRole("option")).toHaveCount(2);
      await page.keyboard.type("s");
      await expect(page.getByRole("option", { name: /Safari/ })).toBeVisible();
      await expect(page).toHaveScreenshot(`${presentation}-palette-${scheme}.png`);
      expect(await axe(page)).toEqual([]);
    });
  }
}

test("palette is keyboard-first: arrows, Return, Escape and calculator", async ({ page }) => {
  await page.goto("/tests/browser.html?session=mac-os&palette");
  const box = page.getByRole("combobox", { name: "Search" });
  await expect(page.getByRole("option").first()).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("option").nth(1)).toHaveAttribute("aria-selected", "true");
  await expect(box).toHaveAttribute("aria-activedescendant", await page.getByRole("option").nth(1).getAttribute("id") ?? "");
  await page.keyboard.press("Enter");
  await box.fill("2+2*3");
  await expect(page.getByRole("option", { name: /^8/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("status")).toHaveText("Copied 8");
  await page.keyboard.press("Escape");
  expect(await page.evaluate(() => (globalThis as unknown as { __fixturePaletteRuns: string[] }).__fixturePaletteRuns)).toEqual(["awake:60", "calc", "hide"]);
  await expect(box).toBeFocused();
});

test("shortcut editor saves, reports reserved chords and restores focus", async ({ page }) => {
  await open(page, "session=mac-os&tools&route=command-palette");
  await expect(page.getByText("Works in every app while this utility is on.")).toBeVisible();
  const edit = page.getByRole("button", { name: "Edit shortcut" });
  await edit.click();
  const dialog = page.getByRole("dialog");
  await dialog.locator(".key-preview").press("Meta+Space");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByRole("alert")).toContainText("The system or most apps already use this shortcut.");
  await dialog.locator(".key-preview").press("Control+Alt+K");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole("img", { name: "Control + Option + K" })).toBeVisible();
  await page.getByRole("button", { name: "Turn off" }).click();
  await expect(page.getByText("Turned off.", { exact: true })).toBeVisible();
});

test("Linux with the FileChooser portal offers Choose", async ({ page }) => {
  await open(page, "session=wayland&tools&portal&route=batch-rename");
  await expect(page.getByRole("button", { name: "Choose…" })).toBeVisible();
});

test("Wayland with the GlobalShortcuts portal waits for the desktop to confirm", async ({ page }) => {
  await open(page, "session=wayland&tools&portal&route=command-palette");
  await expect(page.getByText("Waiting for the desktop to confirm this shortcut.")).toBeVisible();
  expect(await axe(page)).toEqual([]);
});

test("Wayland reports global shortcuts as unsupported and keeps the dashboard entry", async ({ page }) => {
  await open(page, "session=wayland&tools&route=command-palette");
  await expect(page.getByText("Wayland needs the GlobalShortcuts portal").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Open Command Palette" })).toBeEnabled();
});

test("color picker validates input, copies explicitly and keeps history opt-in", async ({ page }) => {
  await open(page, "session=mac-os&tools&route=color-picker");
  await page.getByRole("textbox", { name: "Color", exact: true }).fill("not a color");
  await expect(page.getByRole("alert")).toContainText("Use HEX, rgb(), hsl(), hsv(), cmyk() or oklch().");
  await page.getByRole("textbox", { name: "Color", exact: true }).fill("#336699");
  await expect(page.getByText("rgb(51, 102, 153)")).toBeVisible();
  await page.getByRole("button", { name: "Copy RGB" }).click();
  await expect(page.getByRole("switch", { name: "Remember picked and copied colors" })).toHaveAttribute("aria-checked", "false");
  await page.getByRole("switch", { name: "Remember picked and copied colors" }).click();
  await expect(page.getByRole("button", { name: "Use #14b8a6" })).toBeVisible();
  await page.getByRole("button", { name: "Clear" }).click();
  await expect(page.getByRole("button", { name: "Use #14b8a6" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Pick from screen" })).toBeVisible();
});

test("awake turns off and reports status", async ({ page }) => {
  await open(page, "session=wayland&tools&route=awake");
  await page.getByRole("button", { name: "Duration" }).click().catch(() => undefined);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Keep awake" }).click();
  await expect(page.getByText("Keeping the computer awake")).toBeVisible();
  await expect(page.getByText(/^(1 h 0 min|59 min \d+ s) left\.$/)).toBeVisible();
  await page.getByRole("button", { name: "Turn off" }).click();
  await expect(page.getByText("The computer sleeps normally.")).toBeVisible();
});

// macOS native chrome: AppKit draws sidebar/toolbar/search; the page renders content only.
// Native pixels are verified separately by scripts/verify-macos-webview.py captures.
for (const scheme of schemes) {
  test.describe(`macos native-chrome content ${scheme}`, () => {
    test.use({ colorScheme: scheme });
    for (const route of ["dashboard", "general", "color-picker"]) {
      test(`${route} content-only matches baseline and passes axe`, async ({ page }) => {
        await open(page, `session=mac-os&native&route=${route}`);
        await expect(page.locator("html")).toHaveAttribute("data-shell", "native");
        await expect(page.locator(".titlebar")).toBeHidden();
        await expect(page.locator("nav")).toBeHidden();
        const height = await page.evaluate(() => document.documentElement.scrollHeight);
        await page.setViewportSize({ width: 1060, height: Math.max(720, height) });
        await expect(page).toHaveScreenshot(`macos-native-${route}-${scheme}.png`);
        expect(await axe(page)).toEqual([]);
      });
    }
  });
}

test("native chrome messages navigate without stealing focus and sync the sidebar", async ({ page }) => {
  await open(page, "session=mac-os&native&route=dashboard");
  await page.evaluate(() => (window as unknown as { __lduShell: { navigate(r: string): void } }).__lduShell.navigate("awake"));
  await expect(page.locator("h1")).toHaveText("Awake");
  await page.evaluate(() => (window as unknown as { __lduShell: { search(q: string): void } }).__lduShell.search("history"));
  await expect(page.locator("h1")).toHaveText("Results for “history”");
  await expect(page.locator("h1")).not.toBeFocused();
  const routes = await page.evaluate(() => (globalThis as unknown as { __fixtureShellRoutes: string[] }).__fixtureShellRoutes);
  expect(routes).toEqual(["dashboard", "awake", "search"]);
});

test.describe("window sizes and scaling", () => {
  for (const [presentation, session] of presentations) {
    for (const [name, width, height] of [["compact", 900, 700], ["minimal", 560, 760], ["minimum-window", 420, 460]] as const) {
      test(`${presentation} ${name} layout has no horizontal overflow`, async ({ page }) => {
        await page.setViewportSize({ width, height });
        await open(page, `${session}&route=color-picker`);
        await noHorizontalOverflow(page);
        await expect(page).toHaveScreenshot(`${presentation}-color-picker-${name}.png`);
      });
    }

    test(`${presentation} HiDPI rendering at 2x`, async ({ browser }) => {
      const context = await browser.newContext({ deviceScaleFactor: 2, viewport: { width: 1100, height: 720 } });
      const page = await context.newPage();
      await open(page, `${session}&route=general`);
      await expect(page).toHaveScreenshot(`${presentation}-general-2x.png`);
      await context.close();
    });

    test(`${presentation} shortcut sheet and theme menu`, async ({ page, browserName }) => {
      await open(page, `${session}&route=general&tools`);
      await page.getByRole("button", { name: /App theme/ }).click();
      await expect(page.getByRole("listbox")).toBeVisible();
      await expect(page).toHaveScreenshot(`${presentation}-theme-menu.png`);
      expect(await axe(page)).toEqual([]);
      await page.keyboard.press("Escape");
      await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: "Color Picker" }).click();
      await page.getByRole("button", { name: "Edit shortcut" }).click();
      await page.keyboard.press("Control+Alt+K");
      if (presentation === "macos" && browserName === "chromium") {
        const cdp = await page.context().newCDPSession(page);
        const setTransparency = (value: "reduce" | "no-preference") => cdp.send("Emulation.setEmulatedMedia", {
          features: [
            { name: "prefers-color-scheme", value: "light" },
            { name: "prefers-reduced-transparency", value },
          ],
        });
        const scrim = page.locator(".dialog-smoke");
        await setTransparency("reduce");
        await expect(scrim).toHaveCSS("background-color", "rgba(0, 0, 0, 0.45)");
        // Capture the existing light baseline using its default transparency preference.
        await setTransparency("no-preference");
        await expect(scrim).toHaveCSS("background-color", "rgba(0, 0, 0, 0.14)");
      }
      await expect(page).toHaveScreenshot(`${presentation}-shortcut-dialog.png`);
      expect(await axe(page)).toEqual([]);
      const labels = await page.getByRole("dialog").locator(".dialog-footer button").allTextContents();
      expect(labels).toEqual(presentation === "macos" ? ["Reset", "Cancel", "Save"] : ["Save", "Reset", "Cancel"]);
    });
  }

  test("200% text zoom reflows without horizontal scrolling", async ({ page }) => {
    await page.setViewportSize({ width: 640, height: 800 });
    await open(page, "route=general");
    await page.evaluate(() => { document.documentElement.style.fontSize = "200%"; document.body.style.zoom = "2"; });
    await noHorizontalOverflow(page);
  });
});

test.describe("interaction states", () => {
  test("search suggests settings and navigates by keyboard", async ({ page }) => {
    await open(page, "route=dashboard&tools");
    await page.keyboard.press("Meta+f");
    const search = page.getByRole("combobox", { name: "Search utilities and settings" });
    await expect(search).toBeFocused();
    await search.pressSequentially("history");
    await expect(page.getByRole("listbox", { name: "Search suggestions" })).toBeVisible();
    await expect(page).toHaveScreenshot("macos-search-suggestions.png");
    expect(await axe(page)).toEqual([]);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expect(page.locator("h1")).toHaveText("Color Picker");
    await expect(page.locator("#setting-color-picker-history")).toBeFocused();
  });

  test("search submit shows all results", async ({ page }) => {
    await open(page, "route=dashboard");
    const search = page.getByRole("combobox", { name: "Search utilities and settings" });
    await search.fill("shortcut");
    await search.press("Enter");
    await expect(page.locator("h1")).toHaveText("Results for “shortcut”");
    await expect(page.locator("h1")).toBeFocused();
    expect(await page.locator("main .card").count()).toBeGreaterThanOrEqual(2);
  });

  test("theme combo box works by keyboard", async ({ page }) => {
    await open(page, "route=general");
    const combo = page.getByRole("button", { name: /App theme/ });
    await combo.focus();
    await page.keyboard.press("ArrowDown");
    await expect(page.getByRole("listbox")).toBeVisible();
    await expect(page).toHaveScreenshot("macos-theme-dropdown-open.png");
    expect(await axe(page)).toEqual([]);
    await page.keyboard.press("End");
    await page.keyboard.press("Enter");
    await expect(page.locator("html")).toHaveAttribute("data-appearance", "dark");
    await expect(combo).toBeFocused();
    await expect(combo).toContainText("Dark");
  });

  test("sort menu reorders utilities", async ({ page }) => {
    await open(page, "route=dashboard");
    await page.getByRole("switch", { name: "Enable Text Transformations" }).click();
    await page.getByRole("button", { name: "Sort utilities" }).click();
    await expect(page.getByRole("menu")).toBeVisible();
    await page.getByRole("menuitemradio", { name: "By status" }).click();
    await expect(page.locator(".module-row").first()).toContainText("Text Transformations");
  });

  test("shortcut editor dialog traps focus and restores it", async ({ page, browserName }) => {
    // Wayland: global shortcuts are unsupported, so Save stays disabled with a reason.
    await open(page, "route=color-picker&tools&session=wayland");
    const edit = page.getByRole("button", { name: "Edit shortcut" });
    await edit.click();
    const dialog = page.getByRole("dialog", { name: "Pick a color" });
    await expect(dialog).toBeVisible();
    await page.keyboard.press("Control+Alt+K");
    await expect(dialog.locator("kbd")).toHaveText(["Ctrl", "Alt", "K"]);
    await expect(dialog.getByRole("button", { name: "Save" })).toBeDisabled();
    await expect(dialog).toContainText("Shortcuts are unavailable");
    await expect(page).toHaveScreenshot("macos-shortcut-dialog-focus.png");
    expect(await axe(page)).toEqual([]);
    for (let i = 0; i < 4; i += 1) await page.keyboard.press(tabKey(browserName));
    expect(await dialog.evaluate((el) => el.contains(document.activeElement))).toBe(true);
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(edit).toBeFocused();
  });

  test("Linux sessions use text modifier labels", async ({ page }) => {
    await open(page, "route=command-palette&session=wayland&tools");
    await page.getByRole("button", { name: "Edit shortcut" }).click();
    await page.keyboard.press("Control+Shift+P");
    await expect(page.getByRole("dialog").locator("kbd")).toHaveText(["Ctrl", "Shift", "P"]);
  });

  test("tooltip appears on keyboard focus", async ({ page, browserName }) => {
    await open(page, "route=dashboard");
    await page.getByRole("button", { name: "Sort utilities" }).focus();
    await page.keyboard.press(browserName === "webkit" ? "Alt+Shift+Tab" : "Shift+Tab");
    await page.keyboard.press(tabKey(browserName));
    await expect(page.getByRole("tooltip")).toHaveText("Sort utilities");
  });

  test("navigation moves focus to the page heading and skip link reaches main", async ({ page, browserName }) => {
    await open(page, "route=dashboard");
    await page.keyboard.press(tabKey(browserName));
    await expect(page.getByRole("button", { name: "Skip to main content" })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.locator("main")).toBeFocused();
    await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: "Awake" }).click();
    await expect(page.locator("h1")).toBeFocused();
    await expect(page.locator("h1")).toHaveText("Awake");
  });

  test("Linux search uses Ctrl+F", async ({ page }) => {
    await open(page, "session=x11&route=dashboard");
    await page.keyboard.press("Control+f");
    await expect(page.getByRole("combobox", { name: "Search utilities and settings" })).toBeFocused();
  });

  test("macOS sidebar collapses into an overlay on narrow windows", async ({ page }) => {
    await page.setViewportSize({ width: 700, height: 700 });
    await open(page, "session=mac-os&route=dashboard");
    await expect(page.locator("nav")).toHaveAttribute("data-mode", "hidden");
    await page.getByRole("button", { name: "Navigation" }).click();
    await expect(page.locator("nav")).toHaveAttribute("data-mode", "overlay");
    await expect(page).toHaveScreenshot("macos-nav-overlay.png");
  });

  test("Fluent compact pane exposes names and overlay closes on Escape", async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 700 });
    await open(page, "session=wayland&route=dashboard");
    await expect(page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: "Color Picker" })).toBeVisible();
    await page.getByRole("button", { name: "Navigation" }).click();
    await expect(page.locator("nav")).toHaveAttribute("data-mode", "overlay");
    await expect(page).toHaveScreenshot("fluent-nav-overlay.png");
    await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: "General" }).focus();
    await page.keyboard.press("Escape");
    await expect(page.locator("nav")).toHaveAttribute("data-mode", "compact");
  });

  test("write failure shows an alert and keeps the previous state", async ({ page }) => {
    await open(page, "route=awake&failing");
    const toggle = page.getByRole("switch", { name: "Enable Awake" });
    await toggle.click();
    await expect(page.getByRole("alert")).toContainText("could not be saved");
    await expect(toggle).toHaveAttribute("aria-checked", "false");
  });

  test("read-only storage disables preferences", async ({ page }) => {
    await open(page, "route=general&readonly");
    await expect(page.getByText("Settings are read-only")).toBeVisible();
    await expect(page.getByRole("button", { name: /App theme/ })).toBeDisabled();
    await expect(page).toHaveScreenshot("macos-general-read-only.png");
  });
});
