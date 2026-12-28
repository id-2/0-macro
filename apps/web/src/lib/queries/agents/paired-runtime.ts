/** The harness slug of an agent on a paired machine, as the server stores it. */
export const PAIRED_RUNTIME_HARNESS = 'roxd';

/**
 * Whether a stored harness slug names a paired machine. The server stores
 * `roxd` and still accepts rows written as `macrod`, the name discovery
 * requests keep.
 */
export function isPairedRuntime(harness: string | null | undefined): boolean {
  return harness === PAIRED_RUNTIME_HARNESS || harness === 'macrod';
}
