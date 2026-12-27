import '../../../src/index.css';
import { CreateMenuAction } from '@app/features/command/components/CreateMenuAction';
import { LauncherDetails } from '@app/features/command/components/LauncherDetails';
import type { CreatableBlock } from '@app/features/command/types';
import { RowDoneButton } from '@app/features/notifications-inbox/components/row-done-button';
import { ReviewsBoardStages } from '@app/features/reviews-view/components/ReviewsBoardStages';
import { ReviewsEmptyState } from '@app/features/reviews-view/components/ReviewsEmptyState';
import { DEFAULT_LIGHT_THEME } from '@app/features/theme/constants';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { setInterfaceLanguage } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { createSignal, For } from 'solid-js';
import { render } from 'solid-js/web';

const params = new URLSearchParams(location.search);
setInterfaceLanguage(params.get('lang') === 'ru' ? 'ru' : 'en');
applyTheme(DEFAULT_LIGHT_THEME);
// Boot writes this in the app; the touch styles read it.
document.documentElement.dataset.touchDevice = String(isTouchDevice());

const block = (
  id: string,
  blockName: CreatableBlock['blockName'],
  hotkey: CreatableBlock['hotkey'],
  actionLabel?: string
): CreatableBlock => ({
  id,
  label: id,
  blockName,
  hotkey,
  actionLabel,
  description: '',
  keyDownHandler: () => true,
});
const ITEMS = [
  block('Document', 'md', 'd'),
  block('Task', 'task', 't'),
  block('Chat with agent', 'agent', 'a', 'Start agent chat'),
];
const STAGES = [
  'Draft',
  'Review',
  'Conflicts',
  'Failing',
  'Approved',
  'Merged',
];

function CreateMenu() {
  const [selected, setSelected] = createSignal(0);
  const [created, setCreated] = createSignal('');
  const create = (item: CreatableBlock) => setCreated(item.label);
  return (
    <section data-testid="create" class="w-full max-w-3xl">
      <LauncherDetails
        sections={[
          { group: { id: 'other', label: 'Other', tagline: '' }, items: ITEMS },
        ]}
        items={ITEMS}
        selectedIndex={selected()}
        itemId={(item) => item.id ?? item.label}
        onSelect={setSelected}
        onChoose={create}
      />
      <CreateMenuAction item={ITEMS[selected()]!} onChoose={create} />
      <button type="button" onClick={() => setSelected(1)}>
        Select Task
      </button>
      <output data-testid="created">{created()}</output>
    </section>
  );
}

function ReviewStages() {
  const [board, setBoard] = createSignal<HTMLElement>();
  const [count, setCount] = createSignal(1);
  // A refetch while the keyboard is on a stage, on a key the page ignores.
  window.addEventListener('keydown', (event) => {
    if (event.key === 'F9') setCount((current) => current + 1);
  });
  return (
    <section data-testid="board" ref={setBoard} class="w-full max-w-3xl">
      <ReviewsBoardStages
        board={board}
        stages={STAGES.map((label) => ({
          id: label,
          label,
          count: String(count()),
        }))}
      />
      <div data-kanban-board-viewport class="flex overflow-x-auto">
        <For each={STAGES}>
          {(label) => (
            <div data-kanban-board-column class="h-20 w-60 shrink-0 border">
              {label}
            </div>
          )}
        </For>
      </div>
    </section>
  );
}

function DoneRow() {
  const [done, setDone] = createSignal(0);
  const [opened, setOpened] = createSignal(0);
  return (
    <section data-testid="row" class="w-80">
      <div
        role="none"
        class="group/done-row flex justify-between p-3"
        onClick={() => setOpened((times) => times + 1)}
      >
        <span>Run stopped with an error</span>
        <RowDoneButton
          time="5m"
          highlighted={params.has('highlighted')}
          onDone={() => setDone((times) => times + 1)}
        />
      </div>
      <output data-testid="row-result">
        done {done()}, opened {opened()}
      </output>
    </section>
  );
}

const noop = () => {};

render(
  () => (
    <main class="flex h-dvh flex-col gap-6 overflow-y-auto bg-surface p-6 text-ink *:shrink-0">
      <CreateMenu />
      <ReviewStages />
      <section data-testid="connect" class="h-80 w-full max-w-3xl">
        <ReviewsEmptyState
          scope="all"
          search=""
          hasFilters={false}
          hasAuthorIdentity={false}
          githubAccountStatus="unlinked"
          onClearSearch={noop}
          onClearFilters={noop}
          onConnectGithub={noop}
          onRetryGithub={noop}
        />
      </section>
      <DoneRow />
    </main>
  ),
  document.getElementById('root')!
);
