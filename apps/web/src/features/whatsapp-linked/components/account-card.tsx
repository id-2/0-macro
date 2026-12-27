import { t } from '@app/lib/i18n';
import DotsThreeIcon from '@phosphor/dots-three.svg';
import LinkBreakIcon from '@phosphor/link-break.svg';
import WhatsappIcon from '@phosphor/whatsapp-logo.svg';
import { Button, Dropdown, Item } from '@ui';
import { Show } from 'solid-js';
import type { WhatsAppAccount } from '../core/account';
import { WhatsAppTile } from './whatsapp-tile';

/**
 * Nothing linked yet: what linking means, and Connect. A phone
 * can't scan its own screen, so on one it says to link from a computer.
 */
export function ConnectCard(props: {
  reconnect: boolean;
  /** This is the phone that would have to scan the code. */
  phone: boolean;
  pending: boolean;
  onConnect: () => void;
}) {
  return (
    <Item variant="outlined">
      <WhatsAppTile />
      <Item.Content>
        <Item.Title>WhatsApp</Item.Title>
        <Item.Description>
          {props.reconnect
            ? t('externalChat.reconnectDescription')
            : t('externalChat.connectDescription')}
        </Item.Description>
        <Show when={props.phone}>
          <Item.Description>{t('externalChat.phoneHint')}</Item.Description>
        </Show>
      </Item.Content>
      <Show when={!props.phone}>
        <Item.Actions class="self-center">
          <Button
            type="button"
            variant="primary"
            disabled={props.pending}
            onClick={props.onConnect}
          >
            {props.reconnect
              ? t('externalChat.reconnect')
              : t('externalChat.connect')}
          </Button>
        </Item.Actions>
      </Show>
    </Item>
  );
}

/**
 * The linked account as a slim strip above the chat list: number, state, and
 * a menu to disconnect it. One account at a time: to switch, disconnect and
 * connect again.
 */
export function AccountStrip(props: {
  account: WhatsAppAccount;
  pending: boolean;
  onDisconnect: () => void;
}) {
  return (
    <div class="flex min-w-0 shrink-0 items-center gap-2 text-sm">
      <span
        aria-hidden="true"
        class="flex size-5 shrink-0 items-center justify-center rounded-md bg-[#25D366] text-[#fff]"
      >
        <WhatsappIcon class="size-3.5" />
      </span>
      <span class="ph-no-capture truncate font-medium text-ink">
        {props.account.phone ?? t('externalChat.yourWhatsApp')}
      </span>
      <span class="shrink-0 text-ink-extra-muted">
        {t('externalChat.connected')}
      </span>
      <Dropdown placement="bottom-end">
        <Dropdown.Trigger
          variant="ghost"
          size="icon-sm"
          class="text-ink-muted hover:text-ink"
          aria-label={t('externalChat.accountOptions')}
          disabled={props.pending}
        >
          <DotsThreeIcon class="size-4" />
        </Dropdown.Trigger>
        <Dropdown.Content class="min-w-52">
          <Dropdown.Group>
            <Dropdown.Item
              class="text-failure data-highlighted:text-failure data-highlighted:bg-failure-bg"
              onSelect={props.onDisconnect}
            >
              <LinkBreakIcon class="size-4" />
              {t('externalChat.disconnect')}
            </Dropdown.Item>
          </Dropdown.Group>
        </Dropdown.Content>
      </Dropdown>
    </div>
  );
}
