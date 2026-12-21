import { usePreference } from '@app/preferences/use-preference';
import CheckIcon from '@icon/system/regular/check.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import TagIcon from '@icon/system/regular/tag.svg';
import XIcon from '@icon/system/regular/x.svg';
import { createMemo, createSignal, For, Show } from 'solid-js';

export const DRIVE_DOC_TAGS_STORAGE_KEY = 'macro:drive:doc-tags:v1';

export type DocumentTagColor =
  | 'blue'
  | 'emerald'
  | 'amber'
  | 'rose'
  | 'violet'
  | 'slate';

export type DocumentTag = {
  id: string;
  label: string;
  color: DocumentTagColor;
};

export type DocumentTagsState = {
  catalog: DocumentTag[];
  byEntity: Record<string, string[]>;
};

export const TAG_COLOR_CLASSES: Record<DocumentTagColor, string> = {
  blue: 'border-blue-500/30 bg-blue-500/10 text-blue-700 dark:text-blue-300',
  emerald:
    'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300',
  amber:
    'border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300',
  rose: 'border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-300',
  violet:
    'border-violet-500/30 bg-violet-500/10 text-violet-700 dark:text-violet-300',
  slate: 'border-edge-muted bg-hover text-ink-muted',
};

const TAG_COLOR_SWATCHES: readonly {
  color: DocumentTagColor;
  label: string;
  dotClass: string;
}[] = [
  { color: 'blue', label: 'Синий', dotClass: 'bg-blue-500' },
  { color: 'emerald', label: 'Зелёный', dotClass: 'bg-emerald-500' },
  { color: 'amber', label: 'Жёлтый', dotClass: 'bg-amber-500' },
  { color: 'rose', label: 'Красный', dotClass: 'bg-rose-500' },
  { color: 'violet', label: 'Фиолетовый', dotClass: 'bg-violet-500' },
  { color: 'slate', label: 'Серый', dotClass: 'bg-slate-400' },
];

export const DEFAULT_DOCUMENT_TAGS: readonly DocumentTag[] = [
  { id: 'important', label: 'Важно', color: 'rose' },
  { id: 'draft', label: 'Черновик', color: 'amber' },
  { id: 'review', label: 'Ревью', color: 'blue' },
  { id: 'product', label: 'Продукт', color: 'violet' },
  { id: 'archive', label: 'Архив', color: 'slate' },
];

const DEFAULT_TAGS_STATE: DocumentTagsState = {
  catalog: [...DEFAULT_DOCUMENT_TAGS],
  byEntity: {},
};

function makeTagId(label: string): string {
  const slug = label
    .trim()
    .toLowerCase()
    .replace(/\s+/g, '-')
    .replace(/[^\p{L}\p{N}-]+/gu, '');
  return slug || `tag-${Date.now()}`;
}

/**
 * Persisted custom document & database tag catalog and entity assignments.
 */
export function useDocumentTags() {
  const [state, setState] = usePreference<DocumentTagsState>(
    DRIVE_DOC_TAGS_STORAGE_KEY,
    { default: DEFAULT_TAGS_STATE }
  );

  const catalog = () => state().catalog;

  const getEntityTagIds = (entityId: string): string[] =>
    state().byEntity[entityId] ?? [];

  const getEntityTags = (entityId: string): DocumentTag[] => {
    const ids = new Set(getEntityTagIds(entityId));
    return state().catalog.filter((tag) => ids.has(tag.id));
  };

  const toggleTag = (entityId: string, tagId: string) => {
    setState((prev) => {
      const current = prev.byEntity[entityId] ?? [];
      const next = current.includes(tagId)
        ? current.filter((id) => id !== tagId)
        : [...current, tagId];
      return {
        ...prev,
        byEntity: {
          ...prev.byEntity,
          [entityId]: next,
        },
      };
    });
  };

  const removeTag = (entityId: string, tagId: string) => {
    setState((prev) => {
      const current = prev.byEntity[entityId] ?? [];
      return {
        ...prev,
        byEntity: {
          ...prev.byEntity,
          [entityId]: current.filter((id) => id !== tagId),
        },
      };
    });
  };

  const createTag = (
    label: string,
    color: DocumentTagColor,
    assignToEntityId?: string
  ): DocumentTag | null => {
    const trimmed = label.trim();
    if (!trimmed) return null;

    const existing = state().catalog.find(
      (tag) => tag.label.toLowerCase() === trimmed.toLowerCase()
    );
    if (existing) {
      if (
        assignToEntityId &&
        !getEntityTagIds(assignToEntityId).includes(existing.id)
      ) {
        toggleTag(assignToEntityId, existing.id);
      }
      return existing;
    }

    const baseId = makeTagId(trimmed);
    const usedIds = new Set(state().catalog.map((tag) => tag.id));
    let id = baseId;
    let suffix = 2;
    while (usedIds.has(id)) {
      id = `${baseId}-${suffix++}`;
    }

    const nextTag: DocumentTag = { id, label: trimmed, color };
    setState((prev) => {
      const nextByEntity = assignToEntityId
        ? {
            ...prev.byEntity,
            [assignToEntityId]: [
              ...(prev.byEntity[assignToEntityId] ?? []),
              nextTag.id,
            ],
          }
        : prev.byEntity;
      return {
        catalog: [...prev.catalog, nextTag],
        byEntity: nextByEntity,
      };
    });
    return nextTag;
  };

  return {
    state,
    catalog,
    getEntityTagIds,
    getEntityTags,
    toggleTag,
    removeTag,
    createTag,
  };
}

