import { createRoot } from "react-dom/client";
import { Dashboard } from "./dashboard";
import { nativeBridge } from "./bridge";
import "./style.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing dashboard root");
createRoot(root).render(<Dashboard bridge={nativeBridge} />);
