import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { SERVER_HOSTS } from '@core/constant/servers';
import { useChannelsContext } from '@core/context/channels';
import { useEmail, useUserId } from '@core/context/user';
import {
  isAllowedHandle,
  mailboxAddress,
  mailboxNameError,
  ROX_MAILBOX_FOLDERS,
  type RoxMailboxPreferences,
  readRoxMailboxPreferences,
  writeRoxMailboxPreferences,
} from '@core/email/rox-mailbox';
import { useEmailLinks } from '@core/email-link';
import { fireAndForget } from '@core/util/fireAndForget';
import { platformFetch } from '@core/util/platformFetch';
import { Button, ToggleSwitch } from '@ui';
import { createEffect, createSignal, For, Show } from 'solid-js';
import { SettingsCard, SettingsRow, SettingsSection } from './primitives';

// Russian captions for the two addresses live only in
// lib/i18n/locales/ru-pending/mail.json. This screen does not load that file.

const inputClass = 'settings-input w-full min-w-0';

/**
 * Claims a mailbox name through the auth handle route, then opens the ROX
 * link. Does not call the mail host or `RoxMailboxProvisioner::production`.
 */
async function claimMailboxName(handle: string): Promise<void> {
  const response = await platformFetch(
    `${SERVER_HOSTS['auth-service']}/user/handle`,
    {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ handle }),
    }
  );
  if (response.status === 409) {
    throw new Error('taken');
  }
  if (!response.ok) {
    throw new Error('rejected');
  }
  const body = (await response.json()) as { address?: unknown };
  if (typeof body.address !== 'string' || body.address.length === 0) {
    throw new Error('rejected');
  }
}

