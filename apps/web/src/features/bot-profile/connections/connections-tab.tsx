import { ChoiceRow, SettingsSection } from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import { EmptyLine, Loaded } from '../components/loaded';
import { SaveForm } from '../components/save-form';
import { useBotProfile } from '../context/bot-profile-context';
import type { BotApp } from '../core/profile-bot';
import type { ProfileTabProps } from '../views/shared/tabs';
import { SitesSection } from './sites-section';

function sameItems(a: readonly string[], b: readonly string[]): boolean {
  const known = new Set(b);
  return a.length === b.length && a.every((item) => known.has(item));
}

/** What the viewer connected, which is what the bot can use of it. */
function ConnectedApps() {
  const { capabilities, host } = useBotProfile();
  const apps = capabilities.connectedApps();

  return (
    <div class="grid min-w-0 gap-1">
      <Loaded read={apps} label={t('botProfile.appsLoading')} rows={1}>
        {(names) => (
          <EmptyLine>
            {names().length > 0
              ? t('botProfile.appsConnected', { apps: names().join(', ') })
              : t('botProfile.appsNone')}
          </EmptyLine>
        )}
      </Loaded>
      <div>
        <Button
          size="sm"
          variant="ghost"
          onClick={() => host.openConnections()}
        >
          {t('botProfile.appsManage')}
        </Button>
      </div>
    </div>
  );
}

function AppsForm(props: ProfileTabProps) {
  const { slots } = useBotProfile();
  const saved = () => props.bot.apps;
  const savedApps = () => {
    const apps = saved();
    return apps.scope === 'selected' ? apps.servers : [];
  };
  // Undefined follows what is saved, so a change made elsewhere shows.
  const [scopeDraft, setScope] = createSignal<
    'owner_connections' | 'selected'
  >();
  const [appsDraft, setApps] = createSignal<BotApp[]>();
  const scope = () => scopeDraft() ?? saved().scope;
  const apps = () => appsDraft() ?? savedApps();
  const slugs = (list: readonly BotApp[]) => list.map((app) => app.app_slug);
  const dirty = () =>
    scope() !== saved().scope ||
    (scope() === 'selected' && !sameItems(slugs(apps()), slugs(savedApps())));

  return (
    <SettingsSection
      title={t('botProfile.apps')}
      description={t('botProfile.appsDescription')}
    >
      <SaveForm
        label={t('botProfile.apps')}
        dirty={dirty()}
        problem={
          scope() === 'selected' && apps().length === 0
            ? t('botProfile.appsChooseOne')
            : undefined
        }
        save={() =>
          props.source.saveApps(
            scope() === 'selected'
              ? { scope: 'selected', servers: apps() }
              : { scope: 'owner_connections' }
          )
        }
        onSaved={() => {
          setScope(undefined);
          setApps(undefined);
        }}
      >
        {(saving) => (
          <>
            <fieldset class="grid min-w-0 gap-2" disabled={saving()}>
              <legend class="sr-only">{t('botProfile.apps')}</legend>
              <ChoiceRow
                name="bot-apps"
                value="owner_connections"
                checked={scope() === 'owner_connections'}
                title={t('botProfile.appsAll')}
                description={t('botProfile.appsAllDescription')}
                onChange={() => setScope('owner_connections')}
              />
              <ChoiceRow
                name="bot-apps"
                value="selected"
                checked={scope() === 'selected'}
                title={t('botProfile.appsSome')}
                description={t('botProfile.appsSomeDescription')}
                onChange={() => setScope('selected')}
              />
            </fieldset>
            <Show when={scope() === 'selected'} fallback={<ConnectedApps />}>
              <slots.AppPicker selected={apps()} onChange={setApps} />
            </Show>
          </>
        )}
      </SaveForm>
    </SettingsSection>
  );
}

function ReachForm(props: ProfileTabProps) {
  const { slots } = useBotProfile();
  const saved = () => props.bot.reach;
  const [scopeDraft, setScope] = createSignal<'all' | 'selected'>();
  const [channelsDraft, setChannels] = createSignal<string[]>();
  const scope = () => scopeDraft() ?? saved().scope;
  const channelIds = () => channelsDraft() ?? saved().channelIds;
  const dirty = () =>
    scope() !== saved().scope ||
    (scope() === 'selected' && !sameItems(channelIds(), saved().channelIds));

  return (
    <SettingsSection
      title={t('botProfile.reach')}
      description={t('botProfile.reachDescription')}
    >
      <SaveForm
        label={t('botProfile.reach')}
        dirty={dirty()}
        problem={
          scope() === 'selected' && channelIds().length === 0
            ? t('botProfile.reachChooseOne')
            : undefined
        }
        save={() =>
          props.source.saveReach({ scope: scope(), channelIds: channelIds() })
        }
        onSaved={() => {
          setScope(undefined);
          setChannels(undefined);
        }}
      >
        {(saving) => (
          <>
            <fieldset class="grid min-w-0 gap-2" disabled={saving()}>
              <legend class="sr-only">{t('botProfile.reach')}</legend>
              <ChoiceRow
                name="bot-reach"
                value="all"
                checked={scope() === 'all'}
                title={t('botProfile.reachAll')}
                description={t('botProfile.reachAllDescription')}
                onChange={() => setScope('all')}
              />
              <ChoiceRow
                name="bot-reach"
                value="selected"
                checked={scope() === 'selected'}
                title={t('botProfile.reachSome')}
                description={t('botProfile.reachSomeDescription')}
                onChange={() => setScope('selected')}
              />
            </fieldset>
            <Show when={scope() === 'selected'}>
              <slots.ChannelPicker
                channelIds={channelIds()}
                onChange={setChannels}
              />
            </Show>
          </>
        )}
      </SaveForm>
    </SettingsSection>
  );
}

/** The apps the bot may use, the sites its browser may visit, and the channels
 *  it answers in. */
export function ConnectionsTab(props: ProfileTabProps) {
  return (
    <>
      <AppsForm {...props} />
      <SitesSection {...props} />
      <ReachForm {...props} />
    </>
  );
}
