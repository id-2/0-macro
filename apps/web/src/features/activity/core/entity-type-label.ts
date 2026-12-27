import { type TranslationKey, t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import { capitalize } from './capitalize';
import type { ActivityEntityType } from './event';

/** Types the feed can name but not resolve; raw names differ in case by source. */
const UNRESOLVED_TYPES: Record<string, TranslationKey> = {
  CRM_PIPELINE: 'activity.type_pipeline',
  CHANNEL_MESSAGE: 'activity.type_message',
  CALL: 'activity.type_call',
  CALENDAR_EVENT: 'activity.type_calendarEvent',
  FOREIGN_ENTITY: 'activity.type_externalItem',
  TEAM: 'activity.type_team',
  STATIC_FILE: 'activity.type_file',
  REMINDER: 'activity.type_reminder',
  SKILL: 'activity.type_skill',
  AGENT_SESSION: 'activity.type_agentSession',
  SCHEDULED_ACTION: 'activity.type_routine',
  DATABASE_ROW: 'activity.type_databaseRow',
  EXTERNAL_CHAT: 'activity.type_externalChat',
  WHATSAPP_GROUP: 'activity.type_whatsappGroup',
  HARNESS: 'activity.type_runtime',
};

/**
 * What kind of item an activity row is about, in lower case for use inside
 * the row's sentence. `block` is the block the item opens in, which tells a
 * task from other documents.
 */
export function entityTypeLabel(
  entityType: ActivityEntityType,
  block?: string | null
): string {
  const key = match(entityType)
    .returnType<TranslationKey>()
    .with('document', () =>
      block === 'task' ? 'activity.type_task' : 'activity.type_document'
    )
    .with('project', () => 'activity.type_folder')
    .with('initiative', () => 'activity.type_project')
    .with('chat', () => 'activity.type_chat')
    .with('email-thread', () => 'activity.type_emailThread')
    .with('channel', () => 'activity.type_channel')
    .with('user', () => 'activity.type_user')
    .with('database', () => 'activity.type_database')
    .with('form', () => 'activity.type_form')
    .with('crm-company', () => 'activity.type_company')
    .with('crm-contact', () => 'activity.type_contact')
    .with(
      { kind: 'unsupported' },
      ({ raw }) => UNRESOLVED_TYPES[raw.toUpperCase()] ?? 'activity.type_other'
    )
    .exhaustive();
  return t(key);
}

/** The same label where it starts a line of its own. */
export function entityTypeTitle(
  entityType: ActivityEntityType,
  block?: string | null
): string {
  return capitalize(entityTypeLabel(entityType, block));
}
