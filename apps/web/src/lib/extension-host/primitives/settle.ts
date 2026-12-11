/**
 * Runs package code with a time cap and never throws. The host is the one
 * place that must survive any package failure, so this is its only try/catch.
 */
export type Settled<T> =
  | { ok: true; value: T }
  | { ok: false; timeout: boolean; error: unknown };

export async function settle<T>(
  work: () => T | Promise<T>,
  capMs: number
): Promise<Settled<T>> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<Settled<T>>((resolve) => {
    timer = setTimeout(
      () => resolve({ ok: false, timeout: true, error: undefined }),
      capMs
    );
  });
  const run = (async (): Promise<Settled<T>> => {
    try {
      return { ok: true, value: await work() };
    } catch (error) {
      return { ok: false, timeout: false, error };
    }
  })();
  const result = await Promise.race([run, timeout]);
  clearTimeout(timer);
  return result;
}
