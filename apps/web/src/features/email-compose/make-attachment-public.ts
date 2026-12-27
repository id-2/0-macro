import { analytics } from '@app/lib/analytics';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { ensureEmailAttachmentPublic } from '@queries/email/integration';
import { Telemetry } from '@rox-one/observability';

export const makeAttachmentPublic = async (attachmentId: string) => {
  const result = await ensureEmailAttachmentPublic(attachmentId);
  if (!result) return;
  if (!result.isErr()) {
    toast.success(t('mailCompose.recipientsCanView'), {
      subtext: t('mailCompose.sharedPublic'),
    });
    analytics.track('share_entity', {
      entityType: 'email_attachment',
      entityId: attachmentId,
      shareMethod: 'attachment_public',
      accessLevel: 'view',
    });
  } else {
    toast.alert(t('mailCompose.recipientsCannotView'), {
      subtext: t('mailCompose.askOwner'),
    });
    Telemetry.error('Failed to make attachment public', {
      errors: JSON.stringify(result.error),
    });
  }
};