export type DocumentTagBadgesProps = {
  entityId: string;
  editable?: boolean;
  compact?: boolean;
  class?: string;
};

/**
 * Colored tag pills for a document or database with an inline quick tag picker.
 */
export function DocumentTagBadges(props: DocumentTagBadgesProps) {
  const tags = useDocumentTags();
  const [pickerOpen, setPickerOpen] = createSignal(false);
  const [draftLabel, setDraftLabel] = createSignal('');
  const [draftColor, setDraftColor] = createSignal<DocumentTagColor>('blue');

  const assigned = createMemo(() => tags.getEntityTags(props.entityId));
  const assignedIds = createMemo(
    () => new Set(tags.getEntityTagIds(props.entityId))
  );
  const editable = () => props.editable ?? true;

  const submitNewTag = (event: SubmitEvent) => {
    event.preventDefault();
    const created = tags.createTag(draftLabel(), draftColor(), props.entityId);
    if (created) {
      setDraftLabel('');
    }
  };

  return (
    <div
      class={`relative inline-flex flex-wrap items-center gap-1 ${props.class ?? ''}`}
    >
      <For each={assigned()}>
        {(tag) => (
          <span
            data-tag-id={tag.id}
            data-tag-color={tag.color}
            class={`inline-flex items-center gap-1 rounded-full border font-medium leading-none ${
              TAG_COLOR_CLASSES[tag.color]
            } ${props.compact ? 'px-1.5 py-0.5 text-[10px]' : 'px-2 py-0.5 text-[11px]'}`}
          >
            <span>{tag.label}</span>
            <Show when={editable()}>
              <button
                type="button"
                aria-label={`Убрать тег ${tag.label}`}
                onClick={(event) => {
                  event.stopPropagation();
                  tags.removeTag(props.entityId, tag.id);
                }}
                class="inline-flex size-3 items-center justify-center rounded-full opacity-70 transition-opacity hover:opacity-100"
              >
                <XIcon aria-hidden="true" class="size-2.5" />
              </button>
            </Show>
          </span>
        )}
      </For>

      <Show when={editable()}>
        <button
          type="button"
          aria-label="Выбрать теги"
          aria-expanded={pickerOpen()}
          onClick={(event) => {
            event.stopPropagation();
            setPickerOpen((open) => !open);
          }}
          class={`inline-flex items-center gap-1 rounded-full border border-dashed border-edge-muted font-medium leading-none text-ink-extra-muted transition-colors hover:bg-hover hover:text-ink ${
            props.compact
              ? 'px-1.5 py-0.5 text-[10px]'
              : 'px-2 py-0.5 text-[11px]'
          }`}
        >
          <TagIcon aria-hidden="true" class="size-3" />
          <span>Тег</span>
        </button>
      </Show>

      <Show when={editable() && pickerOpen()}>
        <div
          role="dialog"
          aria-label="Выбор тегов"
          onClick={(event) => event.stopPropagation()}
          class="absolute left-0 top-full z-20 mt-1.5 flex w-60 flex-col gap-2 rounded-xl border border-edge-muted bg-popover p-2.5 shadow-lg"
        >
          <div class="flex flex-col gap-1">
            <For each={tags.catalog()}>
              {(tag) => {
                const selected = () => assignedIds().has(tag.id);
                return (
                  <button
                    type="button"
                    aria-pressed={selected()}
                    onClick={() => tags.toggleTag(props.entityId, tag.id)}
                    class="flex items-center justify-between gap-2 rounded-lg px-2 py-1 text-left text-xs transition-colors hover:bg-hover"
                  >
                    <span
                      class={`inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-medium leading-none ${TAG_COLOR_CLASSES[tag.color]}`}
                    >
                      {tag.label}
                    </span>
                    <Show when={selected()}>
                      <CheckIcon aria-hidden="true" class="size-3.5 text-ink" />
                    </Show>
                  </button>
                );
              }}
            </For>
          </div>

          <form
            onSubmit={submitNewTag}
            class="flex flex-col gap-1.5 border-t border-edge-muted pt-2"
          >
            <input
              type="text"
              value={draftLabel()}
              onInput={(event) => setDraftLabel(event.currentTarget.value)}
              placeholder="Новый тег"
              aria-label="Название нового тега"
              class="h-7 rounded-md border border-edge-muted bg-transparent px-2 text-xs text-ink placeholder:text-ink-placeholder focus:outline-none focus:ring-1 focus:ring-ink/30"
            />
            <div class="flex items-center justify-between gap-1">
              <div class="flex items-center gap-1">
                <For each={TAG_COLOR_SWATCHES}>
                  {(swatch) => (
                    <button
                      type="button"
                      aria-label={`Цвет: ${swatch.label}`}
                      aria-pressed={draftColor() === swatch.color}
                      onClick={() => setDraftColor(swatch.color)}
                      class={`size-4 rounded-full ${swatch.dotClass} ${
                        draftColor() === swatch.color
                          ? 'ring-2 ring-ink/60 ring-offset-1'
                          : 'opacity-70 hover:opacity-100'
                      }`}
                    />
                  )}
                </For>
              </div>
              <button
                type="submit"
                disabled={!draftLabel().trim()}
                class="inline-flex items-center gap-1 rounded-md border border-edge-muted px-2 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-hover disabled:opacity-40"
              >
                <PlusIcon aria-hidden="true" class="size-3" />
                <span>Добавить</span>
              </button>
            </div>
          </form>
        </div>
      </Show>
    </div>
  );
}
