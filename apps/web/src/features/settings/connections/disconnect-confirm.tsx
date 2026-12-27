import { t } from '@app/lib/i18n';
import { ConfirmDialog } from '@ui';

export type DisconnectConfirm = {
  title: string;
  body: string;
  confirmLabel?: string;
  onConfirm: () => void;
};

export function DisconnectConfirmDialog(props: {
  request: DisconnectConfirm | null;
  onClose: () => void;
}) {
  return (
    <ConfirmDialog
      open={props.request !== null}
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
<<<<<<< HEAD
      title={props.request?.title ?? 'Disconnect from Rox'}
||||||| 969dd62ca1
      title={props.request?.title ?? 'Disconnect from Macro'}
=======
      title={props.request?.title ?? t('settingsIntegrations.disconnectTitle')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
      body={props.request?.body}
      confirmLabel={
        props.request?.confirmLabel ??
        t('settingsIntegrations.disconnectConfirm')
      }
      tone="danger"
      onConfirm={() => {
        const request = props.request;
        if (!request) return;
        props.onClose();
        request.onConfirm();
      }}
    />
  );
}
