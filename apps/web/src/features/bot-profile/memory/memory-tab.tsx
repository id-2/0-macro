import { formatCompactRelativeTimestamp } from '@app/features/entity/utils/timestamp';
import {
  SettingsCard,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { EmptyLine, Loaded } from '../components/loaded';
import { useBotProfile } from '../context/bot-profile-context';
import type { BotEntry } from '../core/memory';
import type { ProfileTabProps } from '../views/shared/tabs';
import { MemoryEntry } from './memory-entry';

/** Where the bot learned something: a conversation to open, when known. */
function OwnSource(props: { entry: BotEntry }) {
  const { host } = useBotProfile();
  return (
    <span class="flex flex-wrap items-center gap-x-1.5">
      <Show
        when={props.entry.sourceSessionId}
        fallback={<span>{t('botProfile.memorySourceUnknown')}</span>}
      >
        {(sessionId) => (
          <Button
            variant="link"
            size="xs"
            onClick={() => host.openSession(sessionId())}
          >
            {t('botProfile.memoryFromChat')}
          </Button>
        )}
      </Show>
      <span class="tabular-nums">
        {formatCompactRelativeTimestamp(props.entry.updatedAt)}
      </span>
    </span>
  );
}

/** What this bot alone remembers, and what all of the owner's bots share. */
export function MemoryTab(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const source = capabilities.memory(() => props.bot.id);

  return (
    <>
      <SettingsSection
        title={t('botProfile.memoryOwn')}
        description={t('botProfile.memoryOwnDescription', {
          name: props.bot.name,
        })}
      >
        <Loaded read={source.memory} label={t('botProfile.memoryLoading')}>
          {(memory) => (
            <Show
              when={memory().own.length > 0}
              fallback={<EmptyLine>{t('botProfile.memoryOwnEmpty')}</EmptyLine>}
            >
              <SettingsCard>
                <ul class="grid min-w-0" data-memory-scope="bot">
                  <Key each={memory().own} by="id">
                    {(entry) => (
                      <MemoryEntry
                        content={entry().content}
                        source={<OwnSource entry={entry()} />}
                        deleteBody={t('botProfile.memoryDeleteOwn')}
                        startEdit={() => {
                          const { id } = entry();
                          return {
                            save: (content) => source.editOwn(id, content),
                          };
                        }}
                        startRemove={() => {
                          const { id } = entry();
                          return () => source.removeOwn(id);
                        }}
                      />
                    )}
                  </Key>
                </ul>
              </SettingsCard>
            </Show>
          )}
        </Loaded>
      </SettingsSection>

      <SettingsSection
        title={t('botProfile.memoryShared')}
        description={t('botProfile.memorySharedDescription')}
      >
        <Loaded read={source.memory} label={t('botProfile.memoryLoading')}>
          {(memory) => (
            <Show
              when={memory().shared.entries.length > 0}
              fallback={
                <EmptyLine>{t('botProfile.memorySharedEmpty')}</EmptyLine>
              }
            >
              <SettingsCard>
                <ul class="grid min-w-0" data-memory-scope="shared">
                  <Key each={memory().shared.entries} by="line">
                    {(entry) => (
                      <MemoryEntry
                        content={entry().content}
                        source={t('botProfile.memoryFromYou')}
                        deleteBody={t('botProfile.memoryDeleteShared')}
                        // Lines move as others are deleted: the revision they
                        // were read at tells the server which one was meant.
                        startEdit={() => {
                          const { line } = entry();
                          const { revision } = memory().shared;
                          return {
                            save: (content) =>
                              source.editShared(line, revision, content),
                          };
                        }}
                        startRemove={() => {
                          const { line } = entry();
                          const { revision } = memory().shared;
                          return () => source.removeShared(line, revision);
                        }}
                      />
                    )}
                  </Key>
                </ul>
              </SettingsCard>
            </Show>
          )}
        </Loaded>
      </SettingsSection>
    </>
  );
}
