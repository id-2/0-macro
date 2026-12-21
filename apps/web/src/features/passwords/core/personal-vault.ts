import { v5 as uuidv5 } from 'uuid';

/**
 * Fixed UUIDv5 namespace shared with `passwords_core::models::PERSONAL_VAULT_NAMESPACE`
 * so a solo user without an active Team resolves the exact same deterministic
 * personal vault scope on client and server.
 */
export const PERSONAL_VAULT_NAMESPACE = '9a4e1c72-6b3d-4f81-a5e0-3d2c8b7a9104';

/**
 * Derives the deterministic personal password vault UUID for `userId` (`macro|<email>`).
 */
export function personalVaultId(userId: string): string {
  return uuidv5(userId.trim().toLowerCase(), PERSONAL_VAULT_NAMESPACE);
}
