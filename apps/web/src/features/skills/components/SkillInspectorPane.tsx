import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import InfoIcon from '@icon/system/regular/info.svg';
import type {
  RegisteredSkillDetail,
  SkillRevisionRecord,
} from '@service-storage/skills';
import {
  Badge,
  Button,
  CopyButton,
  EmptyStatePanel,
  Skeleton,
  Tabs,
  ToggleSwitch,
} from '@ui';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  type ParentProps,
  Show,
  Switch,
} from 'solid-js';
import {
  readSkillInstructions,
  skillDisplayText,
} from '../core/builtin-skills';
import {
  isReadOnlySkillScope,
  type OpenSkillVisibility,
  shortSha256,
  splitSkillMarkdown,
} from '../core/skills-catalog';
import { CopyDigestButton } from './CopyDigestButton';
import {
  type AddSkillBinding,
  type BindingTargets,
  SkillBindings,
} from './SkillBindings';
import { SkillMarkdownPreview } from './SkillMarkdownPreview';
import { ScopeIcon, ScopeLabel, scopeExplanation } from './skill-scope';

type SkillInspectorPaneProps = {
  detail: RegisteredSkillDetail | undefined;
  loading: boolean;
  error?: boolean;
  toggling: boolean;
  bindingBusy: boolean;
  /** Why the list no longer shows this skill, when it doesn't. */
  visibility?: OpenSkillVisibility;
  /** The name of the filter the list is on. */
  tabLabel?: string;
  targets?: BindingTargets;
  /** The signed-in person, so their own versions read as theirs. */
  currentUserId?: string;
  onShowInList?: () => void;
  onRetry?: () => void;
  onBackMobile: () => void;
  /** The touch shell's header holds Back. */
  backInShell?: boolean;
  onToggle: (skillId: string, enabled: boolean) => void;
  onFork: (detail: RegisteredSkillDetail) => void;
  onEditRevision: (detail: RegisteredSkillDetail) => void;
  onArchive: (skillId: string) => void;
  onAddBinding: AddSkillBinding;
  onRemoveBinding: (skillId: string, bindingId: string) => void;
};

export function SkillInspectorPane(props: SkillInspectorPaneProps) {
  return (
    <div class="flex h-full min-h-0 flex-col bg-surface">
      <InspectorBar {...props} />
      <Switch
        fallback={
          <div class="flex min-h-0 flex-1 items-center justify-center p-6">
            <EmptyStatePanel
              centered
              title={t('skills.inspectorEmptyTitle')}
              description={t('skills.inspectorEmptyDescription')}
            />
          </div>
        }
      >
        <Match when={props.detail}>
          {(detail) => (
            // A form or a chosen version belongs to one skill only.
            <Show when={detail().id} keyed>
              <InspectorBody {...props} detail={detail()} />
            </Show>
          )}
        </Match>
        <Match when={props.loading}>
          <Skeleton.List
            label={t('skills.loading')}
            count={6}
            class="px-3 pt-4"
          />
        </Match>
        <Match when={props.error}>
          <div role="alert" class="flex flex-col items-start gap-2 p-5">
            <p class="text-sm text-ink">{t('skills.detailError')}</p>
            <Button
              size="md"
              variant="secondary"
              onClick={() => props.onRetry?.()}
            >
              {t('skills.retry')}
            </Button>
          </div>
        </Match>
      </Switch>
    </div>
  );
}

