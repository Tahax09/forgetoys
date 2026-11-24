// SPDX-License-Identifier: MIT
// Browser harness for Playwright. Query: route, session, readonly, states, failing.
import { createRoot } from "react-dom/client";
import type { Route } from "../ui/catalog";
import { Dashboard } from "../ui/dashboard";
import type { Snapshot } from "../ui/model";
import { fixtureBridge } from "./fixture";
import "../ui/style.css";

const query = new URLSearchParams(location.search);
const root = document.getElementById("root");
if (!root) throw new Error("Missing browser test root");
document.documentElement.dataset.appearance = "system";
createRoot(root).render(
  <Dashboard initialRoute={(query.get("route") ?? "dashboard") as Route} bridge={fixtureBridge({
    session: (query.get("session") ?? "mac-os") as Snapshot["session"],
    readOnly: query.has("readonly"),
    allStates: query.has("states"),
    failing: query.has("failing"),
  })} />,
);
