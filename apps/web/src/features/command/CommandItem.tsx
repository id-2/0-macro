import { t } from '@app/lib/i18n';
import { UserIcon } from '@core/component/UserIcon';
import { hasValidHotkey } from '@core/hotkey/utils';
import { getShownEmailFor } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { type CrmContactEntity, Entity, type EntityData } from '@entity';
import CopyIcon from '@icon/system/regular/copy.svg';
import ProjectIcon from '@icon/system/regular/cube.svg';
import FolderSimpleIcon from '@icon/system/regular/folder-simple.svg';
import SearchIcon from '@icon/system/regular/magnifying-glass.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import WideStar from '@icon/system/regular/sparkle.svg';
import Terminal from '@icon/system/regular/terminal.svg?component-solid';
import BooksIcon from '@phosphor/books.svg';
import { enqueueDocumentWakeup, isWakeableDocument } from '@queries/preview';
import { useNavigate } from '@solidjs/router';
import { Badge, Button, CommandMenuListItem, Hotkey } from '@ui';
import { createEffect, For, Match, Show, Switch } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { buildKbOpenPath, copyKbUriToClipboard } from './kb-items';
import { CommandState } from './state';
import type { DisplayHotkeyStep } from './types';
import {
  type AskAiItem,
  type CommandMenuItem,
  isAskAiItem,
  isCommandItem,
  isEntityItem,
  isKbCommandItem,
  isKbUriItem,
  isSearchItem,
  isUserItem,
  type SearchItem,
  type UserItem,
} from './useCommandItems';

interface CommandItemProps {
  item: CommandMenuItem;
  index: number;
  selected: boolean;
  onSelect: (item: CommandMenuItem, openInNewSplit: boolean) => void;
  onMouseMove?: (index: number) => void;
}

function CommandItemHotkey(props: { item: CommandMenuItem }) {
  const commandItem = () => (isCommandItem(props.item) ? props.item : null);
  const command = () => commandItem()?.data ?? null;
  const token = () => command()?.hotkeyToken;
  const sequence = () => commandItem()?.displayHotkeySequence;

  const shortcut = () => {
    const item = commandItem();
    const cmd = item?.data;
    if (!cmd) return undefined;
    if (hasValidHotkey(token())) return undefined;
    return item?.displayHotkey ?? cmd.hotkeys?.[0];
  };

  const hasHotkey = () =>
    !commandItem()?.hideHotkey &&
    (hasValidHotkey(token()) ||
      Boolean(shortcut()) ||
      Boolean(sequence()?.length));

  const StepHotkey = (step: DisplayHotkeyStep) => (
    <div class="p-2 py-0.5 border border-edge-muted rounded-md">
      <Hotkey
        token={step.token}
        shortcut={step.shortcut}
        class="flex gap-1 items-center"
      />
    </div>
  );

  return (
    <Show when={hasHotkey()}>
      <div class="pr-2 flex items-center justify-center text-[0.75rem] font-medium text-ink-extra-muted">
        <Show
          when={sequence()?.length}
          fallback={
            <div class="p-2 py-0.5 border border-edge-muted rounded-md">
              <Hotkey
                token={token()}
                shortcut={shortcut()}
                class="flex gap-1 items-center"
              />
            </div>
          }
        >
          <div class="flex items-center gap-1">
            <For each={sequence()}>
              {(step, index) => (
                <>
                  {StepHotkey(step)}
                  <Show when={index() < (sequence()?.length ?? 0) - 1}>
                    <span class="text-ink-extra-muted">
                      {t('commandMenu.hotkeyThen')}
                    </span>
                  </Show>
                </>
              )}
            </For>
          </div>
        </Show>
      </div>
    </Show>
  );
}

function CommandDisplay(props: { item: CommandMenuItem }) {
  const command = () => (isCommandItem(props.item) ? props.item.data : null);

  const description = () => {
    const cmd = command();
    if (!cmd) return '';
    return typeof cmd.description === 'function'
      ? cmd.description()
      : cmd.description;
  };

  return (
    <div class="flex items-center gap-2 flex-1 min-w-0">
      <div class="size-5 mobile:scale-150 flex items-center justify-center text-ink-muted shrink-0">
        <Show
          when={command()?.commandPaletteIcon}
          fallback={
            <Show when={command()?.icon} fallback={<Terminal class="size-4" />}>
              {(icon) => <Dynamic component={icon()} class="size-4" />}
            </Show>
          }
        >
          {(Icon) => <Dynamic component={Icon()} class="size-4" />}
        </Show>
      </div>
      <Show
        when={command()?.displayComponent}
        fallback={<span class="truncate">{description()}</span>}
      >
        {(comp) => <Dynamic component={comp()} />}
      </Show>
    </div>
  );
}

