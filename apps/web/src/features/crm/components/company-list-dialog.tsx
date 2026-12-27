import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Dialog, Panel } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { CrmListSkeleton } from './list-state';

/** Mounted for one editing session so cancel never changes the stored collection. */
export function CrmListDialog(props: {
  initial?: { id: string; name: string; companyIds: string[] };
  companies: { id: string; name: string }[];
  loading: boolean;
  onSave: (name: string, ids: string[]) => Promise<void>;
  onDelete?: () => Promise<void>;
  onClose: () => void;
}) {
  const [name, setName] = createSignal(props.initial?.name ?? '');
  const [search, setSearch] = createSignal('');
  const [ids, setIds] = createSignal(props.initial?.companyIds ?? []);
  const [pending, setPending] = createSignal(false);
  const [error, setError] = createSignal('');
  const filtered = createMemo(() =>
    props.companies.filter((c) =>
      c.name.toLowerCase().includes(search().toLowerCase())
    )
  );
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (pending() || !name().trim()) return;
    setPending(true);
    try {
      await props.onSave(name().trim(), ids());
      props.onClose();
    } catch {
      setError(t('crmExtra.listSaveFailed'));
    } finally {
      setPending(false);
    }
  }
  async function remove() {
    if (pending() || !props.onDelete) return;
    setPending(true);
    try {
      await props.onDelete();
      props.onClose();
    } catch {
      setError(t('crmExtra.listDeleteFailed'));
    } finally {
      setPending(false);
    }
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !pending() && props.onClose()}
      class="w-112 max-w-[calc(100vw-2rem)]"
    >
      <Panel>
        <Panel.Body>
          <form class="flex flex-col gap-4 p-5" onSubmit={save}>
            <Dialog.Title class="text-base font-semibold">
              {props.initial ? t('crmExtra.editList') : t('crmExtra.newList')}
            </Dialog.Title>
            <Dialog.Description class="text-sm text-ink-muted">
              {t('crmExtra.listDescription')}
            </Dialog.Description>
            <label class="flex flex-col gap-1.5 text-sm">
              {t('crmExtra.listName')}
              <input
                required
                maxlength={100}
                value={name()}
                onInput={(e) => setName(e.currentTarget.value)}
                placeholder={t('crmExtra.listNamePlaceholder')}
                class="rounded-lg border border-edge-muted bg-input px-3 py-2 outline-none focus:border-accent"
              />
            </label>
            <input
              aria-label={t('crmExtra.findCompaniesForList')}
              placeholder={t('crmExtra.findCompanies')}
              value={search()}
              onInput={(e) => setSearch(e.currentTarget.value)}
              class="rounded-lg border border-edge-muted bg-input px-3 py-2 text-sm outline-none focus:border-accent"
            />
            <div class="max-h-64 overflow-auto">
              <For each={filtered()}>
                {(company) => (
                  <label class="flex items-center gap-3 rounded-lg px-2 py-2 text-sm hover:bg-hover">
                    <input
                      type="checkbox"
                      checked={ids().includes(company.id)}
                      disabled={pending()}
                      onChange={(e) =>
                        setIds((current) =>
                          e.currentTarget.checked
                            ? [...current, company.id]
                            : current.filter((id) => id !== company.id)
                        )
                      }
                    />
                    <span class="truncate">{company.name}</span>
                  </label>
                )}
              </For>
              <Show when={!filtered().length && props.loading}>
                <CrmListSkeleton
                  label={t('crm.loadingCompanies')}
                  count={5}
                  panel
                />
              </Show>
              <Show when={!filtered().length && !props.loading}>
                <p class="py-3 text-sm text-ink-muted">
                  {t('crmExtra.noMatchingCompanies')}
                </p>
              </Show>
            </div>
            <p class="text-xs text-ink-muted">
              {t('crmExtra.listSelected', { count: ids().length })}
            </p>
            <Show when={error()}>
              <p role="alert" class="text-sm text-failure">
                {error()}
              </p>
            </Show>
            <div class="flex items-center gap-2">
              <Show when={props.onDelete}>
                <Button
                  variant="ghost"
                  disabled={pending()}
                  onClick={() => fireAndForget(remove(), 'crm')}
                >
                  {t('crmExtra.deleteList')}
                </Button>
              </Show>
              <Button
                variant="ghost"
                class="ml-auto"
                disabled={pending()}
                onClick={props.onClose}
              >
                {t('crmExtra.cancel')}
              </Button>
              <Button
                type="submit"
                variant="secondary"
                disabled={pending() || !name().trim()}
              >
                {pending() ? t('crmExtra.saving') : t('crmExtra.saveList')}
              </Button>
            </div>
          </form>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}
