import { join } from "node:path";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  // Works from any address, also from a folder on a site.
  base: "./",
  plugins: [react()],
  worker: { format: "es" },
  build: {
    target: "esnext",
    emptyOutDir: true,
    // Every browser that has WebGPU does this by itself.
    modulePreload: { polyfill: false },
    rolldownOptions: {
      input: ["index", "speed", "updates"].map((name) => join(import.meta.dirname, `${name}.html`)),
    },
  },
});
