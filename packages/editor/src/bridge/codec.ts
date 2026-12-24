import { type Rate, timestampOf } from "./time.ts";

/** How a browser makes the pieces of a film. The `level` only has to be known for VP9. */
export type Codec = {
  name: "H.264" | "VP9" | "AV1";
  level: number;
  config: VideoEncoderConfig;
};

/** What the numbers in the pictures mean that the engine makes: the colors of a screen. */
export const COLORS: VideoColorSpaceInit = {
  primaries: "bt709",
  transfer: "iec61966-2-1",
  matrix: "bt709",
  fullRange: false,
};

/**
 * The size of a film whose shorter side has this many points, or the largest one of the same
 * shape with no side longer than `most`. Both sides are even.
 */
export function sizeFor(size: [number, number], short: number, most: number): [number, number] {
  const scale = Math.min(short / Math.min(...size), most / Math.max(...size));
  const side = (points: number) => 2 * Math.max(1, Math.round((points * scale) / 2));
  const [width, height] = size.map((points) => Math.min(side(points), 2 * Math.floor(most / 2)));
  return [width ?? 2, height ?? 2];
}

type Size = [width: number, height: number];

/** One size that a film can be exported in. `why` is why that cannot be done here. */
export type Choice = {
  /** Its name. `near` stands in for `film` where that cannot be done. */
  short: "film" | "near" | "720" | "1080";
  size: Size;
  note: string;
  why: string;
};

export const tooLarge = (side: number) => `the graphics card makes up to ${side} points on a side`;

/** The nearest even number. Both are as near, so it is the one that can be halved twice. */
const even = (n: number) => (n % 2 === 0 ? n : Math.max(2, n % 4 === 1 ? n - 1 : n + 1));

/**
 * The sizes for a film on a card that makes pictures with up to `side` points on a side: its own
 * one first, and where that cannot be done the one that comes nearest. For a video, `works` says
 * what the encoder can make. When that is nothing, whoever makes the video says why.
 */
export function sizesFor(film: Size, side: number, works?: (size: Size) => boolean): Choice[] {
  const whyNot = (size: Size) => {
    if (Math.max(...size) > side) return tooLarge(side);
    if (!works) return "";
    if (size.some((points) => points % 2 === 1)) return "both sides of a video have to be even";
    return works(size) ? "" : "this browser cannot make a video of this size";
  };
  const why = whyNot(film);
  const all: Choice[] = [{ short: "film", size: film, note: "as the film", why }];
  if (why) {
    const nearest: Size = [even(film[0]), even(film[1])];
    const own = Math.min(...film);
    const less = [own, 2160, 1440, 1080, 720].filter((short) => short <= own);
    const size = [nearest, ...less.map((short) => sizeFor(film, short, side))].find(
      (size) => !whyNot(size),
    );
    if (!size) return sizesFor(film, side, () => true);
    const note = size === nearest ? "the nearest even size" : "the largest here";
    all.push({ short: "near", size, note, why: "" });
  }
  for (const short of ["720", "1080"] as const) {
    const size = sizeFor(film, Number(short), side);
    const note = Math.min(...size) < Number(short) ? "the largest here" : "";
    all.push({ short, size, note, why: "" });
  }
  return all;
}

/** The most that a level allows. Every codec counts in its own way. */
type Level = [name: string, picture: number, second: number, ...more: number[]];

/** In blocks of 16 by 16 points. */
const H264: Level[] = [
  ["1f", 3600, 108_000],
  ["20", 5120, 216_000],
  ["28", 8192, 245_760],
  ["2a", 8704, 522_240],
  ["32", 22_080, 589_824],
  ["33", 36_864, 983_040],
  ["34", 36_864, 2_073_600],
];
/** In points, and then how long a side can be and how many million bits a second has. */
const VP9: Level[] = [
  ["31", 983_040, 36_864_000, 2752, 12],
  ["40", 2_228_224, 83_558_400, 4160, 18],
  ["41", 2_228_224, 160_432_128, 4160, 30],
  ["50", 8_912_896, 311_951_360, 8384, 60],
  ["51", 8_912_896, 588_251_136, 8384, 120],
];
/** In points, and then the longest width, the longest height and the million bits. */
const AV1: Level[] = [
  ["05", 1_065_024, 31_950_720, 5504, 3096, 10],
  ["08", 2_359_296, 70_778_880, 6144, 3456, 12],
  ["09", 2_359_296, 141_557_760, 6144, 3456, 20],
  ["12", 8_912_896, 267_386_880, 8192, 4352, 30],
  ["13", 8_912_896, 534_773_760, 8192, 4352, 40],
];

/** The lowest level that is enough, or the highest one there is. */
function levelOf(levels: Level[], fits: (level: Level) => boolean): string {
  return (levels.find(fits) ?? levels.at(-1))?.[0] ?? "";
}

