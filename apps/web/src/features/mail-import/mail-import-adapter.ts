import { useFlowTrace } from '@app/observability/flow';
import {
  assertQueryAccount,
  isCurrentQueryAccount,
  type QueryAccount,
} from '@queries/auth/account-scope';
import { queryClient } from '@queries/client';
import { Telemetry } from '@rox-one/observability';
import { emailClient } from '@service-email/client';
import type { MailImportHistory, MailImportSource } from './context/contracts';
import { createMailImportHistory } from './queries/mail-import-history';
import { createMailImportSource as createSource } from './queries/mail-import-source';

export function useMailImportHistory(account: QueryAccount): MailImportHistory {
  return createMailImportHistory({
    account,
    client: emailClient,
    queryClient,
    assertAccount: assertQueryAccount,
    trace: useFlowTrace(),
  });
}

/** Credentials and archive bodies pass through the existing authenticated transport. */
export function createMailImportSource(
  account: QueryAccount
): MailImportSource {
  return createSource({
    account,
    client: emailClient,
    queryClient,
    isCurrentAccount: isCurrentQueryAccount,
    captureTrace: Telemetry.captureContext,
  });
}
