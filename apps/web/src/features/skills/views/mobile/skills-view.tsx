import { t } from '@app/lib/i18n';
import { MobileHeader } from '@components/app/mobile-header/mobile-header';
import { useSplitBackInterceptor } from '@components/app/split-layout/back-interceptor';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import PlusIcon from '@icon/system/regular/plus.svg';
import { Button } from '@ui';
import { Show } from 'solid-js';
import {
  type SkillsHeaderProps,
  type SkillsInitialParams,
  SkillsWorkspace,
} from '../shared/skills-workspace';

/** Touch: the title, New, and Back live in the shell's floating header. */
export function MobileSkillsView(props: { initial?: SkillsInitialParams }) {
  return <SkillsWorkspace initial={props.initial} header={SkillsHeader} />;
}

/**
 * The shell's Back closes the open skill first and leaves Skills only from the
 * list, as Android's Back does.
 */
function SkillsHeader(props: SkillsHeaderProps) {
  const panel = useSplitPanelOrThrow();
  useSplitBackInterceptor(() => {
    if (!panel.isPanelActive() || !props.skillOpen) return false;
    props.onCloseSkill();
    return true;
  });

  return (
    <>
      <MobileHeader
        trailing={
          <Show when={!props.skillOpen}>
            <Button
              variant="ghost"
              size="icon-md"
              finish="island"
              class="shrink-0"
              aria-label={t('skills.actionNewSkill')}
              onClick={() => props.onNewSkill()}
              data-testid="skills-new-button"
            >
              <PlusIcon class="size-6" />
            </Button>
          </Show>
        }
      >
        {/* The shell shows no Back without history, as on a link to one skill. */}
        <Show when={props.skillOpen && !panel.handle.canGoBack()}>
          <MobileHeader.Back onBack={() => props.onCloseSkill()} />
        </Show>
        <MobileHeader.Title
          label={
            (props.skillOpen ? props.skillTitle : undefined) ??
            t('skills.title')
          }
        />
      </MobileHeader>
      <h1 class="sr-only">{t('skills.title')}</h1>
    </>
  );
}
