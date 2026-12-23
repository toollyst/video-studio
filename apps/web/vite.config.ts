import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  // Works from any address, also from a folder on a site.
  base: "./",
  plugins: [react()],
  worker: { format: "es" },
  build: { target: "esnext", emptyOutDir: true },
});
