import { setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RowDoneButton } from './row-done-button';

beforeEach(() => setInterfaceLanguage('en'));
afterEach(cleanup);

it('completes the row without opening it', () => {
  const onDone = vi.fn();
  const open = vi.fn();
  render(() => (
    <div onClick={open}>
      <RowDoneButton time="5m" highlighted onDone={onDone} />
    </div>
  ));
  fireEvent.click(screen.getByRole('button', { name: 'Mark done' }));
  expect(onDone).toHaveBeenCalledOnce();
  expect(open).not.toHaveBeenCalled();
});

it('takes the place of the time on the highlighted row only', () => {
  const slot = () =>
    screen.getByRole('button', { hidden: true }).parentElement?.className;
  render(() => <RowDoneButton time="5m" highlighted onDone={vi.fn()} />);
  expect(slot()).not.toContain('not-touch:hidden');
  expect(screen.getByText('5m').className).toContain('not-touch:invisible');
  cleanup();
  render(() => (
    <RowDoneButton time="5m" highlighted={false} onDone={vi.fn()} />
  ));
  expect(slot()).toContain('not-touch:hidden');
});
