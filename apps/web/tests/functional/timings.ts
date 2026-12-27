/** The spread of a set of timings, in milliseconds to one decimal. */
export function summary(samples: number[]) {
  const sorted = samples.toSorted((a, b) => a - b);
  const at = (q: number) =>
    Math.round(sorted[Math.ceil(q * sorted.length) - 1] * 10) / 10;
  return { n: sorted.length, p50: at(0.5), p95: at(0.95), max: at(1) };
}
