// SPDX-License-Identifier: MIT
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { expect, test, type Page } from "@playwright/test";
import type { OcrSnapshot } from "../../ui/model";

function inject(page: Page, value: OcrSnapshot) {
  return page.evaluate((update) => {
    (window as unknown as { __fixtureOcr: (value: OcrSnapshot) => void }).__fixtureOcr(update);
  }, value);
}

test("Text Extractor handles editable RTL text, clipboard, permission denial and cancellation", async ({ page }) => {
  await page.goto("/tests/browser.html?route=text-extractor&ocr&tools");
  await expect(page.getByRole("heading", { name: "Text Extractor" })).toBeVisible();
  const recognize = page.getByRole("button", { name: "Recognize text" });
  await expect(recognize).toBeDisabled();
  await page.getByRole("button", { name: "Select screen region…" }).click();
  await expect(page.getByRole("alert")).toContainText("Screen Recording permission is required");
  await inject(page, { selected: "arabic.png", status: null });
  await page.getByRole("button", { name: "Recognition language English" }).click();
  await page.getByRole("option", { name: "العربية" }).click();
  await recognize.click();
  await expect(page.getByRole("status").filter({ hasText: "Recognizing text" })).toBeVisible();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(recognize).toBeEnabled();
  await recognize.click();
  await inject(page, { selected: "arabic.png", status: { kind: "result", text: "مرحبًا بالعالم ١٢٣" } });
  const result = page.getByRole("textbox", { name: "Recognized text" });
  await expect(result).toHaveValue("مرحبًا بالعالم ١٢٣");
  await expect(result).toHaveAttribute("dir", "auto");
  await expect(result).toHaveAttribute("lang", "ar");
  await expect(result).toHaveCSS("direction", "rtl");
  await result.fill("نص قابل للتعديل");
  await page.getByRole("button", { name: "Copy text" }).click();
  expect(await page.evaluate(() => Reflect.get(window, "__fixtureOcrClipboard"))).toBe("نص قابل للتعديل");
  await page.addScriptTag({ content: readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8") });
  const violations = await page.evaluate(async () => {
    const axe = (window as unknown as { axe: { run: (document: Document, options: object) => Promise<{ violations: { id: string }[] }> } }).axe;
    const result = await axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } });
    return result.violations.map((violation) => violation.id);
  });
  expect(violations).toEqual([]);
  await page.getByRole("button", { name: "General", exact: true }).click();
  await expect(result).toHaveCount(0);
  await page.getByRole("button", { name: "Text Extractor", exact: true }).click();
  await expect(recognize).toBeDisabled();
});

test("Text Extractor exposes the runtime capability gap on Linux", async ({ page }) => {
  await page.goto("/tests/browser.html?route=text-extractor&ocr&tools&session=wayland");
  await expect(page.getByRole("switch", { name: "Enable Text Extractor" })).toBeDisabled();
  await expect(page.getByText("Offline OCR is unavailable on this Linux build")).toBeVisible();
  await expect(page.getByRole("button", { name: "Recognize text" })).toHaveCount(0);
  await page.goto("/tests/browser.html?route=diagnostics&ocr&session=wayland");
  await expect(page.getByText("Offline text recognition", { exact: true })).toBeVisible();
});
