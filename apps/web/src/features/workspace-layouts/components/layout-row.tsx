import { t } from '@app/lib/i18n';
import DotsThreeIcon from '@icon/system/regular/dots-three.svg';
import { Dropdown } from '@ui';
import { paneTotal, type WorkspaceLayout } from '../core/workspace-layout';

/** A saved layout: its name opens it, and its menu changes it. */
export function LayoutRow(props: {
  layout: WorkspaceLayout;
  disabled: boolean;
  onOpen: () => void;
  onSaveOver: () => void;
  onRename: () => void;
  onDelete: () => void;
}) {
  const summary = () =>
    [
      t('workspaceLayouts.tabCount', {
        count: props.layout.state.tabs.length,
      }),
      t('tabs.splitCount', { count: paneTotal(props.layout.state) }),
    ].join(' · ');

  return (
    <div class="flex items-center gap-1">
      <button
        type="button"
        class="flex min-h-12 min-w-0 flex-1 flex-col justify-center rounded-lg px-3 text-left outline-none hover:bg-hover focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-50"
        disabled={props.disabled}
        onClick={() => props.onOpen()}
      >
        <span class="w-full truncate text-sm text-ink">
          {props.layout.name}
        </span>
        <span class="w-full truncate text-xs text-ink-muted">{summary()}</span>
      </button>
      <Dropdown placement="bottom-end">
        <Dropdown.Trigger
          variant="ghost"
          size="icon-md"
          disabled={props.disabled}
          aria-label={t('workspaceLayouts.actions', {
            name: props.layout.name,
          })}
        >
          <DotsThreeIcon class="size-4" />
        </Dropdown.Trigger>
        <Dropdown.Content class="min-w-48 max-w-[calc(100vw-2rem)]">
          <Dropdown.Group>
            <Dropdown.Item onSelect={props.onSaveOver}>
              {t('workspaceLayouts.saveOver')}
            </Dropdown.Item>
            <Dropdown.Item onSelect={props.onRename}>
              {t('common.rename')}
            </Dropdown.Item>
            <Dropdown.Item onSelect={props.onDelete}>
              <span class="text-failure-ink">{t('common.delete')}</span>
            </Dropdown.Item>
          </Dropdown.Group>
        </Dropdown.Content>
      </Dropdown>
    </div>
  );
}
