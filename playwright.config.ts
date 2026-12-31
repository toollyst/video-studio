import { readdirSync, readFileSync } from "node:fs";
import { defineConfig } from "@playwright/test";

const testDir = "apps/web/tests";
/** These look at a browser that has no WebGPU. */
const NO_CARD = ["no-webgpu.spec.ts", "video.spec.ts"];
/** How many seconds each file took, see `cargo xtask shares`. */
const took: Record<string, number> = JSON.parse(readFileSync("tests/browser-times.json", "utf8"));
/** What counts for a file that nobody measured yet. */
const USUAL = 60;

/**
 * What one of several machines tests: `KINO_PART=2/6` is the second of six. Playwright would give
 * each the same number of tests. This gives them about the same to do: whoever has the least so
 * far gets the next file, the longest first.
 */
function share(files: string[], [part = 1, of = 1]: number[]): string[] {
  const parts = Array.from({ length: of }, () => ({ files: [] as string[], seconds: 0 }));
  const long = (file: string) => took[file] ?? USUAL;
  for (const file of files.toSorted((a, b) => long(b) - long(a) || (a < b ? -1 : 1))) {
    const least = parts.reduce((least, one) => (one.seconds < least.seconds ? one : least));
    least.files.push(file);
    least.seconds += long(file);
  }
  return parts[part - 1]?.files ?? [];
}
const all = readdirSync(testDir).filter((file) => file.endsWith(".spec.ts"));
const mine = share(all, process.env.KINO_PART?.split("/").map(Number) ?? []);

/**
 * What says how long something may take, and comes close to that when others draw beside it, is
 * done after all others there, one at a time. Here on a desk it would only do all others first.
 */
const ALONE = /@alone/;
const last = process.env.CI ? { grepInvert: ALONE } : {};

const chromium = process.env.KINO_CHROMIUM;
const launch = chromium ? { executablePath: chromium } : {};
// Another port lets two checkouts be tested at the same time.
const port = process.env.KINO_PORT ?? "4173";
const address = `http://localhost:${port}`;
// Whoever was here before begins with an empty project, and not with the example.
const seen = { origin: address, localStorage: [{ name: "kopfkino.example", value: "seen" }] };

/** With a card that is only software. */
const card = {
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
};
const withCard = mine.filter((file) => !NO_CARD.includes(file));

export default defineConfig({
  testDir,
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
      testMatch: withCard,
      ...last,
      use: card,
    },
    {
      name: "no webgpu",
      testMatch: mine.filter((file) => NO_CARD.includes(file)),
      use: { launchOptions: { ...launch, args: ["--disable-features=WebGPUService,WebGPU"] } },
    },
    ...(process.env.CI
      ? [
          {
            name: "alone",
            testMatch: withCard,
            grep: ALONE,
            workers: 1,
            dependencies: ["webgpu", "no webgpu"],
            use: card,
          },
        ]
      : []),
  ],
});
