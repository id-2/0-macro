import { formatLocale, t } from '@app/lib/i18n';
import { Button, TextField } from '@ui';
import {
  createMemo,
  createSignal,
  createUniqueId,
  For,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import {
  type CommitmentField,
  type CommitmentLayout,
  commitmentCalendar,
  commitmentDeadline,
  importCommitmentLayout,
  initialCommitmentLayout,
  localOffset,
  moveCommitmentField,
  verifyCommitment,
} from '../core/commitment';

const FIELD_LABELS = {
  promise: 'routinesUi.commitmentPromise',
  quote: 'routinesUi.commitmentQuote',
  deadline: 'routinesUi.commitmentDeadline',
  draft: 'routinesUi.commitmentDraft',
} as const;

const REMINDERS = [
  { minutes: 15, label: 'routinesUi.commitmentQuarter' },
  { minutes: 60, label: 'routinesUi.commitmentHour' },
  { minutes: 1440, label: 'routinesUi.commitmentDay' },
] as const;

function CommitmentEditor() {
  let source: HTMLTextAreaElement | undefined;
  const [layout, setLayout] = createSignal(initialCommitmentLayout());
  const [message, setMessage] = createSignal('');
  const [quote, setQuote] = createSignal('');
  const [promise, setPromise] = createSignal('');
  const [wall, setWall] = createSignal('');
  const [offset, setOffset] = createSignal<string>();
  const [reply, setReply] = createSignal<string>();
  const [paste, setPaste] = createSignal('');
  const [invalid, setInvalid] = createSignal(false);
  const [applied, setApplied] = createSignal(false);
  const [tooLong, setTooLong] = createSignal(false);
  const [late, setLate] = createSignal(false);
  const [receipt, setReceipt] = createSignal<string>();

  const zone = createMemo(
    () => offset() ?? localOffset(wall() ? new Date(wall()) : new Date())
  );
  const deadline = createMemo(() => commitmentDeadline(wall(), zone()));
  const quoted = () => !!quote().trim() && message().includes(quote().trim());
  const dateLabel = createMemo(() => {
    if (!deadline()) return '';
    const date = new Intl.DateTimeFormat(formatLocale(), {
      timeZone: 'UTC',
      dateStyle: 'medium',
      timeStyle: 'short',
    }).format(new Date(wall() + ':00Z'));
    return t('routinesUi.commitmentTime', { date, offset: zone() });
  });
  const draft = createMemo(() => {
    if (reply() !== undefined) return reply() ?? '';
    if (!deadline() || !promise().trim()) return '';
    return t('routinesUi.commitmentReply', {
      promise: promise().trim(),
      date: dateLabel(),
    });
  });
  const checked = () =>
    verifyCommitment({
      message: message(),
      quote: quote(),
      promise: promise(),
      wall: wall(),
      offset: zone(),
      draft: draft(),
    });

  // Editing any part of the record revokes the previous download immediately.
  function revise() {
    setReceipt(undefined);
    setLate(false);
  }

  function useQuote() {
    if (!source) return;
    const text =
      source.value.slice(source.selectionStart, source.selectionEnd).trim() ||
      source.value.trim();
    setTooLong(text.length > 500);
    if (!text || text.length > 500) return;
    if (!promise() || promise() === quote().replace(/\s+/g, ' '))
      setPromise(text.replace(/\s+/g, ' '));
    setQuote(text);
    revise();
  }

  function updateLayout(next: CommitmentLayout) {
    setLayout(next);
    setApplied(false);
    revise();
  }

  function applyTemplate() {
    const next = importCommitmentLayout(paste());
    setInvalid(!next);
    if (!next) return;
    updateLayout(next);
    setPaste('');
    setApplied(true);
  }

  function confirm() {
    const entry = checked();
    if (!entry || receipt()) return;
    const now = new Date();
    if (
      entry.deadline.valueOf() - layout().leadMinutes * 60_000 <=
      now.valueOf()
    ) {
      setLate(true);
      return;
    }
    setReceipt(
      commitmentCalendar(entry, layout().leadMinutes, crypto.randomUUID(), now)
    );
  }

  const calendar = createMemo(() => {
    const data = receipt();
    if (!data) return;
    const url = URL.createObjectURL(
      new Blob([data], { type: 'text/calendar;charset=utf-8' })
    );
    onCleanup(() => URL.revokeObjectURL(url));
    return url;
  });

  const move = (field: CommitmentField, by: -1 | 1) =>
    updateLayout(moveCommitmentField(layout(), field, by));

  return (
    <div class="grid min-w-0 gap-3">
      <p class="text-xs text-ink-muted">{t('routinesUi.commitmentPrivacy')}</p>
      <TextField
        value={message()}
        onChange={(value) => {
          setMessage(value);
          setTooLong(false);
          revise();
        }}
      >
        <TextField.Label>{t('routinesUi.commitmentMessage')}</TextField.Label>
        <TextField.TextArea
          rows={3}
          ref={source}
          maxlength={12000}
          autocomplete="off"
        />
        <TextField.Description>
          {t('routinesUi.commitmentSelection')}
        </TextField.Description>
      </TextField>
      <div>
        <Button
          type="button"
          variant="secondary"
          size="md"
          disabled={!message().trim()}
          onClick={useQuote}
        >
          {t('routinesUi.commitmentUseQuote')}
        </Button>
      </div>
      <Show when={tooLong()}>
        <p role="alert" class="text-failure">
          {t('routinesUi.commitmentLong')}
        </p>
      </Show>
      <For each={layout().fields}>
        {(field, index) => (
          <section class="grid min-w-0 gap-2 rounded-xl border border-edge-muted p-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h4 class="font-medium">{t(FIELD_LABELS[field])}</h4>
              <div class="flex gap-1">
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  aria-label={t('routinesUi.commitmentUp', {
                    field: t(FIELD_LABELS[field]),
                  })}
                  disabled={index() === 0}
                  onClick={() => move(field, -1)}
                >
                  {t('routinesUi.flowEarlier')}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  aria-label={t('routinesUi.commitmentDown', {
                    field: t(FIELD_LABELS[field]),
                  })}
                  disabled={index() === 3}
                  onClick={() => move(field, 1)}
                >
                  {t('routinesUi.flowLater')}
                </Button>
              </div>
            </div>
            <Switch>
              <Match when={field === 'promise'}>
                <TextField
                  value={promise()}
                  onChange={(text) => {
                    setPromise(text);
                    revise();
                  }}
                >
                  <TextField.Input
                    aria-label={t('routinesUi.commitmentPromise')}
                    autocomplete="off"
                    maxlength={500}
                  />
                </TextField>
              </Match>
              <Match when={field === 'quote'}>
                <TextField
                  value={quote()}
                  onChange={(text) => {
                    setQuote(text);
                    revise();
                  }}
                >
                  <TextField.TextArea
                    aria-label={t('routinesUi.commitmentQuote')}
                    autocomplete="off"
                    rows={2}
                    maxlength={500}
                  />
                </TextField>
                <Show when={!quoted()}>
                  <p class="text-xs text-ink-muted">
                    {t('routinesUi.commitmentMismatch')}
                  </p>
                </Show>
              </Match>
              <Match when={field === 'deadline'}>
                <div class="grid min-w-0 gap-2 sm:grid-cols-[1fr_8rem]">
                  <TextField
                    class="min-w-0"
                    value={wall()}
                    onChange={(value) => {
                      setWall(value);
                      revise();
                    }}
                  >
                    <TextField.Input
                      type="datetime-local"
                      aria-label={t('routinesUi.commitmentDeadline')}
                    />
                  </TextField>
                  <TextField
                    class="min-w-0"
                    value={zone()}
                    onChange={(value) => {
                      setOffset(value);
                      revise();
                    }}
                  >
                    <TextField.Input
                      aria-label={t('routinesUi.commitmentOffset')}
                      maxlength={6}
                    />
                  </TextField>
                </div>
                <p class="text-xs text-ink-muted">
                  {t('routinesUi.commitmentZone')}
                </p>
                <Show when={wall() && !deadline()}>
                  <p class="text-xs text-failure">
                    {t('routinesUi.commitmentBadDate')}
                  </p>
                </Show>
                <p class="text-xs font-medium">
                  {t('routinesUi.commitmentRemind')}
                </p>
                <div class="flex flex-wrap gap-1.5">
                  <For each={REMINDERS}>
                    {(option) => (
                      <Button
                        size="md"
                        type="button"
                        variant={
                          layout().leadMinutes === option.minutes
                            ? 'primary'
                            : 'secondary'
                        }
                        aria-pressed={layout().leadMinutes === option.minutes}
                        onClick={() =>
                          updateLayout({
                            ...layout(),
                            leadMinutes: option.minutes,
                          })
                        }
                      >
                        {t(option.label)}
                      </Button>
                    )}
                  </For>
                </div>
              </Match>
              <Match when={field === 'draft'}>
                <TextField
                  value={draft()}
                  onChange={(value) => {
                    setReply(value);
                    revise();
                  }}
                >
                  <TextField.TextArea
                    rows={4}
                    autocomplete="off"
                    aria-label={t('routinesUi.commitmentDraft')}
                    maxlength={2000}
                    placeholder={t('routinesUi.commitmentPlaceholder')}
                  />
                </TextField>
                <Show when={reply() !== undefined}>
                  <p class="text-xs text-ink-muted">
                    {t('routinesUi.commitmentEdited')}
                  </p>
                  <Button
                    size="sm"
                    type="button"
                    variant="secondary"
                    onClick={() => {
                      setReply(undefined);
                      revise();
                    }}
                  >
                    {t('routinesUi.commitmentRefresh')}
                  </Button>
                </Show>
              </Match>
            </Switch>
          </section>
        )}
      </For>
      <Show when={deadline()}>
        <p class="font-medium">{dateLabel()}</p>
        <Show when={promise().trim()}>
          <p class="text-xs text-ink-muted break-words">
            {t('routinesUi.commitmentCalendarHint', {
              promise: promise().trim(),
            })}
          </p>
        </Show>
      </Show>
      <Show when={late()}>
        <p role="alert" class="text-failure">
          {t('routinesUi.commitmentLate')}
        </p>
      </Show>
      <Show
        when={calendar()}
        fallback={
          <Button
            variant="primary"
            size="lg"
            type="button"
            disabled={!checked()}
            onClick={confirm}
          >
            {t('routinesUi.commitmentAccept')}
          </Button>
        }
      >
        {(href) => (
          <div class="grid gap-1 rounded-lg bg-control p-3">
            <p role="status">{t('routinesUi.commitmentAccepted')}</p>
            <a
              class="font-medium underline"
              href={href()}
              download="commitment.ics"
            >
              {t('routinesUi.commitmentCalendar')}
            </a>
          </div>
        )}
      </Show>
      <details class="min-w-0">
        <summary class="font-medium">
          {t('routinesUi.commitmentLayout')}
        </summary>
        <div class="mt-3 grid min-w-0 gap-2">
          <p class="text-xs text-ink-muted">
            {t('routinesUi.commitmentLayoutHelp')}
          </p>
          <TextField readOnly value={JSON.stringify(layout())}>
            <TextField.Label>
              {t('routinesUi.commitmentExport')}
            </TextField.Label>
            <TextField.TextArea
              rows={3}
              class="font-mono text-xs"
              onFocus={(event) => event.currentTarget.select()}
            />
          </TextField>
          <TextField
            value={paste()}
            onChange={(value) => {
              setPaste(value);
              setInvalid(false);
              setApplied(false);
            }}
          >
            <TextField.Label>
              {t('routinesUi.commitmentImport')}
            </TextField.Label>
            <TextField.TextArea
              rows={3}
              class="font-mono text-xs"
              maxlength={1024}
            />
          </TextField>
          <Show when={invalid()}>
            <p role="alert" class="text-failure">
              {t('routinesUi.commitmentInvalid')}
            </p>
          </Show>
          <Show when={applied()}>
            <p role="status">{t('routinesUi.commitmentApplied')}</p>
          </Show>
          <Button
            type="button"
            size="md"
            variant="secondary"
            disabled={!paste().trim()}
            onClick={applyTemplate}
          >
            {t('routinesUi.commitmentApply')}
          </Button>
        </div>
      </details>
    </div>
  );
}

/** Keep the message scoped to an open editor, outside the AI draft request. */
export function ClientCommitments() {
  const [open, setOpen] = createSignal(false);
  const id = createUniqueId();
  return (
    <div class="grid min-w-0 gap-3 rounded-xl border border-edge-muted p-3 text-sm text-ink ph-no-capture ph-mask">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="font-semibold">{t('routinesUi.commitmentTitle')}</h3>
        <Button
          type="button"
          size="md"
          variant="secondary"
          aria-expanded={open()}
          aria-controls={id}
          onClick={() => setOpen(!open())}
        >
          {t(
            open() ? 'routinesUi.commitmentClose' : 'routinesUi.commitmentOpen'
          )}
        </Button>
      </div>
      <div id={id} hidden={!open()}>
        <Show when={open()}>
          <CommitmentEditor />
        </Show>
      </div>
    </div>
  );
}
