// SPDX-License-Identifier: MIT
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { expect, test, type Page } from "@playwright/test";
import type { RulerStatus } from "../../ui/model";

const fixtureResult = (page: Page, result: RulerStatus) => page.evaluate((value) => {
  (window as unknown as { __fixtureRulerResult: (status: RulerStatus) => void }).__fixtureRulerResult(value);
}, result);

test("Screen Ruler provides keyboard controls, clear units, copy and scoped cleanup", async ({ page }) => {
  await page.goto("/tests/browser.html?ruler&route=screen-ruler&tools");
  await expect(page.getByRole("heading", { name: "Screen Ruler" })).toBeVisible();
  const chooseMode = page.getByRole("button", { name: "Measurement mode Horizontal" });
  await chooseMode.focus();
  await page.keyboard.press("Space");
  await expect(page.getByRole("option")).toHaveCount(4);
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Measurement mode Point to point" })).toBeFocused();
  const start = page.getByRole("button", { name: "Start measurement" });
  await start.click();
  await page.getByRole("button", { name: "Cancel measurement" }).click();
  await expect(start).toBeEnabled();

  await start.click();
  await fixtureResult(page, { kind: "failed", error: "outside-display" });
  await expect(page.getByRole("alert")).toContainText("Choose both points on the same display.");
  await start.click();
  await fixtureResult(page, { kind: "measured", measurement: {
    mode: "point-to-point", value: { kind: "length", length: { points: 200, backing_pixels: 400 } },
  } });
  const result = page.getByLabel("Measurement result");
  await expect(result).toContainText("Logical points200");
  await expect(result).toContainText("Display backing pixels400");
  await page.getByRole("button", { name: "Copy measurement" }).click();
  expect(await page.evaluate(() => Reflect.get(window, "__fixtureRulerState")().copies)).toBe(1);

  await page.addScriptTag({ content: readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8") });
  const violations = await page.evaluate(async () => {
    const axe = (window as unknown as { axe: { run: (document: Document, options: object) => Promise<{ violations: { id: string }[] }> } }).axe;
    const result = await axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } });
    return result.violations.map((violation) => violation.id);
  });
  expect(violations).toEqual([]);
  await page.getByRole("button", { name: "General", exact: true }).click();
  await expect(result).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "__fixtureRulerState")().scoped)).toBe(false);
});

for (const session of ["x11", "wayland"] as const) {
  test(`Screen Ruler refuses globally unsupported ${session} geometry`, async ({ page }) => {
    await page.goto(`/tests/browser.html?ruler&route=screen-ruler&tools&session=${session}&portal`);
    await expect(page.getByRole("switch", { name: "Enable Screen Ruler" })).toBeDisabled();
    await expect(page.getByText("Screen Ruler is unavailable on this desktop session.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Start measurement" })).toHaveCount(0);
  });
}
