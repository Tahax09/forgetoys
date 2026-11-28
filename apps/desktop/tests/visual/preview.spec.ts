// SPDX-License-Identifier: MIT
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { type Page, expect, test } from "@playwright/test";
import type { QuickPreview } from "../../ui/model";

const axeSource = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");

async function selected(page: Page, value: QuickPreview) {
  await page.evaluate((preview) => {
    (window as unknown as { __fixturePreview: (value: QuickPreview) => void }).__fixturePreview(preview);
  }, value);
}

for (const session of ["mac-os", "wayland"] as const) {
  test(`Quick Preview is passive, accessible and releases its view on ${session}`, async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 460 });
    await page.goto(`/tests/browser.html?preview&tools&route=quick-preview&session=${session}`);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Quick Preview");
    await expect(page.getByText("Choose a file", { exact: true })).toBeVisible();
    await expect(page.getByRole("button", { name: "Choose…" })).toHaveCount(session === "mac-os" ? 1 : 0);

    const inert = '<script>window.__previewRan=1</script> <img src="https://invalid.example/">';
    await selected(page, { id: 1, name: "notes.md", kind: "text", text: inert, encoding: "utf8" });
    const text = page.locator("textarea.preview-text");
    await expect(text).toHaveValue(inert);
    await expect(text.locator("script, img")).toHaveCount(0);
    await text.focus();
    await expect(text).toBeFocused();
    expect(await page.locator("main").evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);

    await page.addScriptTag({ content: axeSource });
    const violations = await page.evaluate(async () => {
      const axe = (window as unknown as { axe: { run: (document: Document, options: object) => Promise<{ violations: { id: string }[] }> } }).axe;
      const result = await axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } });
      return result.violations.map((violation) => violation.id);
    });
    expect(violations).toEqual([]);

    await selected(page, { id: 2, name: "picture.png", kind: "image", width: 1, height: 1 });
    const image = page.getByRole("img", { name: "Preview of picture.png" });
    await expect.poll(() => image.evaluate((el) => [...((el as HTMLCanvasElement).getContext("2d")?.getImageData(0, 0, 1, 1).data ?? [])])).toEqual([128, 64, 32, 255]);
    await expect(text).toHaveCount(0);
    await selected(page, { id: 3, name: "manual.pdf", kind: "failed", error: "unsupported-format" });
    await expect(page.getByRole("alert")).toContainText("This file type is outside the preview formats.");
    await expect(image).toHaveCount(0);
    await selected(page, { id: 4, name: "pending.png", kind: "loading" });
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect(page.getByText("Choose a file", { exact: true })).toBeVisible();
    await expect(page.getByText("Loading preview…")).toHaveCount(0);
    await page.getByRole("switch", { name: "Enable Quick Preview" }).click();
    await expect(page.getByText("Turn on Quick Preview to use it")).toBeVisible();
    await expect(image).toHaveCount(0);
  });
}
