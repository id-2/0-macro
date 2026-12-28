export type SearchPage = {
  href: string;
  title: string;
  context: string;
  text: string;
};

function words(value: string): string[] {
  return (
    value
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[\u0300-\u036f]/g, '')
      .match(/[\p{L}\p{N}]+/gu) ?? []
  );
}

// Words that carry no topic, so «как пригласить команду» still finds the page.
const FILLER = new Set(
  'как где что кто чем и или в во на с со к для по из у о об мне я the a an to in on of how do i my is'.split(
    ' '
  )
);

/** Russian endings change with the case: «команду» has to find «команда». */
function stem(word: string): string {
  return /^\p{Script=Cyrillic}{6,}$/u.test(word) ? word.slice(0, -2) : word;
}

// Same one-edit tolerance as the app's Settings search, without its app imports.
function nearWord(a: string, b: string): boolean {
  if (a.length < 4 || Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  if (a.length === b.length) {
    return (
      a.slice(i + 1) === b.slice(i + 1) ||
      (a[i] === b[i + 1] &&
        a[i + 1] === b[i] &&
        a.slice(i + 2) === b.slice(i + 2))
    );
  }
  return a.length > b.length
    ? a.slice(i + 1) === b.slice(i)
    : a.slice(i) === b.slice(i + 1);
}

function matchWord(query: string, candidate: string, fuzzy: boolean): number {
  if (query === candidate) return 12;
  if (candidate.startsWith(query)) return 9;
  if (query.length >= 3 && candidate.includes(query)) return 6;
  if (candidate.startsWith(stem(query))) return 5;
  return fuzzy && nearWord(query, candidate) ? 4 : 0;
}

export function createPageSearch(pages: readonly SearchPage[]) {
  const index = pages.map((page) => ({
    page,
    title: words(page.title),
    context: words(page.context),
    text: [...new Set(words(page.text))],
  }));
  return (query: string): SearchPage[] => {
    const all = words(query);
    const topics = all.filter((word) => !FILLER.has(word));
    const tokens = topics.length ? topics : all;
    if (!tokens.length) return [];
    return index
      .map(({ page, title, context, text }) => {
        const scores = tokens.map((token) =>
          Math.max(
            0,
            ...title.map((word) => matchWord(token, word, true) * 4),
            ...context.map((word) => matchWord(token, word, false) * 2),
            ...text.map((word) => matchWord(token, word, false))
          )
        );
        return {
          page,
          score: scores.every(Boolean) ? scores.reduce((a, b) => a + b, 0) : 0,
        };
      })
      .filter(({ score }) => score > 0)
      .sort(
        (a, b) => b.score - a.score || a.page.title.localeCompare(b.page.title)
      )
      .slice(0, 8)
      .map(({ page }) => page);
  };
}
