import { setInterfaceLanguage } from '@app/lib/i18n';
import { ThrownResultError } from '@core/util/result';
import { QueryClient, QueryObserver } from '@tanstack/solid-query';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { bylineText } from './core/routine-suggestions';
import {
  WORKSPACE_ACCENTS,
  workspaceAccentNamed,
} from './core/workspace-accent';
import {
  claimHandleErrorMessage,
  executeClaimHandle,
  toViewerState,
} from './create-app-onboarding-context';

afterEach(() => {
  vi.restoreAllMocks();
  setInterfaceLanguage('ru');
});

describe('claimHandleErrorMessage', () => {
  it('localizes known error codes and HTTP statuses into Russian', () => {
    expect(
      claimHandleErrorMessage(409, JSON.stringify({ code: 'handle_taken' }))
    ).toBe('Это имя пользователя уже занято. Выберите другое.');
    expect(
      claimHandleErrorMessage(
        409,
        JSON.stringify({ code: 'handle_already_claimed' })
      )
    ).toBe('Имя пользователя уже выбрано для этого аккаунта.');
    expect(
      claimHandleErrorMessage(
        400,
        JSON.stringify({ code: 'handle_invalid_or_reserved' })
      )
    ).toBe('Недопустимое или зарезервированное имя пользователя.');
    expect(claimHandleErrorMessage(401, 'unauthorized')).toBe(
      'Сессия истекла. Войдите снова и попробуйте ещё раз.'
    );
    expect(claimHandleErrorMessage(500, 'oops')).toBe(
      'Не удалось закрепить имя пользователя. Попробуйте ещё раз.'
    );
  });
});

describe('executeClaimHandle', () => {
  it.each([
    { tag: 'AlreadyInitialized' },
    { tag: 'FailedToInitialize', message: 'Failed to initialize' },
    {
      tag: 'FailedToInitialize',
      message:
        'Rox mailbox writes are not enabled in the reader-only rollout stage',
    },
  ])(
    'treats non-blocking initEmailLink error ($tag) as warning and still syncs',
    async (error) => {
      const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
      const onSynced = vi.fn().mockResolvedValue(undefined);

      await expect(
        executeClaimHandle('ada', {
          fetchHandle: async () => new Response('{}', { status: 200 }),
          initEmailLink: async () => ({
            isErr: () => true,
            error,
          }),
          onSynced,
        })
      ).resolves.toBeUndefined();

      expect(warn).toHaveBeenCalledOnce();
      expect(onSynced).toHaveBeenCalledOnce();
    }
  );

  it('throws a localized Russian error when handle claim fails', async () => {
    const onSynced = vi.fn().mockResolvedValue(undefined);
    await expect(
      executeClaimHandle('taken', {
        fetchHandle: async () =>
          new Response(JSON.stringify({ code: 'handle_taken' }), {
            status: 409,
          }),
        initEmailLink: async () => ({ isErr: () => false }),
        onSynced,
      })
    ).rejects.toThrow('Это имя пользователя уже занято. Выберите другое.');
    expect(onSynced).not.toHaveBeenCalled();
  });

  it('continues and syncs when handle was already claimed for this account', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const onSynced = vi.fn().mockResolvedValue(undefined);
    const initEmailLink = vi.fn().mockResolvedValue({ isErr: () => false });

    await expect(
      executeClaimHandle('ada', {
        fetchHandle: async () =>
          new Response(JSON.stringify({ code: 'handle_already_claimed' }), {
            status: 409,
          }),
        initEmailLink,
        onSynced,
      })
    ).resolves.toBeUndefined();

    expect(warn).toHaveBeenCalledOnce();
    expect(initEmailLink).toHaveBeenCalledOnce();
    expect(onSynced).toHaveBeenCalledOnce();
  });
});

describe('toViewerState', () => {
  const queryKey = ['user-info'];
  const observe = (queryFn: () => Promise<never>) =>
    new QueryObserver(
      new QueryClient({ defaultOptions: { queries: { retry: false } } }),
      { queryKey, queryFn }
    );

  it('waits for an account that was dropped from memory and not read again yet', () => {
    const result = observe(() => new Promise(() => {})).getCurrentResult();
    expect(result).toMatchObject({ status: 'pending', fetchStatus: 'idle' });
    expect(toViewerState(result)).toEqual({ t: 'loading' });
  });

  it('reports a rejected session as signed out', async () => {
    const result = await observe(() =>
      Promise.reject(
        new ThrownResultError([{ code: 'UNAUTHORIZED', message: '' }])
      )
    ).refetch();
    expect(toViewerState(result)).toEqual({ t: 'signed-out' });
  });
});

describe('workspace accents and routine byline', () => {
  it('defaults to Sky Blue when accent name is unknown', () => {
    expect(workspaceAccentNamed('unknown')).toEqual(WORKSPACE_ACCENTS[5]);
    expect(workspaceAccentNamed('unknown')).toEqual({
      name: 'Sky',
      color: '#7abde5',
    });
  });

  it('localizes Rox template byline in Russian by default and English when selected', () => {
    setInterfaceLanguage('ru');
    expect(bylineText({ from: 'macro' })).toBe('Шаблон от Rox');
    setInterfaceLanguage('en');
    expect(bylineText({ from: 'macro' })).toBe('Template from Rox');
  });
});
