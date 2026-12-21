import type { SearchedContactPerson } from '@app/lib/service-clients/service-contacts/client';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { ok } from 'neverthrow';
import type { ParentProps } from 'solid-js';
import { afterEach, describe, expect, it } from 'vitest';
import {
  type ContactsClientLike,
  createContactsSource,
} from '../queries/contacts-source';
import { ContactsScreen } from '../route-views';

function createContactsHarness(initial?: {
  saved?: string[];
  directory?: SearchedContactPerson[];
}) {
  const saved = [...(initial?.saved ?? [])];
  const directory = [...(initial?.directory ?? [])];
  const addedUserIds: string[] = [];
  const composedTo: string[] = [];
  const copiedValues: string[] = [];

  const client: ContactsClientLike = {
    async listContacts() {
      return [...saved];
    },
    async searchContacts(query: string) {
      const needle = query.trim().toLowerCase();
      return directory.filter(
        (person) =>
          person.userId.toLowerCase().includes(needle) ||
          (person.name?.toLowerCase().includes(needle) ?? false)
      );
    },
    async addContact(userId: string) {
      addedUserIds.push(userId);
      if (!saved.includes(userId)) {
        saved.push(userId);
      }
      return ok(undefined);
    },
  };

  const source = createContactsSource(client);

  return {
    addedUserIds,
    composedTo,
    copiedValues,
    deps: {
      source,
      trackPageView: () => {},
      onComposeEmail: (email: string) => {
        composedTo.push(email);
      },
      writeClipboard: async (value: string) => {
        copiedValues.push(value);
      },
      FrameRoot: (props: ParentProps) => <>{props.children}</>,
      FrameBody: (props: ParentProps) => <>{props.children}</>,
    },
  };
}

afterEach(cleanup);

describe('/app/contacts standalone personal address book', () => {
  it('renders an unblocked personal address book empty state for a solo user without a team', async () => {
    const harness = createContactsHarness({ saved: [] });
    render(() => <ContactsScreen deps={harness.deps} />);

    await waitFor(() => {
      expect(screen.getByTestId('contacts-empty')).toBeTruthy();
    });
    expect(
      screen.getByText('Your personal address book is empty')
    ).toBeTruthy();
    expect(screen.getByTestId('contacts-count').textContent).toBe('0');
  });

  it('validates email input and saves a new personal contact out of the box', async () => {
    const harness = createContactsHarness({ saved: [] });
    render(() => <ContactsScreen deps={harness.deps} />);

    await waitFor(() => {
      expect(
        screen.getByRole('button', { name: 'Add your first contact' })
      ).toBeTruthy();
    });
    fireEvent.click(
      screen.getByRole('button', { name: 'Add your first contact' })
    );

    const emailInput = screen.getByLabelText('Contact email');
    const nameInput = screen.getByLabelText('Display name');

    fireEvent.input(emailInput, { target: { value: 'invalid-email' } });
    fireEvent.submit(screen.getByTestId('add-contact-form'));

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain(
        'Enter a valid email address.'
      );
    });
    expect(harness.addedUserIds).toEqual([]);

    fireEvent.input(emailInput, { target: { value: 'Jordan@Example.com' } });
    fireEvent.input(nameInput, { target: { value: 'Jordan Lee' } });
    fireEvent.submit(screen.getByTestId('add-contact-form'));

    await waitFor(() => {
      expect(screen.getByTestId('contact-detail')).toBeTruthy();
    });
    expect(harness.addedUserIds).toEqual(['macro|jordan@example.com']);
    expect(screen.getByTestId('contacts-count').textContent).toBe('1');
    expect(screen.getAllByText('Jordan Lee').length).toBeGreaterThanOrEqual(1);
    expect(
      screen.getAllByText('jordan@example.com').length
    ).toBeGreaterThanOrEqual(1);

    fireEvent.click(screen.getByRole('button', { name: 'Copy email' }));
    await waitFor(() => {
      expect(harness.copiedValues).toEqual(['jordan@example.com']);
    });

    fireEvent.click(screen.getByRole('button', { name: 'Send email' }));
    expect(harness.composedTo).toEqual(['jordan@example.com']);
  });

  it('searches saved contacts and directory people and filters between All, Saved, and Team', async () => {
    const harness = createContactsHarness({
      saved: ['macro|saved.friend@example.com'],
      directory: [
        {
          userId: 'macro|teammate.sam@example.com',
          name: 'Sam Patel',
          isTeammate: true,
          isAgent: false,
          lists: ['team'],
        },
      ],
    });
    render(() => <ContactsScreen deps={harness.deps} />);

    await waitFor(() => {
      expect(screen.getAllByText('Saved Friend').length).toBeGreaterThanOrEqual(
        1
      );
    });

    const searchInput = screen.getByLabelText('Search contacts');
    fireEvent.input(searchInput, { target: { value: 'sam' } });

    await waitFor(() => {
      expect(screen.getAllByText('Sam Patel').length).toBeGreaterThanOrEqual(1);
    });

    fireEvent.click(screen.getByRole('tab', { name: 'Team' }));
    expect(screen.getAllByText('Sam Patel').length).toBeGreaterThanOrEqual(1);
    expect(screen.queryByText('Saved Friend')).toBeNull();

    fireEvent.click(screen.getByRole('tab', { name: 'Saved' }));
    expect(screen.queryByText('Sam Patel')).toBeNull();
  });
});
