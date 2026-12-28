import profiles from './request-profiles.json';

export interface RequestMatch {
  id: string;
  reason: string;
}

export function requestWords(text: string): string[] {
  return (
    text
      .toLowerCase()
      .replaceAll('ё', 'е')
      .match(/[\p{L}\p{N}]+/gu) ?? []
  );
}

interface Signal {
  id: string;
  words: string[];
}

// Only the small routing vocabulary is needed while the panel is closed.
const INDEX = new Map<string, Signal[]>();
for (const { id, signals } of profiles) {
  for (const phrase of signals) {
    const words = requestWords(phrase);
    if (!words.length) continue;
    const key = words[0].slice(0, 2);
    const bucket = INDEX.get(key) ?? [];
    bucket.push({ id, words });
    INDEX.set(key, bucket);
  }
}

function matches(token: string, stem: string) {
  // "PR" must not match "PRD", "price", or "product".
  if (/^[a-z0-9]{1,4}$/.test(stem) || stem.length <= 2) return token === stem;
  return token.startsWith(stem);
}

/** Prefer specific phrases, not a count of repeated mentions in pasted text. */
export function matchRequest(draft: string): RequestMatch[] {
  const words = requestWords(draft.slice(0, 4096));
  const scores = new Map<string, { reason: string; score: number }>();
  for (const [at, token] of words.entries()) {
    const explicit = token.toUpperCase();
    if (/^W\d{3}$/.test(explicit) && profiles.some((p) => p.id === explicit)) {
      scores.set(explicit, { reason: explicit, score: 1000 });
    }
    for (const signal of INDEX.get(token.slice(0, 2)) ?? []) {
      const { id, words: phrase } = signal;
      if (!phrase.every((stem, i) => matches(words[at + i] ?? '', stem)))
        continue;
      const score = phrase.length * 10 + Math.min(phrase.join('').length, 20);
      if (score <= (scores.get(id)?.score ?? 0)) continue;
      scores.set(id, {
        score,
        reason: words.slice(at, at + phrase.length).join(' '),
      });
    }
  }
  return [...scores]
    .sort(([, a], [, b]) => b.score - a.score)
    .slice(0, 3)
    .map(([id, { reason }]) => ({ id, reason }));
}
