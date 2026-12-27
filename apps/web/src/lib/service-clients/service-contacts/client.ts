import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { ok } from 'neverthrow';

export interface GetContactsResponse {
  contacts: string[];
}

export interface SearchedContactPerson {
  userId: string;
  name: string | null;
  isTeammate: boolean;
  isAgent: boolean;
  lists: string[];
}

export interface SearchContactsResponse {
  people: SearchedContactPerson[];
}

const SIMPLE_EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/**
 * Normalizes a raw email (`person@example.com`) or Rox principal
 * (`macro|person@example.com`) into a validated lowercase contact identity.
 */
export function normalizeContactPrincipal(
  rawInput: string
): { userId: string; email: string } | null {
  const trimmed = rawInput.trim().toLowerCase();
  if (!trimmed) return null;
  const email = trimmed.startsWith('macro|')
    ? trimmed.slice('macro|'.length).trim()
    : trimmed;
  if (!SIMPLE_EMAIL_PATTERN.test(email)) return null;
  return {
    userId: `macro|${email}`,
    email,
  };
}

/** Extracts the readable email address from a `macro|<email>` user ID. */
export function emailFromContactUserId(userId: string): string {
  const trimmed = userId.trim();
  return trimmed.toLowerCase().startsWith('macro|')
    ? trimmed.slice('macro|'.length)
    : trimmed;
}

export const contactsClient = {
  async listContacts(signal?: AbortSignal): Promise<string[]> {
    const result = await fetchWithToken<GetContactsResponse | null>(
      `${SERVER_HOSTS.contacts}/contacts`,
      {
        method: 'GET',
        signal,
      }
    );
    if (result.isOk()) {
      return result.value?.contacts ?? [];
    }
    // `GET /contacts` returns HTTP 404 when a brand-new account has zero saved contacts.
    if (
      result.error.some(
        (err) => err.code === 'NOT_FOUND' || err.message?.includes('404')
      )
    ) {
      return [];
    }
    const [{ code, message }] = result.error;
    throw new Error(`Failed to load contacts: ${code} - ${message}`);
  },

  async searchContacts(
    query: string,
    limit = 50,
    signal?: AbortSignal
  ): Promise<SearchedContactPerson[]> {
    const trimmed = query.trim();
    if (trimmed.length < 2) return [];
    const params = new URLSearchParams({
      query: trimmed,
      limit: String(limit),
    });
    const result = await fetchWithToken<SearchContactsResponse>(
      `${SERVER_HOSTS.contacts}/contacts/search?${params.toString()}`,
      {
        method: 'GET',
        signal,
      }
    );
    if (result.isOk()) {
      return result.value?.people ?? [];
    }
    const [{ code, message }] = result.error;
    throw new Error(`Failed to search contacts: ${code} - ${message}`);
  },

  async addContact(userId: string) {
    const result = await fetchWithToken(`${SERVER_HOSTS.contacts}/contacts`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ user_id: userId }),
    });
    if (result.isOk()) {
      return ok(undefined);
    }
    return result;
  },
};
