import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, cn } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../primitives';
import {
  ScopeOwnershipNotice,
  useAccountScope,
  useScopedDraft,
  useScopedQuery,
} from './AccountScopeContext';
import type { ContactItem, ContactTab } from './types';
import { projectSafeContact } from './types';

const CONTACT_TABS: readonly ContactTab[] = [
  'all',
  'friends',
  'requests',
  'following',
  'blocked',
];

function tabLabel(tab: ContactTab): string {
  switch (tab) {
    case 'all':
      return t('roxAccount.contactsTabAll');
    case 'friends':
      return t('roxAccount.contactsTabFriends');
    case 'requests':
      return t('roxAccount.contactsTabRequests');
    case 'following':
      return t('roxAccount.contactsTabFollowing');
    case 'blocked':
      return t('roxAccount.contactsTabBlocked');
  }
}

export type ContactsDirectoryProps = {
  onMessageContact?: (contact: ContactItem) => void;
};

/**
 * Standalone Contacts section with keyboard-accessible tabs, @handle/name
 * search, owner-private notes/tags/favorites, and strict hiding of external
 * sign-in emails.
 */
export function ContactsDirectory(props: ContactsDirectoryProps) {
  const scope = useAccountScope();
  const isPersonalScope = () => scope.scopeKind() === 'personal';

  const [activeTab, setActiveTab] = useScopedDraft<ContactTab>(() => 'all');
  const [searchQuery, setSearchQuery] = useScopedDraft(() => '');
  const [selectedContactId, setSelectedContactId] = useScopedDraft<
    string | null
  >(() => null);
  const [noteDraft, setNoteDraft] = useScopedDraft(() => '');
  const [tagDraft, setTagDraft] = useScopedDraft(() => '');
  const [statusNotice, setStatusNotice] = useScopedDraft<string | undefined>(
    () => undefined
  );
  const [busy, setBusy] = createSignal(false);

  const tabRefs = new Map<ContactTab, HTMLButtonElement>();

  const query = useScopedQuery<ContactItem[]>(
    () => `contacts:${searchQuery().trim().toLowerCase()}`,
    async (ctx) => {
      const items = await scope.client().fetchContacts(ctx, searchQuery());
      return items.map(projectSafeContact);
    },
    { enabled: isPersonalScope }
  );

  const filteredContacts = createMemo(() => {
    const items = query.data() ?? [];
    const q = searchQuery().trim().toLowerCase();
    const tab = activeTab();
    return items.filter((contact) => {
      if (tab === 'friends' && contact.relationship !== 'friend') return false;
      if (
        tab === 'requests' &&
        contact.relationship !== 'incoming_request' &&
        contact.relationship !== 'outgoing_request'
      ) {
        return false;
      }
      if (tab === 'following' && contact.relationship !== 'following') {
        return false;
      }
      if (tab === 'blocked' && contact.relationship !== 'blocked') return false;
      if (tab === 'all' && contact.relationship === 'blocked') return false;

      if (!q) return true;
      return (
        contact.handle.toLowerCase().includes(q) ||
        contact.displayName.toLowerCase().includes(q) ||
        contact.personalNote.toLowerCase().includes(q) ||
        contact.personalTags.some((tag) => tag.toLowerCase().includes(q))
      );
    });
  });

  const selectedContact = createMemo(() => {
    const id = selectedContactId();
    if (!id) return undefined;
    return (query.data() ?? []).find((c) => c.id === id);
  });

  const openContact = (contact: ContactItem) => {
    setSelectedContactId(contact.id);
    setNoteDraft(contact.personalNote);
    setTagDraft('');
    setStatusNotice(undefined);
  };

  const handleTabKeyDown = (event: KeyboardEvent, current: ContactTab) => {
    const idx = CONTACT_TABS.indexOf(current);
    let nextIdx: number | undefined;
    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
      nextIdx = (idx + 1) % CONTACT_TABS.length;
    } else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
      nextIdx = (idx - 1 + CONTACT_TABS.length) % CONTACT_TABS.length;
    } else if (event.key === 'Home') {
      nextIdx = 0;
    } else if (event.key === 'End') {
      nextIdx = CONTACT_TABS.length - 1;
    } else if (event.key === 'Escape') {
      setSelectedContactId(null);
      return;
    }
    if (nextIdx !== undefined) {
      event.preventDefault();
      const target = CONTACT_TABS[nextIdx];
      if (target) {
        setActiveTab(target);
        tabRefs.get(target)?.focus();
      }
    }
  };

  const updateLocalContact = (updated: ContactItem) => {
    const safe = projectSafeContact(updated);
    const current = query.data() ?? [];
    query.mutateLocal(
      current.map((item) => (item.id === safe.id ? safe : item))
    );
  };

  const handleSaveNote = async (contact: ContactItem) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .updateContactPersonalData(req.context, contact.id, {
          personalNote: noteDraft(),
        });
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        updateLocalContact(updated);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleAddTag = async (contact: ContactItem) => {
    const tag = tagDraft().trim();
    if (!tag || contact.personalTags.includes(tag) || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .updateContactPersonalData(req.context, contact.id, {
          personalTags: [...contact.personalTags, tag],
        });
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        updateLocalContact(updated);
        setTagDraft('');
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleToggleFavorite = async (contact: ContactItem) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .updateContactPersonalData(req.context, contact.id, {
          favorite: !contact.favorite,
        });
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        updateLocalContact(updated);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRelationship = async (
    contact: ContactItem,
    action:
      | 'add_friend'
      | 'accept_friend'
      | 'remove_friend'
      | 'block'
      | 'unblock'
  ) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .updateContactRelationship(req.context, contact.id, action);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        updateLocalContact(updated);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleReport = async (contact: ContactItem) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      await scope
        .client()
        .reportContact(req.context, contact.id, 'user_report');
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        setStatusNotice(
          t('roxAccount.contactsReportedToast', {
            handle: `@${contact.handle}`,
          })
        );
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  return (
    <SettingsPage
      title={t('roxAccount.contactsTitle')}
      description={t('roxAccount.contactsDescription')}
      signpost={
        <div class="flex flex-col gap-1">
          <ScopeOwnershipNotice />
          <span class="text-xs text-ink-extra-muted">
            {t('roxAccount.contactsExternalEmailHidden')}
          </span>
        </div>
      }
    >
      <Show
        when={isPersonalScope()}
        fallback={
          <SettingsCard>
            <div class="p-4 text-sm text-ink-muted">
              {t('roxAccount.teamWorkspacePrivacyGuarantee')}
            </div>
          </SettingsCard>
        }
      >
        <div class="flex flex-col gap-3">
          <div
            role="tablist"
            aria-label={t('roxAccount.contactsTitle')}
            class="flex flex-wrap gap-1 rounded-xl border border-edge-muted bg-ink/4 p-1"
          >
            <For each={CONTACT_TABS}>
              {(tab) => (
                <button
                  ref={(el) => tabRefs.set(tab, el)}
                  type="button"
                  role="tab"
                  aria-selected={activeTab() === tab}
                  tabIndex={activeTab() === tab ? 0 : -1}
                  onClick={() => setActiveTab(tab)}
                  onKeyDown={(event) => handleTabKeyDown(event, tab)}
                  class={cn(
                    'rounded-lg px-3 py-1.5 text-xs font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-accent',
                    activeTab() === tab
                      ? 'bg-panel text-ink shadow-xs'
                      : 'text-ink-muted hover:text-ink'
                  )}
                >
                  {tabLabel(tab)}
                </button>
              )}
            </For>
          </div>

          <input
            type="search"
            aria-label={t('roxAccount.contactsSearchPlaceholder')}
            placeholder={t('roxAccount.contactsSearchPlaceholder')}
            class="settings-input w-full"
            value={searchQuery()}
            onInput={(event) => setSearchQuery(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                setSearchQuery('');
              }
            }}
          />
        </div>

        <Show when={statusNotice()}>
          {(notice) => (
            <div
              role="status"
              class="rounded-lg border border-edge-muted bg-accent-bg px-3 py-2 text-xs text-accent"
            >
              {notice()}
            </div>
          )}
        </Show>

        <SettingsCard>
          <Show when={query.loading()}>
            <div role="status" class="px-4 py-3 text-sm text-ink-muted">
              {t('roxAccount.statusLoading')}
            </div>
          </Show>

          <For
            each={filteredContacts()}
            fallback={
              <Show when={!query.loading()}>
                <SettingsRow label={t('roxAccount.contactsEmpty')} muted />
              </Show>
            }
          >
            {(contact) => (
              <SettingsRow
                stackOnNarrow
                label={
                  <button
                    type="button"
                    class="text-left font-medium text-ink hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
                    onClick={() => openContact(contact)}
                  >
                    {contact.displayName}{' '}
                    <span class="font-normal text-ink-muted">
                      @{contact.handle}
                    </span>
                    <Show when={contact.favorite}>
                      <span class="ml-1.5 rounded bg-accent-bg px-1.5 py-0.5 text-[10px] font-medium text-accent">
                        ★
                      </span>
                    </Show>
                  </button>
                }
                description={
                  <div class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                    <Show when={contact.showRoxEmail && contact.roxEmail}>
                      <span>{contact.roxEmail}</span>
                    </Show>
                    <For each={contact.personalTags}>
                      {(tag) => (
                        <span class="rounded bg-edge-muted px-1.5 py-0.5 text-[10px] text-ink-muted">
                          {tag}
                        </span>
                      )}
                    </For>
                  </div>
                }
              >
                <div class="flex flex-wrap items-center gap-1.5">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      fireAndForget(
                        handleToggleFavorite(contact),
                        'rox-contact-fav'
                      )
                    }
                  >
                    {contact.favorite
                      ? t('roxAccount.contactsUnfavorite')
                      : t('roxAccount.contactsFavorite')}
                  </Button>
                  <Show when={contact.relationship === 'incoming_request'}>
                    <Button
                      variant="primary"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          handleRelationship(contact, 'accept_friend'),
                          'rox-contact-accept'
                        )
                      }
                    >
                      {t('roxAccount.contactsAcceptFriend')}
                    </Button>
                  </Show>
                  <Show
                    when={
                      contact.relationship === 'none' ||
                      contact.relationship === 'following'
                    }
                  >
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          handleRelationship(contact, 'add_friend'),
                          'rox-contact-add-friend'
                        )
                      }
                    >
                      {t('roxAccount.contactsAddFriend')}
                    </Button>
                  </Show>
                  <Show when={contact.relationship === 'friend'}>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          handleRelationship(contact, 'remove_friend'),
                          'rox-contact-remove-friend'
                        )
                      }
                    >
                      {t('roxAccount.contactsRemoveFriend')}
                    </Button>
                  </Show>
                  <Show when={contact.relationship !== 'blocked'}>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => props.onMessageContact?.(contact)}
                    >
                      {t('roxAccount.contactsMessage')}
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          handleReport(contact),
                          'rox-contact-report'
                        )
                      }
                    >
                      {t('roxAccount.contactsReport')}
                    </Button>
                    <Button
                      variant="danger"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          handleRelationship(contact, 'block'),
                          'rox-contact-block'
                        )
                      }
                    >
                      {t('roxAccount.contactsBlock')}
                    </Button>
                  </Show>
                  <Show when={contact.relationship === 'blocked'}>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          handleRelationship(contact, 'unblock'),
                          'rox-contact-unblock'
                        )
                      }
                    >
                      {t('roxAccount.contactsUnblock')}
                    </Button>
                  </Show>
                </div>
              </SettingsRow>
            )}
          </For>
        </SettingsCard>

        <Show when={selectedContact()}>
          {(contact) => (
            <SettingsSection
              title={`${contact().displayName} (@${contact().handle})`}
            >
              <SettingsCard>
                <SettingsRow
                  stackOnNarrow
                  align="start"
                  label={t('roxAccount.contactsPrivateNotesLabel')}
                >
                  <div class="flex w-72 max-w-full flex-col gap-2">
                    <textarea
                      aria-label={t('roxAccount.contactsPrivateNotesLabel')}
                      placeholder={t(
                        'roxAccount.contactsPrivateNotesPlaceholder'
                      )}
                      rows={3}
                      class="settings-input min-h-20 w-full resize-y py-2"
                      value={noteDraft()}
                      onInput={(event) =>
                        setNoteDraft(event.currentTarget.value)
                      }
                    />
                    <div class="flex justify-end">
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy()}
                        onClick={() =>
                          fireAndForget(
                            handleSaveNote(contact()),
                            'rox-contact-save-note'
                          )
                        }
                      >
                        {t('roxAccount.save')}
                      </Button>
                    </div>
                  </div>
                </SettingsRow>
                <SettingsRow
                  stackOnNarrow
                  label={t('roxAccount.contactsTagsLabel')}
                >
                  <form
                    class="flex items-center gap-2"
                    onSubmit={(event) => {
                      event.preventDefault();
                      fireAndForget(
                        handleAddTag(contact()),
                        'rox-contact-add-tag'
                      );
                    }}
                  >
                    <input
                      type="text"
                      aria-label={t('roxAccount.contactsTagsLabel')}
                      placeholder={t('roxAccount.contactsAddTagPlaceholder')}
                      class="settings-input w-44"
                      value={tagDraft()}
                      onInput={(event) =>
                        setTagDraft(event.currentTarget.value)
                      }
                    />
                    <Button type="submit" variant="secondary" size="sm">
                      {t('roxAccount.save')}
                    </Button>
                  </form>
                </SettingsRow>
              </SettingsCard>
            </SettingsSection>
          )}
        </Show>
      </Show>
    </SettingsPage>
  );
}
