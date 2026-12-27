/** The pipeline a quick action returns to: the last one opened, else the first. */
export function pipelineToOpen<T extends { id: string }>(
  pipelines: readonly T[],
  lastOpened: string | undefined
): T | undefined {
  return pipelines.find((one) => one.id === lastOpened) ?? pipelines[0];
}
