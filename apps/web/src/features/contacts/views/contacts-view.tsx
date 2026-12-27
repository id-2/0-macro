import type { SearchedContactPerson } from '@app/lib/service-clients/service-contacts/client';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  onCleanup,
  onMount,
  Show,
} from 'solid-js';
import {
  buildContactEntries,
  type ContactEntry,
  type ContactFilter,
  type ContactsSource,
  filterContactEntries,
} from '../queries/contacts-source';

export interface ContactsViewProps {
  source: ContactsSource;
  onComposeEmail?: (email: string) => void;
  writeClipboard?: (value: string) => Promise<void>;
}

const FILTER_TABS: ReadonlyArray<readonly [ContactFilter, string]> = [
  ['all', 'All'],
  ['saved', 'Saved'],
  ['team', 'Team'],
];

function initialsFor(name: string, email: string): string {
  const source = name.trim() || email.trim();
  const parts = source.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0]!.charAt(0)}${parts[1]!.charAt(0)}`.toUpperCase();
  }
  return source.slice(0, 2).toUpperCase();
}

/**
 * Standalone `/app/contacts` personal address book for solo and team users.
 * Works out of the box without requiring an active Team.
 */
export function ContactsView(props: ContactsViewProps) {
  const [savedIds, setSavedIds] = createSignal<string[]>([]);
  const [searchedPeople, setSearchedPeople] = createSignal<
    SearchedContactPerson[]
  >([]);
  const [localNames, setLocalNames] = createSignal<Map<string, string>>(
    new Map()
  );
  const [loading, setLoading] = createSignal(true);
  const [loadError, setLoadError] = createSignal<string | null>(null);

  const [query, setQuery] = createSignal('');
  const [filter, setFilter] = createSignal<ContactFilter>('all');
  const [selectedId, setSelectedId] = createSignal<string | null>(null);

  const [addingOpen, setAddingOpen] = createSignal(false);
  const [draftEmail, setDraftEmail] = createSignal('');
  const [draftName, setDraftName] = createSignal('');
  const [submitting, setSubmitting] = createSignal(false);
  const [formError, setFormError] = createSignal<string | null>(null);
  const [copiedUserId, setCopiedUserId] = createSignal<string | null>(null);

  const loadSavedContacts = async (signal?: AbortSignal) => {
    setLoading(true);
    setLoadError(null);
    try {
      const contacts = await props.source.listSaved(signal);
      if (signal?.aborted) return;
      setSavedIds(contacts);
    } catch (error) {
      if (signal?.aborted) return;
      setLoadError(
        error instanceof Error ? error.message : 'Unable to load contacts.'
      );
    } finally {
      if (!signal?.aborted) {
        setLoading(false);
      }
    }
  };

  onMount(() => {
    const controller = new AbortController();
    onCleanup(() => controller.abort());
    void loadSavedContacts(controller.signal);
  });

  createEffect(() => {
    const currentQuery = query().trim();
    if (currentQuery.length < 2) {
      setSearchedPeople([]);
      return;
    }
    const controller = new AbortController();
    onCleanup(() => controller.abort());
    void props.source
      .searchPeople(currentQuery, controller.signal)
      .then((people) => {
        if (!controller.signal.aborted) {
          setSearchedPeople(people);
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setSearchedPeople([]);
        }
      });
  });

  const allEntries = createMemo<ContactEntry[]>(() =>
    buildContactEntries(savedIds(), searchedPeople(), localNames())
  );

  const visibleEntries = createMemo<ContactEntry[]>(() =>
    filterContactEntries(allEntries(), query(), filter())
  );

  const selectedEntry = createMemo<ContactEntry | undefined>(() => {
    const list = visibleEntries();
    const currentId = selectedId();
    if (currentId) {
      const matched =
        list.find((item) => item.userId === currentId) ??
        allEntries().find((item) => item.userId === currentId);
      if (matched) return matched;
    }
    return list[0];
  });

  const handleAddContact = async (event: SubmitEvent) => {
    event.preventDefault();
    setFormError(null);
    setSubmitting(true);
    try {
      const outcome = await props.source.addContact(draftEmail(), draftName());
      if (!outcome.ok) {
        setFormError(outcome.error);
        return;
      }
      const { entry } = outcome;
      if (draftName().trim()) {
        setLocalNames((prev) => {
          const next = new Map(prev);
          next.set(entry.userId, draftName().trim());
          return next;
        });
      }
      setSavedIds((prev) =>
        prev.includes(entry.userId) ? prev : [...prev, entry.userId]
      );
      setSelectedId(entry.userId);
      setDraftEmail('');
      setDraftName('');
      setAddingOpen(false);
    } finally {
      setSubmitting(false);
    }
  };

  const handleCopyEmail = async (entry: ContactEntry) => {
    const copy =
      props.writeClipboard ??
      ((value: string) => navigator.clipboard.writeText(value));
    await copy(entry.email);
    setCopiedUserId(entry.userId);
  };

  const openAddForm = () => {
    setFormError(null);
    setAddingOpen(true);
  };

  return (
    <div
      class="flex h-full min-h-0 w-full flex-col bg-surface text-ink"
      data-testid="contacts-view"
    >
      <header class="flex flex-wrap items-center justify-between gap-3 border-b border-edge-muted px-6 py-4">
        <div class="flex items-center gap-2.5">
          <h1 class="text-base font-semibold tracking-tight">Contacts</h1>
          <span
            class="rounded-full bg-surface-subtle px-2 py-0.5 text-xs text-ink-muted"
            data-testid="contacts-count"
          >
            {allEntries().length}
          </span>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <input
            type="search"
            aria-label="Search contacts"
            placeholder="Search by name or email..."
            value={query()}
            onInput={(event) => setQuery(event.currentTarget.value)}
            class="h-8 w-64 rounded-md border border-edge-muted bg-surface-subtle px-3 text-sm text-ink placeholder:text-ink-muted focus:border-ink focus:outline-none"
          />

          <div
            class="inline-flex rounded-md border border-edge-muted bg-surface-subtle p-0.5 text-xs"
            role="tablist"
            aria-label="Contact filters"
          >
            <For each={FILTER_TABS}>
              {([key, label]) => (
                <button
                  type="button"
                  role="tab"
                  aria-selected={filter() === key}
                  onClick={() => setFilter(key)}
                  class={`rounded px-2.5 py-1 transition-colors ${
                    filter() === key
                      ? 'bg-surface font-medium text-ink shadow-xs'
                      : 'text-ink-muted hover:text-ink'
                  }`}
                >
                  {label}
                </button>
              )}
            </For>
          </div>

          <button
            type="button"
            onClick={() =>
              addingOpen() ? setAddingOpen(false) : openAddForm()
            }
            class="h-8 rounded-md bg-ink px-3 text-xs font-medium text-surface hover:opacity-90"
          >
            {addingOpen() ? 'Close' : 'Add contact'}
          </button>
        </div>
      </header>

      <Show when={addingOpen()}>
        <form
          onSubmit={(event) => void handleAddContact(event)}
          class="flex flex-wrap items-end gap-3 border-b border-edge-muted bg-surface-subtle/50 px-6 py-3"
          data-testid="add-contact-form"
        >
          <label class="flex flex-col gap-1 text-xs text-ink-muted">
            <span>Email address</span>
            <input
              type="text"
              aria-label="Contact email"
              placeholder="person@example.com"
              value={draftEmail()}
              onInput={(event) => {
                setDraftEmail(event.currentTarget.value);
                if (formError()) setFormError(null);
              }}
              class="h-8 w-64 rounded-md border border-edge-muted bg-surface px-2.5 text-sm text-ink focus:border-ink focus:outline-none"
            />
          </label>

          <label class="flex flex-col gap-1 text-xs text-ink-muted">
            <span>Display name (optional)</span>
            <input
              type="text"
              aria-label="Display name"
              placeholder="Alex Rivera"
              value={draftName()}
              onInput={(event) => setDraftName(event.currentTarget.value)}
              class="h-8 w-52 rounded-md border border-edge-muted bg-surface px-2.5 text-sm text-ink focus:border-ink focus:outline-none"
            />
          </label>

          <button
            type="submit"
            disabled={submitting()}
            class="h-8 rounded-md bg-ink px-3 text-xs font-medium text-surface disabled:opacity-50"
          >
            {submitting() ? 'Saving...' : 'Save contact'}
          </button>

          <Show when={formError()}>
            {(message) => (
              <p role="alert" class="text-xs text-danger">
                {message()}
              </p>
            )}
          </Show>
        </form>
      </Show>

      <div class="flex min-h-0 flex-1">
        <Show
          when={!loading()}
          fallback={
            <div
              class="flex flex-1 items-center justify-center p-8 text-sm text-ink-muted"
              data-testid="contacts-loading"
            >
              Loading contacts...
            </div>
          }
        >
          <Show
            when={!loadError()}
            fallback={
              <div
                class="flex flex-1 flex-col items-center justify-center gap-3 p-8 text-center"
                data-testid="contacts-error"
              >
                <p class="text-sm text-ink">{loadError()}</p>
                <button
                  type="button"
                  onClick={() => void loadSavedContacts()}
                  class="rounded-md border border-edge-muted px-3 py-1.5 text-xs font-medium text-ink"
                >
                  Retry
                </button>
              </div>
            }
          >
            <Show
              when={visibleEntries().length > 0}
              fallback={
                <div
                  class="flex flex-1 flex-col items-center justify-center gap-3 p-10 text-center"
                  data-testid="contacts-empty"
                >
                  <Show
                    when={allEntries().length === 0 && !query().trim()}
                    fallback={
                      <>
                        <h2 class="text-sm font-medium text-ink">
                          No matching contacts
                        </h2>
                        <p class="max-w-sm text-xs text-ink-muted">
                          Try another search term or add a new contact by email.
                        </p>
                      </>
                    }
                  >
                    <h2 class="text-sm font-medium text-ink">
                      Your personal address book is empty
                    </h2>
                    <p class="max-w-md text-xs text-ink-muted">
                      Save people by email address to keep their contact details
                      ready across Mail, Calendar, and Chat, with or without a
                      team.
                    </p>
                    <button
                      type="button"
                      onClick={openAddForm}
                      class="mt-1 rounded-md bg-ink px-3.5 py-1.5 text-xs font-medium text-surface"
                    >
                      Add your first contact
                    </button>
                  </Show>
                </div>
              }
            >
              <aside
                aria-label="Contact list"
                class="w-80 shrink-0 overflow-y-auto border-r border-edge-muted"
              >
                <ul class="divide-y divide-edge-muted">
                  <For each={visibleEntries()}>
                    {(entry) => {
                      const isActive = () =>
                        selectedEntry()?.userId === entry.userId;
                      return (
                        <li>
                          <button
                            type="button"
                            onClick={() => setSelectedId(entry.userId)}
                            aria-current={isActive() ? 'true' : undefined}
                            class={`flex w-full items-center gap-3 px-4 py-3 text-left transition-colors ${
                              isActive()
                                ? 'bg-surface-subtle'
                                : 'hover:bg-surface-subtle/60'
                            }`}
                          >
                            <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-surface-subtle text-xs font-semibold text-ink">
                              {initialsFor(entry.displayName, entry.email)}
                            </span>
                            <span class="min-w-0 flex-1">
                              <span class="block truncate text-sm font-medium text-ink">
                                {entry.displayName}
                              </span>
                              <span class="block truncate text-xs text-ink-muted">
                                {entry.email}
                              </span>
                            </span>
                            <Show when={entry.isTeammate}>
                              <span class="rounded bg-surface-subtle px-1.5 py-0.5 text-[10px] font-medium text-ink-muted">
                                Team
                              </span>
                            </Show>
                          </button>
                        </li>
                      );
                    }}
                  </For>
                </ul>
              </aside>

              <section
                aria-label="Contact details"
                class="flex flex-1 flex-col overflow-y-auto p-6"
              >
                <Show when={selectedEntry()}>
                  {(active) => (
                    <div
                      class="max-w-lg space-y-5"
                      data-testid="contact-detail"
                    >
                      <div class="flex items-center gap-4">
                        <div class="flex h-12 w-12 items-center justify-center rounded-full bg-surface-subtle text-base font-semibold text-ink">
                          {initialsFor(active().displayName, active().email)}
                        </div>
                        <div class="min-w-0">
                          <h2 class="truncate text-lg font-semibold text-ink">
                            {active().displayName}
                          </h2>
                          <p class="truncate text-sm text-ink-muted">
                            {active().email}
                          </p>
                        </div>
                      </div>

                      <div class="flex flex-wrap gap-2">
                        <Show when={active().isSaved}>
                          <span class="rounded-full border border-edge-muted px-2.5 py-0.5 text-xs text-ink-muted">
                            Saved contact
                          </span>
                        </Show>
                        <Show when={active().isTeammate}>
                          <span class="rounded-full border border-edge-muted px-2.5 py-0.5 text-xs text-ink-muted">
                            Teammate
                          </span>
                        </Show>
                      </div>

                      <dl class="space-y-3 rounded-lg border border-edge-muted p-4 text-xs">
                        <div class="flex justify-between gap-4">
                          <dt class="text-ink-muted">Email</dt>
                          <dd class="font-medium text-ink">{active().email}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                          <dt class="text-ink-muted">Identity</dt>
                          <dd class="font-mono text-ink-muted">
                            {active().userId}
                          </dd>
                        </div>
                      </dl>

                      <div class="flex flex-wrap items-center gap-2">
                        <button
                          type="button"
                          onClick={() => void handleCopyEmail(active())}
                          class="rounded-md border border-edge-muted px-3 py-1.5 text-xs font-medium text-ink hover:bg-surface-subtle"
                        >
                          {copiedUserId() === active().userId
                            ? 'Copied'
                            : 'Copy email'}
                        </button>

                        <button
                          type="button"
                          onClick={() => {
                            if (props.onComposeEmail) {
                              props.onComposeEmail(active().email);
                            } else {
                              window.location.assign(
                                `mailto:${encodeURIComponent(active().email)}`
                              );
                            }
                          }}
                          class="rounded-md bg-ink px-3 py-1.5 text-xs font-medium text-surface hover:opacity-90"
                        >
                          Send email
                        </button>

                        <Show when={!active().isSaved}>
                          <button
                            type="button"
                            onClick={() => {
                              void props.source
                                .addContact(
                                  active().email,
                                  active().displayName
                                )
                                .then((outcome) => {
                                  if (outcome.ok) {
                                    setSavedIds((prev) =>
                                      prev.includes(outcome.entry.userId)
                                        ? prev
                                        : [...prev, outcome.entry.userId]
                                    );
                                  }
                                });
                            }}
                            class="rounded-md border border-edge-muted px-3 py-1.5 text-xs font-medium text-ink hover:bg-surface-subtle"
                          >
                            Save to contacts
                          </button>
                        </Show>
                      </div>
                    </div>
                  )}
                </Show>
              </section>
            </Show>
          </Show>
        </Show>
      </div>
    </div>
  );
}
