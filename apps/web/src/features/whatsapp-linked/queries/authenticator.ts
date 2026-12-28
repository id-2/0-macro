import { t } from '@app/lib/i18n';
import { invoke } from '@app/lib/tauri/invoke';
import { desktopAppLink } from '@core/auth/desktop-app-link';
import { isPlatform, isTauri } from '@core/util/platform';
import { Channel } from '@tauri-apps/api/core';
import { ResultAsync } from 'neverthrow';
import { match, P } from 'ts-pattern';
import type {
  PasskeyEvent,
  PasskeyFailure,
} from '../context/whatsapp-linked-context';
import type { PasskeyChallenge } from '../core/pairing';

/** Whether this is Macro desktop, the only place a passkey can be answered. */
export function canAuthenticatePasskey(): boolean {
  return isTauri() && isPlatform('desktop');
}

/** The desktop app's errors (`whatsapp_passkey::AuthenticationError`) in words. */
function passkeyFailure(error: unknown): PasskeyFailure {
  const message = match(error)
    .with('invalid', () => t('externalChat.passkeyInvalid'))
    .with('unverified', () => t('externalChat.passkeyUnverified'))
    // Desktop builds from before the command answer "command ... not found".
    .with(P.string.regex(/not found/i), () => t('externalChat.passkeyUpdate'))
    .with(P.union('unavailable', 'unsupported'), () =>
      t('externalChat.passkeyUnavailable')
    )
    .otherwise(() => t('externalChat.passkeyUnfinished'));
  return { kind: 'passkey-failed', message };
}

/**
 * Signs WhatsApp's passkey challenge with the desktop authenticator (caBLE or
 * the OS WebAuthn API). The assertion only leaves through the passkey route.
 */
export function authenticateWhatsAppPasskey(
  pairingId: string,
  challenge: PasskeyChallenge,
  onEvent: (event: PasskeyEvent) => void
): ResultAsync<Record<string, unknown>, PasskeyFailure> {
  const events = new Channel<PasskeyEvent>();
  events.onmessage = onEvent;
  return ResultAsync.fromPromise(
    invoke<Record<string, unknown>>('whatsapp_passkey_authenticate', {
      pairingId,
      challenge,
      onEvent: events,
    }),
    passkeyFailure
  );
}

/** A deep link that opens this pairing in Macro desktop, by id only. */
export function desktopPairingUrl(pairingId: string): string {
  return desktopAppLink(
    `/external?whatsappPairing=${encodeURIComponent(pairingId)}`
  );
}
