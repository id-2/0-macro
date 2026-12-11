import type {
  CallError,
  CallErrorCode,
  Capability,
} from '@macro-inc/extension-sdk';

/**
 * The SDK's error shape, thrown by refused host calls. `code` is one of the
 * SDK's `CallErrorCode` values, or a contract 6.6 code the server sent (such
 * as `too_late` for a card answer).
 */
export class HostCallError extends Error implements CallError {
  override readonly name = 'ExtensionError' as const;
  readonly code: CallErrorCode;
  constructor(
    code: CallErrorCode | (string & {}),
    readonly capability?: Capability
  ) {
    super(code);
    this.code = code as CallErrorCode;
  }
}
