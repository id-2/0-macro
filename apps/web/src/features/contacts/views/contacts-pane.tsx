import { ViewSidebar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { UserIcon } from '@core/component/UserIcon';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { getDisplayName, getShownEmailFor, tryRoxId } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import ChatIcon from '@icon/system/regular/chat-circle.svg';
import MoreIcon from '@icon/system/regular/dots-three.svg';
import EmailIcon from '@icon/system/regular/envelope.svg';
import AddIcon from '@icon/system/regular/user-plus.svg';
import { Button, cn, Dropdown, Skeleton, Tabs } from '@ui';
import {
  createMemo,
  createSignal,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { Virtualizer } from 'virtua/solid';
import { AddContactDialog } from '../components/add-contact-dialog';
import {
  CONTACT_FILTERS,
  type ContactEntry,
  type ContactFilter,
} from '../core/contact-entries';
import {
  type ContactList,
  createContactList,
} from '../primitives/create-contact-list';

const CONTACT_ROW_HEIGHT = 48;
const CONTACT_TOUCH_ROW_HEIGHT = 60;

type ContactsPaneProps = {
  /** Above the search, such as the switch back to the chats. */
  top?: JSX.Element;
  /** The person whose conversation is on screen. */
  activeUserId?: string;
  onOpen: (contact: ContactEntry, event: MouseEvent) => void;
  onComposeEmail: (email: string) => void;
};

/**
 * The viewer's contacts as a list beside a conversation: choosing a person
 * opens the chat with them and the list stays where it was.
 */
export function ContactsPane(props: ContactsPaneProps) {
  const list = createContactList();
  const [viewport, setViewport] = createSignal<HTMLDivElement>();
  const [adding, setAdding] = createSignal(false);
  const count = () => list.visible().length;

  const save = async (contact: ContactEntry) => {
    const saved = await list.add(contact.email);
    if (saved.isErr()) toast.failure(t('contacts.saveFailed'));
  };
  const focusRow = (from: Element | undefined, step: 1 | -1) => {
    const rows = [
      ...(viewport()?.querySelectorAll<HTMLElement>('[data-contact-open]') ??
        []),
    ];
    const index = from ? rows.indexOf(from as HTMLElement) + step : 0;
    rows[index]?.focus();
  };

  return (
    <div class="flex min-h-0 flex-1 flex-col touch:pt-(--mobile-content-inset-top)">
      {props.top}
      <div
        class="flex shrink-0 items-center gap-2 px-(--sidebar-gutter) pt-2 touch:px-(--mobile-chrome-gutter)"
        style={{ '--view-search-height': 'var(--sidebar-row-height)' }}
      >
        <div class="min-w-0 flex-1">
          <ViewSidebar.Search
            label={t('contacts.search')}
            value={list.query()}
            onValueChange={list.setQuery}
            focusResults={() => focusRow(undefined, 1)}
            hasResults={() => count() > 0}
          />
        </div>
        <Button
          variant="ghost"
          size="icon-md"
          aria-label={t('contacts.add')}
          tooltip={t('contacts.add')}
          onClick={() => setAdding(true)}
        >
          <AddIcon class="size-4" />
        </Button>
      </div>
      <div class="shrink-0 px-(--sidebar-gutter) pt-2 touch:px-(--mobile-chrome-gutter)">
        <Tabs<ContactFilter>
          aria-label={t('contacts.filters')}
          variant="choices"
          size="sm"
          options={CONTACT_FILTERS.map((value) => ({
            value,
            label: t(`contacts.filter_${value}`),
          }))}
          value={list.filter()}
          onChange={list.setFilter}
        />
      </div>
      <Show when={!list.isLoading()}>
        <p
          role="status"
          class="shrink-0 px-(--sidebar-gutter) pt-3 pb-1 pl-[calc(var(--sidebar-gutter)+var(--sidebar-item-inset))] text-xs text-ink-extra-muted"
        >
          {list.isSearching()
            ? t('contacts.searching')
            : `${t('contacts.count', { count: count() })} · ${t(`contacts.source_${list.filter()}`)}`}
        </p>
      </Show>
      <Show when={list.loadFailed() || list.searchFailed()}>
        <div
          role="alert"
          class="mx-(--sidebar-gutter) mt-1 flex shrink-0 items-center gap-2 rounded-lg border border-edge-muted p-2 pl-3 text-xs text-ink-muted"
        >
          <span class="min-w-0 flex-1">
            {list.loadFailed()
              ? t('contacts.loadFailed')
              : t('contacts.searchFailed')}
          </span>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => fireAndForget(list.retry(), 'contacts')}
          >
            {t('common.retry')}
          </Button>
        </div>
      </Show>
      <div
        ref={setViewport}
        class="scrollbar-hidden min-h-0 flex-1 overflow-y-auto px-(--sidebar-gutter) pb-3 touch:pb-(--mobile-content-inset-bottom)"
        onKeyDown={(event) => {
          if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
          const row = document.activeElement;
          if (!row?.matches('[data-contact-open]')) return;
          event.preventDefault();
          focusRow(row, event.key === 'ArrowDown' ? 1 : -1);
        }}
      >
        <Switch>
          <Match when={count() > 0}>
            <Virtualizer
              data={list.visible()}
              scrollRef={viewport()}
              itemSize={
                isTouchDevice() ? CONTACT_TOUCH_ROW_HEIGHT : CONTACT_ROW_HEIGHT
              }
              bufferSize={400}
            >
              {(contact) => (
                <ContactRow
                  contact={contact}
                  active={contact.userId === props.activeUserId}
                  onOpen={(event) => props.onOpen(contact, event)}
                  onComposeEmail={() => props.onComposeEmail(contact.email)}
                  onSave={() => fireAndForget(save(contact), 'contacts')}
                />
              )}
            </Virtualizer>
          </Match>
          <Match when={list.isLoading() || list.isSearching()}>
            <Skeleton.List
              label={t('contacts.loading')}
              variant="entity"
              count={8}
            />
          </Match>
          <Match when={!list.loadFailed() || !list.isEmpty()}>
            <ContactsEmpty list={list} onAdd={() => setAdding(true)} />
          </Match>
        </Switch>
      </div>
      <AddContactDialog
        open={adding()}
        onOpenChange={setAdding}
        onAdd={async (email, name) => {
          const added = await list.add(email, name);
          if (added.isErr()) return added.error;
          // The list shows who was added, whatever was searched before.
          list.setQuery('');
          list.setFilter('all');
          return undefined;
        }}
      />
    </div>
  );
}

function ContactRow(props: {
  contact: ContactEntry;
  active: boolean;
  onOpen: (event: MouseEvent) => void;
  onComposeEmail: () => void;
  onSave: () => void;
}) {
  // Rows on screen alone ask for names, not the whole address book.
  const name = createMemo(() => {
    if (props.contact.isNamed) return props.contact.displayName;
    const known = getDisplayName(tryRoxId(props.contact.userId));
    return known && known !== props.contact.email
      ? known
      : props.contact.displayName;
  });
  const email = () =>
    props.contact.isAgent
      ? undefined
      : getShownEmailFor(props.contact.userId, props.contact.email);

  return (
    <div class="group/contact relative">
      <button
        type="button"
        data-contact-open=""
        data-press-surface={props.active ? 'self' : ''}
        aria-current={props.active ? 'page' : undefined}
        aria-label={t('contacts.openChat', { name: name() })}
        onClick={(event) => props.onOpen(event)}
        class={cn(
          'flex h-12 w-full min-w-0 items-center gap-2.5 rounded-lg px-(--sidebar-item-inset) pr-10 text-left outline-none touch:h-15',
          'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent',
          props.active ? 'bg-active' : 'not-touch:hover:bg-hover'
        )}
      >
        <UserIcon
          id={props.contact.userId}
          name={name()}
          size="md"
          suppressClick
          showTooltip={false}
        />
        <span class="ph-no-capture min-w-0 flex-1">
          <span class="block truncate text-sm text-ink">{name()}</span>
          <Show when={email()}>
            <span class="block truncate text-xs text-ink-muted">{email()}</span>
          </Show>
        </span>
      </button>
      <span
        class={cn(
          'absolute top-1/2 right-(--sidebar-action-inset) -translate-y-1/2',
          'not-touch:opacity-0 group-hover/contact:opacity-100 focus-within:opacity-100 has-data-expanded:opacity-100'
        )}
      >
        <Dropdown placement="bottom-end">
          <Dropdown.Trigger
            as={ViewSidebar.Control}
            aria-label={t('contacts.actionsFor', { name: name() })}
          >
            <MoreIcon class="size-4" />
          </Dropdown.Trigger>
          <Dropdown.Content class="min-w-48">
            <Dropdown.Group>
              <Dropdown.Item
                onSelect={() => props.onOpen(new MouseEvent('click'))}
              >
                <ChatIcon class="size-4 shrink-0" />
                {t('contacts.message')}
              </Dropdown.Item>
              <Show when={email()}>
                {(address) => (
                  <>
                    <Dropdown.Item onSelect={() => props.onComposeEmail()}>
                      <EmailIcon class="size-4 shrink-0" />
                      {t('contacts.sendEmail')}
                    </Dropdown.Item>
                    <Dropdown.CopyItem
                      onCopy={() => navigator.clipboard.writeText(address())}
                    >
                      {t('contacts.copyEmail')}
                    </Dropdown.CopyItem>
                  </>
                )}
              </Show>
            </Dropdown.Group>
            <Show when={!props.contact.isSaved && email()}>
              <Dropdown.Group>
                <Dropdown.Item onSelect={() => props.onSave()}>
                  <AddIcon class="size-4 shrink-0" />
                  {t('contacts.save')}
                </Dropdown.Item>
              </Dropdown.Group>
            </Show>
          </Dropdown.Content>
        </Dropdown>
      </span>
    </div>
  );
}

function ContactsEmpty(props: { list: ContactList; onAdd: () => void }) {
  const content = () => {
    if (props.list.query().trim()) {
      return {
        title: t('contacts.noMatches'),
        description: t('contacts.noMatchesHint'),
      };
    }
    if (props.list.filter() === 'team') {
      return {
        title: t('contacts.emptyTeam'),
        description: t('contacts.emptyTeamHint'),
      };
    }
    return {
      title: t('contacts.empty'),
      description: t('contacts.emptyHint'),
    };
  };
  return (
    <div class="flex flex-col items-center gap-2 px-4 pt-10 text-center">
      <h2 class="text-sm font-medium text-ink">{content().title}</h2>
      <p class="text-xs leading-5 text-balance text-ink-muted">
        {content().description}
      </p>
      <Button variant="secondary" size="sm" class="mt-2" onClick={props.onAdd}>
        <AddIcon class="size-3.5" />
        {t('contacts.add')}
      </Button>
    </div>
  );
}
