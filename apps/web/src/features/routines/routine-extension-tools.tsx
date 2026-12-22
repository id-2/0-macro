import { t } from '@app/lib/i18n';
import { useOptionalExtensionHost } from '@app/lib/extension-host/context/extension-host-context';
import { agentToolName } from '@app/lib/extension-host/core/rules';
import { Checkbox } from '@ui';
import { For, Show } from 'solid-js';
import { StepNote } from './components/routine-code-step';
import { Field } from './components/routine-steps';
import { MAX_STEP_TOOLS } from './core/routine-steps';

/** An extension tool an Ask AI step may name. */
export type ExtensionToolChoice = {
  /** `ext__<package>__<tool>`, as the step stores it. */
  name: string;
  title: string;
  description: string;
};

/**
 * Agent tools of the viewer's enabled extensions whose capabilities are
 * granted, as the extension host registered them; empty without a host.
 */
export function useExtensionToolChoices(): () => ExtensionToolChoice[] {
  const host = useOptionalExtensionHost();
  return () =>
    (host?.registries.rows('agentTool') ?? []).map((row) => ({
      name: agentToolName(row.packageId, row.contribution.id),
      title: host!.translate(row.key, row.contribution.titleKey),
      description: row.contribution.description,
    }));
}

/**
 * The extension tools an Ask AI step may call. A tool named before its
 * extension was disabled stays listed so it can be unchecked; the run fails
 * that step until it is available again.
 */
export function RoutineExtensionTools(props: {
  tools: string[];
  onChange(tools: string[]): void;
}) {
  const choices = useExtensionToolChoices();
  const rows = () => [
    ...choices(),
    ...props.tools
      .filter((name) => !choices().some((choice) => choice.name === name))
      .map((name) => ({ name, title: name, description: '' })),
  ];
  const toggle = (name: string, on: boolean) =>
    props.onChange(
      on
        ? [...props.tools, name]
        : props.tools.filter((tool) => tool !== name)
    );
  // Without any extension tool there is nothing to pick.
  return (
    <Show when={rows().length > 0}>
      <Field label={t('routineMenu.stepTools')}>
        <div class="grid gap-0.5">
          <For each={rows()}>
            {(row) => (
              <Checkbox
                class="flex min-h-8 items-start gap-2 rounded-md px-2 py-1 not-touch:hover:bg-hover touch:min-h-11"
                checked={props.tools.includes(row.name)}
                disabled={
                  !props.tools.includes(row.name) &&
                  props.tools.length >= MAX_STEP_TOOLS
                }
                onChange={(on) => toggle(row.name, on)}
              >
                <Checkbox.Control class="mt-0.5" />
                <span class="grid min-w-0">
                  <span class="truncate text-sm">{row.title}</span>
                  <Show when={row.description}>
                    <span class="text-xs text-ink-muted">
                      {row.description}
                    </span>
                  </Show>
                </span>
              </Checkbox>
            )}
          </For>
        </div>
        <StepNote>{t('routineMenu.stepToolsHint')}</StepNote>
      </Field>
    </Show>
  );
}
