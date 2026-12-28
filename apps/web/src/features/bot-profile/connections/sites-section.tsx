// What signing out means is worded after OpenBot's list of sign-ins
// (CopilotKit/OpenBot, MIT; see ../browser/LICENSE).
import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '@app/features/settings/primitives';
import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Key } from '@solid-primitives/keyed';
import { Button, ConfirmDialog, TextField } from '@ui';
import { createSignal, Show } from 'solid-js';
import { type SiteAccess, siteFrom } from '../browser/browser';
import { EmptyLine, Loaded } from '../components/loaded';
import {
  type Outcome,
  type SitesSource,
  useBotProfile,
} from '../context/bot-profile-context';
import { createChange } from '../primitives/lifecycle';
import type { ProfileTabProps } from '../views/shared/tabs';

function dayOf(iso: string): string {
  return new Intl.DateTimeFormat(formatLocale(), {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  }).format(new Date(iso));
}

function loginText({ login, unlisted }: SiteAccess): string {
  if (!login) return t('botBrowser.loginNone');
  const date = dayOf(login.expiresAt);
  const text =
    Date.parse(login.expiresAt) <= Date.now()
      ? t('botBrowser.loginExpired', { date })
      : t('botBrowser.loginUntil', { date });
  return unlisted ? `${text} · ${t('botBrowser.siteUnlisted')}` : text;
}

function AddSite(props: { source: SitesSource }) {
  const change = createChange();
  const [typed, setTyped] = createSignal('');
  const [error, setError] = createSignal<string>();

  const add = async () => {
    const site = siteFrom(typed());
    if (!site) {
      setError(t('botBrowser.siteInvalid'));
      return;
    }
    setError(undefined);
    const outcome = await change.run(() => props.source.add(site));
    if (!outcome) return;
    if (outcome.ok) setTyped('');
    else
      setError(
        outcome.status === 400
          ? t('botBrowser.siteRefused')
          : t('botBrowser.siteAddFailed')
      );
  };

  return (
    <form
      aria-label={t('botBrowser.siteAdd')}
      class="grid min-w-0 gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        fireAndForget(add(), 'bot-profile');
      }}
    >
      <div class="flex min-w-0 flex-wrap items-end gap-2">
        <TextField
          class="min-w-0 flex-1 basis-52"
          value={typed()}
          onChange={(value: string) => {
            setTyped(value);
            setError(undefined);
          }}
          disabled={change.pending()}
        >
          <TextField.Label>{t('botBrowser.siteLabel')}</TextField.Label>
          <TextField.Input
            placeholder="example.com"
            inputmode="url"
            autocapitalize="off"
            autocomplete="off"
            spellcheck={false}
          />
        </TextField>
        <Button
          type="submit"
          variant="secondary"
          disabled={!typed().trim() || change.pending()}
        >
          {t('botBrowser.siteAdd')}
        </Button>
      </div>
      <Show when={error()}>
        {(message) => (
          <p role="alert" class="text-sm text-failure">
            {message()}
          </p>
        )}
      </Show>
    </form>
  );
}

type Asking = { action: 'remove' | 'signOut'; site: string };

function SiteRow(props: { site: SiteAccess; onAsk(asking: Asking): void }) {
  const name = () => props.site.site;
  return (
    <SettingsRow
      stackOnNarrow
      label={<span class="break-all">{name()}</span>}
      description={loginText(props.site)}
    >
      <Show when={props.site.login}>
        <Button
          size="sm"
          variant="ghost"
          aria-label={t('botBrowser.signOutNamed', { site: name() })}
          onClick={() => props.onAsk({ action: 'signOut', site: name() })}
        >
          {t('botBrowser.signOut')}
        </Button>
      </Show>
      <Show when={!props.site.unlisted}>
        <Button
          size="sm"
          variant="ghost"
          aria-label={t('botBrowser.siteRemoveNamed', { site: name() })}
          onClick={() => props.onAsk({ action: 'remove', site: name() })}
        >
          {t('botBrowser.siteRemove')}
        </Button>
      </Show>
    </SettingsRow>
  );
}

function SiteList(props: { source: SitesSource }) {
  const change = createChange();
  // The dialog keeps its words while it closes.
  const [asked, setAsked] = createSignal<Asking>();
  const [asking, setAsking] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const removes = () => asked()?.action === 'remove';

  const confirm = async () => {
    const what = asked();
    if (!what) return;
    setFailed(false);
    const outcome = await change.run(
      (): Promise<Outcome> =>
        what.action === 'remove'
          ? props.source.remove(what.site)
          : props.source.signOut(what.site)
    );
    if (!outcome) return;
    // Not found: it is already gone.
    if (outcome.ok || outcome.status === 404) setAsking(false);
    else setFailed(true);
  };

  return (
    <>
      <Loaded
        read={props.source.sites}
        label={t('botBrowser.sitesLoading')}
        control="button"
      >
        {(sites) => (
          <Show
            when={sites().length > 0}
            fallback={<EmptyLine>{t('botBrowser.sitesEmpty')}</EmptyLine>}
          >
            <SettingsCard>
              <Key each={sites()} by="site">
                {(site) => (
                  <SiteRow
                    site={site()}
                    onAsk={(what) => {
                      setAsked(what);
                      setFailed(false);
                      setAsking(true);
                    }}
                  />
                )}
              </Key>
            </SettingsCard>
          </Show>
        )}
      </Loaded>
      <ConfirmDialog
        open={asking()}
        onOpenChange={setAsking}
        title={
          removes()
            ? t('botBrowser.siteRemoveTitle', { site: asked()?.site ?? '' })
            : t('botBrowser.signOutTitle', { site: asked()?.site ?? '' })
        }
        confirmLabel={
          removes() ? t('botBrowser.siteRemove') : t('botBrowser.signOut')
        }
        cancelLabel={t('common.cancel')}
        pending={change.pending()}
        onConfirm={() => fireAndForget(confirm(), 'bot-profile')}
      >
        <div class="grid gap-2">
          <p>
            {removes()
              ? t('botBrowser.siteRemoveDescription')
              : t('botBrowser.signOutDescription')}
          </p>
          <Show when={failed()}>
            <p role="alert" class="text-failure">
              {t('botBrowser.siteChangeFailed')}
            </p>
          </Show>
        </div>
      </ConfirmDialog>
    </>
  );
}

function Sites(props: { botId: string }) {
  const { capabilities } = useBotProfile();
  const source = capabilities.sites(() => props.botId);

  return (
    <SettingsSection
      title={t('botBrowser.sites')}
      description={t('botBrowser.sitesDescription')}
    >
      <SiteList source={source} />
      <AddSite source={source} />
    </SettingsSection>
  );
}

/** Check availability without opening a browser or requesting a screen. */
export function SitesSection(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const { browser } = capabilities.browser(() => props.bot.id);
  function message() {
    if (browser.status() === 'loading') return t('botBrowser.loading');
    if (browser.status() === 'failed') return t('botBrowser.loadFailed');
    return t('botBrowser.unavailable');
  }

  return (
    <Show
      when={browser.data()?.available}
      fallback={
        <SettingsSection title={t('botBrowser.connection')}>
          <SettingsCard>
            <div class="flex items-center justify-between gap-3 p-3">
              <p role="status" class="text-sm text-ink-muted">
                {message()}
              </p>
              <Show when={browser.status() !== 'loading'}>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => browser.retry()}
                >
                  {t('botBrowser.checkAgain')}
                </Button>
              </Show>
            </div>
          </SettingsCard>
        </SettingsSection>
      }
    >
      <Sites botId={props.bot.id} />
    </Show>
  );
}
