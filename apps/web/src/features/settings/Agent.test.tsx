/**
 * @vitest-environment jsdom
 */

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Agent } from './Agent';
import { SettingsPage } from './primitives';

vi.mock('@core/component/AI/component/McpSetupCards', () => ({
  McpSetupCards: () => null,
}));

afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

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
