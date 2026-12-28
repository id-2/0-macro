/**
 * Whether a stored harness slug names a paired machine. The server stores
 * `roxd` and still accepts rows written as `macrod`, the name discovery
 * requests keep.
 */
export function isPairedRuntime(harness: string | null | undefined): boolean {
  return harness === 'roxd' || harness === 'macrod';
}
