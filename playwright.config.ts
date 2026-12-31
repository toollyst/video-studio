import { defineConfig } from "@playwright/test";

const chromium = process.env.KINO_CHROMIUM;
const launch = chromium ? { executablePath: chromium } : {};
// Another port lets two checkouts be tested at the same time.
const port = process.env.KINO_PORT ?? "4173";
const address = `http://localhost:${port}`;
// Whoever was here before begins with an empty project, and not with the example.
const seen = { origin: address, localStorage: [{ name: "kopfkino.example", value: "seen" }] };

export default defineConfig({
  testDir: "apps/web/tests",
  snapshotPathTemplate: "tests/images/{arg}{ext}",
  updateSnapshots: "none",
  forbidOnly: !!process.env.CI,
  retries: 0,
  // Machines without a graphics card draw everything with the processor, and other tests say how
  // fast it has to be.
  timeout: 60_000,
  expect: { timeout: 15_000 },
  reporter: process.env.CI
    ? [
        ["github"],
        ["list"],
        ["html", { open: "never" }],
        ["json", { outputFile: "test-results/times.json" }],
      ]
    : "list",
  use: { baseURL: address, channel: "chromium", storageState: { cookies: [], origins: [seen] } },
  webServer: {
    command: `pnpm exec vite preview apps/web --port ${port} --strictPort`,
    url: address,
    reuseExistingServer: false,
    // Killed the hard way, Vite leaves a lock behind and the next run does not start.
    gracefulShutdown: { signal: "SIGTERM", timeout: 2000 },
  },
  projects: [
    {
      name: "webgpu",
      testMatch: [
        "axes",
        "quality",
        "covered",
        "numbers",
        "scene",
        "draw",
        "blocked",
        "browser-store",
        "card",
        "cells",
        "choose",
        "clock",
        "color",
        "copies",
        "cut",
        "attach",
        "defaults",
        "drop",
        "engine",
        "entity",
        "example",
        "export",
        "export-part",
        "export-size",
        "facing",
        "film-color",
        "films",
        "find",
        "follow",
        "formats",
        "inside",
        "jobs",
        "keys",
        "layers",
        "leave",
        "library",
        "lens",
        "exposure",
        "focus",
        "lamps",
        "shadows",
        "sky",
        "sky-photo",
        "fog",
        "list",
        "make",
        "mesh",
        "move",
        "names",
        "new-project",
        "pace",
        "parts",
        "parent",
        "paths",
        "pin",
        "snap",
        "turn",
        "shuttle",
        "edges",
        "rows",
        "stretch",
        "which",
        "aim",
        "preview",
        "picture",
        "plan",
        "play",
        "problems",
        "projects",
        "redraw",
        "rig",
        "saving",
        "shapes",
        "shell",
        "sound",
        "speed",
        "updates",
        "strip",
        "surface",
        "timecode",
        "two-tabs",
        "views",
        "whole",
      ].map((it) => `${it}.spec.ts`),
      use: {
        launchOptions: {
          ...launch,
          // Draws and shows in software where there is no graphics card. All of these are needed:
          // with other mixes the card is lost as soon as a picture goes on screen.
          args: [
            "--enable-unsafe-webgpu",
            "--enable-features=Vulkan",
            "--use-vulkan=swiftshader",
            "--use-angle=swiftshader",
            "--enable-unsafe-swiftshader",
            "--use-webgpu-adapter=swiftshader",
            "--ignore-gpu-blocklist",
            // Or a page whose card was stopped twice would not get it back for two minutes, and
            // after the third time nobody would.
            "--disable-domain-blocking-for-3d-apis",
            "--disable-gpu-process-crash-limit",
          ],
        },
      },
    },
    {
      name: "no webgpu",
      testMatch: ["no-webgpu.spec.ts", "video.spec.ts"],
      use: { launchOptions: { ...launch, args: ["--disable-features=WebGPUService,WebGPU"] } },
    },
  ],
});
