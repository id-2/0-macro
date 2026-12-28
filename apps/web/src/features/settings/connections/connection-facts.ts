import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';

export type ConnectionFactId =
  | 'owner'
  | 'access'
  | 'sync'
  | 'history'
  | 'limits'
  | 'disconnect';

/** One thing to know about a connection before making or ending it. */
export type ConnectionFact = { id: ConnectionFactId; text: string };

/** What the facts are about. */
export type ConnectionSubject =
  | {
      kind: 'gmail' | 'outlook' | 'imap';
      /** Addresses of the viewer's own inboxes. */
      own: readonly string[];
      /** Addresses of inboxes other people shared with the viewer. */
      shared: readonly string[];
    }
  | { kind: 'github'; username: string | undefined }
  | { kind: 'granola' }
  /** The viewer's own WhatsApp, linked as a device. */
  | { kind: 'whatsapp' }
  /** An app agents use through MCP. */
  | { kind: 'app'; name: string }
  /** An MCP server the user added by URL. */
  | { kind: 'server' }
  /** Rox's own MCP server, set up in an AI app. */
  | { kind: 'rox-mcp' }
  | { kind: 'local-agents' };

export function connectionFactLabel(id: ConnectionFactId): string {
  return match(id)
    .with('owner', () => t('settingsIntegrations.factOwner'))
    .with('access', () => t('settingsIntegrations.factAccess'))
    .with('sync', () => t('settingsIntegrations.factSync'))
    .with('history', () => t('settingsIntegrations.factHistory'))
    .with('limits', () => t('settingsIntegrations.factLimits'))
    .with('disconnect', () => t('settingsIntegrations.factDisconnect'))
    .exhaustive();
}

function inboxOwner(own: readonly string[], shared: readonly string[]): string {
  const lines = [];
  if (own.length > 0)
    lines.push(
      t('settingsIntegrations.ownerInboxes', { accounts: own.join(', ') })
    );
  if (shared.length > 0)
    lines.push(
      t('settingsIntegrations.ownerSharedInboxes', {
        accounts: shared.join(', '),
      })
    );
  return lines.length > 0
    ? lines.join(' ')
    : t('settingsIntegrations.ownerInbox');
}

/**
 * Whose a connection is, what it may do, what it syncs, what happens to
 * history, and what disconnecting does. Each line states what the code does
 * today, and says so where Rox can't tell (such as the time of the last sync).
 */
export function connectionFacts(subject: ConnectionSubject): ConnectionFact[] {
  return match(subject)
    .with({ kind: 'gmail' }, { kind: 'outlook' }, { kind: 'imap' }, (mail) => [
      { id: 'owner' as const, text: inboxOwner(mail.own, mail.shared) },
      {
        id: 'access' as const,
        text: match(mail.kind)
          .with('gmail', () => t('settingsIntegrations.gmailAccess'))
          .with('outlook', () => t('settingsIntegrations.outlookAccess'))
          .with('imap', () => t('settingsIntegrations.imapAccess'))
          .exhaustive(),
      },
      { id: 'sync' as const, text: t('settingsIntegrations.mailSync') },
      { id: 'history' as const, text: t('settingsIntegrations.mailHistory') },
      {
        id: 'disconnect' as const,
        text: t('settingsIntegrations.mailDisconnect'),
      },
    ])
    .with({ kind: 'github' }, ({ username }) => [
      {
        id: 'owner' as const,
        text: username
          ? t('settingsIntegrations.githubOwnerNamed', { username })
          : t('settingsIntegrations.githubOwner'),
      },
      { id: 'access' as const, text: t('settingsIntegrations.githubAccess') },
      { id: 'sync' as const, text: t('settingsIntegrations.githubSync') },
      {
        id: 'disconnect' as const,
        text: t('settingsIntegrations.githubDisconnect'),
      },
    ])
    .with({ kind: 'granola' }, () => [
      { id: 'owner' as const, text: t('settingsIntegrations.granolaOwner') },
      { id: 'access' as const, text: t('settingsIntegrations.granolaAccess') },
      { id: 'sync' as const, text: t('settingsIntegrations.granolaSync') },
      {
        id: 'history' as const,
        text: t('settingsIntegrations.granolaHistory'),
      },
      {
        id: 'disconnect' as const,
        text: t('settingsIntegrations.granolaDisconnect'),
      },
    ])
    .with({ kind: 'whatsapp' }, () => [
      { id: 'owner' as const, text: t('settingsIntegrations.whatsappOwner') },
      { id: 'access' as const, text: t('settingsIntegrations.whatsappAccess') },
      { id: 'sync' as const, text: t('settingsIntegrations.whatsappSync') },
      {
        id: 'history' as const,
        text: t('settingsIntegrations.whatsappHistory'),
      },
      {
        id: 'disconnect' as const,
        text: t('settingsIntegrations.whatsappDisconnect'),
      },
    ])
    .with({ kind: 'app' }, ({ name }) => [
      {
        id: 'owner' as const,
        text: t('settingsIntegrations.appOwner', { name }),
      },
      {
        id: 'access' as const,
        text: t('settingsIntegrations.appAccess', { name }),
      },
      {
        id: 'sync' as const,
        text: t('settingsIntegrations.appSync', { name }),
      },
      { id: 'history' as const, text: t('settingsIntegrations.appHistory') },
      {
        id: 'disconnect' as const,
        text: t('settingsIntegrations.appDisconnect', { name }),
      },
    ])
    .with({ kind: 'server' }, () => [
      { id: 'owner' as const, text: t('settingsIntegrations.serverOwner') },
      { id: 'access' as const, text: t('settingsIntegrations.serverAccess') },
      { id: 'sync' as const, text: t('settingsIntegrations.serverSync') },
      {
        id: 'disconnect' as const,
        text: t('settingsIntegrations.serverDisconnect'),
      },
    ])
    .with({ kind: 'rox-mcp' }, () => [
      { id: 'access' as const, text: t('settingsIntegrations.roxMcpAccess') },
    ])
    .with({ kind: 'local-agents' }, () => [
      {
        id: 'access' as const,
        text: t('settingsIntegrations.localAgentsAccess'),
      },
      {
        id: 'sync' as const,
        text: t('settingsIntegrations.localAgentsSync'),
      },
    ])
    .exhaustive();
}
