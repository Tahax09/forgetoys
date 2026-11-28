// SPDX-License-Identifier: MIT
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { expect, test, type Page } from "@playwright/test";
import type { LocksmithReport, LocksmithSnapshot } from "../../ui/model";

function setScan(page: Page, snapshot: LocksmithSnapshot) {
  return page.evaluate((value) => {
    (window as unknown as { __fixtureLocksmith: (snapshot: LocksmithSnapshot) => void }).__fixtureLocksmith(value);
  }, snapshot);
}

for (const session of ["mac-os", "wayland"] as const) {
  test(`File Locksmith reports scoped references and releases selections on ${session}`, async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 620 });
    await page.goto(`/tests/browser.html?route=file-locksmith&locksmith&tools&session=${session}&portal`);
    await expect(page.getByRole("heading", { name: "File Locksmith" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Choose folders…" })).toBeVisible();
    const scan = page.getByRole("button", { name: "Scan selection" });
    await expect(scan).toBeDisabled();
    await setScan(page, { selected: ["reports"], status: null });
    await scan.focus();
    await expect(scan).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.getByText("Scanning file references…")).toBeVisible();
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect(scan).toBeEnabled();
    await scan.click();

    const report: LocksmithReport = {
      rows: [
        { target: 0, file: "reports/draft.txt", pid: 73, process: "Fixture", uid: 1000, reference: "open-handle", count: 2 },
        { target: 1, file: "reports/index.txt", pid: 73, process: "Fixture", uid: 1000, reference: "mapped-file", count: 1 },
      ],
      coverage: {
        targets: 3, skipped_items: 0, inaccessible_items: 2, selection_limited: true, processes_checked: 12,
        restricted_processes: 1, changed_processes: 0, incomplete_processes: 0,
        process_limit: false, result_limit: false, timed_out: false, lock_observation: session === "wayland",
      },
    };
    if (session === "wayland") report.rows.push({ ...report.rows[0], reference: "advisory-lock", count: 1 });
    await setScan(page, { selected: ["reports"], status: { kind: "ready", report } });
    const table = page.getByRole("table", { name: "Observed file references" });
    await expect(table.getByText("Open handle")).toBeVisible();
    await expect(table.getByText("Mapped file")).toBeVisible();
    await expect(table.getByText("Confirmed advisory lock")).toHaveCount(session === "wayland" ? 1 : 0);
    await expect(page.getByText("Partial results")).toBeVisible();
    await expect(page.getByText("Advisory lock information is unavailable on this platform.")).toHaveCount(session === "mac-os" ? 1 : 0);
    const region = page.getByRole("region", { name: "File references" });
    await region.focus();
    await expect(region).toBeFocused();
    expect(await page.locator("main").evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);

    await page.addScriptTag({ content: readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8") });
    const violations = await page.evaluate(async () => {
      const axe = (window as unknown as { axe: { run: (document: Document, options: object) => Promise<{ violations: { id: string }[] }> } }).axe;
      const result = await axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } });
      return result.violations.map((violation) => violation.id);
    });
    expect(violations).toEqual([]);

    await page.getByRole("button", { name: "Refresh scan" }).click();
    await setScan(page, { selected: ["reports"], status: { kind: "failed", error: "permission-denied" } });
    await expect(page.getByRole("alert")).toContainText("This session denied process inspection.");
    await page.setViewportSize({ width: 1200, height: 800 });
    await page.getByRole("button", { name: "General", exact: true }).click();
    await expect(page.getByRole("heading", { name: "General" })).toBeVisible();
    await page.getByRole("button", { name: "File Locksmith", exact: true }).click();
    await expect(scan).toBeDisabled();
    await expect(table).toHaveCount(0);
  });
}
