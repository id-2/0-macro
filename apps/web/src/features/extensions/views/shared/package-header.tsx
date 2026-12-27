import { t } from '@app/lib/i18n';
import type { JSX } from 'solid-js';
import { VersionText } from '../../components/extension-tile';
import { PackageIcon } from '../../components/package-icon';
import { StateBadge } from '../../components/state-badge';
import { TemporaryBadge } from '../../components/temporary-badge';
import type { ExtensionCardModel } from '../../core/card-model';

/**
 * The top of an open card: what it is, its version and state, the profile a
 * change goes to, then every action, so none waits below the fold.
 */
export function PackageHeader(props: {
  card: ExtensionCardModel;
  profileName: string | undefined;
  headingRef?: (heading: HTMLHeadingElement) => void;
  onKeep: () => void;
  /** Between the facts and the actions, so a reason comes before its button (S5). */
  banner: JSX.Element;
  actions: JSX.Element;
}) {
  return (
    <header class="flex flex-col gap-4">
      <div class="flex min-w-0 items-start gap-4">
        <PackageIcon
          packageId={props.card.id}
          categories={props.card.categories}
          size="lg"
        />
        <div class="min-w-0 flex-1">
          <h1
            ref={(element) => {
              props.headingRef?.(element);
              // F3: entering a card puts focus on its heading.
              queueMicrotask(() => element.focus());
            }}
            tabIndex={-1}
            class="text-xl font-semibold text-ink outline-none wrap-anywhere"
          >
            {props.card.name}
          </h1>
          <p class="mt-1 text-sm text-ink-muted">{props.card.task}</p>
          <div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-muted">
            <StateBadge state={props.card.state} />
            <TemporaryBadge packageId={props.card.id} onKeep={props.onKeep} />
            <span>{props.card.publisher}</span>
            <VersionText card={props.card} />
            {props.profileName && (
              <span>
                {t('extensions.profileTarget', { name: props.profileName })}
              </span>
            )}
          </div>
        </div>
      </div>
      {props.banner}
      <div class="flex flex-wrap items-center gap-2">{props.actions}</div>
    </header>
  );
}
