// SPDX-License-Identifier: MIT
import { createRoot } from "react-dom/client";
import { paletteBridge } from "./bridge";
import { Palette } from "./palette";
import { detectPlatform, presentationFor } from "./platform";
import "./style.css";
import "./presentation-macos.css";

document.documentElement.dataset.platform = presentationFor(detectPlatform());
const root = document.getElementById("root");
if (!root) throw new Error("Missing palette root");
createRoot(root).render(<Palette bridge={paletteBridge} />);
