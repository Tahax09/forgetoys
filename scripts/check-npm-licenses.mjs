// SPDX-License-Identifier: MIT
import { readFileSync } from "node:fs";

const { packages } = JSON.parse(
  readFileSync(new URL("../apps/desktop/package-lock.json", import.meta.url), "utf8"),
);
const allowed = new Set([
  "0BSD",
  "Apache-2.0",
  "Apache-2.0 OR MIT",
  "BlueOak-1.0.0",
  "BSD-3-Clause",
  "ISC",
  "MIT",
  "MIT OR Apache-2.0",
  "MPL-2.0",
]);

let count = 0;
for (const [path, info] of Object.entries(packages)) {
  if (!path) continue;
  count += 1;
  if (!allowed.has(info.license)) {
    console.error(`License requires review: ${path} (${info.license ?? "missing"})`);
    process.exitCode = 1;
  }
}
if (!process.exitCode) console.log(`Checked declarations for ${count} npm lock entries.`);
