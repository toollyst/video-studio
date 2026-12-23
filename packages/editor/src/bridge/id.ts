const LETTERS = "0123456789abcdefghjkmnpqrstvwxyz";

/**
 * A new id that begins with these two letters: a UUIDv7 as 26 letters, the way the engine
 * writes it. Its first part is the time, and 74 bits are chance.
 */
export function newId(
  kind: string,
  time = Date.now(),
  chance = crypto.getRandomValues(new Uint8Array(10)),
): string {
  const random = chance.reduce((all, byte) => (all << 8n) | BigInt(byte), 0n);
  const [high, low] = [(random >> 62n) & 0xfffn, random & 0x3fff_ffff_ffff_ffffn];
  const all = (BigInt(time) << 80n) | (7n << 76n) | (high << 64n) | (2n << 62n) | low;
  const letter = (_: unknown, at: number) => LETTERS[Number((all >> BigInt(5 * (25 - at))) & 31n)];
  return `${kind}_${Array.from({ length: 26 }, letter).join("")}`;
}

/**
 * Whether a placement came with the new project that began with this scene. The engine counts
 * all ids of a new project up from one seed, and no two others are that near to each other.
 */
export function cameWith(scene: string, placement: string): boolean {
  const number = (id: string) =>
    [...id.slice(3)].reduce((all, letter) => (all << 5n) | BigInt(LETTERS.indexOf(letter)), 0n);
  const after = number(placement) - number(scene);
  return after > 0n && after < 16n;
}
