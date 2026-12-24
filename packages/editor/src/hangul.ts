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
  if (final === 0) return range(open, SAME_VOWEL);
  // The consonant below can belong to the next syllable, and of two only the second one.
  const is = FINALS[final] ?? "";
  const [stays, goes = is] = PAIRS[is] ?? "";
  const before = goes === is ? open : open + FINALS.indexOf(stays ?? "");
  return `(?:${syllable}|${String.fromCharCode(before)}${beginning(goes)})`;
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
