// SolidJS views for `rox.thread-status-badges` using @rox-one/extension-sdk/ui.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Card,
  Panel,
  ToggleSwitch,
  useHostSetting,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  onCleanup,
  Show,
} from 'solid-js';
import {
  ALL_THREAD_BADGE_STATUSES,
  BADGE_SETTING_KEYS,
  normalizeThreadStatus,
  statusBadgeVariant,
  statusLabelKey,
  type ThreadBadgeStatus,
} from './model';

function StatusSettingToggle(props: {
  host: ComponentProps['host'];
  status: ThreadBadgeStatus;
}) {
  const t = useHostTranslate(props.host);
  const key = BADGE_SETTING_KEYS[props.status];
  const setting = useHostSetting<boolean>(props.host, key, true);
  return (
    <ToggleSwitch
      size="sm"
      checked={setting.value()}
      label={t(`setting_${key}_label`)}
      onChange={(checked: boolean) => {
        void setting.set(checked);
      }}
    />
  );
}

export function RowStatusBadgeSlot(props: SlotProps<'session-row-status'>) {
  const t = useHostTranslate(props.host);
  const status = createMemo(() => normalizeThreadStatus(props.props.state));
  const settingKey = () => {
    const s = status();
    return s ? BADGE_SETTING_KEYS[s] : 'show-running';
  };
  const visibleSetting = useHostSetting<boolean>(
    props.host,
    settingKey(),
    true
  );
  const [settingsVersion, setSettingsVersion] = createSignal(0);
  const offSettings = props.host.settings.onChange(() => {
    if (!props.host.context.signal.aborted) {
      setSettingsVersion((n) => n + 1);
    }
  });
  onCleanup(offSettings);

  const shouldShow = createMemo(() => {
    settingsVersion();
    if (!props.host.permissions.has('sessions.read')) return false;
    const s = status();
    if (!s) return false;
    try {
      const explicit = props.host.settings.get<boolean>(BADGE_SETTING_KEYS[s]);
      return typeof explicit === 'boolean' ? explicit : visibleSetting.value();
    } catch {
      return visibleSetting.value();
    }
  });

  return (
    <Show when={shouldShow() && status()}>
      {(resolved) => (
        <Badge
          variant={statusBadgeVariant(resolved())}
          size="xs"
          data-testid={`thread-row-status-${resolved()}`}
        >
          {t(statusLabelKey(resolved()))}
        </Badge>
      )}
    </Show>
  );
}

export function HeaderStatusBadgeSlot(props: SlotProps<'thread-header-row'>) {
  const t = useHostTranslate(props.host);
  const [resolved, setResolved] = createSignal<ThreadBadgeStatus | null>(null);

  createEffect(() => {
    if (
      props.props.conversation !== 'agent' ||
      !props.host.permissions.has('sessions.read')
    ) {
      setResolved(null);
      return;
    }
    const getFn = props.host.data?.sessions?.get;
    if (!getFn) {
      setResolved(null);
      return;
    }
    void getFn(props.props.conversationId)
      .then((snap) => {
        if (!props.host.context.signal.aborted && snap) {
          setResolved(normalizeThreadStatus(snap.status));
        }
      })
      .catch(() => {
        if (!props.host.context.signal.aborted) {
          setResolved(null);
        }
      });
  });

  const [settingsVersion, setSettingsVersion] = createSignal(0);
  const offSettings = props.host.settings.onChange(() => {
    if (!props.host.context.signal.aborted) {
      setSettingsVersion((n) => n + 1);
    }
  });
  onCleanup(offSettings);

  const isEnabled = createMemo(() => {
    settingsVersion();
    const current = resolved();
    if (!current) return false;
    try {
      const val = props.host.settings.get<boolean>(BADGE_SETTING_KEYS[current]);
      return typeof val === 'boolean' ? val : true;
    } catch {
      return true;
    }
  });

  return (
    <Show when={isEnabled() && resolved()}>
      {(status) => (
        <Badge
          variant={statusBadgeVariant(status())}
          size="xs"
          data-testid={`thread-header-status-${status()}`}
        >
          {t(statusLabelKey(status()))}
        </Badge>
      )}
    </Show>
  );
}

export function ThreadStatusSettingsPage(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  return (
    <Panel class="flex flex-col gap-3 p-3" data-testid="thread-status-settings">
      <Panel.Header>
        <h3 class="text-sm font-semibold text-ink">
          {t('panel_settings_title')}
        </h3>
      </Panel.Header>
      <Panel.Body>
        <Card variant="outlined" class="border-edge-muted bg-panel">
          <Card.Body class="flex flex-col gap-2.5 p-3">
            <For each={ALL_THREAD_BADGE_STATUSES}>
              {(status) => (
                <StatusSettingToggle host={props.host} status={status} />
              )}
            </For>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
