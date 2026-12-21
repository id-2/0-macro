import { t } from '@app/lib/i18n';
import surfaces from '@rox-one/extension-sdk/surfaces.json';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';

const rows = Object.entries(surfaces.surfaces);

export function PluginGuide(props: { onOpenPackage: (id: string) => void }) {
  const [copy, setCopy] = createSignal<'copied' | 'failed'>();
  const scenario = surfaces.scenario;

  async function copyForAgent() {
    try {
      await navigator.clipboard.writeText(JSON.stringify(surfaces, null, 2));
      setCopy('copied');
    } catch {
      setCopy('failed');
    }
  }

  return (
    <section class="mx-auto flex max-w-3xl flex-col gap-4">
      <h2 class="text-base font-semibold text-ink">
        {t('extensions.tabGuide')}
      </h2>
      <p class="text-sm text-ink-muted">{t('extensions.guideIntro')}</p>
      <div class="flex flex-wrap items-center gap-3">
        <code>{`${scenario.packageId} / ${scenario.contributionId}`}</code>
        <Button
          type="button"
          variant="secondary"
          onClick={() => props.onOpenPackage(scenario.packageId)}
        >
          {t('extensions.guideOpenPackage')}
        </Button>
        <Button type="button" variant="secondary" onClick={copyForAgent}>
          {t('extensions.guideCopyForAgent')}
        </Button>
        <Show when={copy()}>
          {(result) => (
            <p role="status" class="text-sm text-ink-muted">
              {result() === 'copied'
                ? t('extensions.guideCopied')
                : t('extensions.guideCopyFailed')}
            </p>
          )}
        </Show>
      </div>
      <table class="w-full text-left text-sm text-ink">
        <caption class="sr-only">{t('extensions.guideMatrix')}</caption>
        <thead>
          <tr>
            <th scope="col" class="py-2">
              {t('extensions.guideSurface')}
            </th>
            <th scope="col" class="py-2">
              {t('extensions.guideStatus')}
            </th>
          </tr>
        </thead>
        <tbody>
          <For each={rows}>
            {([name, status]) => (
              <tr class="border-t border-edge-muted">
                <th scope="row" class="py-2 font-normal">
                  <code>{name}</code>
                </th>
                <td class="py-2">
                  <code>{status}</code>
                </td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </section>
  );
}
