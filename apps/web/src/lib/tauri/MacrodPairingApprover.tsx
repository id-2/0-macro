import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useUserId } from '@core/context/user';
import { useSignedInAccountLabel } from '@core/user/signed-in-account';
import { fireAndForget } from '@core/util/fireAndForget';
import { fetchUserInfo } from '@queries/auth/user-info';
import { useApproveOwnHarnessPairingMutation } from '@queries/harnesses/harnesses';
import { ConfirmDialog } from '@ui';
import { macrodStatus, macrodStop, onMacrodStatus } from './macrod';
import { createPairingConfirmation } from './pairing-confirmation';

const SURFACE = 'macrod-pairing-approver';

/**
 * Asks before the bundled macrod daemon joins the signed-in account, wherever
 * the user is in the app. The daemon also opens a pairing on its own (at app
 * launch or a restart, when its credential is gone), and whoever is signed in
 * then may not be who set it up, so the question names the account. Mounted by
 * `LocalRuntimeHost`.
 */
export function MacrodPairingApprover() {
  const approve = useApproveOwnHarnessPairingMutation();
  const userId = useUserId();
  const account = useSignedInAccountLabel();
  const pairing = createPairingConfirmation({
    status: macrodStatus,
    onStatus: onMacrodStatus,
    stop: macrodStop,
    shownUserId: userId,
    fetchUserId: async () => (await fetchUserInfo({ fresh: true })).id,
    approve: (code) => approve.mutateAsync(code),
    onApproveFailed: (error) => {
      console.error('Failed to approve the pairing', error);
      toast.failure(t('localRuntime.pairFailed'));
    },
  });

  return (
    <ConfirmDialog
      open={pairing.code() !== undefined && userId() !== undefined}
      onOpenChange={(open) => {
        if (!open) fireAndForget(pairing.decline(), SURFACE);
      }}
      title={t('localRuntime.pairTitle')}
      body={
        <>
          <p>{t('localRuntime.pairBody', { account: account() })}</p>
          <p class="mt-2">
            {t('localRuntime.pairCode', { code: pairing.code() ?? '' })}
          </p>
        </>
      }
      confirmLabel={t('localRuntime.pairConfirm')}
      cancelLabel={t('localRuntime.pairDecline')}
      // Declining turns the daemon off, so only the buttons answer.
      dismissible={false}
      pending={pairing.pending()}
      onConfirm={() => fireAndForget(pairing.connect(), SURFACE)}
    />
  );
}
