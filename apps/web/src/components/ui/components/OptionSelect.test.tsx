/** @vitest-environment jsdom */
import { Dialog as KobalteDialog } from '@kobalte/core/dialog';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, describe, expect, it } from 'vitest';
import {
  OptionSelect,
  type OptionSelectOption,
  type OptionSelectProps,
} from './OptionSelect';

afterEach(cleanup);

const LAYOUTS: OptionSelectOption[] = [
  { value: '', label: 'Any layout' },
  { value: 'board', label: 'Board' },
  { value: 'calendar', label: 'Calendar', disabled: true },
  { value: 'list', label: 'List' },
];

function setup(props: Partial<OptionSelectProps> = {}) {
  const [value, setValue] = createSignal(props.value ?? 'board');
  const changes: string[] = [];
  render(() => (
    <OptionSelect
      label="Layout"
      options={LAYOUTS}
      {...props}
      value={value()}
      onChange={(next) => {
        changes.push(next);
        setValue(next);
      }}
    />
  ));
  return { changes, setValue, trigger: screen.getByRole('button') };
}

const isOpen = (trigger: HTMLElement) =>
  trigger.getAttribute('aria-expanded') === 'true';

async function focusedOption(name: string) {
  const option = await screen.findByRole('option', { name });
  await waitFor(() => expect(document.activeElement).toBe(option));
  return option;
}

describe('OptionSelect', () => {
  it('is named by its label and the chosen option', () => {
    setup();
    expect(screen.getByRole('button', { name: 'Layout Board' })).toBeTruthy();
  });

  it.each(['field', 'button'] as const)(
    'opens a %s on the chosen option, skips a disabled one, and closes',
    async (trigger) => {
      const select = setup({ trigger });
      select.trigger.focus();
      fireEvent.keyDown(select.trigger, { key: 'ArrowDown' });
      const board = await focusedOption('Board');
      expect(board.getAttribute('aria-selected')).toBe('true');

      fireEvent.keyDown(board, { key: 'ArrowDown' });
      const list = await focusedOption('List');
      fireEvent.keyDown(list, { key: 'Enter' });

      await waitFor(() => expect(isOpen(select.trigger)).toBe(false));
      expect(select.changes).toEqual(['list']);
      expect(select.trigger.textContent).toBe('List');
    }
  );

  it('moves to an option by its first letters', async () => {
    const { trigger } = setup();
    fireEvent.keyDown(trigger, { key: 'Enter' });
    fireEvent.keyDown(await focusedOption('Board'), { key: 'L' });
    const list = await focusedOption('List');
    expect(document.activeElement).toBe(list);
  });

  it('chooses an option whose value is empty', async () => {
    const { trigger, changes } = setup();
    fireEvent.keyDown(trigger, { key: 'ArrowDown' });
    fireEvent.click(await screen.findByRole('option', { name: 'Any layout' }));
    expect(changes).toEqual(['']);
    await waitFor(() => expect(trigger.textContent).toBe('Any layout'));
  });

  it('closes without a change when the chosen option is picked again', async () => {
    const { trigger, changes } = setup();
    fireEvent.keyDown(trigger, { key: 'ArrowDown' });
    fireEvent.keyDown(await focusedOption('Board'), { key: 'Enter' });
    await waitFor(() => expect(isOpen(trigger)).toBe(false));
    expect(changes).toEqual([]);
    expect(trigger.textContent).toBe('Board');
  });

  it('reports nothing while its options are rebuilt or lose the value', () => {
    const [options, setOptions] = createSignal(LAYOUTS);
    const changes: string[] = [];
    render(() => (
      <OptionSelect
        label="Layout"
        placeholder="Mixed"
        options={options()}
        value="board"
        onChange={(next) => changes.push(next)}
      />
    ));
    setOptions(LAYOUTS.map((option) => ({ ...option })));
    expect(screen.getByRole('button').textContent).toBe('Board');
    setOptions(LAYOUTS.filter(({ value }) => value !== 'board'));
    expect(screen.getByRole('button').textContent).toBe('Mixed');
    setOptions(LAYOUTS);
    expect(screen.getByRole('button').textContent).toBe('Board');
    expect(changes).toEqual([]);
  });

  it('does not open while disabled', () => {
    const { trigger } = setup({ disabled: true });
    fireEvent.keyDown(trigger, { key: 'ArrowDown' });
    fireEvent.pointerDown(trigger, { button: 0, pointerType: 'mouse' });
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('is reached from a visible label', () => {
    render(() => (
      <>
        <label for="layout">View</label>
        <OptionSelect
          id="layout"
          label="View"
          options={LAYOUTS}
          value="list"
          onChange={() => {}}
        />
      </>
    ));
    expect(screen.getByLabelText('View', { selector: 'button' })).toBe(
      screen.getByRole('button')
    );
  });

  it('closes only itself on Escape inside a dialog', async () => {
    render(() => (
      <KobalteDialog defaultOpen>
        <KobalteDialog.Portal>
          <KobalteDialog.Content class="portal-scope" aria-label="Share">
            <OptionSelect
              label="Layout"
              options={LAYOUTS}
              value="board"
              onChange={() => {}}
            />
          </KobalteDialog.Content>
        </KobalteDialog.Portal>
      </KobalteDialog>
    ));
    const dialog = await screen.findByRole('dialog', { name: 'Share' });
    const trigger = within(dialog).getByRole('button');
    fireEvent.keyDown(trigger, { key: 'ArrowDown' });
    const board = await focusedOption('Board');
    expect(dialog.contains(board)).toBe(true);
    fireEvent.keyDown(board, { key: 'Escape' });
    await waitFor(() => expect(isOpen(trigger)).toBe(false));
    expect(screen.getByRole('dialog', { name: 'Share' })).toBe(dialog);
  });

  it('keeps the keys pressed in the list from the panel around it', async () => {
    const panelKeys: string[] = [];
    render(() => (
      <div onKeyDown={(event) => panelKeys.push(event.key)}>
        <OptionSelect
          label="Layout"
          options={LAYOUTS}
          value="board"
          onChange={() => {}}
        />
      </div>
    ));
    const trigger = screen.getByRole('button');
    fireEvent.keyDown(trigger, { key: 'ArrowDown' });
    const board = await focusedOption('Board');
    panelKeys.length = 0;
    fireEvent.keyDown(board, { key: 'ArrowDown' });
    fireEvent.keyDown(await focusedOption('List'), { key: 'Escape' });
    await waitFor(() => expect(isOpen(trigger)).toBe(false));
    expect(panelKeys).toEqual([]);
  });

  it('tells a screen reader that its value is invalid', () => {
    const { trigger } = setup({ invalid: true });
    expect(trigger.getAttribute('aria-invalid')).toBe('true');
  });

  it('closes on Tab without choosing', async () => {
    const { changes, trigger } = setup();
    fireEvent.keyDown(trigger, { key: 'ArrowDown' });
    fireEvent.keyDown(await focusedOption('Board'), { key: 'ArrowDown' });
    fireEvent.keyDown(await focusedOption('List'), { key: 'Tab' });
    await waitFor(() => expect(isOpen(trigger)).toBe(false));
    expect(changes).toEqual([]);
  });
});
