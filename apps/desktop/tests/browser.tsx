import axe from "axe-core";
import { createRoot } from "react-dom/client";
import { Dashboard } from "../ui/dashboard";
import { fixtureBridge } from "./fixture";
import "../ui/style.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing browser test root");
createRoot(root).render(<Dashboard bridge={fixtureBridge()} />);
Object.assign(window, { axe });
