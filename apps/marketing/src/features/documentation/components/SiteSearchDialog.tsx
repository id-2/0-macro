import { Dialog } from '@kobalte/core/dialog';
import { SiteSearch } from './SiteSearch';

/** The same search from any page, opened with Ctrl K or the header button. */
export default function SiteSearchDialog(props: { onClose: () => void }) {
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay class="rx-search-overlay" />
        <Dialog.Content class="rx rx-search-dialog" lang="ru">
          <Dialog.Title class="rx-sr-only">Поиск по сайту</Dialog.Title>
          <SiteSearch
            autofocus
            label="Поиск по сайту"
            placeholder="Найти страницу"
            onNavigate={props.onClose}
          />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
}
