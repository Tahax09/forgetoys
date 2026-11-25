import { createRoot } from "react-dom/client";
import { Dashboard } from "./dashboard";
import { nativeBridge } from "./bridge";
import { detectPlatform, presentationFor } from "./platform";
import "./style.css";
import "./presentation-macos.css";

// Pick the presentation before first paint; the snapshot confirms it.
document.documentElement.dataset.platform = presentationFor(detectPlatform());

const root = document.getElementById("root");
if (!root) throw new Error("Missing dashboard root");
createRoot(root).render(<Dashboard bridge={nativeBridge} />);
