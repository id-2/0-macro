import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import ArchiveIcon from '@icon/system/regular/archive.svg';
import UndoIcon from '@icon/system/regular/arrow-u-up-left.svg';
import { Button, ButtonGroup, ConfirmDialog } from '@ui';
import { createSignal, createUniqueId, onCleanup, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';

type RecordVisibilityActionProps = {
  recordId: string;
  kind: 'company' | 'contact';
  name: string;
  hidden: boolean;
  canManage: boolean;
  pending: boolean;
  iconOnly?: boolean;
  grouped?: boolean;
  /** A labelled button, as the details panel shows it. */
  labelled?: boolean;
  parentArchived?: boolean;
  parentPending?: boolean;
  onOpenParent?: () => void;
  onChange: (
    hidden: boolean,
    onSuccess: () => void,
    onError: () => void
  ) => void;
};

/** Archive uses the existing reversible, team-scoped hidden state. */
export function RecordVisibilityAction(props: RecordVisibilityActionProps) {
  // A labelled control remounts when its record flips, as the identity one
  // does, so its confirmation unmounts with the old state instead of closing
  // over the new one: on phones that close can stall halfway.
  return (
    <Show when={props.recordId} keyed>
      {(recordId) => (
        <Show
          when={props.labelled && props.hidden}
          fallback={<VisibilityControl {...props} recordId={recordId} />}
        >
          <VisibilityControl {...props} recordId={recordId} />
        </Show>
      )}
    </Show>
  );
}

function controlSize(props: RecordVisibilityActionProps) {
  if (props.hidden || props.labelled) return 'xs';
  if (isTouchDevice()) return 'icon-lg';
  return props.grouped ? 'icon-sm' : 'icon-md';
}

/** The open section's control in `scope`: its tab, or on touch the picker. */
function focusOpenSection(scope: ParentNode) {
  const control = scope.querySelector<HTMLElement>(
    '[data-crm-record-sections] :is(:checked, [aria-haspopup])'
  );
  control?.focus({ preventScroll: true });
  return !!control && document.activeElement === control;
}

/** Whether nothing holds focus, as after a focused control disappears. */
const focusLost = () =>
  !document.activeElement || document.activeElement === document.body;

function VisibilityControl(props: RecordVisibilityActionProps) {
  const [confirming, setConfirming] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const [submitting, setSubmitting] = createSignal(false);
  const permissionHintId = createUniqueId();
  const permissionHint = t('crmExtra.visibilityPermission');
  let alive = true;
  let button: HTMLButtonElement | undefined;
  // Read when the change starts: a pending button is disabled and drops focus.
  let returnFocus = false;
  let sheet: HTMLElement | null | undefined;
  let pane: HTMLElement | null | undefined;
  onCleanup(() => {
    alive = false;
    if (!submitting() || !returnFocus) return;
    const id = props.recordId;
    const labelled = props.labelled;
    requestAnimationFrame(() => {
      const open = sheet?.isConnected ? sheet : undefined;
      // Someone who moved on while the change saved keeps their focus. A sheet
      // focuses itself when its control goes, which isn't moving on.
      if (!focusLost() && document.activeElement !== open) return;
      // The same record can be open in another split.
      const scope = open ?? pane ?? document;
      const controls = [
        ...scope.querySelectorAll<HTMLButtonElement>(
          `[data-crm-visibility-record="${CSS.escape(id)}"]`
        ),
      ];
      // The details control turns into its opposite in place.
      const opposite =
        (labelled &&
          controls.find((control) =>
            control.hasAttribute('data-crm-visibility-labelled')
          )) ||
        controls[0];
      opposite?.focus();
      if (opposite && document.activeElement === opposite) return;
      // A details sheet that stays open would pull focus back into itself.
      if (open) {
        open.focus({ preventScroll: true });
        return;
      }
      // The opposite control isn't on screen with the details closed; the
      // record keeps focus instead.
      if (focusOpenSection(scope)) return;
      pane?.focus({ preventScroll: true });
    });
  });
  const label = () =>
    props.hidden ? t('crmExtra.restore') : t('crmExtra.archive');
  const pending = () => props.pending || submitting();
  // An icon button names itself in a tooltip; a labelled one reads as text.
  const tooltip = () => {
    if (!props.canManage) return permissionHint;
    return props.hidden || props.labelled ? undefined : label();
  };
  const chip = () => props.hidden && !props.labelled;
  const text = () => {
    if (chip()) return label();
    if (props.kind === 'company')
      return props.hidden
        ? t('crmExtra.restoreCompany')
        : t('crmExtra.archiveCompany');
    return props.hidden
      ? t('crmExtra.restorePerson')
      : t('crmExtra.archivePerson');
  };
  const confirmTitle = () => {
    if (props.kind === 'company')
      return props.hidden
        ? t('crmExtra.restoreCompanyTitle')
        : t('crmExtra.archiveCompanyTitle');
    return props.hidden
      ? t('crmExtra.restorePersonTitle')
      : t('crmExtra.archivePersonTitle');
  };
  const submit = () => {
    if (!props.canManage || pending() || props.parentPending) return;
    if (props.hidden && props.parentArchived) return;
    setFailed(false);
    returnFocus = confirming() || document.activeElement === button;
    sheet = button?.closest<HTMLElement>('[role="dialog"]');
    pane = button?.closest<HTMLElement>('[data-split-id]');
    setSubmitting(true);
    props.onChange(
      !props.hidden,
      () => {
        if (!alive) return;
        setSubmitting(false);
        setConfirming(false);
      },
      () => {
        if (!alive) return;
        setSubmitting(false);
        setFailed(true);
        if (!returnFocus || confirming()) return;
        // The mutation leaves pending, which re-enables the button, after this.
        requestAnimationFrame(() => {
          if (alive && focusLost()) button?.focus();
        });
      }
    );
  };
  const activate = () => {
    setFailed(false);
    if (props.hidden && props.kind === 'contact' && !props.parentArchived) {
      submit();
    } else {
      setConfirming(true);
    }
  };

  return (
    <>
      <Dynamic
        component={props.grouped ? ButtonGroup.Button : Button}
        ref={button}
        data-crm-visibility-record={props.recordId}
        data-crm-visibility-labelled={props.labelled ? '' : undefined}
        variant={chip() ? 'secondary' : 'ghost'}
        finish={chip() ? 'flat' : undefined}
        size={controlSize(props)}
        class={
          chip()
            ? "focus-visible:ring-2 focus-visible:ring-accent/20 touch:min-h-6 touch:min-w-11 touch:my-2.5 touch:before:absolute touch:before:-inset-x-px touch:before:top-1/2 touch:before:h-11 touch:before:-translate-y-1/2 touch:before:content-['']"
            : undefined
        }
        aria-label={props.labelled ? undefined : label()}
        aria-describedby={!props.canManage ? permissionHintId : undefined}
        tooltip={tooltip()}
        disabled={!props.canManage || pending() || props.parentPending}
        onClick={activate}
      >
        <Show
          when={props.hidden}
          fallback={
            <ArchiveIcon
              class={props.labelled ? 'size-3' : 'size-4 touch:size-6'}
            />
          }
        >
          <UndoIcon class="size-3" />
        </Show>
        <Show when={props.hidden || props.labelled}>{text()}</Show>
      </Dynamic>
      <Show when={!props.canManage}>
        <span id={permissionHintId} class="sr-only">
          {permissionHint}
        </span>
      </Show>
      <Show when={failed() && !confirming()}>
        <span role="alert" class="text-xs text-failure">
          {t('crmExtra.restoreFailed')}
        </span>
      </Show>
      <ConfirmDialog
        open={confirming()}
        onOpenChange={(open) => {
          setConfirming(open);
          if (!open) setFailed(false);
        }}
        onCloseAutoFocus={(event) => {
          if (button?.isConnected) {
            event.preventDefault();
            button.focus();
          }
        }}
        title={
          props.hidden && props.parentArchived
            ? t('crmExtra.restoreCompanyFirst')
            : confirmTitle()
        }
        confirmLabel={
          props.hidden && props.parentArchived
            ? t('crmExtra.openCompany')
            : label()
        }
        pending={pending()}
        onConfirm={() => {
          if (!props.canManage || pending()) return;
          if (props.hidden && props.parentArchived) {
            setConfirming(false);
            props.onOpenParent?.();
          } else submit();
        }}
        body={
          <>
            <Show
              when={props.hidden}
              fallback={
                <>
                  {t('crmExtra.archiveBody', { name: props.name })}
                  <Show when={props.kind === 'company'}>
                    {' '}
                    {t('crmExtra.archiveBodyPeople')}
                  </Show>
                </>
              }
            >
              <Show
                when={props.parentArchived}
                fallback={
                  <>
                    {t('crmExtra.restoreBody', { name: props.name })}
                    <Show when={props.kind === 'company'}>
                      {' '}
                      {t('crmExtra.restoreBodyPeople')}
                    </Show>
                  </>
                }
              >
                {t('crmExtra.archivedPersonParent')}
              </Show>
            </Show>
            <Show when={failed()}>
              <p role="alert" class="mt-3 text-failure">
                {t('crmExtra.changeRetryOrCancel')}
              </p>
            </Show>
          </>
        }
      />
    </>
  );
}
