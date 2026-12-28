import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { catchToResult } from '@core/util/result';
import {
  type AccountCopy,
  accountScope,
  findUnownedEdits,
  openAccountCopy,
  takeUnownedEdits,
} from '@rox-one/collaboration/collab/account-copy';
import { type Accessor, createEffect, on } from 'solid-js';

/** Asks whether unsent edits last saved at `savedAt` are the person's own. */
export type AskIfOwn = (
  documentId: string,
  savedAt: number
) => Promise<boolean>;

const askIfOwn: AskIfOwn = async (documentId, savedAt) => {
  // Rarely shown, so an editor's session doesn't load the dialog up front.
  const [{ confirmDialog }, { fetchDocumentMetadata }] = await Promise.all([
    import('@ui'),
    import('@queries/storage/document-metadata'),
  ]);
  const document = await catchToResult(() => fetchDocumentMetadata(documentId));
  const name = document.isOk() ? document.value.documentName : undefined;
  const date = new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'long',
    timeStyle: 'short',
  }).format(savedAt);
  return confirmDialog({
    title: t('unsentEdits.title'),
    body: name
      ? t('unsentEdits.named', { name, date })
      : t('unsentEdits.unnamed', { date }),
    confirmLabel: t('unsentEdits.take'),
    cancelLabel: t('unsentEdits.leave'),
  });
};

/** The accounts' documents already asked about since the page loaded. */
const asked = new Set<string>();

/**
 * Edits stored before local copies had an owner may be another person's. Asks
 * once per page load, and adds them under `account` only on a yes; otherwise
 * they stay where they are, unsent.
 */
export async function offerUnownedEdits(
  documentId: string,
  account: string,
  ask: AskIfOwn = askIfOwn
): Promise<void> {
  const question = accountScope(account, documentId);
  if (asked.has(question)) return;
  asked.add(question);
  const newest = (await findUnownedEdits(documentId)).at(-1);
  if (newest && (await ask(documentId, newest.createdAt)))
    await takeUnownedEdits(documentId, account);
}

/**
 * The signed-in account's saved copy of a document, for an editor's session.
 * Once the person can edit, offers them any unsent edits without an owner.
 */
export function useAccountCopy(options: {
  documentId: string;
  account: string | undefined;
  canEdit: Accessor<boolean>;
}): AccountCopy {
  const { documentId, account, canEdit } = options;
  if (account)
    createEffect(
      on(canEdit, (editable) => {
        if (editable)
          fireAndForget(
            offerUnownedEdits(documentId, account),
            'unowned-edits'
          );
      })
    );
  return openAccountCopy(documentId, account);
}
