/** The ratio that `16:9`, `2.39` or `1920/800` means, or nothing. */
export function ratioOf(text: string): number | undefined {
  const [, wide, high = "1"] = /^\s*(\d*\.?\d+)\s*(?:[:/x×]\s*(\d*\.?\d+)\s*)?$/.exec(text) ?? [];
  const ratio = Number(wide) / Number(high);
  return ratio >= 0.05 && ratio <= 20 ? ratio : undefined;
}
