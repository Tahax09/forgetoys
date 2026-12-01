// SPDX-License-Identifier: MIT
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { expect, test } from "@playwright/test";

for (const session of ["mac-os", "x11", "wayland"]) {
  test(`Quick Accent uses native chooser activation and scope on ${session}`, async ({ page }) => {
    await page.goto(`/tests/browser.html?accent&route=quick-accent&session=${session}`);
    const enable = page.getByRole("switch", { name: "Enable Quick Accent" });
    await expect(enable).not.toBeChecked();
    await expect(page.getByRole("button", { name: "Choose character" })).toHaveCount(0);
    await enable.click();

    const language = page.getByRole("button", { name: "Language group All supported languages" });
    await language.focus();
    await page.keyboard.press("Space");
    await page.keyboard.press("f");
    await page.keyboard.press("Enter");
    await expect(page.getByRole("button", { name: "Language group French" })).toBeFocused();
    await expect(page.getByText("Activation shortcut", { exact: true })).toHaveCount(session === "mac-os" ? 1 : 0);

    await page.getByRole("button", { name: "Choose character" }).press("Enter");
    const open = () => page.evaluate(() => Reflect.get(window, "__fixtureAccentState")());
    await expect.poll(open).toBe(true);
    await page.getByRole("button", { name: "General", exact: true }).click();
    await expect.poll(open).toBe(false);

    await page.getByRole("button", { name: "Quick Accent", exact: true }).click();
    await expect(page.getByRole("button", { name: "Language group French" })).toBeVisible();
    await page.getByRole("button", { name: "Choose character" }).click();
    await expect.poll(open).toBe(true);
    await enable.click();
    await expect.poll(open).toBe(false);
  });
}

test("Quick Accent reports denied activation and exposes an accessible settings page", async ({ page }) => {
  await page.goto("/tests/browser.html?accent&accent-error&tools&route=quick-accent");
  await page.getByRole("button", { name: "Choose character" }).click();
  await expect(page.getByRole("alert")).toContainText("Close the password or secure input field");
  await page.addScriptTag({ content: readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8") });
  const violations = await page.evaluate(async () => {
    const axe = Reflect.get(window, "axe");
    const result: { violations: { id: string }[] } = await axe.run(document, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
    });
    return result.violations.map((violation) => violation.id);
  });
  expect(violations).toEqual([]);
  await page.goto("/tests/browser.html?accent&tools&route=quick-accent&states");
  await expect(page.getByRole("button", { name: "Choose character" })).toBeDisabled();
  await page.goto("/tests/browser.html?accent&tools&route=quick-accent&session=unknown");
  await expect(page.getByRole("switch", { name: "Enable Quick Accent" })).toBeDisabled();
});
