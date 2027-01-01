import { type Rate, timestampOf } from "../time.ts";

/** The codecs there are, the one that opens in most places first. */
export const NAMES = ["H.264", "VP9", "AV1"] as const;
/** One of them, or the first one that a browser has. */
export type Wanted = (typeof NAMES)[number] | "any";
/** What the sound of a video is. Nothing of it is lost with the second one. */
export type Heard = "AAC" | "FLAC";
/** What somebody wants a video to be. */
export type How = {
  /** How many bits each point of a picture gets. */
  bits: number;
  /** So many times as much noise is in its AAC as nobody hears. */
  noise: number;
  codec: Wanted;
  sound?: Heard;
};
/** How many points the shorter side can have, and that of what is nearest to what cannot be. */
export type Shorter = { shorter: number[]; nearest: number[] };

/** How a browser makes the pieces of a film. The `level` only has to be known for VP9. */
export type Codec = {
  name: (typeof NAMES)[number];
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
  /** `film`, `near`, or how many points the shorter side has. */
  short: string;
  size: Size;
  note: string;
  why: string;
};

export const tooLarge = (side: number) => `the graphics card makes up to ${side} points on a side`;

/** The nearest even number. Both are as near, so it is the one that can be halved twice. */
const even = (n: number) => (n % 2 === 0 ? n : Math.max(2, n % 4 === 1 ? n - 1 : n + 1));

/**
 * The sizes for a film where pictures can have up to `side` points on a side: its own one first, and where that cannot be done the one that comes nearest. For a video, `works` says
 * what the encoder can make. When that is nothing, whoever makes the video says why.
 */
export function sizesFor(
  film: Size,
  side: number,
  { shorter, nearest: steps }: Shorter,
  works?: (size: Size) => boolean,
): Choice[] {
  const whyNot = (size: Size) => {
    const isLarge = Math.max(...size) > side;
    if (!works) return isLarge ? `pictures have up to ${side} points on a side here` : "";
    if (isLarge) return tooLarge(side);
    if (size.some((points) => points % 2 === 1)) return "both sides of a video have to be even";
    return works(size) ? "" : "this browser cannot make a video of this size";
  };
  const why = whyNot(film);
  const all: Choice[] = [{ short: "film", size: film, note: "as the film", why }];
  if (why) {
    const nearest: Size = [even(film[0]), even(film[1])];
    const own = Math.min(...film);
    const less = [own, ...steps].filter((short) => short <= own);
    const size = [nearest, ...less.map((short) => sizeFor(film, short, side))].find(
      (size) => !whyNot(size),
    );
    if (!size) return sizesFor(film, side, { shorter, nearest: steps }, () => true);
    const note = size === nearest ? "the nearest even size" : "the largest here";
    all.push({ short: "near", size, note, why: "" });
  }
  for (const points of shorter) {
    const short = `${points}`;
    const size = sizeFor(film, points, side);
    const note = Math.min(...size) < points ? "the largest here" : "";
    all.push({ short, size, note, why: "" });
  }
  return all;
}

/** The most that a level allows. Every codec counts in its own way. */
type Level = [name: string, picture: number, second: number, ...more: number[]];

