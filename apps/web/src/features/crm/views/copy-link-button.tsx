import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import LinkIcon from '@icon/system/regular/link.svg';
import { Button, ButtonGroup, CopyButton } from '@ui';
import { useCrmContext } from '../context/crm-context';

export function CrmCopyLinkButton(props: {
  id: string;
  type: 'company' | 'contact';
  grouped?: boolean;
}) {
  const { copyRecordLink } = useCrmContext();
  const copyLink = () => copyRecordLink({ type: props.type, id: props.id });
  const copyLabel = () =>
    props.type === 'company'
      ? t('crmExtra.copyCompanyLink')
      : t('crmExtra.copyContactLink');
  const size = () => {
    if (isTouchDevice()) return 'icon-lg';
    return props.grouped ? 'icon-sm' : 'icon-md';
  };

  return (
    <CopyButton
      aria-label={copyLabel()}
      as={props.grouped ? ButtonGroup.Button : Button}
      variant="ghost"
      size={size()}
      tooltip={copyLabel()}
      onClick={copyLink}
      icon={<LinkIcon class="size-4 touch:size-6" />}
    ></CopyButton>
  );
}
