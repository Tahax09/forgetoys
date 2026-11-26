import { defineConfig } from "vite";
import tailwindcss from "@tailwindcss/vite";

// Two bundled documents: the dashboard and the Command Palette window.
export default defineConfig({
  plugins: [tailwindcss()],
  build: { rollupOptions: { input: { main: "index.html", palette: "palette.html" } } },
});
