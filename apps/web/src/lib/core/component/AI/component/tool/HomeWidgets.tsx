import { refreshConfiguredHome } from '@app/features/home/queries/home-widgets';
import { type TranslationKey, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import SlidersIcon from '@icon/system/regular/sliders-horizontal.svg';
import type { NamedTool } from '@service-cognition/generated/tools/tool';
import { createEffect, createSignal, Show } from 'solid-js';
import { BaseTool } from './BaseTool';
import { Tool } from './Tool';
import { createToolRenderer, type RenderContext } from './ToolRenderer';

/** What both tools answer with: the widgets as they now are. */
type HomeWidgetsNow = Pick<
  NamedTool<'ConfigureHomeWidgets', 'response'>['data'],
  'settings' | 'mailShown' | 'sessionsShown'
>;

function WidgetLine(props: {
  title: TranslationKey;
  shown: boolean;
  parts: readonly [TranslationKey, boolean | undefined][];
  rows: number | undefined;
}) {
  const parts = () =>
    props.parts.filter(([, on]) => on).map(([label]) => t(label));
  return (
    <div class="py-1 text-xs">
      <p class="text-ink">
        {t(props.title)}{' '}
        <span class="text-ink-muted">
          {props.shown ? t('homeWidgets.toolOnHome') : t('homeWidgets.toolOff')}
        </span>
      </p>
      <p class="text-ink-muted wrap-break-word">
        {parts().join(', ') || t('homeWidgets.nothingChosen')}
      </p>
      <Show when={props.rows}>
        {(rows) => (
          <p class="text-ink-muted">
            {t('homeWidgets.settingsRows')}: {rows()}
          </p>
        )}
      </Show>
    </div>
  );
}

function HomeWidgetsCard(props: {
  label: string;
  now?: HomeWidgetsNow;
  renderContext: RenderContext['renderContext'];
}) {
  const [expanded, setExpanded] = createSignal(false);
  return (
    <BaseTool
      type="call"
      icon={SlidersIcon}
      renderContext={props.renderContext}
      response={
        expanded() ? (
          <Show when={props.now}>
            {(now) => (
              <div>
                <WidgetLine
                  title="homeWidgets.mailTitle"
                  shown={now().mailShown}
                  rows={now().settings.mail.rows}
                  parts={[
                    [
                      'homeWidgets.showIncoming',
                      now().settings.mail.incoming,
                    ],
                    [
                      'homeWidgets.showNeedsReply',
                      now().settings.mail.needsReply,
                    ],
                    ['homeWidgets.showBrief', now().settings.mail.brief],
                    ['homeWidgets.showDrafts', now().settings.mail.drafts],
                  ]}
                />
                <WidgetLine
                  title="homeWidgets.sessionsTitle"
                  shown={now().sessionsShown}
                  rows={now().settings.sessions.rows}
                  parts={[
                    [
                      'homeWidgets.showWaiting',
                      now().settings.sessions.waiting,
                    ],
                    [
                      'homeWidgets.showFinished',
                      now().settings.sessions.finished,
                    ],
                    [
                      'homeWidgets.showNextSteps',
                      now().settings.sessions.nextSteps,
                    ],
                  ]}
                />
              </div>
            )}
          </Show>
        ) : undefined
      }
    >
      <div class="flex min-w-0 flex-1 items-center justify-between gap-3">
        <span class="min-w-0 truncate">{props.label}</span>
        <Tool.ResultToggle
          expanded={expanded()}
          onToggle={() => setExpanded((value) => !value)}
          showToggle={props.now !== undefined}
        />
      </div>
    </BaseTool>
  );
}

export const homeWidgetHandlers = {
  ReadHomeWidgets: createToolRenderer({
    name: 'ReadHomeWidgets',
    render: (ctx) => (
      <HomeWidgetsCard
        label={t('homeWidgets.toolRead')}
        now={ctx.response?.data}
        renderContext={ctx.renderContext}
      />
    ),
  }),
  ConfigureHomeWidgets: createToolRenderer({
    name: 'ConfigureHomeWidgets',
    handleResponse: refreshConfiguredHome,
    render: (ctx) => {
      // Agent sessions render folded results without `handleResponse`, so an
      // open Home beside the chat is told from here.
      createEffect(() => {
        if (ctx.response)
          fireAndForget(refreshConfiguredHome(), 'ai-home-widgets');
      });
      return (
        <HomeWidgetsCard
          label={t('homeWidgets.toolConfigure')}
          now={ctx.response?.data}
          renderContext={ctx.renderContext}
        />
      );
    },
  }),
};
