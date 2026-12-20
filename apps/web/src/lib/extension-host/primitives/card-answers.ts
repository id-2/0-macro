/**
 * Chat card answers (contract section 11): the value is checked against the
 * card's `answerSchema` and posted once as an `AgentAction::Prompt` with a
 * deterministic UUIDv5 action id.
 */
import type { ExtensionHostServices } from '../context/contracts';
import { canonicalJson, matchesAnswerSchema } from '../core/answer-schema';
import { isContributionEnabled } from '../core/rules';
import type { ContributionOf, PackageId } from '../core/types';
import { CARD_ANSWER_NAMESPACE, uuidV5 } from '../core/uuid-v5';
import { authorize, type BrokerScope, postBrokeredCardAnswer } from './broker';
import { HostCallError } from './host-call-error';
import { type PackageRecord, splitKey } from './registration';

/** What a chat card passes to `submitCardAnswer` (contract section 11). */
export type CardAnswerRequest = {
  sessionId: string;
  turn: number;
  cardId: string;
  value: unknown;
};

export function createCardAnswers(input: {
  services: ExtensionHostServices;
  records: ReadonlyMap<PackageId, PackageRecord>;
}): (key: string, request: CardAnswerRequest) => Promise<void> {
  const { services, records } = input;
  const submittedAnswers = new Set<string>();

  return async (key, request) => {
    const { packageId, contributionId } = splitKey(key);
    const record = records.get(packageId);
    if (!record || record.scope.signal.aborted)
      throw new HostCallError('deactivated');
    if (services.protectedSurface?.()) throw new HostCallError('forbidden');
    const contribution = record.manifest.contributions.find(
      (c): c is ContributionOf<'chatCard'> =>
        c.kind === 'chatCard' && c.id === contributionId
    );
    if (
      !contribution ||
      !isContributionEnabled(contribution, record.enabled, services.platform) ||
      contribution.answerSchema === undefined
    ) {
      throw new HostCallError('invalid_input');
    }
    if (!matchesAnswerSchema(contribution.answerSchema, request.value)) {
      throw new HostCallError('invalid_input');
    }
    const scope: BrokerScope = {
      packagePolicy: services.packagePolicy,
      context: {
        packageId: record.manifest.id,
        version: record.manifest.version,
        profileId: record.profileId,
        installId: record.enabled.installId,
        locale: services.locale?.() ?? 'en',
        signal: record.scope.signal,
      },
      declared: new Set(record.manifest.permissions.map((p) => p.capability)),
      granted: () => new Set(record.enabled.grantedCapabilities),
    };
    authorize(scope, 'sessions.write');
    if (!services.transport) throw new HostCallError('host_unavailable');
    const actionId = uuidV5(
      `${request.sessionId}:${request.turn}:${request.cardId}`,
      CARD_ANSWER_NAMESPACE
    );
    if (submittedAnswers.has(actionId))
      throw new HostCallError('idempotency_key_reused');
    const prompt = `Card ${request.cardId} answered: ${canonicalJson(request.value)}`;
    try {
      await postBrokeredCardAnswer(scope, services.transport, {
        sessionId: request.sessionId,
        actionId,
        prompt,
      });
      submittedAnswers.add(actionId);
    } catch (error) {
      if (
        error instanceof HostCallError &&
        (error.code as string) === 'idempotency_key_reused'
      ) {
        submittedAnswers.add(actionId);
      }
      throw error;
    }
  };
}
