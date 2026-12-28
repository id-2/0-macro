import { t } from '@app/lib/i18n';
import { ThrownResultError } from '@core/util/result';
import { describe, expect, it } from 'vitest';
import { pairingFailureMessage } from './pairing-failure';

const refusal = (code: string, message: string) =>
  new ThrownResultError([{ code, message }]);

describe('pairingFailureMessage', () => {
  it.each([
    refusal('NOT_FOUND', 'Resource not found'),
    refusal('GONE', 'Resource deleted'),
  ])('says an unknown, expired or used code cannot be used: %s', (error) => {
    expect(pairingFailureMessage(error, 'fallback')).toBe(
      t('settingsMachines.pairingInvalid')
    );
  });

  it.each([
    refusal('HTTP_ERROR', 'HTTP error! status: 400'),
    new Error('offline'),
  ])('never shows the client error itself: %s', (error) => {
    expect(pairingFailureMessage(error, 'fallback')).toBe('fallback');
  });
});
