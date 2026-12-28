import { interfaceLanguage, setInterfaceLanguage } from '@app/lib/i18n';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { formatBookingNotice, parseBookingNotice } from './booking-notice';
import { DAY_UNITS, describeBookingValue, MINUTE_UNITS } from './booking-units';

describe('booking amounts in Russian', () => {
  const before = interfaceLanguage();
  beforeAll(() => setInterfaceLanguage('ru'));
  afterAll(() => setInterfaceLanguage(before));

  it.each([
    [1, '1 минута'],
    [30, '30 минут'],
    [60, '1 час'],
    [120, '2 часа'],
    [300, '5 часов'],
  ])('declines %i minutes', (minutes, text) => {
    expect(
      describeBookingValue(minutes, MINUTE_UNITS).replace(/\s/g, ' ')
    ).toBe(text);
  });

  it('declines days', () => {
    expect(describeBookingValue(60, DAY_UNITS).replace(/\s/g, ' ')).toBe(
      '60 дней'
    );
  });

  it.each([0, 45, 120, 150])(
    'reads back the notice it wrote: %i',
    (minutes) => {
      expect(parseBookingNotice(formatBookingNotice(minutes))).toBe(minutes);
    }
  );
});
