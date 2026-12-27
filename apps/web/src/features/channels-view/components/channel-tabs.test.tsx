import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  ChannelPinnedContacts,
  PINNED_CONTACTS_PREFERENCE_KEY,
} from './ChannelPinnedContacts';
import {
  CHANNEL_TABS_PREFERENCE_KEY,
  type ChannelTabsApiAdapter,
  ChannelTabsBar,
  isSafeExternalUrl,
} from './ChannelTabsBar';

vi.mock('@icon/system/regular/plus.svg', () => ({ default: () => null }));
vi.mock('@icon/system/regular/x.svg', () => ({ default: () => null }));
vi.mock('@icon/system/regular/caret-down.svg', () => ({ default: () => null }));
vi.mock('@icon/system/regular/trash.svg', () => ({ default: () => null }));

beforeEach(() => {
  localStorage.clear();
  vi.clearAllMocks();
});

afterEach(cleanup);

describe('ChannelPinnedContacts', () => {
  it('renders pinned contacts from preference storage and handles selection and unpin', () => {
    localStorage.setItem(
      PINNED_CONTACTS_PREFERENCE_KEY,
      JSON.stringify([
        { id: 'u1', name: 'Анна Петрова', unread: true },
        { id: 'u2', name: 'Иван', unread: false },
      ])
    );

    const onSelect = vi.fn();
    const onUnpin = vi.fn();

    render(() => (
      <ChannelPinnedContacts
        onSelectContact={onSelect}
        onUnpinContact={onUnpin}
      />
    ));

    expect(screen.getByText('АП')).toBeTruthy();
    expect(screen.getByText('ИВ')).toBeTruthy();
    expect(screen.getByLabelText('Непрочитанное')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Анна Петрова' }));
    expect(onSelect).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'u1', name: 'Анна Петрова' })
    );

    fireEvent.click(
      screen.getByRole('button', { name: 'Открепить Анна Петрова' })
    );
    expect(onUnpin).toHaveBeenCalledWith('u1');
    expect(screen.queryByRole('button', { name: 'Анна Петрова' })).toBeNull();
  });

  it('shows the add contact button when onAddClick is provided', () => {
    const onAddClick = vi.fn();
    render(() => <ChannelPinnedContacts onAddClick={onAddClick} />);
    fireEvent.click(screen.getByRole('button', { name: 'Закрепить контакт' }));
    expect(onAddClick).toHaveBeenCalledTimes(1);
  });
});

describe('isSafeExternalUrl', () => {
  it('allows only http and https URLs without whitespace', () => {
    expect(isSafeExternalUrl('https://example.com/docs')).toBe(true);
    expect(isSafeExternalUrl('http://localhost:3000/board')).toBe(true);
    expect(isSafeExternalUrl('javascript:alert(1)')).toBe(false);
    expect(isSafeExternalUrl('data:text/html,hi')).toBe(false);
    expect(isSafeExternalUrl('ftp://example.com')).toBe(false);
    expect(isSafeExternalUrl('')).toBe(false);
  });
});

describe('ChannelTabsBar', () => {
  it('renders built-in tabs and + Вкладка dropdown items', () => {
    render(() => <ChannelTabsBar channelId="ch-1" />);

    expect(screen.getByRole('tab', { name: 'Чат' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Файлы' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Задачи' })).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Вкладка' }));

    expect(
      screen.getByRole('menuitem', { name: 'Закрепить документ' })
    ).toBeTruthy();
    expect(
      screen.getByRole('menuitem', { name: 'Закрепить базу' })
    ).toBeTruthy();
    expect(
      screen.getByRole('menuitem', { name: 'Внешняя ссылка' })
    ).toBeTruthy();
    expect(
      screen.getByRole('menuitem', { name: 'Управлять вкладками' })
    ).toBeTruthy();
  });

  it('validates external link URLs and persists valid custom tabs via adapter', async () => {
    const apiAdapter: ChannelTabsApiAdapter = {
      createTab: vi.fn(async (payload) => ({
        id: 'tab-remote-1',
        kind: payload.kind,
        title: payload.title,
        targetUrl: payload.targetUrl,
      })),
      deleteTab: vi.fn(async () => {}),
      reorderTabs: vi.fn(async () => {}),
    };

    render(() => <ChannelTabsBar channelId="ch-1" apiAdapter={apiAdapter} />);

    fireEvent.click(screen.getByRole('button', { name: 'Вкладка' }));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Внешняя ссылка' }));

    fireEvent.input(screen.getByLabelText('Название вкладки'), {
      target: { value: 'Дизайн' },
    });
    fireEvent.input(screen.getByLabelText('URL внешней ссылки'), {
      target: { value: 'javascript:alert(1)' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Добавить' }));

    expect(screen.getByRole('alert').textContent).toContain('https://');
    expect(apiAdapter.createTab).not.toHaveBeenCalled();

    fireEvent.input(screen.getByLabelText('URL внешней ссылки'), {
      target: { value: 'https://example.com/design' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Добавить' }));

    const createdTab = await screen.findByRole('tab', { name: 'Дизайн' });
    expect(createdTab).toBeTruthy();
    expect(apiAdapter.createTab).toHaveBeenCalledWith({
      channelId: 'ch-1',
      kind: 'external_link',
      title: 'Дизайн',
      targetUrl: 'https://example.com/design',
    });

    const persisted = JSON.parse(
      localStorage.getItem(CHANNEL_TABS_PREFERENCE_KEY) ?? '{}'
    );
    expect(persisted['ch-1']).toHaveLength(1);
    expect(persisted['ch-1'][0].title).toBe('Дизайн');

    // Open manage panel and delete custom tab.
    fireEvent.click(screen.getByRole('button', { name: 'Вкладка' }));
    fireEvent.click(
      screen.getByRole('menuitem', { name: 'Управлять вкладками' })
    );
    fireEvent.click(screen.getByRole('button', { name: 'Удалить Дизайн' }));

    await vi.waitFor(() => {
      expect(apiAdapter.deleteTab).toHaveBeenCalledWith('ch-1', 'tab-remote-1');
    });
    expect(screen.queryByRole('tab', { name: 'Дизайн' })).toBeNull();
  });
});
