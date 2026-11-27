// SPDX-License-Identifier: MIT
import { fileURLToPath } from "node:url";
import { defineConfig, devices } from "@playwright/test";

// Dedicated port, away from Vite's dev (5173) and preview (4173) defaults.
const port = 4317;
const screenshot = { maxDiffPixelRatio: 0.002, animations: "disabled", caret: "hide" } as const;

export default defineConfig({
  testDir: "tests/visual",
  fullyParallel: true,
  reporter: [["list"], ["./tests/failure-log-reporter.ts"]],
  // Baselines are per engine and OS because native system fonts differ.
  snapshotPathTemplate: "tests/visual/baselines/{platform}-{projectName}/{arg}{ext}",
  expect: { toHaveScreenshot: screenshot },
  // Keep a trace for any failure so intermittent failures leave evidence (test-results/).
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    viewport: { width: 1280, height: 800 },
    locale: "en-US",
    colorScheme: "light",
    trace: "retain-on-failure",
  },
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"], viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 },
      expect: process.platform === "darwin" ? {
        toHaveScreenshot: {
          ...screenshot,
          stylePath: fileURLToPath(new URL("tests/visual/chromium-macos-screenshot.css", import.meta.url)),
        },
      } : undefined,
    },
    { name: "webkit", use: { ...devices["Desktop Safari"], viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 } },
  ],
  webServer: {
    command: `npx vite --port ${port} --strictPort --host 127.0.0.1`,
    url: `http://127.0.0.1:${port}/tests/browser.html`,
    // Never attach to a server we did not start: `vite preview` (default port 4173) or a
    // stale dev server answers 200 with the wrong bundle and fails every test.
    reuseExistingServer: false,
  },
});
