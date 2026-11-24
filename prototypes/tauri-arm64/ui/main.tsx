import { createRoot } from "react-dom/client";
import "./style.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing probe root");

createRoot(root).render(
  <main className="m-6">
    <h1 className="text-2xl font-bold">Stage 0 Tauri Probe</h1>
    <p>The native webview loaded this bundled page.</p>
  </main>,
);
