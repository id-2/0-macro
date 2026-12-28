import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import type { ErrorResponseHandler } from '@core/util/safeFetch';
import type { SuggestedEdit } from './generated/schemas/suggestedEdit';
import type { SuggestedEditDecision } from './generated/schemas/suggestedEditDecision';
import type { SuggestedEditFailure } from './generated/schemas/suggestedEditFailure';
import type { SuggestedEditFailureCode } from './generated/schemas/suggestedEditFailureCode';
import type { SuggestedEditList } from './generated/schemas/suggestedEditList';

export type { SuggestedEdit, SuggestedEditDecision, SuggestedEditFailureCode };

const refusal: ErrorResponseHandler<SuggestedEditFailureCode> = async (
  response
) => {
  const failure: Partial<SuggestedEditFailure> | null = await response
    .json()
    .catch(() => null);
  if (failure?.error)
    return { code: failure.error, message: failure.message ?? '' };
  return {
    code: 'HTTP_ERROR',
    message: `HTTP error! status: ${response.status}`,
  };
};

const documentUrl = (documentId: string) =>
  `${SERVER_HOSTS['document-storage-service']}/documents/${encodeURIComponent(documentId)}`;

/** Edits agents suggest for the text a document discussion is on. */
export const suggestedEditsClient = {
  async list(documentId: string, rootId: string): Promise<SuggestedEdit[]> {
    const { items } = await throwOnErr(() =>
      fetchWithToken<SuggestedEditList>(
        `${documentUrl(documentId)}/discussions/${encodeURIComponent(rootId)}/suggested-edits`
      )
    );
    return items;
  },
  /** Throws a `ThrownResultError` with a `SuggestedEditFailureCode`. */
  decide(
    documentId: string,
    messageId: string,
    decision: SuggestedEditDecision
  ): Promise<SuggestedEdit> {
    return throwOnErr(() =>
      fetchWithToken<SuggestedEdit, SuggestedEditFailureCode>(
        `${documentUrl(documentId)}/suggested-edits/${encodeURIComponent(messageId)}/decision`,
        {
          method: 'POST',
          body: JSON.stringify({ decision }),
          // Programs are refused, and an API credential counts as one.
          personalSession: true,
          errorResponseHandler: refusal,
        }
      )
    );
  },
};