/** The codecs to try, the one that opens in most places first. */
export function codecsFor([width, height]: [number, number], [a, b]: Rate): Codec[] {
  const second = a / b;
  const bitrate = Math.round((width * height * a * 0.2) / b);
  const [points, blocks] = [width * height, Math.ceil(width / 16) * Math.ceil(height / 16)];
  const longer = Math.max(width, height);
  const h264 = levelOf(
    H264,
    ([, most, rate]) =>
      blocks <= most && blocks * second <= rate && Math.ceil(longer / 16) <= Math.sqrt(8 * most),
  );
  const enough = ([, most, rate]: Level) => points <= most && points * second <= rate;
  const vp9 = levelOf(VP9, (level) => {
    const [, , , side = 0, million = 0] = level;
    return enough(level) && longer <= side && bitrate <= million * 1e6;
  });
  const av1 = levelOf(AV1, (level) => {
    const [, , , wide = 0, high = 0, million = 0] = level;
    return enough(level) && width <= wide && height <= high && bitrate <= million * 1e6;
  });
  const config = {
    width,
    height,
    framerate: second,
    bitrate,
    bitrateMode: "variable",
    // The other one may leave pictures out.
    latencyMode: "quality",
  } as const;
  const h264As = (profile: string): Codec => ({
    name: "H.264",
    level: Number.parseInt(h264, 16),
    config: { ...config, codec: `avc1.${profile}${h264}`, avc: { format: "avc" } },
  });
  return [
    h264As("6400"),
    h264As("42E0"),
    {
      name: "VP9",
      level: Number(vp9),
      config: { ...config, codec: `vp09.00.${vp9}.08.01.01.13.01.00` },
    },
    { name: "AV1", level: Number(av1), config: { ...config, codec: `av01.0.${av1}M.08` } },
  ];
}

/** A try whether a browser can use a codec. `works` is not there until it knows. */
export type Trial = { works: boolean | undefined; close: () => void };

/**
 * Finds out whether a grey picture comes out as it should. Some browsers say yes and make broken
 * films, and some never say anything. `heard` is called when it knows.
 */
export function tryCodec({ name, config }: Codec, rate: Rate, heard: () => void): Trial {
  let encoder: VideoEncoder | undefined;
  let closed = false;
  const trial: Trial = {
    works: undefined,
    close: () => {
      closed = true;
      if (encoder && encoder.state !== "closed") encoder.close();
    },
  };
  const timestamp = timestampOf(1, rate);
  const made: [EncodedVideoChunk, EncodedVideoChunkMetadata | undefined][] = [];
  async function works(): Promise<boolean> {
    const { supported } = await VideoEncoder.isConfigSupported(config);
    if (!supported || closed) return false;
    encoder = new VideoEncoder({
      output: (piece, about) => made.push([piece, about]),
      error: () => {},
    });
    encoder.configure(config);
    const { width, height } = config;
    const points = new Uint8Array(width * height * 1.5).fill(128);
    const size = { codedWidth: width, codedHeight: height };
    const about = { ...size, format: "I420", timestamp, colorSpace: COLORS } as const;
    const frame = new VideoFrame(points, about);
    encoder.encode(frame, { keyFrame: true });
    frame.close();
    await encoder.flush();
    const [[piece, more] = []] = made;
    if (made.length !== 1 || piece?.type !== "key" || piece.timestamp !== timestamp) return false;
    if (name !== "H.264") return true;
    const description = more?.decoderConfig?.description;
    if (!description) return false;
    // The first byte of what follows its length there is written twice by a browser.
    const [first, second] = bytesOf(description).subarray(8);
    return !(first === 0x67 && second === 0x67);
  }
  // It was asked whether it can do this. An error is a no as well.
  const known = works().catch(() => false);
  known.then((works) => {
    trial.works = works;
    trial.close();
    heard();
  });
  return trial;
}

/** How long a codec can take to say something, in milliseconds. */
const PATIENCE = 10_000;

/** Whether any codec makes a video of this size. */
async function canMake(size: Size, rate: Rate): Promise<boolean> {
  for (const codec of codecsFor(size, rate)) {
    const { promise, resolve } = Promise.withResolvers<void>();
    const trial = tryCodec(codec, rate, resolve);
    const timer = setTimeout(resolve, PATIENCE);
    await promise;
    clearTimeout(timer);
    trial.close();
    if (trial.works) return true;
  }
  return false;
}

/** What the encoder can do, or who waits to know it. It is asked once for every size and rate. */
const known = new Map<string, boolean | Promise<unknown>>();

/** The sizes for a video. What nobody knows yet can be done. */
export function videoSizes(film: Size, rate: Rate, side: number): Choice[] {
  return sizesFor(film, side, (size) => known.get(`${size} ${rate}`) !== false);
}

/** Comes back when all is known that these sizes depend on. */
export async function askEncoder(film: Size, rate: Rate, side: number): Promise<void> {
  const missing: Size[] = [];
  sizesFor(film, side, (size) => {
    const is = known.get(`${size} ${rate}`);
    if (typeof is !== "boolean") missing.push(size);
    return is !== false;
  });
  const [size] = missing;
  if (!size) return;
  const name = `${size} ${rate}`;
  const asked = known.get(name) ?? canMake(size, rate).then((works) => known.set(name, works));
  known.set(name, asked);
  await asked;
  return askEncoder(film, rate, side);
}

export function bytesOf(all: AllowSharedBufferSource): Uint8Array {
  if (!ArrayBuffer.isView(all)) return new Uint8Array(all);
  return new Uint8Array(all.buffer, all.byteOffset, all.byteLength);
}