function EntityDisplay(props: { entity: EntityData; matchedMember?: string }) {
  createEffect(() => {
    if (!isWakeableDocument(props.entity)) return;

    enqueueDocumentWakeup(props.entity);
  });

  return (
    <div class="flex items-center gap-2 flex-1 min-w-0">
      <div class="size-5 mobile:scale-150 p-0.5 flex items-center justify-center text-ink-muted shrink-0">
        <Entity.Icon entity={props.entity} />
      </div>
      <Entity.Title entity={props.entity} matchedMember={props.matchedMember} />
    </div>
  );
}

function ContactDisplay(props: { contact: CrmContactEntity }) {
  const showEmail = () =>
    Boolean(props.contact.name) && props.contact.name !== props.contact.email;

  return (
    <div class="flex items-center gap-2 flex-1 min-w-0">
      <div class="size-5 mobile:scale-150 p-0.5 flex items-center justify-center text-ink-muted shrink-0">
        <Entity.Icon entity={props.contact} />
      </div>
      <span class="truncate">
        <Show when={showEmail()} fallback={props.contact.email}>
          {props.contact.name}
          {/* An en space is the 0.5em gap; unlike a margin, Safari's truncated-text tooltip keeps it. */}
          {' '}
          <span class="opacity-50">{props.contact.email}</span>
        </Show>
      </span>
    </div>
  );
}

function UserDisplay(props: { item: UserItem }) {
  const name = () => props.item.data.name;
  const email = () => getShownEmailFor(props.item.id, props.item.data.email);
  const showEmail = () => Boolean(name() && email()) && name() !== email();

  return (
    <div class="flex items-center gap-2 flex-1 min-w-0">
      <div class="size-5 mobile:scale-150 flex items-center justify-center shrink-0">
        <UserIcon
          id={props.item.id}
          name={props.item.data.name}
          size="sm"
          isDeleted={false}
        />
      </div>
      <span class="truncate">
        <Show when={showEmail()} fallback={name() || email()}>
          {name()}
          {/* An en space is the 0.5em gap; unlike a margin, Safari's truncated-text tooltip keeps it. */}
          {' '}
          <span class="opacity-50">{email()}</span>
        </Show>
      </span>
    </div>
  );
}

function SearchDisplay(props: { item: SearchItem }) {
  return (
    <div class="flex items-center gap-2 flex-1 min-w-0">
      <div class="size-5 mobile:scale-150 flex items-center justify-center text-ink-muted shrink-0">
        <SearchIcon class="size-4" />
      </div>
      <span class="truncate text-ink">
        {t('commandMenu.searchFor', { query: props.item.query })}
      </span>
    </div>
  );
}

function AskAiDisplay(props: { item: AskAiItem }) {
  return (
    <div class="flex items-center gap-2 flex-1 min-w-0">
      <div class="size-5 mobile:scale-150 flex items-center justify-center text-ink-muted shrink-0">
        <WideStar class="size-4" />
      </div>
      <span class="truncate text-ink">
        {t('commandMenu.askAiAbout', { query: props.item.query })}
      </span>
    </div>
  );
}

