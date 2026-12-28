/**
 * @vitest-environment jsdom
 */

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Agent } from './Agent';
import { SettingsPage } from './primitives';

vi.mock('@core/component/AI/component/McpSetupCards', () => ({
  McpSetupCards: () => <div>setup cards</div>,
}));
const open = vi.hoisted(() => ({ mcp: false }));
vi.mock('@core/constant/availability', () => ({ OPEN: open }));

afterEach(() => {
  open.mcp = false;
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

describe('Agent settings', () => {
  it('shows the MCP server page in Russian when Russian is selected', () => {
    setInterfaceLanguage('ru');
    render(() => <Agent />);

    expect(
      screen.getByRole('heading', { name: 'Сервер MCP Rox' })
    ).not.toBeNull();
    expect(
      screen.getByText(
        'Подключите другие агенты и инструменты к рабочему пространству Rox.'
      )
    ).not.toBeNull();
    expect(
      screen.getByRole('heading', { name: 'Подключение клиента' })
    ).not.toBeNull();
  });

  it('gives an address to connect to only once the server is open', () => {
    setInterfaceLanguage('ru');
    const closed = render(() => <Agent />);
    expect(screen.getByText('Скоро')).not.toBeNull();
    expect(screen.queryByText('setup cards')).toBeNull();
    closed.unmount();

    open.mcp = true;
    render(() => <Agent />);
    expect(screen.queryByText('Скоро')).toBeNull();
    expect(screen.getByText('setup cards')).not.toBeNull();
  });

  it('localizes the default back action in Russian', () => {
    setInterfaceLanguage('ru');
    render(() => (
      <SettingsPage title="Test settings" onBack={() => {}}>
        <div>Content</div>
      </SettingsPage>
    ));

    expect(screen.getByRole('button', { name: 'Назад' })).not.toBeNull();
  });
});
