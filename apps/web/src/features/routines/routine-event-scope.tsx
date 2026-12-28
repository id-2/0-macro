import { t } from '@app/lib/i18n';
import { useQuickAccessEntities } from '@property/editors/selectors/entityUtils';
import { PropertyEntitySelector } from '@property/editors/selectors/PropertyEntitySelector';
import { Tabs } from '@ui';
import { Show, Suspense } from 'solid-js';
import { RoutinePickerSkeleton } from './components/routine-skeletons';
import {
  callEventScopeLabel,
  type RoutineEventName,
} from './core/routine-triggers';
import { InboxScopeLabel } from './routine-event-inboxes';

type ScopeProps = {
  kind: 'CHANNEL' | 'DOCUMENT' | 'TASK' | 'THREAD' | 'CALL_RECORD';
  ids?: string[];
  events?: readonly RoutineEventName[];
};

export function RoutineEventScopeLabel(props: ScopeProps) {
  const entities = useQuickAccessEntities(() => props.kind);
  const label = () => {
    if (props.kind === 'CALL_RECORD' && props.ids === undefined)
      return callEventScopeLabel(props.events ?? ['call.ended']);
    if (props.ids === undefined) return t(`routinesUi.scope_any_${props.kind}`);
    if (!props.ids.length) return t(`routinesUi.scope_choose_${props.kind}`);
    if (props.ids.length > 1)
      return t(`routinesUi.scope_count_${props.kind}`, {
        total: props.ids.length,
      });
    const entity = entities.items().find((item) => item.id === props.ids?.[0]);
    return entity?.data.name ?? t(`routinesUi.scope_selected_${props.kind}`);
  };
  return (
    <Show
      when={props.kind === 'THREAD' && props.ids === undefined}
      fallback={<span title={label()}>{label()}</span>}
    >
      <InboxScopeLabel />
    </Show>
  );
}

/** Inline search inside the trigger panel; never opens another popover. */
export function RoutineEntityPicker(props: {
  entityType: ScopeProps['kind'] | 'USER' | 'INITIATIVE';
  placeholder: string;
  ids: string[];
  onChange: (ids: string[]) => void;
}) {
  return (
    <Suspense
      fallback={
        <RoutinePickerSkeleton label={t('routinesUi.loadingItems')} search />
      }
    >
      <div class="overflow-hidden rounded-lg border border-edge-muted">
        <PropertyEntitySelector
          config={{
            isMultiSelect: true,
            placeholder: props.placeholder,
            specificEntityType: props.entityType,
            visibleCheckboxes: true,
          }}
          selectedOptions={() => new Set(props.ids)}
          setSelectedOptions={(ids) => props.onChange([...ids])}
        />
      </div>
    </Suspense>
  );
}

export function RoutineEventScope(
  props: ScopeProps & {
    onChange: (ids: string[] | undefined) => void;
  }
) {
  return (
    <div class="grid gap-1.5">
      <span class="text-xs font-medium">{t('routinesUi.appliesTo')}</span>
      <Tabs
        aria-label={t('routinesUi.appliesTo')}
        size="sm"
        fullWidth
        options={[
          {
            value: 'any',
            label: t(`routinesUi.scope_any_${props.kind}`),
          },
          {
            value: 'specific',
            label: t(`routinesUi.scope_specific_${props.kind}`),
          },
        ]}
        value={props.ids === undefined ? 'any' : 'specific'}
        onChange={(value) => props.onChange(value === 'any' ? undefined : [])}
      />
      <Show
        when={props.ids}
        fallback={
          <p class="text-xs text-ink-muted">
            {t(`routinesUi.scope_every_${props.kind}`)}
          </p>
        }
      >
        {(ids) => (
          <RoutineEntityPicker
            entityType={props.kind}
            placeholder={t(`routinesUi.scope_search_${props.kind}`)}
            ids={ids()}
            onChange={props.onChange}
          />
        )}
      </Show>
    </div>
  );
}