export function RoxMailboxSettings() {
  const email = useEmail();
  const userId = useUserId();
  const channelContext = useChannelsContext();
  const { query, initEmailLink } = useEmailLinks();
  const [name, setName] = createSignal('');
  const [claiming, setClaiming] = createSignal(false);
  const [prefs, setPrefs] = createSignal(readRoxMailboxPreferences('pending'));
  const [tagDraft, setTagDraft] = createSignal('');
  const [ruleFrom, setRuleFrom] = createSignal('');
  const [ruleTag, setRuleTag] = createSignal('');
  const [loadedFor, setLoadedFor] = createSignal('');

  const links = () => (query.isSuccess ? query.data.links : []);
  const roxLink = () =>
    links().find((link) => link.provider === 'ROX' && link.rox_id === userId());
  const mailboxId = () => roxLink()?.id ?? 'pending';
  const roxAddress = () => {
    const linked = roxLink()?.email_address;
    if (linked) return linked;
    const typed = name().trim();
    return isAllowedHandle(typed) ? mailboxAddress(typed) : undefined;
  };
  const nameError = () => mailboxNameError(name().trim());
  const channelOptions = () =>
    channelContext
      .channels()
      .filter((channel) => channel.name)
      .map((channel) => ({
        id: channel.id,
        name: channel.name ?? channel.id,
      }));

  createEffect(() => {
    const id = mailboxId();
    if (loadedFor() === id) return;
    setLoadedFor(id);
    setPrefs(readRoxMailboxPreferences(id));
  });

  const save = (next: RoxMailboxPreferences) => {
    setPrefs(next);
    writeRoxMailboxPreferences(mailboxId(), next);
  };

  const claim = async () => {
    const handle = name().trim();
    if (claiming() || !isAllowedHandle(handle) || roxLink()) return;
    setClaiming(true);
    try {
      await claimMailboxName(handle);
      const opened = await initEmailLink();
      if (opened.isErr()) {
        toast.failure(t('settingsRoxMailbox.savedNotOpened'));
        return;
      }
      toast.success(t('settingsRoxMailbox.nowDefault'));
      setName('');
    } catch (cause) {
      toast.failure(
        cause instanceof Error && cause.message === 'taken'
          ? t('settingsRoxMailbox.nameTaken')
          : t('settingsRoxMailbox.nameFailed')
      );
    } finally {
      setClaiming(false);
    }
  };

  const addTag = () => {
    const tag = tagDraft().trim();
    if (!tag || prefs().tags.some((existing) => existing === tag)) return;
    save({ ...prefs(), tags: [...prefs().tags, tag] });
    setTagDraft('');
  };

  const addRule = () => {
    const from = ruleFrom().trim();
    const tag = ruleTag().trim();
    if (!from || !tag) return;
    save({ ...prefs(), rules: [...prefs().rules, { from, tag }] });
    setRuleFrom('');
    setRuleTag('');
  };

  return (
    <SettingsSection
      title={t('settingsRoxMailbox.title')}
      description={t('settingsRoxMailbox.description')}
    >
      <SettingsCard>
        <SettingsRow
          label={t('settingsRoxMailbox.signIn')}
          description={t('settingsRoxMailbox.signInDescription')}
        >
          <span class="ph-no-capture text-sm text-ink">
            {email() || t('settingsRoxMailbox.noSignIn')}
          </span>
        </SettingsRow>
        <SettingsRow
          label={t('settingsRoxMailbox.title')}
          description={t('settingsRoxMailbox.mailboxDescription')}
        >
          <span class="ph-no-capture flex items-center gap-2 text-sm text-ink">
            <span>{roxAddress() ?? t('settingsRoxMailbox.chooseName')}</span>
            <Show when={roxAddress()}>
              <span class="rounded bg-edge-muted px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide text-ink-muted">
                {t('settingsRoxMailbox.default')}
              </span>
            </Show>
          </span>
        </SettingsRow>
        <Show when={!roxLink() && !query.isPending}>
          <SettingsRow
            stackOnNarrow
            align="start"
            label={t('settingsRoxMailbox.mailboxName')}
            description={t('settingsRoxMailbox.nameHint')}
          >
            <form
              class="flex min-w-0 flex-col gap-2"
              onSubmit={(event) => {
                event.preventDefault();
                fireAndForget(claim(), 'email-settings');
              }}
            >
              <input
                class={inputClass}
                type="text"
                autocomplete="username"
                minLength={3}
                maxLength={32}
                pattern="[a-z0-9._-]+"
                aria-label={t('settingsRoxMailbox.mailboxName')}
                value={name()}
                disabled={claiming()}
                onInput={(event) => setName(event.currentTarget.value)}
              />
              <Show when={nameError()}>
                <p role="alert" class="text-sm text-ink-muted">
                  {nameError()}
                </p>
              </Show>
              <Button
                type="submit"
                variant="secondary"
                size="sm"
                disabled={claiming() || !isAllowedHandle(name().trim())}
              >
                {claiming()
                  ? t('settingsRoxMailbox.savingName')
                  : t('settingsRoxMailbox.useMailbox')}
              </Button>
            </form>
          </SettingsRow>
        </Show>
      </SettingsCard>

      <SettingsCard>
        <SettingsRow
          label={t('settingsRoxMailbox.folders')}
          description={t('settingsRoxMailbox.foldersDescription')}
        />
        <For each={ROX_MAILBOX_FOLDERS}>
          {(folder) => (
            <SettingsRow label={folder.name} description={folder.detail}>
              <Show when={folder.id === 'inbox'}>
                <span class="text-xs text-ink-muted">
                  {t('settingsRoxMailbox.default')}
                </span>
              </Show>
            </SettingsRow>
          )}
        </For>
      </SettingsCard>

      <SettingsCard>
        <SettingsRow
          stackOnNarrow
          label={t('settingsRoxMailbox.autoTags')}
          description={t('settingsRoxMailbox.autoTagsDescription')}
        >
          <form
            class="flex min-w-0 items-center gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              addTag();
            }}
          >
            <input
              class={inputClass}
              type="text"
              aria-label={t('settingsRoxMailbox.autoTag')}
              value={tagDraft()}
              onInput={(event) => setTagDraft(event.currentTarget.value)}
            />
            <Button type="submit" variant="secondary" size="sm">
              {t('settingsRoxMailbox.addTag')}
            </Button>
          </form>
        </SettingsRow>
        <For each={prefs().tags}>
          {(tag) => (
            <SettingsRow label={tag}>
              <Button
                variant="ghost"
                size="sm"
                aria-label={t('settingsRoxMailbox.removeTag', { tag })}
                onClick={() =>
                  save({
                    ...prefs(),
                    tags: prefs().tags.filter((existing) => existing !== tag),
                  })
                }
              >
                {t('settingsRoxMailbox.remove')}
              </Button>
            </SettingsRow>
          )}
        </For>
      </SettingsCard>

      <SettingsCard>
        <SettingsRow
          stackOnNarrow
          align="start"
          label={t('settingsRoxMailbox.rules')}
          description={t('settingsRoxMailbox.rulesDescription')}
        >
          <form
            class="flex min-w-0 flex-col gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              addRule();
            }}
          >
            <input
              class={inputClass}
              type="text"
              aria-label={t('settingsRoxMailbox.ruleSender')}
              placeholder={t('settingsRoxMailbox.sender')}
              value={ruleFrom()}
              onInput={(event) => setRuleFrom(event.currentTarget.value)}
            />
            <input
              class={inputClass}
              type="text"
              aria-label={t('settingsRoxMailbox.ruleTag')}
              placeholder={t('settingsRoxMailbox.tag')}
              value={ruleTag()}
              onInput={(event) => setRuleTag(event.currentTarget.value)}
            />
            <Button type="submit" variant="secondary" size="sm">
              {t('settingsRoxMailbox.addRule')}
            </Button>
          </form>
        </SettingsRow>
        <For each={prefs().rules}>
          {(rule) => (
            <SettingsRow
              label={rule.from}
              description={t('settingsRoxMailbox.applyTag', { tag: rule.tag })}
            >
              <Button
                variant="ghost"
                size="sm"
                aria-label={t('settingsRoxMailbox.removeRule', {
                  sender: rule.from,
                })}
                onClick={() =>
                  save({
                    ...prefs(),
                    rules: prefs().rules.filter(
                      (existing) => existing !== rule
                    ),
                  })
                }
              >
                {t('settingsRoxMailbox.remove')}
              </Button>
            </SettingsRow>
          )}
        </For>
      </SettingsCard>

      <SettingsCard>
        <SettingsRow
          stackOnNarrow
          label={t('settingsRoxMailbox.forwarding')}
          description={t('settingsRoxMailbox.forwardingDescription')}
        >
          <ToggleSwitch
            size="md"
            label={t('settingsRoxMailbox.forwardFrom')}
            labelClass="sr-only"
            checked={prefs().forwardEnabled}
            onChange={(checked) =>
              save({ ...prefs(), forwardEnabled: checked })
            }
          />
        </SettingsRow>
        <SettingsRow label={t('settingsRoxMailbox.forwardTo')}>
          <input
            class={inputClass}
            type="text"
            autocomplete="off"
            aria-label={t('settingsRoxMailbox.forwardAddress')}
            value={prefs().forwardTo}
            onInput={(event) =>
              save({ ...prefs(), forwardTo: event.currentTarget.value })
            }
          />
        </SettingsRow>
      </SettingsCard>

      <SettingsCard>
        <SettingsRow
          stackOnNarrow
          label={t('settingsRoxMailbox.channelCopy')}
          description={t('settingsRoxMailbox.channelCopyDescription')}
        >
          <ToggleSwitch
            size="md"
            label={t('settingsRoxMailbox.copyToChannel')}
            labelClass="sr-only"
            checked={prefs().copyEnabled}
            onChange={(checked) => save({ ...prefs(), copyEnabled: checked })}
          />
        </SettingsRow>
        <SettingsRow
          stackOnNarrow
          label={t('settingsRoxMailbox.channel')}
          description={t('settingsRoxMailbox.channelDescription')}
        >
          <select
            class={inputClass}
            aria-label={t('settingsRoxMailbox.channelFor')}
            value={prefs().channelId ?? ''}
            onChange={(event) =>
              save({
                ...prefs(),
                channelId: event.currentTarget.value || null,
              })
            }
          >
            <option value="">{t('settingsRoxMailbox.chooseChannel')}</option>
            <For each={channelOptions()}>
              {(channel) => <option value={channel.id}>{channel.name}</option>}
            </For>
          </select>
        </SettingsRow>
      </SettingsCard>
    </SettingsSection>
  );
}
