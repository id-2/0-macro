/**
 * Cross-tab BroadcastChannel invalidation bus for `/app/skills` runtime toggles and mutations.
 */

export const SKILLS_EFFECTIVE_CHANNEL = 'rox:skills-effective';

export type SkillsMutationReason =
  | 'created'
  | 'forked'
  | 'updated'
  | 'archived'
  | 'binding-changed';

export type SkillsEffectiveBroadcastMessage =
  | {
      type: 'skill-toggled';
      skillId: string;
      enabled: boolean;
      updatedAt: string;
      originTabId: string;
    }
  | {
      type: 'skills-mutated';
      skillId?: string;
      reason: SkillsMutationReason;
      originTabId: string;
    };

export interface BroadcastChannelLike {
  onmessage: ((event: { data: unknown }) => void) | null;
  postMessage(message: unknown): void;
  close(): void;
}

export interface SkillsBroadcastBus {
  readonly tabId: string;
  publish(
    payload:
      | {
          type: 'skill-toggled';
          skillId: string;
          enabled: boolean;
          updatedAt: string;
        }
      | {
          type: 'skills-mutated';
          skillId?: string;
          reason: SkillsMutationReason;
        }
  ): void;
  subscribe(
    listener: (event: SkillsEffectiveBroadcastMessage) => void
  ): () => void;
  close(): void;
}

function isSkillsBroadcastMessage(
  value: unknown
): value is SkillsEffectiveBroadcastMessage {
  if (!value || typeof value !== 'object') return false;
  const record = value as Record<string, unknown>;
  if (typeof record.originTabId !== 'string' || !record.originTabId)
    return false;
  if (record.type === 'skill-toggled') {
    return (
      typeof record.skillId === 'string' &&
      typeof record.enabled === 'boolean' &&
      typeof record.updatedAt === 'string'
    );
  }
  if (record.type === 'skills-mutated') {
    return typeof record.reason === 'string';
  }
  return false;
}

function defaultChannelFactory(name: string): BroadcastChannelLike | null {
  if (typeof BroadcastChannel === 'undefined') return null;
  const native = new BroadcastChannel(name);
  let currentHandler: ((event: { data: unknown }) => void) | null = null;
  return {
    get onmessage() {
      return currentHandler;
    },
    set onmessage(handler) {
      currentHandler = handler;
      native.onmessage = handler
        ? (ev: MessageEvent) => handler({ data: ev.data })
        : null;
    },
    postMessage(message: unknown) {
      native.postMessage(message);
    },
    close() {
      native.close();
    },
  };
}

export function createSkillsBroadcastBus(options?: {
  tabId?: string;
  channelFactory?: (name: string) => BroadcastChannelLike | null;
}): SkillsBroadcastBus {
  const tabId =
    options?.tabId ??
    (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
      ? crypto.randomUUID()
      : `tab-${Math.random().toString(36).slice(2)}`);
  const factory = options?.channelFactory ?? defaultChannelFactory;
  const channel = factory(SKILLS_EFFECTIVE_CHANNEL);
  const listeners = new Set<(event: SkillsEffectiveBroadcastMessage) => void>();

  if (channel) {
    channel.onmessage = (rawEvent) => {
      const data = rawEvent.data;
      if (!isSkillsBroadcastMessage(data)) return;
      if (data.originTabId === tabId) return;
      for (const listener of listeners) {
        listener(data);
      }
    };
  }

  return {
    tabId,
    publish(payload) {
      if (!channel) return;
      const message: SkillsEffectiveBroadcastMessage =
        payload.type === 'skill-toggled'
          ? { ...payload, originTabId: tabId }
          : { ...payload, originTabId: tabId };
      channel.postMessage(message);
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    close() {
      listeners.clear();
      if (channel) {
        channel.onmessage = null;
        channel.close();
      }
    },
  };
}
