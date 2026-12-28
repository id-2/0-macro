import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Checkbox, Input } from '@ui';
import {
  createSignal,
  For,
  Index,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
} from 'solid-js';
import {
  blockObjectId,
  RelationField,
  type RelationSource,
  RollupField,
} from './BlockRelationFields';
import { BlockScroll } from './BlockScroll';
import {
  type BlockData,
  type Field,
  MAX_BLOCK_FIELDS,
  MAX_BLOCK_TAGS,
  MAX_TAG_TEMPLATES,
  splitTags,
  templateAncestors,
  templateColumns,
  validateBlockData,
  validFieldValue,
  type Workspace,
  withTemplates,
} from './block-data';
import type { OutlineBlock } from './block-outline';
import { readRollup } from './block-rollups';

export type PropertyDraft = {
  row: OutlineBlock;
  data: BlockData;
  workspace: Workspace;
};

export function BlockProperties(props: {
  draft: PropertyDraft;
  source: RelationSource;
  onCancel: () => void;
  /** `parent` is the tag the saved template extends, when it extends one. */
  onSave: (value: BlockData, template: boolean, parent?: string) => boolean;
}) {
  const { data, workspace, row } = props.draft;
  const [names, setNames] = createSignal(data.tags.join(', '));
  const [fields, setFields] = createSignal(data.fields);
  const [remember, setRemember] = createSignal(false);
  const savedParent = (tag: string | undefined) =>
    workspace.templates.find((t) => t.tag === tag)?.extends ?? '';
  const [parent, setParent] = createSignal(savedParent(data.tags[0]));
  // Whether the parent was typed here, rather than taken from the first tag.
  let parentTyped = false;
  // The parent whose fields the draft holds, so changing it can drop them.
  let appliedParent = parent();
  const [error, setError] = createSignal<
    | 'markdownEditor.wsChanged'
    | 'markdownEditor.wsInvalid'
    | 'markdownEditor.wsTagLimit'
    | 'markdownEditor.wsFieldLimit'
    | 'markdownEditor.wsTemplateLimit'
    | 'markdownEditor.wsExtendsCycle'
    | 'markdownEditor.rollupFailed'
  >();
  const [templateOverflow, setTemplateOverflow] = createSignal(false);
  let first: HTMLInputElement | undefined;
  onMount(() => first?.focus());

  function applyTags(value: string) {
    const tags = splitTags(value);
    if (tags.length > Math.max(MAX_BLOCK_TAGS, data.tags.length)) {
      setError('markdownEditor.wsTagLimit');
      return false;
    }
    const next = withTemplates({ tags, fields: fields() }, workspace.templates);
    const overflow =
      next.fields.length > Math.max(MAX_BLOCK_FIELDS, data.fields.length);
    setTemplateOverflow(overflow);
    if (overflow) {
      setError('markdownEditor.wsFieldLimit');
      return false;
    }
    setFields(next.fields);
    setError(undefined);
    if (!parentTyped) {
      setParent(savedParent(tags[0]));
      appliedParent = splitTags(parent())[0] ?? '';
    }
    return true;
  }
  function patch(index: number, values: Partial<Field>) {
    setFields((old) =>
      old.map((f, i) => (i === index ? { ...f, ...values } : f))
    );
  }
  function save() {
    if (templateOverflow() && !applyTags(names())) return;
    const tags = splitTags(names());
    if (tags.length > Math.max(MAX_BLOCK_TAGS, data.tags.length)) {
      setError('markdownEditor.wsTagLimit');
      return;
    }
    const value = validateBlockData({ tags, fields: fields() }, data);
    if (!value || (remember() && !tags.length)) {
      setError('markdownEditor.wsInvalid');
      return;
    }
    if (remember() && value.fields.length > MAX_BLOCK_FIELDS) {
      setError('markdownEditor.wsFieldLimit');
      return;
    }
    if (
      remember() &&
      value.fields.length > 0 &&
      workspace.templates.length >= MAX_TAG_TEMPLATES &&
      !workspace.templates.some((template) => template.tag === tags[0])
    ) {
      setError('markdownEditor.wsTemplateLimit');
      return;
    }
    const base = splitTags(parent())[0];
    if (
      remember() &&
      base !== undefined &&
      (base === tags[0] ||
        templateAncestors(workspace.templates, base).includes(tags[0]))
    ) {
      setError('markdownEditor.wsExtendsCycle');
      return;
    }
    if (remember() && base !== undefined) {
      // The tag's fields with its parent's must fit on one block.
      const names = new Set(
        templateColumns(workspace.templates, base).map((c) => c.name)
      );
      for (const f of value.fields) names.add(f.name);
      if (names.size > MAX_BLOCK_FIELDS) {
        setError('markdownEditor.wsFieldLimit');
        return;
      }
    }
    if (!props.onSave(value, remember(), remember() ? base : undefined))
      setError('markdownEditor.wsChanged');
  }
  const [saving, setSaving] = createSignal(false);
  let open = true;
  onCleanup(() => {
    open = false;
  });
  /** A rollup looks for blocks that name this one, so give it an id first. */
  async function saveRollups() {
    setSaving(true);
    const of = await blockObjectId(props.source, row);
    if (!open) return;
    setSaving(false);
    if (!of) {
      setError('markdownEditor.rollupFailed');
      return;
    }
    setFields((list) =>
      list.map((f) => {
        const rollup = f.type === 'rollup' ? readRollup(f.value) : undefined;
        return rollup ? { ...f, value: JSON.stringify({ ...rollup, of }) } : f;
      })
    );
    save();
  }
  function apply() {
    if (fields().some((f) => f.type === 'rollup' && f.value))
      fireAndForget(saveRollups(), 'block-rollup-save');
    else save();
  }
  /** Swap the empty fields the previous parent added for the new parent's
   * fields, its own parents' included. */
  function applyParent(value: string) {
    const base = splitTags(value)[0] ?? '';
    if (base === appliedParent) return;
    const kept = new Set(
      base ? templateColumns(workspace.templates, base).map((c) => c.name) : []
    );
    const dropped = new Set(
      appliedParent
        ? templateColumns(workspace.templates, appliedParent)
            .map((c) => c.name)
            .filter((name) => !kept.has(name))
        : []
    );
    const remaining = fields().filter(
      (f) => !(dropped.has(f.name) && f.value === '')
    );
    const next = base
      ? withTemplates({ tags: [base], fields: remaining }, workspace.templates)
      : { fields: remaining };
    if (next.fields.length > Math.max(MAX_BLOCK_FIELDS, data.fields.length)) {
      setError('markdownEditor.wsFieldLimit');
      return;
    }
    appliedParent = base;
    setFields(next.fields);
    setError(undefined);
  }
  return (
    <BlockScroll>
      <div
        class="ph-no-capture mx-auto flex max-w-xl flex-col gap-3 p-4 text-sm"
        onKeyDown={(event) => {
          event.stopPropagation();
          if (!event.isComposing && event.key === 'Escape') props.onCancel();
        }}
      >
        <div class="flex items-center gap-2">
          <Button variant="ghost" size="sm" onClick={props.onCancel}>
            {t('common.back')}
          </Button>
          <span class="truncate font-medium">
            {row.text || t('markdownEditor.emptyBlock')}
          </span>
        </div>
        <label class="flex flex-col gap-1">
          <span class="text-xs text-ink-muted">
            {t('markdownEditor.wsTags')}
          </span>
          <Input
            ref={(el) => {
              first = el;
            }}
            value={names()}
            onInput={(event) => setNames(event.currentTarget.value)}
            onBlur={() => applyTags(names())}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.isComposing) {
                e.preventDefault();
                applyTags(names());
              }
            }}
          />
        </label>
        <Show when={workspace.templates.length}>
          <div class="flex flex-wrap items-center gap-1 text-xs text-ink-muted">
            {t('markdownEditor.wsTemplates')}
            <For each={workspace.templates}>
              {(item) => (
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    const value = splitTags(names() + ',' + item.tag).join(
                      ', '
                    );
                    setNames(value);
                    applyTags(value);
                  }}
                >
                  #{item.tag}
                  <Show when={item.extends}>
                    {(base) => <span class="opacity-70"> ← #{base()}</span>}
                  </Show>
                </Button>
              )}
            </For>
          </div>
        </Show>
        <Index each={fields()}>
          {(field, i) => (
            <div class="flex flex-col gap-2 rounded-md border border-edge-muted p-2">
              <div class="flex flex-wrap items-center gap-1">
                <div class="min-w-24 flex-1">
                  <Input
                    aria-label={`${t('markdownEditor.wsField')} ${i + 1}`}
                    placeholder={t('markdownEditor.wsField')}
                    value={field().name}
                    onInput={(e) => patch(i, { name: e.currentTarget.value })}
                  />
                </div>
                <select
                  class="rounded border border-edge-muted bg-surface p-1 text-sm"
                  aria-label={`${t('markdownEditor.wsType')} ${i + 1}`}
                  value={field().type}
                  onChange={(e) => {
                    const type = e.currentTarget.value;
                    if (
                      type === 'text' ||
                      type === 'number' ||
                      type === 'date' ||
                      type === 'checkbox' ||
                      type === 'location' ||
                      type === 'relation' ||
                      type === 'rollup'
                    ) {
                      const next: Field = { ...field(), type };
                      patch(i, {
                        type,
                        value: validFieldValue(next) ? next.value : '',
                      });
                    }
                  }}
                >
                  <option value="text">{t('markdownEditor.wsText')}</option>
                  <option value="number">{t('markdownEditor.wsNumber')}</option>
                  <option value="date">{t('markdownEditor.wsDate')}</option>
                  <option value="checkbox">
                    {t('markdownEditor.wsCheck')}
                  </option>
                  <option value="location">
                    {t('markdownEditor.wsPlace')}
                  </option>
                  <option value="relation">
                    {t('markdownEditor.wsRelation')}
                  </option>
                  <option value="rollup">{t('markdownEditor.wsRollup')}</option>
                </select>
              </div>
              <div class="flex flex-wrap items-center gap-1">
                <div class="min-w-24 flex-1">
                  <Switch
                    fallback={
                      <Input
                        aria-label={`${t('markdownEditor.wsValue')} ${i + 1}`}
                        placeholder={
                          field().type === 'location'
                            ? t('markdownEditor.wsPlaceHint')
                            : t('markdownEditor.wsValue')
                        }
                        type={field().type === 'date' ? 'date' : 'text'}
                        inputMode={
                          field().type === 'number' ? 'decimal' : 'text'
                        }
                        value={field().value}
                        onInput={(e) =>
                          patch(i, { value: e.currentTarget.value })
                        }
                      />
                    }
                  >
                    <Match when={field().type === 'relation'}>
                      <RelationField
                        label={field().name || t('markdownEditor.wsRelation')}
                        value={field().value}
                        onChange={(value) => patch(i, { value })}
                        source={props.source}
                      />
                    </Match>
                    <Match when={field().type === 'rollup'}>
                      <RollupField
                        value={field().value}
                        onChange={(value) => patch(i, { value })}
                      />
                    </Match>
                    <Match when={field().type === 'checkbox'}>
                      <Checkbox
                        checked={field().value === 'true'}
                        onChange={(checked) =>
                          patch(i, { value: String(checked) })
                        }
                      >
                        <Checkbox.Control />
                        <Checkbox.Label>
                          {field().name || t('markdownEditor.wsValue')}
                        </Checkbox.Label>
                      </Checkbox>
                    </Match>
                  </Switch>
                </div>
                <Button
                  size="sm"
                  variant="ghost"
                  aria-label={`${t('markdownEditor.wsRemove')} ${i + 1}`}
                  onClick={() =>
                    setFields((old) => old.filter((_, index) => i !== index))
                  }
                >
                  {t('markdownEditor.wsRemove')}
                </Button>
              </div>
            </div>
          )}
        </Index>
        <Button
          variant="ghost"
          size="sm"
          disabled={fields().length >= MAX_BLOCK_FIELDS}
          onClick={() =>
            setFields((list) => [
              ...list,
              { name: '', type: 'text', value: '' },
            ])
          }
        >
          + {t('markdownEditor.wsAdd')}
        </Button>
        <Checkbox checked={remember()} onChange={setRemember}>
          <Checkbox.Control />
          <Checkbox.Label>{t('markdownEditor.wsTemplate')}</Checkbox.Label>
        </Checkbox>
        <Show when={remember()}>
          <label class="flex flex-col gap-1">
            <span class="text-xs text-ink-muted">
              {t('markdownEditor.wsExtends')}
            </span>
            <Input
              value={parent()}
              placeholder={t('markdownEditor.wsExtendsHint')}
              onInput={(event) => {
                parentTyped = true;
                setParent(event.currentTarget.value);
              }}
              onBlur={() => applyParent(parent())}
            />
          </label>
        </Show>
        <p class="text-xs text-ink-muted">{t('markdownEditor.wsShared')}</p>
        <Show when={error()}>
          {(message) => (
            <p class="text-sm text-failure-ink" role="alert">
              {t(message())}
            </p>
          )}
        </Show>
        <div class="flex gap-2">
          <Button size="sm" disabled={saving()} onClick={apply}>
            {t('markdownEditor.outlineApply')}
          </Button>
          <Button variant="ghost" size="sm" onClick={props.onCancel}>
            {t('common.cancel')}
          </Button>
        </div>
      </div>
    </BlockScroll>
  );
}