export function ItemDisplay(props: { item: CommandMenuItem }) {
  const navigate = useNavigate();

  return (
    <Switch>
      <Match when={isKbUriItem(props.item) && props.item}>
        {(item) => (
          <div class="flex flex-1 min-w-0 items-center gap-2">
            <BooksIcon class="size-4 text-ink-muted shrink-0" />
            <span class="truncate">
              {item().rejected
                ? t('commandMenu.kbUnsupportedItemLink')
                : t('commandMenu.kbOpenItemLink', { uri: item().uri })}
            </span>
            <Badge size="sm" variant={item().rejected ? 'outline' : 'accent'}>
              {t('commandMenu.kbBadge')}
            </Badge>
          </div>
        )}
      </Match>
      <Match when={isKbCommandItem(props.item) && props.item}>
        {(item) => (
          <div class="flex flex-1 min-w-0 items-center gap-2">
            <BooksIcon class="size-4 text-ink-muted shrink-0" />
            <div class="flex min-w-0 flex-1 items-center gap-1.5">
              <span class="truncate text-ink">{item().name}</span>
              <Show when={item().groupName}>
                {(grp) => (
                  <span class="truncate text-xs text-ink-muted">{grp()}</span>
                )}
              </Show>
              <Badge size="sm" variant="secondary">
                {item().fileType.toUpperCase()}
              </Badge>
              <span class="text-[11px] tabular-nums text-ink-extra-muted">
                {item().rank.toFixed(2)}
              </span>
            </div>
            <div class="ml-auto flex shrink-0 items-center gap-1">
              <Show when={item().groupId}>
                <Button
                  size="icon-xs"
                  variant="ghost"
                  aria-label={t('commandMenu.kbRevealInGroup')}
                  data-testid={`cmdk-kb-reveal-${item().recordId}`}
                  onClick={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    CommandState.close();
                    CommandState.setQuery('');
                    navigate(
                      buildKbOpenPath({
                        recordId: item().recordId,
                        groupId: item().groupId,
                        revealGroup: true,
                      })
                    );
                  }}
                >
                  <FolderSimpleIcon class="size-3.5" />
                </Button>
              </Show>
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={t('commandMenu.kbCopyItemLink')}
                data-testid={`cmdk-kb-copy-${item().recordId}`}
                onClick={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  fireAndForget(copyKbUriToClipboard(item().uri), 'kb');
                }}
              >
                <CopyIcon class="size-3.5" />
              </Button>
            </div>
          </div>
        )}
      </Match>
      <Match
        when={
          isEntityItem(props.item) &&
          props.item.data.type === 'initiative' &&
          props.item.data
        }
      >
        {(project) => (
          <div class="flex items-center gap-2 flex-1 min-w-0">
            <ProjectIcon class="size-4 mobile:scale-150 text-ink-muted shrink-0" />
            <span class="truncate">{project().name}</span>
            <span class="ml-auto text-xs text-ink-muted">
              {t('commandMenu.projectBadge')}
            </span>
          </div>
        )}
      </Match>
      <Match when={props.item.kind === 'new-project'}>
        <div class="flex items-center gap-2 flex-1 min-w-0">
          <PlusIcon class="size-4 mobile:scale-150 text-ink-muted" />
          <span>{t('commandMenu.newProject')}</span>
        </div>
      </Match>
      <Match when={isSearchItem(props.item) && props.item}>
        {(item) => <SearchDisplay item={item()} />}
      </Match>
      <Match when={isAskAiItem(props.item) && props.item}>
        {(item) => <AskAiDisplay item={item()} />}
      </Match>
      <Match when={isCommandItem(props.item) && props.item}>
        {(item) => <CommandDisplay item={item()} />}
      </Match>
      <Match
        when={
          isEntityItem(props.item) &&
          props.item.data.type === 'crm_contact' &&
          props.item.data
        }
      >
        {(contact) => <ContactDisplay contact={contact()} />}
      </Match>
      <Match when={isEntityItem(props.item) && props.item}>
        {(item) => (
          <EntityDisplay
            entity={item().data}
            matchedMember={item().matchedMember}
          />
        )}
      </Match>
      <Match when={isUserItem(props.item) && props.item}>
        {(item) => <UserDisplay item={item()} />}
      </Match>
    </Switch>
  );
}

export function CommandItem(props: CommandItemProps) {
  return (
    <CommandMenuListItem
      as="div"
      role="option"
      aria-selected={props.selected}
      selected={props.selected}
      onMouseMove={() => props.onMouseMove?.(props.index)}
      onClick={(e) => {
        e.preventDefault();
        e.stopPropagation();
        props.onSelect(props.item, e.shiftKey);
      }}
    >
      <ItemDisplay item={props.item} />
      <div class="ml-auto">
        <CommandItemHotkey item={props.item} />
      </div>
    </CommandMenuListItem>
  );
}
