import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { ConfirmDialog } from '@ui';
import type { RevokeFlow } from '../../primitives/revoke';

/** Asks before revoking; the revoke applies at once once confirmed. */
export function RevokeConfirm(props: {
  flow: RevokeFlow;
  packageName: string;
}) {
  const state = () => props.flow.state();
  return (
    <ConfirmDialog
      open={state().t === 'confirming' || state().t === 'revoking'}
      onOpenChange={(open) => {
        if (!open) props.flow.cancel();
      }}
      pending={state().t === 'revoking'}
      tone="danger"
      title={t('extensions.confirmRevokeTitle')}
      body={t('extensions.confirmRevokeBody', { name: props.packageName })}
      confirmLabel={t('extensions.permissionRevoke')}
      cancelLabel={t('extensions.cancel')}
      onConfirm={() => fireAndForget(props.flow.confirm(), 'extensions')}
    />
  );
}
