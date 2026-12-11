import { match } from 'ts-pattern';

/**
 * What to tell someone whose Google or Microsoft sign-in came back without
 * completing (`?sso_error=` from the auth service), on the email step it
 * falls back to. Undefined when there was no failed sign-in.
 */
export function ssoFallbackNotice(error: string | undefined) {
  if (!error) return undefined;
  return match(error)
    .with(
      'admin_consent_required',
      () =>
        'Вашей организации нужен администратор для подтверждения Rox. Продолжите с электронной почтой.'
    )
    .with('cancelled', () => 'Вход отменён. Продолжите с электронной почтой.')
    .otherwise(
      () => 'Не удалось войти. Продолжите с электронной почтой.'
    );
}
