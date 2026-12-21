import { HOME_SETUP_PROMOTION as COPY } from '@app/features/sidebar-promotion/core/promotions';
import { SidebarPromotion } from '@app/features/sidebar-promotion/sidebar-promotion';
import { interfaceLanguage } from '@app/lib/i18n';
import type { SetupStatus } from '../agent-setup';

export function HomeSetupPromotion(props: {
  class?: string;
  status: SetupStatus | undefined;
  onOpen: () => void;
}) {
  return (
    <SidebarPromotion
      id={COPY.id}
      applies={
        props.status !== undefined &&
        props.status.run?.state !== 'complete' &&
        props.status.run?.state !== 'rolled_back'
      }
      logos={COPY.logos}
      headline={COPY.headline}
      pitch={COPY.pitch}
      class={props.class}
      dismissLabel={
        interfaceLanguage() === 'en'
          ? 'Dismiss workspace setup'
          : 'Скрыть настройку рабочего пространства'
      }
      action={{ label: COPY.action, onClick: props.onOpen }}
    />
  );
}
