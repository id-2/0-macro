import { interfaceLanguage } from '@app/lib/i18n';
import { t } from '@app/lib/i18n';
import ArrowUp from '@icon/system/bold/arrow-up-bold.svg';
import { Button } from '@ui';
import { useMobileComposer } from './context';

type MobileComposerSendProps = {
  disabled: boolean;
  blockedReason?: string;
  onSend: () => void;
};

export function MobileComposerSend(props: MobileComposerSendProps) {
  const state = useMobileComposer();
  const label = () => (interfaceLanguage() === 'en' ? 'Send' : 'Отправить');
  return (
    <Button
      variant="primary"
      finish="flat"
      size={state.collapsed() ? 'icon-lg' : 'icon-md'}
      class="rounded-full bg-composer-action text-composer-action-ink data-disabled:opacity-50"
<<<<<<< HEAD
      aria-label={label()}
      tooltip={label()}
||||||| 969dd62ca1
      aria-label="Send"
      tooltip="Send"
=======
      aria-label={t('agentsView.send')}
      tooltip={t('agentsView.send')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
      title={props.blockedReason}
      disabled={props.disabled}
      onClick={props.onSend}
    >
      <ArrowUp class="size-5 shrink-0" />
    </Button>
  );
}