/** As tall as the list's own header, so their lines meet at the divider. */
function InspectorBar(props: SkillInspectorPaneProps) {
  return (
    <header class="flex h-14 shrink-0 items-center gap-2 border-b border-edge-muted px-4 lg:px-5">
      <Show when={!props.backInShell}>
        <Button
          size="icon-md"
          variant="ghost"
          class="lg:hidden touch:size-11"
          aria-label={t('skills.backToCatalog')}
          onClick={() => props.onBackMobile()}
        >
          <ArrowLeftIcon class="size-4" />
        </Button>
      </Show>
      <Show when={props.detail}>
        {(detail) => (
          <>
            <ToggleSwitch
              size="md"
              checked={detail().enabled}
              disabled={props.toggling}
              label={
                detail().enabled
                  ? t('skills.statusEnabled')
                  : t('skills.statusDisabled')
              }
              labelClass="text-xs font-medium text-ink"
              aria-describedby="skill-toggle-effect"
              onChange={(enabled: boolean) =>
                props.onToggle(detail().id, enabled)
              }
            />
            <div class="ml-auto flex items-center gap-1">
              <Show
                when={!isReadOnlySkillScope(detail().scopeKind)}
                fallback={
                  <Button
                    size="md"
                    variant="secondary"
                    class="touch:h-11"
                    onClick={() => props.onFork(detail())}
                    data-testid="skill-fork-starter-button"
                  >
                    {t('skills.actionForkStarter')}
                  </Button>
                }
              >
                <Button
                  size="md"
                  variant="ghost"
                  class="touch:h-11"
                  onClick={() => props.onArchive(detail().id)}
                >
                  {t('skills.actionArchive')}
                </Button>
                <Button
                  size="md"
                  variant="ghost"
                  class="max-sm:hidden touch:h-11"
                  onClick={() => props.onFork(detail())}
                >
                  {t('skills.actionForkSkill')}
                </Button>
                <Button
                  size="md"
                  variant="secondary"
                  class="touch:h-11"
                  onClick={() => props.onEditRevision(detail())}
                  data-testid="skill-publish-revision-button"
                >
                  {t('skills.actionNewRevision')}
                </Button>
              </Show>
            </div>
          </>
        )}
      </Show>
    </header>
  );
}

function Section(props: ParentProps<{ title: string; aside?: JSX.Element }>) {
  return (
    <section class="border-t border-edge-muted pt-4" aria-label={props.title}>
      <div class="mb-2 flex min-h-7 flex-wrap items-center justify-between gap-2">
        <h3 class="text-sm font-semibold text-ink">{props.title}</h3>
        {props.aside}
      </div>
      {props.children}
    </section>
  );
}