/** In blocks of 16 by 16 points, and then how many million bits a second has. */
const H264: Level[] = [
  ["1f", 3600, 108_000, 14],
  ["20", 5120, 216_000, 20],
  ["28", 8192, 245_760, 20],
  ["2a", 8704, 522_240, 50],
  ["32", 22_080, 589_824, 135],
  ["33", 36_864, 983_040, 240],
  ["34", 36_864, 2_073_600, 240],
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

/** The codecs to try for that, the one that opens in most places first. */
export function codecsFor([width, height]: Size, [a, b]: Rate, { bits, codec }: How): Codec[] {
  const second = a / b;
  const wanted = Math.round((width * height * a * bits) / b);
  /** With more than the highest level has it would be no film of that kind any more. */
  const within = (levels: Level[]) => Math.min(wanted, (levels.at(-1)?.at(-1) as number) * 1e6);
  const [points, blocks] = [width * height, Math.ceil(width / 16) * Math.ceil(height / 16)];
  const longer = Math.max(width, height);
  const h264 = levelOf(
    H264,
    ([, most, rate, million = 0]) =>
      blocks <= most &&
      blocks * second <= rate &&
      Math.ceil(longer / 16) <= Math.sqrt(8 * most) &&
      within(H264) <= million * 1e6,
  );
  const enough = ([, most, rate]: Level) => points <= most && points * second <= rate;
  const vp9 = levelOf(VP9, (level) => {
    const [, , , side = 0, million = 0] = level;
    return enough(level) && longer <= side && within(VP9) <= million * 1e6;
  });
  const av1 = levelOf(AV1, (level) => {
    const [, , , wide = 0, high = 0, million = 0] = level;
    return enough(level) && width <= wide && height <= high && within(AV1) <= million * 1e6;
  });
  const config = {
    width,
    height,
    framerate: second,
    bitrateMode: "variable",
    // The other one may leave pictures out.
    latencyMode: "quality",
  } as const;
  const h264As = (profile: string): Codec => ({
    name: "H.264",
    level: Number.parseInt(h264, 16),
    config: {
      ...config,
      bitrate: within(H264),
      codec: `avc1.${profile}${h264}`,
      avc: { format: "avc" },
    },
  });
  const all: Codec[] = [
    h264As("6400"),
    h264As("42E0"),
    {
      name: "VP9",
      level: Number(vp9),
      config: {
        ...config,
        bitrate: within(VP9),
        codec: `vp09.00.${vp9}.08.01.01.13.01.00`,
      },
    },
    {
      name: "AV1",
      level: Number(av1),
      config: { ...config, bitrate: within(AV1), codec: `av01.0.${av1}M.08` },
    },
  ];
  return all.filter(({ name }) => codec === "any" || name === codec);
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

/** Whether this codec makes a video of this size. */
async function canMake(size: Size, rate: Rate, how: How): Promise<boolean> {
  if (typeof VideoEncoder === "undefined") return false;
  for (const codec of codecsFor(size, rate, how)) {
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

/** What each codec can do, or who waits to know it. It is asked once for every size and rate. */
const known = new Map<string, boolean | Promise<unknown>>();
const nameOf = (size: Size, rate: Rate, how: How) => `${size} ${rate} ${how.bits} ${how.codec}`;

/** Whether one of these codecs can do it, as far as anybody knows. */
function can(size: Size, rate: Rate, { codec, ...how }: How): boolean | undefined {
  const each = NAMES.filter((name) => codec === "any" || name === codec);
  const all = each.map((codec) => known.get(nameOf(size, rate, { ...how, codec })));
  if (all.includes(true)) return true;
  return all.every((is) => is === false) ? false : undefined;
}

/** Tries these codecs one after another. When any will do, it is enough to know one that can. */
async function ask(size: Size, rate: Rate, { codec, ...rest }: How): Promise<void> {
  for (const name of NAMES) {
    if (codec !== "any" && name !== codec) continue;
    const how = { ...rest, codec: name };
    const key = nameOf(size, rate, how);
    const asked = known.get(key) ?? canMake(size, rate, how).then((is) => known.set(key, is));
    if (!known.has(key)) known.set(key, asked);
    await asked;
    if (known.get(key) === true) return;
  }
}

/** The sizes for a video. What nobody knows yet can be done. */
export function videoSizes(film: Size, rate: Rate, side: number, all: Shorter, how: How): Choice[] {
  return sizesFor(film, side, all, (size) => can(size, rate, how) !== false);
}

/** Comes back when all is known that these sizes depend on. */
export async function askEncoder(
  film: Size,
  rate: Rate,
  side: number,
  all: Shorter,
  how: How,
): Promise<void> {
  const missing: Size[] = [];
  sizesFor(film, side, all, (size) => {
    const is = can(size, rate, how);
    if (is === undefined) missing.push(size);
    return is !== false;
  });
  const [size] = missing;
  if (!size) return;
  await ask(size, rate, how);
  return askEncoder(film, rate, side, all, how);
}

/** Why a codec cannot be used for a video of this size, for each that is known not to work. */
export function whyNot(size: Size, rate: Rate, how: How): string {
  if (can(size, rate, how) !== false) return "";
  if (typeof VideoEncoder === "undefined") return "this browser has no encoder";
  return `this browser cannot make it with ${size.join(" × ")} points`;
}

/** Finds that out for all of them, one after another. */
export async function askCodecs(size: Size, rate: Rate, how: How): Promise<void> {
  for (const codec of NAMES) await ask(size, rate, { ...how, codec });
}

export function bytesOf(all: AllowSharedBufferSource): Uint8Array {
  if (!ArrayBuffer.isView(all)) return new Uint8Array(all);
  return new Uint8Array(all.buffer, all.byteOffset, all.byteLength);
}
