import {
  contactsClient,
  normalizeContactPrincipal,
} from '@app/lib/service-clients/service-contacts/client';
import { queryOptions } from '@tanstack/solid-query';
import { err, ok, type Result } from 'neverthrow';
import { CONTACT_SEARCH_MIN_LENGTH } from '../core/contact-entries';
import { personalContactsKeys } from './keys';

/** What Contacts asks of the contacts service. */
export type ContactsClient = Pick<
  typeof contactsClient,
  'listContacts' | 'searchContacts' | 'addContact'
>;

const SEARCH_LIMIT = 50;

export const savedContactsQueryOptions = (
  userId: string | undefined,
  client: ContactsClient = contactsClient
) =>
  queryOptions({
    queryKey: personalContactsKeys.saved(userId ?? '').queryKey,
    queryFn: ({ signal }) => client.listContacts(signal),
    enabled: Boolean(userId),
  });

export const contactSearchQueryOptions = (
  userId: string | undefined,
  query: string,
  client: ContactsClient = contactsClient
) =>
  queryOptions({
    queryKey: personalContactsKeys.search(userId ?? '', query).queryKey,
    queryFn: ({ signal }) => client.searchContacts(query, SEARCH_LIMIT, signal),
    enabled: Boolean(userId) && query.length >= CONTACT_SEARCH_MIN_LENGTH,
  });

export type AddContactError =
  | { kind: 'invalid-email' }
  | { kind: 'save-failed' };

/** Saves the person behind an address and answers with their user id. */
export async function addContactByEmail(
  rawInput: string,
  client: ContactsClient = contactsClient
): Promise<Result<string, AddContactError>> {
  const principal = normalizeContactPrincipal(rawInput);
  if (!principal) return err({ kind: 'invalid-email' });
  const saved = await client.addContact(principal.userId);
  return saved.isOk() ? ok(principal.userId) : err({ kind: 'save-failed' });
}
