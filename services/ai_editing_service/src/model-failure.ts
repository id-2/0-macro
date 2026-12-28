import { APICallError, RetryError } from 'ai';

/**
 * Why no model answered, for a caller that shows it to a person. The web client
 * words each code itself (`apps/web/src/features/block-md/queries/ai-edit.ts`).
 */
export type ModelFailureCode = 'ai_timeout' | 'ai_busy' | 'ai_unavailable';

const MESSAGES: Record<ModelFailureCode, string> = {
  ai_timeout: 'The AI model did not answer in time. Try again.',
  ai_busy: 'The AI model is busy. Try again in a minute.',
  ai_unavailable: 'The AI model is unavailable right now. Try again later.',
};

/** The model failure behind `error`, or undefined when the edit failed for a
 *  reason of its own (a bad edit, a lost sync socket). */
export function modelFailure(
  error: unknown
): { code: ModelFailureCode; message: string } | undefined {
  const code = failureCode(error);
  return code && { code, message: MESSAGES[code] };
}

function failureCode(error: unknown): ModelFailureCode | undefined {
  if (!(error instanceof Error)) return undefined;
  if (error.name === 'TimeoutError') return 'ai_timeout';
  if (RetryError.isInstance(error)) return failureCode(error.lastError);
  const cause = failureCode(error.cause);
  if (cause !== undefined || !APICallError.isInstance(error)) return cause;
  if (error.statusCode === 429) return 'ai_busy';
  // These refuse this request, not every request.
  if (
    error.statusCode !== undefined &&
    [400, 413, 422].includes(error.statusCode)
  )
    return undefined;
  return 'ai_unavailable';
}
