import { connectionFacts } from '@app/features/settings/connections/connection-facts';
import { ConnectionFactList } from '@app/features/settings/connections/integration-details';
import { t } from '@app/lib/i18n';
import DotsThreeIcon from '@phosphor/dots-three.svg';
import InfoIcon from '@phosphor/info.svg';
import LinkBreakIcon from '@phosphor/link-break.svg';
import WhatsappIcon from '@phosphor/whatsapp-logo.svg';
import { Button, Dropdown, Item } from '@ui';
import { Show } from 'solid-js';
import type { WhatsAppAccount } from '../core/account';
import { WhatsAppTile } from './whatsapp-tile';

/**
 * Nothing linked yet: the state, Connect, and what linking means, read before
 * it is made. A phone can't scan its own screen, so on one it says to link
 * from a computer.
 */
export function ConnectCard(props: {
  reconnect: boolean;
  /** This is the phone that would have to scan the code. */
  phone: boolean;
  pending: boolean;
  onConnect: () => void;
}) {
  return (
    <div class="flex flex-col gap-6">
      <Item variant="outlined" class="flex-wrap">
        <WhatsAppTile />
        {/* Too narrow for both, the button moves under the text. */}
        <Item.Content class="min-w-48">
          <Item.Title>
            WhatsApp
            <span
              class="ml-2 text-xs font-normal text-ink-muted"
              data-whatsapp-status
            >
              {props.reconnect
                ? t('externalChat.signedOut')
                : t('externalChat.notConnected')}
            </span>
          </Item.Title>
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
          <Item.Actions class="ml-auto self-center">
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
      <section
        aria-labelledby="whatsapp-before-connecting"
        class="flex max-w-2xl flex-col gap-4 px-1"
      >
        <h2
          id="whatsapp-before-connecting"
          class="text-sm font-semibold text-ink"
        >
          {t('externalChat.beforeConnecting')}
        </h2>
        <ConnectionFactList facts={connectionFacts({ kind: 'whatsapp' })} />
      </section>
    </div>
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
  /** What the connection does; focus comes back to `opener` afterwards. */
  onAbout: (opener: HTMLElement) => void;
  onDisconnect: () => void;
}) {
  let options!: HTMLButtonElement;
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
          ref={options}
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
            <Dropdown.Item onSelect={() => props.onAbout(options)}>
              <InfoIcon class="size-4" />
              {t('externalChat.about')}
            </Dropdown.Item>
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
