import { setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.mock('@app/components/WorkspaceTexture', () => ({
  WorkspaceTexture: () => null,
}));
vi.mock('@core/component/EntityIcon', () => ({
  ENTITY_ICON_CONFIGS: new Proxy(
    {},
    { get: () => ({ foreground: 'text-ink' }) }
  ),
}));

import type { CreatableBlock } from '../types';
import { CreateMenuAction } from './CreateMenuAction';
import { LauncherDetails } from './LauncherDetails';

const block = (over: Partial<CreatableBlock>): CreatableBlock => ({
  label: '',
  blockName: 'task',
  description: '',
  hotkey: 't',
  keyDownHandler: () => true,
  ...over,
});
const items = [
  block({ id: 'Task', label: 'Task' }),
  block({
    id: 'Agent',
    label: 'Chat with agent',
    actionLabel: 'Start agent chat',
    blockName: 'agent',
  }),
];

const onChoose = vi.fn();
const [selectedIndex, setSelectedIndex] = createSignal(0);

function renderMenu() {
  render(() => (
    <>
      <LauncherDetails
        sections={[
          { group: { id: 'other', label: 'Other', tagline: '' }, items },
        ]}
        items={items}
        selectedIndex={selectedIndex()}
        itemId={(item) => item.id ?? item.label}
        onSelect={setSelectedIndex}
        onChoose={onChoose}
      />
      <CreateMenuAction item={items[selectedIndex()]!} onChoose={onChoose} />
    </>
  ));
}

const row = (name: string) => screen.getByRole('option', { name });
const described = () => screen.getByRole('heading').textContent;
/** jsdom drops these fields from a PointerEvent it builds itself. */
function pointAt(element: HTMLElement, pointerType = 'mouse') {
  const event = new MouseEvent('pointermove', { bubbles: true });
  Object.defineProperties(event, {
    movementX: { value: 1 },
    pointerType: { value: pointerType },
  });
  fireEvent(element, event);
}

beforeEach(() => {
  setInterfaceLanguage('en');
  setSelectedIndex(0);
  onChoose.mockClear();
});
afterEach(cleanup);

it('previews the pointed row and leaves the selection and its button alone', () => {
  renderMenu();
  pointAt(row('Chat with agent'));

  expect(described()).toBe('Chat with agent');
  expect(screen.getByText('Preview. Click the row to create it.')).toBeTruthy();
  expect(row('Task').getAttribute('aria-selected')).toBe('true');
  fireEvent.click(screen.getByRole('button', { name: 'Create Task' }));
  expect(onChoose).toHaveBeenCalledExactlyOnceWith(items[0]);
});

it('describes the selected option again once the pointer leaves the list', () => {
  renderMenu();
  pointAt(row('Chat with agent'));
  fireEvent.pointerLeave(screen.getByRole('listbox'));

  expect(described()).toBe('Task');
  expect(screen.queryByText('Preview. Click the row to create it.')).toBeNull();
});

it('follows the keyboard over a pointer left at rest', () => {
  renderMenu();
  pointAt(row('Task'));
  setSelectedIndex(1);

  expect(described()).toBe('Chat with agent');
  expect(screen.getByRole('button', { name: 'Start agent chat' })).toBeTruthy();
});

it('creates the clicked option, whichever is selected', () => {
  renderMenu();
  fireEvent.click(row('Chat with agent'));
  expect(onChoose).toHaveBeenCalledExactlyOnceWith(items[1]);
});

it('ignores a finger moving over the rows', () => {
  renderMenu();
  pointAt(row('Chat with agent'), 'touch');
  expect(described()).toBe('Task');
});
