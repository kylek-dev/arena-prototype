const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .replace(/[\u2018\u2019]/g, "'")
    .toLowerCase();

/** Whether every word of `query` is in one of `texts`, in any order and
 * whatever the case or the accents. Nothing asked for matches everything. */
export function matches(query: string, ...texts: (string | null | undefined)[]): boolean {
  const text = plain(texts.filter(Boolean).join("\n"));
  return plain(query)
    .split(/\s+/)
    .every((word) => text.includes(word));
}
