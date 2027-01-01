import type { Letter } from "@kopfkino/ui";

const INITIALS = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ";
const FINALS = [..." ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ"];
/** A keyboard makes one letter of two that are typed one after the other. */
const PAIRS = Object.fromEntries(
  "ㄳㄱㅅ ㄵㄴㅈ ㄶㄴㅎ ㄺㄹㄱ ㄻㄹㅁ ㄼㄹㅂ ㄽㄹㅅ ㄾㄹㅌ ㄿㄹㅍ ㅀㄹㅎ ㅄㅂㅅ"
    .split(" ")
    .map((all) => [all[0], all.slice(1)]),
) as Record<string, string>;
const GA = 0xac00;
/** So many syllables begin with the same consonant, and so many also have the same vowel. */
const [SAME_INITIAL, SAME_VOWEL] = [588, 28];

const range = (from: number, count: number) =>
  `[${String.fromCharCode(from)}-${String.fromCharCode(from + count - 1)}]`;

const plain = (letter: string) => letter.replace(/[\\^$.*+?()[\]{}|]/, "\\$&");

/** Every syllable that begins with this consonant, or the consonant alone. */
function beginning(initial: string): string {
  const at = INITIALS.indexOf(initial);
  return at < 0 ? initial : `(?:${initial}|${range(GA + at * SAME_INITIAL, SAME_INITIAL)})`;
}

/** What the last syllable can still become while it is typed. */
function growing(syllable: string): string {
  const code = syllable.charCodeAt(0) - GA;
  if (code < 0 || code >= INITIALS.length * SAME_INITIAL) return plain(syllable);
  const final = code % SAME_VOWEL;
  const open = GA + code - final;
  // Some vowels become others when one more is typed, and these come right after them.
  const vowel = Math.floor((code % SAME_INITIAL) / SAME_VOWEL);
  if (final === 0) return range(open, SAME_VOWEL * ({ 8: 4, 13: 4, 18: 2 }[vowel] ?? 1));
  // The consonant below can belong to the next syllable, and of two only the second one.
  const is = FINALS[final] ?? "";
  const [stays, goes = is] = PAIRS[is] ?? "";
  const before = goes === is ? open : open + FINALS.indexOf(stays ?? "");
  const pairs = FINALS.flatMap((pair, at) =>
    PAIRS[pair]?.[0] === is ? [String.fromCharCode(open + at)] : [],
  );
  return `(?:[${syllable}${pairs.join("")}]|${String.fromCharCode(before)}${beginning(goes)})`;
}

const VOWELS = "ㅏ ㅐ ㅑ ㅒ ㅓ ㅔ ㅕ ㅖ ㅗ ㅗㅏ ㅗㅐ ㅗㅣ ㅛ ㅜ ㅜㅓ ㅜㅔ ㅜㅣ ㅠ ㅡ ㅡㅣ ㅣ".split(
  " ",
);
/** What a Korean keyboard writes where a Latin one has A to Z, and what it does with Shift. */
const PLACES = "ㅁㅠㅊㅇㄷㄹㅎㅗㅑㅓㅏㅣㅡㅜㅐㅔㅂㄱㄴㅅㅕㅍㅈㅌㅛㅋ";
const SHIFTED: Record<string, string> = {
  ...{ ㅂ: "ㅃ", ㅈ: "ㅉ", ㄷ: "ㄸ", ㄱ: "ㄲ", ㅅ: "ㅆ" },
  ...{ ㅐ: "ㅒ", ㅔ: "ㅖ" },
};

/** The keys that write a text, one after the other, without any space. */
function spelled(text: string): string {
  return text.toLowerCase().replace(/\s|[가-힣]/g, (letter) => {
    const at = letter.charCodeAt(0) - GA;
    if (at < 0) return "";
    const final = FINALS[at % SAME_VOWEL] ?? "";
    return [
      INITIALS[Math.floor(at / SAME_INITIAL)],
      VOWELS[Math.floor((at % SAME_INITIAL) / SAME_VOWEL)],
      PAIRS[final] ?? final.trim(),
    ].join("");
  });
}

/**
 * The first of the texts that begins with these keys, or -1. When none does, somebody may have
 * the other keyboard on: then what is written at their places counts.
 */
export function typedAt(texts: string[], typed: Letter[]): number {
  const latin = typed.map(({ key, code }) => /^Key([A-Z])$/.exec(code)?.[1]?.toLowerCase() ?? key);
  const korean = latin.map((letter, at) => {
    const is = PLACES[letter.charCodeAt(0) - 97] ?? letter;
    return typed[at]?.shiftKey ? (SHIFTED[is] ?? is) : is;
  });
  const all = texts.map(spelled);
  for (const keys of [typed.map(({ key }) => key), korean, latin]) {
    const at = all.findIndex((text) => text.startsWith(spelled(keys.join(""))));
    if (at >= 0) return at;
  }
  return -1;
}

/** What was typed lately, ready to look for. */
const ready = new Map<string, RegExp>();

/**
 * Where in a text something is that may still be typed, or -1. A consonant alone stands for
 * every syllable that begins with it, so `ㅅㅈ` and `상ㅈ` are both in `상자`.
 */
export function hangulAt(text: string, query: string): number {
  // Only letters of Hangul can still become other ones.
  if (/^[ -~]*$/.test(query)) return text.indexOf(query);
  let is = ready.get(query);
  if (!is) {
    const letters = [...query].flatMap((letter) => [...(PAIRS[letter] ?? letter)]);
    const parts = letters.map((letter, at) => {
      if (INITIALS.includes(letter)) return beginning(letter);
      return at === letters.length - 1 ? growing(letter) : plain(letter);
    });
    is = new RegExp(parts.join(""));
    if (ready.size > 100) ready.clear();
    ready.set(query, is);
  }
  return text.search(is);
}
