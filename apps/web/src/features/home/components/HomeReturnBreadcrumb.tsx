import { ViewBreadcrumbs } from '@app/components/view-shell';
import { interfaceLanguage } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';

export function HomeReturnBreadcrumb(props: { onReturn: () => void }) {
  return (
    <nav
      aria-label={
        interfaceLanguage() === 'en' ? 'Home location' : 'Раздел «Главная»'
      }
      class="flex items-center gap-0.5"
    >
      <ViewBreadcrumbs.ReturnButton
        data-allow-focus-in-preview
        onClick={props.onReturn}
      >
        {isTouchDevice()
          ? interfaceLanguage() === 'en'
            ? 'Notifications'
            : 'Уведомления'
          : interfaceLanguage() === 'en'
            ? 'Home'
            : 'Главная'}
      </ViewBreadcrumbs.ReturnButton>
      <ViewBreadcrumbs.Separator />
    </nav>
  );
}
