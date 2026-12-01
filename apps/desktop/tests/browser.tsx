// SPDX-License-Identifier: MIT
// Browser harness for Playwright. Query: route, session, readonly, states, failing, native, tools, palette.
import { createRoot } from "react-dom/client";
import type { Route } from "../ui/catalog";
import { Dashboard } from "../ui/dashboard";
import type { Snapshot } from "../ui/model";
import { fixtureBridge, fixturePaletteBridge } from "./fixture";
import { Palette } from "../ui/palette";
import { detectPlatform, presentationFor } from "../ui/platform";
import "../ui/style.css";
import "../ui/presentation-macos.css";

const query = new URLSearchParams(location.search);
const root = document.getElementById("root");
if (!root) throw new Error("Missing browser test root");
document.documentElement.dataset.appearance = "system";
document.documentElement.dataset.platform = presentationFor(detectPlatform(query.get("session") ?? "mac-os"));
createRoot(root).render(query.has("palette") ? <Palette bridge={fixturePaletteBridge()} /> : (
  <Dashboard initialRoute={(query.get("route") ?? "dashboard") as Route} bridge={fixtureBridge({
    session: (query.get("session") ?? "mac-os") as Snapshot["session"],
    readOnly: query.has("readonly"),
    allStates: query.has("states"),
    failing: query.has("failing"),
    nativeChrome: query.has("native"),
    tools: query.has("tools"),
    portal: query.has("portal"),
    preview: query.has("preview"),
    ocr: query.has("ocr"),
    locksmith: query.has("locksmith"),
    ruler: query.has("ruler"),
    accent: query.has("accent"),
    accentError: query.has("accent-error"),
  })} />),
);
