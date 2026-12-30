import { type About, TABLE } from "@kopfkino/api/table";
import { type Defaults, defaults } from "../defaults/defaults.ts";
import { type Facts, why } from "../does.ts";
import { hangulAt } from "../hangul.ts";
import { type Way, waysNow } from "./asks.ts";
import synonyms from "./synonyms.json";

/** One line that can be found, with its texts the way they are compared. */
export type Row = {
  id: string;
  way: Way;
  title: { ko: string; en: string };
  name: string;
  titles: Plain[];
};
/** A text without spaces, and where its words began. */
type Plain = { text: string; starts: number[] };
export type Found = { row: Row; no: string | undefined };

const small = (text: string) => text.normalize("NFC").toLowerCase();

function plain(title: string): Plain {
  const words = small(title).split(/\s+/);
  let at = 0;
  const starts = words.map((word) => {
    at += word.length;
    return at - word.length;
  });
  return { text: words.join(""), starts };
}

export const idOf = ({ name, title }: Way) => (title ? `${name} ${title.en}` : name);

/** The lines of the table: one for each name, or one for each way there is to do it. */
export function rowsOf(table: readonly About[], ways: Way[]): Row[] {
  return table.flatMap(({ name, title }) => {
    const own = ways.filter((way) => way.name === name);
    return (own.length ? own : [{ name }]).map((way: Way) => {
      const titles = [way.title, title].flatMap((one) => (one ? [one.ko, one.en] : []));
      const is = { id: idOf(way), way, title: way.title ?? title, name: small(name) };
      return { ...is, titles: titles.map(plain) };
    });
  });
}
let last: { of: Defaults; rows: Row[] } | undefined;
/** All that there are now. What somebody has a name for is among them. */
export function rowsNow(): Row[] {
  const of = defaults.value;
  if (last?.of !== of) last = { of, rows: rowsOf(TABLE, waysNow()) };
  return last.rows;
}

/** The words of other programs, and what to look for instead. */
const OTHERS = Object.entries(synonyms).flatMap(([words, ours]) => {
  const all = ours.map((one) => plain(one).text);
  return words.split(" ").map((word) => [small(word), all] as const);
});
const NONE = 9;

/** How well a line fits one word: 0 is the title itself, and `NONE` is not at all. */
function rank({ titles, name }: Row, word: string, consonants: boolean): number {
  if (name === word) return 0;
  let best = name.includes(word) ? 3 : NONE;
  for (const { text, starts } of titles) {
    const at = hangulAt(text, word);
    if (at < 0) continue;
    // Many words have the same consonants. It is more likely the beginning that is typed.
    if (consonants) return Math.min(best, at === 0 ? 4 : 4.5);
    if (text === word) return 0;
    const begins = () =>
      starts.includes(at) || starts.some((start) => hangulAt(text.slice(start), word) === 0);
    best = Math.min(best, at === 0 ? 1 : best > 2 && begins() ? 2 : 3);
  }
  return best;
}

const LONE = /[ㄱ-ㅎ]/;
/** After everything that was done already. */
const NEVER = 1000;

/**
 * The lines that fit everything that was typed, the best first. Of those that fit equally well
 * come first what can be done now, what was done last, and what has the shorter title.
 */
export function find(rows: Row[], query: string, facts: Facts, recent: string[]): Found[] {
  const typed = small(query).split(/\s+/).filter(Boolean);
  const whole = typed.join("");
  const words = typed.map((word) => {
    const others = OTHERS.filter(([other]) => word.length > 1 && other.startsWith(word));
    return { word, lone: LONE.test(word), ours: others.flatMap(([, ours]) => ours) };
  });
  const language = /[a-z]/.test(whole) ? "en" : "ko";
  const before = new Map(recent.map((id, at) => [id, at]));

  const fit = (row: Row) => {
    const best = rank(row, whole, LONE.test(whole));
    if (best < 2) return best;
    const each = words.map(({ word, lone, ours }) => {
      const is = word === whole ? best : rank(row, word, lone);
      return is === NONE && ours.some((one) => rank(row, one, false) < NONE) ? 5 : is;
    });
    return Math.min(best, Math.max(...each));
  };
  const all: (Found & { order: number })[] = [];
  for (const row of rows) {
    const how = whole ? fit(row) : 0;
    if (how === NONE) continue;
    const no = why(row.way.name, facts, row.way.given);
    const [off, last] = [no ? 1 : 0, before.get(row.id) ?? NEVER];
    // One number, because there can be thousands to sort for every letter that is typed.
    const order = whole ? (how * 2 + off) * 2 * NEVER + last : last * 2 + off;
    all.push({ row, no, order: order * 1000 + (whole ? row.title[language].length : 0) });
  }
  return all.sort((a, b) => a.order - b.order);
}
