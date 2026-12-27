import { type TranslationKey, t } from '@app/lib/i18n';
import { pickText } from '../core/localized';
import {
  type PermissionReach,
  readScope,
  type ScopeKind,
} from '../core/permission-model';
import type { PermissionSpec } from '../core/types';

// Key tables, not translated strings: `t` runs where the label renders.

const NAME_KEYS: Record<string, TranslationKey> = {
  'tasks.read': 'extensions.cap_tasks_read',
  'tasks.write': 'extensions.cap_tasks_write',
  'projects.read': 'extensions.cap_projects_read',
  'sessions.read': 'extensions.cap_sessions_read',
  'sessions.write': 'extensions.cap_sessions_write',
  'sessions.start': 'extensions.cap_sessions_start',
  'sessions.link': 'extensions.cap_sessions_link',
  'sessions.share': 'extensions.cap_sessions_share',
  'messages.write': 'extensions.cap_messages_write',
  'messages.read': 'extensions.cap_messages_read',
  'model.call': 'extensions.cap_model_call',
  'usage.read': 'extensions.cap_usage_read',
  'documents.read': 'extensions.cap_documents_read',
  'documents.write': 'extensions.cap_documents_write',
  'memory.read': 'extensions.cap_memory_read',
  'memory.write': 'extensions.cap_memory_write',
  'attachments.read': 'extensions.cap_attachments_read',
  'runtimes.read': 'extensions.cap_runtimes_read',
  'files.read': 'extensions.cap_files_read',
  'files.write': 'extensions.cap_files_write',
  'process.launch': 'extensions.cap_process_launch',
  'computer.control': 'extensions.cap_computer_control',
  'network.connect': 'extensions.cap_network_connect',
  'network.publish': 'extensions.cap_network_publish',
  'connections.use': 'extensions.cap_connections_use',
  'connections.manage': 'extensions.cap_connections_manage',
  'secrets.use': 'extensions.cap_secrets_use',
  'catalog.propose': 'extensions.cap_catalog_propose',
  'dictation.transcribe': 'extensions.cap_dictation_transcribe',
  'ui.split': 'extensions.cap_ui_split',
  'profile.read': 'extensions.cap_profile_read',
  'profile.write': 'extensions.cap_profile_write',
  'agents.delegate': 'extensions.cap_agents_delegate',
  'journal.read': 'extensions.cap_journal_read',
};

/** What the permission allows, in words; an unknown one keeps its own name. */
export function permissionName(spec: PermissionSpec, language: string): string {
  const given = pickText(spec.title, language);
  if (given && given !== spec.capability) return given;
  const key = NAME_KEYS[spec.capability];
  return key ? t(key) : spec.capability;
}

const REACH_KEYS = {
  computer: 'extensions.reachComputer',
  outside: 'extensions.reachOutside',
  change: 'extensions.reachChange',
  read: 'extensions.reachRead',
  unknown: 'extensions.reachUnknown',
} as const satisfies Record<PermissionReach, TranslationKey>;

export function reachLabel(reach: PermissionReach): string {
  return t(REACH_KEYS[reach]);
}

const SCOPE_KEYS = {
  team: 'extensions.scope_team',
  project: 'extensions.scope_project',
  entities: 'extensions.scope_entities',
  hosts: 'extensions.scope_hosts',
  pathPrefix: 'extensions.scope_pathPrefix',
  machine: 'extensions.scope_machine',
  machineTool: 'extensions.scope_machineTool',
  connection: 'extensions.scope_connection',
  secretOperation: 'extensions.scope_secretOperation',
  curatorQueue: 'extensions.scope_curatorQueue',
} as const satisfies Record<ScopeKind, TranslationKey>;

/** Where the permission applies, with the sites or program it names. */
export function scopeText(spec: PermissionSpec): string {
  const { kind, names } = readScope(spec.scope, spec.scopeNames);
  const scope = kind ? t(SCOPE_KEYS[kind]) : t('extensions.scopeUnknown');
  return names.length > 0
    ? t('extensions.scopeNamed', { scope, names: names.join(', ') })
    : scope;
}
