import { defineConfig } from "@playwright/test";

const chromium = process.env.KINO_CHROMIUM;
const launch = chromium ? { executablePath: chromium } : {};

export default defineConfig({
  testDir: "apps/web/tests",
  snapshotPathTemplate: "tests/images/{arg}{ext}",
  updateSnapshots: "none",
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [["github"], ["list"], ["html", { open: "never" }]] : "list",
  use: { baseURL: "http://localhost:4173", channel: "chromium" },
  webServer: {
    command: "pnpm exec vite preview apps/web --port 4173 --strictPort",
    url: "http://localhost:4173",
    reuseExistingServer: false,
  },
  projects: [
    {
      name: "webgpu",
      testMatch: "engine.spec.ts",
      use: {
        launchOptions: {
          ...launch,
          // Draws in software where there is no graphics card. Mesa has to be installed, or the
          // card is lost after the first picture on screen.
          args: [
            "--enable-unsafe-webgpu",
            "--enable-features=Vulkan",
            "--use-angle=vulkan",
            "--use-webgpu-adapter=swiftshader",
            "--ignore-gpu-blocklist",
          ],
        },
      },
    },
    {
      name: "no webgpu",
      testMatch: "no-webgpu.spec.ts",
      use: { launchOptions: { ...launch, args: ["--disable-features=WebGPUService,WebGPU"] } },
    },
  ],
});
