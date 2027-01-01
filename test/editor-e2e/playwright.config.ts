import { defineConfig } from "@playwright/test";
import type { Options } from "./app.ts";

/** Without a graphics card everything is drawn by software. With KINO_CARD=1 the real one is used. */
const software = [
  "--enable-unsafe-webgpu",
  "--enable-features=Vulkan",
  "--use-vulkan=swiftshader",
  "--use-angle=swiftshader",
  "--enable-unsafe-swiftshader",
  "--use-webgpu-adapter=swiftshader",
  "--ignore-gpu-blocklist",
  "--disable-domain-blocking-for-3d-apis",
  "--disable-gpu-process-crash-limit",
];
const CI = !!process.env.CI;
const port = process.env.KINO_PORT ?? "4174";
/** Another page than the one that was built here, such as the one that is online. */
const online = process.env.KINO_PAGE;
const chromium = process.env.KINO_CHROMIUM;
/** Every action after every other one takes hours, so this is done at night, or when somebody asks. */
const PAIRS = /pairs\.spec\.ts/;
/** By day this uses every control once, and with KINO_EVERY=1 also what appears because of one. */
const EVERY = process.env.KINO_EVERY === "1" ? [/every\.spec\.ts/] : [];

export default defineConfig<Options>({
  testDir: ".",
  ...(process.env.KINO_PAIRS ? { testMatch: [PAIRS, ...EVERY] } : { testIgnore: PAIRS }),
  outputDir: "../../test-results/editor-e2e/files",
  fullyParallel: true,
  forbidOnly: CI,
  retries: 0,
  // A machine without a graphics card draws everything with the processor.
  timeout: 150_000,
  expect: { timeout: 10_000 },
  reporter: CI
    ? [["list"], ["blob", { outputDir: "../../test-results/editor-e2e/blob" }]]
    : [["list"], ["html", { open: "never", outputFolder: "../../playwright-report" }]],
  use: {
    baseURL: online ?? `http://localhost:${port}/`,
    channel: "chromium",
    viewport: { width: 1366, height: 768 },
    actionTimeout: 15_000,
    screenshot: "only-on-failure",
    launchOptions: {
      ...(chromium && { executablePath: chromium }),
      args: process.env.KINO_CARD ? [] : software,
    },
  },
  ...(!online && {
    webServer: {
      command: `pnpm exec vite preview apps/web --port ${port} --strictPort`,
      cwd: "../..",
      url: `http://localhost:${port}`,
      reuseExistingServer: false,
      gracefulShutdown: { signal: "SIGTERM" as const, timeout: 2000 },
    },
  }),
  projects: [
    { name: "example", use: { kind: "example" } },
    { name: "new", use: { kind: "new" } },
  ],
});
