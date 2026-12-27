import { err, ok } from 'neverthrow';
import { describe, expect, it, vi } from 'vitest';
import {
  addContactByEmail,
  type ContactsClient,
  contactSearchQueryOptions,
} from '../queries/contacts-source';

function client(overrides: Partial<ContactsClient> = {}): ContactsClient {
  return {
    listContacts: vi.fn(async () => []),
    searchContacts: vi.fn(async () => []),
    addContact: vi.fn(async () => ok({} as never)),
    ...overrides,
  };
}

describe('addContactByEmail', () => {
  it('saves the person behind an address', async () => {
    const service = client();
    const added = await addContactByEmail(' Ada@Example.com ', service);
    expect(added.isOk() && added.value).toBe('macro|ada@example.com');
    expect(service.addContact).toHaveBeenCalledWith('macro|ada@example.com');
  });

  it('refuses text that is no address without asking the service', async () => {
    const service = client();
    const added = await addContactByEmail('ada', service);
    expect(added.isErr() && added.error).toEqual({ kind: 'invalid-email' });
    expect(service.addContact).not.toHaveBeenCalled();
  });

  it('says when the service did not save', async () => {
    const service = client({
      addContact: vi.fn(async () =>
        err([{ code: 'SERVER_ERROR', message: 'down' }])
      ) as never,
    });
    const added = await addContactByEmail('ada@example.com', service);
    expect(added.isErr() && added.error).toEqual({ kind: 'save-failed' });
  });
});

describe('contactSearchQueryOptions', () => {
  it('waits for two characters and a signed-in viewer', () => {
    expect(contactSearchQueryOptions('u', 'a').enabled).toBe(false);
    expect(contactSearchQueryOptions('u', 'ad').enabled).toBe(true);
    expect(contactSearchQueryOptions(undefined, 'ad').enabled).toBe(false);
  });
});