function InspectorBody(
  props: SkillInspectorPaneProps & { detail: RegisteredSkillDetail }
) {
  const [openRevisionId, setOpenRevisionId] = createSignal<string>();
  const [showOriginal, setShowOriginal] = createSignal(false);

  const text = () => skillDisplayText(props.detail, interfaceLanguage());
  const olderRevision = (): SkillRevisionRecord | undefined => {
    const id = openRevisionId();
    if (!id || id === props.detail.latestRevisionId) return undefined;
    return props.detail.revisions.find((revision) => revision.id === id);
  };
  const originalBody = () =>
    olderRevision()?.markdownBody ?? props.detail.latestMarkdownBody;
  const digest = () =>
    olderRevision()?.contentSha256 ?? props.detail.latestContentSha256;
  const reading = createMemo(() =>
    readSkillInstructions(props.detail, digest(), interfaceLanguage())
  );
  const translation = () => {
    const current = reading();
    return current.kind === 'translated' ? current : undefined;
  };

  const copyOriginal = async () => {
    try {
      await navigator.clipboard.writeText(originalBody());
    } catch {
      toast.failure(t('prPage.copyFailed'));
      return false;
    }
  };

  return (
    <div class="min-h-0 flex-1 overflow-y-auto">
      <div class="flex flex-col gap-4 px-4 py-4 touch:pb-[calc(max(var(--safe-bottom,0px),var(--mobile-content-inset-bottom,0px))+16px)] lg:px-5">
        <Show
          when={
            props.visibility === 'outside-tab' ||
            props.visibility === 'outside-search'
          }
        >
          <div
            role="status"
            class="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-inset p-3 text-xs text-ink"
          >
            <InfoIcon class="size-4 shrink-0 text-ink-muted" />
            <p class="min-w-0 flex-1 basis-56">
              {props.visibility === 'outside-tab'
                ? t('skills.hiddenByTab', { tab: props.tabLabel ?? '' })
                : t('skills.hiddenBySearch')}
            </p>
            <Button
              size="md"
              variant="secondary"
              class="touch:h-11"
              onClick={() => props.onShowInList?.()}
            >
              {t('skills.showInList')}
            </Button>
          </div>
        </Show>

        <div class="flex items-start gap-3">
          <ScopeIcon scopeKind={props.detail.scopeKind} />
          <div class="flex min-w-0 flex-col gap-1">
            <h2 class="text-lg leading-6 font-semibold text-ink wrap-anywhere">
              {text().title}
            </h2>
            <Show when={text().description}>
              <p class="text-sm text-ink-muted">{text().description}</p>
            </Show>
            <p class="text-xs text-ink-muted">
              <ScopeLabel scopeKind={props.detail.scopeKind} />
              {' · '}
              {scopeExplanation(props.detail.scopeKind)}
              <Show when={props.detail.forkedFromSkillId}>
                {' · '}
                {t('skills.forkedFromBadge')}
              </Show>
            </p>
          </div>
        </div>

        <Section title={t('skills.sectionBindings')}>
          <p id="skill-toggle-effect" class="mb-3 text-xs text-ink-muted">
            {props.detail.enabled
              ? t('skills.effectOn')
              : t('skills.effectOff')}
          </p>
          <SkillBindings
            detail={props.detail}
            busy={props.bindingBusy}
            targets={props.targets}
            onAdd={props.onAddBinding}
            onRemove={props.onRemoveBinding}
          />
        </Section>

        <Section
          title={t('skills.sectionInstructions')}
          aside={
            <div class="flex items-center gap-1">
              <Show when={translation()}>
                <Tabs
                  aria-label={t('skills.readingLabel')}
                  size="sm"
                  value={showOriginal() ? 'original' : 'translation'}
                  onChange={(value) => setShowOriginal(value === 'original')}
                  options={[
                    {
                      value: 'translation',
                      label: t('skills.readingTranslation'),
                    },
                    { value: 'original', label: t('skills.readingOriginal') },
                  ]}
                />
              </Show>
              <CopyButton
                variant="ghost"
                size="icon-sm"
                icon={<CopyIcon class="size-3.5" />}
                aria-label={t('skills.copyInstructions')}
                tooltip={t('skills.copyInstructions')}
                onClick={copyOriginal}
              />
            </div>
          }
        >
          <Show when={olderRevision()}>
            {(revision) => (
              <div
                role="status"
                class="mb-2 flex flex-wrap items-center justify-between gap-2 rounded-xl bg-inset px-3 py-2 text-xs text-ink"
              >
                <span>
                  {t('skills.viewingRevision', {
                    version: revision().revisionNumber,
                    latest: props.detail.latestRevisionNumber,
                  })}
                </span>
                <Button
                  size="sm"
                  variant="secondary"
                  class="touch:h-11"
                  onClick={() => setOpenRevisionId(undefined)}
                >
                  {t('skills.backToLatest')}
                </Button>
              </div>
            )}
          </Show>
          <InstructionsNote reading={reading()} showOriginal={showOriginal()} />
          <Show
            when={!showOriginal() && translation()}
            fallback={
              <SkillMarkdownPreview
                markdownBody={originalBody()}
                title={props.detail.title}
              />
            }
          >
            {(translated) => (
              <SkillMarkdownPreview
                markdownBody={translated().markdown}
                title={text().title}
              />
            )}
          </Show>
        </Section>

        <Section title={t('skills.sectionRevisions')}>
          <p class="mb-2 text-xs text-ink-muted">
            {t('skills.explainRevision')}
          </p>
          <ul class="divide-y divide-divider">
            <For each={props.detail.revisions}>
              {(revision) => (
                <RevisionRow
                  revision={revision}
                  isLatest={revision.id === props.detail.latestRevisionId}
                  isOpen={revision.id === olderRevision()?.id}
                  currentUserId={props.currentUserId}
                  onOpen={() => setOpenRevisionId(revision.id)}
                />
              )}
            </For>
          </ul>
        </Section>

        <TechnicalDetails
          detail={props.detail}
          digest={digest()}
          version={
            olderRevision()?.revisionNumber ?? props.detail.latestRevisionNumber
          }
          frontmatter={splitSkillMarkdown(originalBody()).frontmatterEntries}
        />
      </div>
    </div>
  );
}

function InstructionsNote(props: {
  reading: ReturnType<typeof readSkillInstructions>;
  showOriginal: boolean;
}) {
  const note = () => {
    if (props.showOriginal || props.reading.kind === 'none') return undefined;
    if (props.reading.kind === 'outdated') return t('skills.outdatedNote');
    return props.reading.coverage === 'summary'
      ? t('skills.summaryNote')
      : t('skills.translationNote');
  };
  return (
    <Show when={note()}>
      <p class="mb-2 text-xs text-ink-muted">{note()}</p>
    </Show>
  );
}

