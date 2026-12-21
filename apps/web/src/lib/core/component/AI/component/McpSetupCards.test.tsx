/**
 * @vitest-environment jsdom
 */

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it } from 'vitest';
import { McpSetupCards } from './McpSetupCards';

afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

describe('McpSetupCards', () => {
  it('localizes web-client setup hints and copy controls in Russian', () => {
    setInterfaceLanguage('ru');
    render(() => <McpSetupCards />);

    fireEvent.click(screen.getByRole('button', { name: 'Claude.ai' }));

    expect(
      screen.getByText(
        'Настройки → Подключения → Добавить пользовательское подключение'
      )
    ).not.toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'ChatGPT' }));
    expect(
      screen.getByText(
        'Настройки → Приложения → Дополнительные настройки → включите режим разработчика, затем выберите «Создать приложение».'
      )
    ).not.toBeNull();
    expect(screen.getAllByRole('button', { name: 'Копировать' })).toHaveLength(
      2
    );
  });
});
