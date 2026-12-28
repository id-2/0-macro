import { t } from '@app/lib/i18n';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import CheckIcon from '@icon/system/regular/check.svg';
import DatabaseIcon from '@icon/system/regular/database.svg';
import SearchIcon from '@icon/system/regular/magnifying-glass.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import { Combobox } from '@kobalte/core/combobox';
import { Popover } from '@kobalte/core/popover';
import { Skeleton } from '@ui/components/Skeleton';
import { Tooltip } from '@ui/components/Tooltip';
import { createSignal, Show } from 'solid-js';

type DatabaseChoice = { id: string; name: string };
const AUTOMATIC: DatabaseChoice = {
  id: '',
  get name() {
    return t('databaseAnswers.automatic');
  },
};

export function QueryDatabasePicker(props: {
  databases: DatabaseChoice[];
  /** No explicit id means AI chooses from the accessible databases. */
  value?: string;
  resolvedName?: string;
  loading?: boolean;
  disabled?: boolean;
  onChange: (id: string | undefined) => void;
}) {
  const [open, setOpen] = createSignal(false);
  const name = () =>
    props.value
      ? (props.databases.find((database) => database.id === props.value)
          ?.name ??
        props.resolvedName ??
        (props.loading ? undefined : t('databaseAnswers.databaseUnavailable')))
      : (props.resolvedName ?? t('databaseAnswers.automatic'));
  const description = () =>
    props.value
      ? t('databaseAnswers.allTables', { name: name() ?? '' })
      : props.resolvedName
        ? t('databaseAnswers.chosenAutomatically', { name: name() ?? '' })
        : t('databaseAnswers.letAiChoose');

  const triggerLabel = () =>
    t(
      !props.value && props.resolvedName
        ? 'databaseAnswers.databaseNamedAutomatic'
        : 'databaseAnswers.databaseNamed',
      { name: name() ?? '' }
    );

  return (
    <Popover
      open={open()}
      onOpenChange={setOpen}
      placement="bottom-start"
      gutter={6}
      fitViewport
      overlap
      overflowPadding={8}
    >
      <Tooltip
        as="span"
        label={description()}
        disabled={open()}
        class="min-w-0 max-w-full"
      >
        <Popover.Trigger
          disabled={props.disabled}
          aria-label={triggerLabel()}
          class="flex h-7 min-w-0 max-w-full items-center gap-1.5 rounded-md px-1.5 text-xs text-ink-muted outline-none hover:bg-hover hover:text-ink focus-visible:ring-2 focus-visible:ring-ink/50 disabled:opacity-40 data-expanded:bg-hover"
        >
          <Show
            when={props.value}
            fallback={<SparkleIcon class="size-3.5 shrink-0" />}
          >
            <DatabaseIcon class="size-3.5 shrink-0" />
          </Show>
          <Show
            when={name()}
            fallback={
              <Skeleton.Root label={t('databaseAnswers.loadingDatabases')}>
                <Skeleton.Line size="xs" width={72} />
              </Skeleton.Root>
            }
          >
            {(shown) => <span class="truncate">{shown()}</span>}
          </Show>
          <CaretDownIcon class="size-3 shrink-0" />
        </Popover.Trigger>
      </Tooltip>
      <Popover.Portal>
        <Popover.Content
          class="menu-surface z-action-menu flex w-72 max-w-[calc(100vw-1rem)] min-h-0 flex-col outline-none"
          style={{
            'max-height':
              'min(24rem, var(--kb-popper-content-available-height, calc(100dvh - 1rem)), calc(100dvh - 1rem))',
          }}
        >
          <Popover.Title class="sr-only">
            {t('databaseAnswers.chooseDatabase')}
          </Popover.Title>
          <DatabaseChoices
            databases={props.databases}
            value={props.value}
            loading={props.loading}
            onClose={() => setOpen(false)}
            onChange={(id) => {
              props.onChange(id);
              setOpen(false);
            }}
          />
        </Popover.Content>
      </Popover.Portal>
    </Popover>
  );
}

function DatabaseChoices(props: {
  databases: DatabaseChoice[];
  value?: string;
  loading?: boolean;
  onChange: (id: string | undefined) => void;
  onClose: () => void;
}) {
  const [search, setSearch] = createSignal('');
  const choices = () => [AUTOMATIC, ...props.databases];
  const matching = () =>
    choices().filter((choice) =>
      choice.name
        .toLocaleLowerCase()
        .includes(search().trim().toLocaleLowerCase())
    );
  return (
    <Combobox<DatabaseChoice>
      open
      onOpenChange={(isOpen) => {
        if (!isOpen) props.onClose();
      }}
      options={choices()}
      value={
        choices().find((choice) => choice.id === (props.value ?? '')) ?? null
      }
      optionValue="id"
      optionTextValue="name"
      optionLabel={() => ''}
      allowsEmptyCollection
      allowDuplicateSelectionEvents
      disallowEmptySelection
      closeOnSelection={false}
      defaultFilter="contains"
      onInputChange={setSearch}
      onChange={(choice) => {
        if (choice) props.onChange(choice.id || undefined);
      }}
      class="flex min-h-0 flex-col"
      itemComponent={(itemProps) => (
        <Combobox.Item
          item={itemProps.item}
          class="flex min-w-0 items-center gap-2 rounded-md px-2 py-2 text-sm outline-none data-highlighted:bg-hover"
        >
          <Show
            when={itemProps.item.rawValue.id}
            fallback={<SparkleIcon class="size-4 shrink-0 text-ink-muted" />}
          >
            <DatabaseIcon class="size-4 shrink-0 text-ink-muted" />
          </Show>
          <Combobox.ItemLabel
            class="min-w-0 flex-1 truncate"
            title={itemProps.item.rawValue.name}
          >
            {itemProps.item.rawValue.name}
          </Combobox.ItemLabel>
          <Show when={!itemProps.item.rawValue.id}>
            <span class="shrink-0 text-xs text-ink-muted">
              {t('databaseAnswers.aiChooses')}
            </span>
          </Show>
          <Combobox.ItemIndicator class="flex size-4 shrink-0 items-center">
            <CheckIcon class="size-3.5" />
          </Combobox.ItemIndicator>
        </Combobox.Item>
      )}
    >
      <div class="flex shrink-0 items-center gap-2 border-b border-edge-muted px-3 py-2">
        <SearchIcon class="size-3.5 shrink-0 text-ink-muted" />
        <Combobox.Input
          aria-label={t('databaseAnswers.searchDatabases')}
          placeholder={t('databaseAnswers.findDatabase')}
          class="h-7 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-ink-placeholder"
          onKeyDown={(event) => {
            if (event.key !== 'Tab') event.stopPropagation();
          }}
        />
      </div>
      <Combobox.Listbox
        aria-label={t('databaseAnswers.databases')}
        class="min-h-0 max-h-64 overflow-y-auto overscroll-contain p-1"
      />
      <Show when={props.loading}>
        <Skeleton.List
          label={t('databaseAnswers.loadingDatabases')}
          count={3}
          class="p-1"
        />
      </Show>
      <Show when={!matching().length && !props.loading}>
        <p role="status" class="px-3 py-4 text-center text-xs text-ink-muted">
          {t('databaseAnswers.noDatabasesFound')}
        </p>
      </Show>
    </Combobox>
  );
}
