import { useOptionalExtensionHost } from '@app/lib/extension-host/context/extension-host-context';
import { agentToolName } from '@app/lib/extension-host/core/rules';
import { t } from '@app/lib/i18n';
import { Checkbox } from '@ui';
import { createMemo, For, Show } from 'solid-js';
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
  const listed = useExtensionToolChoices();
  const choices = createMemo(
    () => new Map(listed().map((choice) => [choice.name, choice]))
  );
  // Rows by name, so checking one keeps every row, and its focus, in place.
  const names = createMemo(() => [
    ...new Set([...choices().keys(), ...props.tools]),
  ]);
  const toggle = (name: string, on: boolean) =>
    props.onChange(
      on ? [...props.tools, name] : props.tools.filter((tool) => tool !== name)
    );
  // Without any extension tool there is nothing to pick.
  return (
    <Show when={names().length > 0}>
      <Field label={t('routineMenu.stepTools')}>
        <div class="grid gap-0.5">
          <For each={names()}>
            {(name) => (
              <Checkbox
                class="flex min-h-8 items-start gap-2 rounded-md px-2 py-1 not-touch:hover:bg-hover touch:min-h-11"
                checked={props.tools.includes(name)}
                disabled={
                  !props.tools.includes(name) &&
                  props.tools.length >= MAX_STEP_TOOLS
                }
                onChange={(on) => toggle(name, on)}
              >
                <Checkbox.Control class="mt-0.5" />
                <span class="grid min-w-0">
                  <Checkbox.Label class="truncate text-sm">
                    {choices().get(name)?.title ?? name}
                  </Checkbox.Label>
                  <Show when={choices().get(name)?.description}>
                    {(description) => (
                      <Checkbox.Description class="text-xs text-ink-muted">
                        {description()}
                      </Checkbox.Description>
                    )}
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