function RevisionRow(props: {
  revision: SkillRevisionRecord;
  isLatest: boolean;
  isOpen: boolean;
  currentUserId?: string;
  onOpen: () => void;
}) {
  const author = () => {
    if (props.revision.createdBy === 'system') return t('skills.authorSystem');
    if (props.revision.createdBy === props.currentUserId)
      return t('skills.authorYou');
    return props.revision.createdBy;
  };
  return (
    <li class="flex flex-wrap items-center gap-x-2 gap-y-1 py-2 text-xs">
      <span class="font-medium text-ink">
        {t('skills.revisionBadge', { version: props.revision.revisionNumber })}
      </span>
      <Show when={props.isLatest}>
        <Badge size="xs" variant="secondary">
          {t('skills.currentRevision')}
        </Badge>
      </Show>
      <span class="text-ink-muted wrap-anywhere">
        {new Intl.DateTimeFormat(formatLocale(), {
          dateStyle: 'medium',
          timeStyle: 'short',
        }).format(new Date(props.revision.createdAt))}
        {' · '}
        {t('skills.revisionMeta', { author: author() })}
      </span>
      <Show when={!props.isLatest && !props.isOpen}>
        <Button
          size="sm"
          variant="ghost"
          class="ml-auto touch:h-11"
          aria-label={t('skills.viewRevision', {
            version: props.revision.revisionNumber,
          })}
          onClick={() => props.onOpen()}
        >
          {t('skills.viewRevisionShort')}
        </Button>
      </Show>
    </li>
  );
}

function TechnicalRow(props: ParentProps<{ label: string; hint?: string }>) {
  return (
    <div class="grid gap-x-4 gap-y-0.5 py-2 sm:grid-cols-[12rem_minmax(0,1fr)]">
      <dt class="text-xs text-ink-muted">{props.label}</dt>
      <dd class="min-w-0 text-xs text-ink wrap-anywhere">
        {props.children}
        <Show when={props.hint}>
          <p class="text-[11px] leading-4 text-ink-muted">{props.hint}</p>
        </Show>
      </dd>
    </div>
  );
}

function TechnicalDetails(props: {
  detail: RegisteredSkillDetail;
  digest: string;
  version: number;
  frontmatter: Array<[string, string]>;
}) {
  return (
    <details class="group border-t border-edge-muted pt-2">
      <summary class="-mx-2 flex min-h-9 list-none items-center gap-1.5 rounded-lg px-2 text-sm font-semibold text-ink outline-none hover:bg-hover keyboard:focus-visible:ring-2 keyboard:focus-visible:ring-edge-focus touch:min-h-11 [&::-webkit-details-marker]:hidden">
        <CaretRightIcon class="size-3.5 shrink-0 text-ink-muted transition-transform duration-120 group-open:rotate-90 motion-reduce:transition-none" />
        {t('skills.technicalDetails')}
      </summary>
      <dl class="divide-y divide-divider">
        <TechnicalRow
          label={t('skills.techSlug')}
          hint={t('skills.techSlugHint')}
        >
          <code>{props.detail.slug}</code>
        </TechnicalRow>
        <TechnicalRow label={t('skills.techRevision')}>
          {props.version}
        </TechnicalRow>
        <TechnicalRow
          label={t('skills.techDigest')}
          hint={t('skills.techDigestHint')}
        >
          <span class="flex items-center gap-1">
            <code>{`sha256:${shortSha256(props.digest, 12)}`}</code>
            <CopyDigestButton digest={props.digest} />
          </span>
        </TechnicalRow>
        <TechnicalRow label={t('skills.techSkillId')}>
          <code>{props.detail.id}</code>
        </TechnicalRow>
        <Show when={props.detail.tags.length > 0}>
          <TechnicalRow label={t('skills.techTags')}>
            {props.detail.tags.join(', ')}
          </TechnicalRow>
        </Show>
        <Show when={props.frontmatter.length > 0}>
          <TechnicalRow label={t('skills.techFrontmatter')}>
            <code>
              {props.frontmatter
                .map(([key, value]) => `${key}: ${value}`)
                .join('; ')}
            </code>
          </TechnicalRow>
        </Show>
      </dl>
    </details>
  );
}
