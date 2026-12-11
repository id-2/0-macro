import { isAllowedHandle } from '@core/constant/mailbox-handle';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import InfoIcon from '@icon/system/regular/info.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import { Popover } from '@kobalte/core/popover';
import {
  formatTeamProfileUrl,
  normalizeTeamHandleInput,
  setPendingTeamCreationOptions,
  TEAM_STORAGE_CONTRIBUTION_OPTIONS,
  type TeamVisibility,
} from '@queries/team/teams';
import { Button, ToggleSwitch } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import {
  ContinueButton,
  SecondaryButton,
  SkipButton,
} from '../components/controls';
import {
  InvitesPanel,
  OnTeamPanel,
  TeamLoadError,
  TeamStatus,
} from '../components/team-panels';
import {
  InviteEmailList,
  TeamSetup,
  TeamSetupFields,
} from '../components/team-setup';
import { useOnboardingContext } from '../context/onboarding-context';
import {
  createReferralForm,
  createTeamForm,
  createTeamInviteLinkCopy,
  createTeamStep,
  type TeamFormSeed,
  teamFormSeed,
} from '../primitives/team-step';

/** Set up your team: already a member → confirmation with the team's invite
 * link, pending invites → join, a work domain → create (with a domain-derived
 * name and same-domain teammates pre-added to the invite list), and a
 * personal address → refer friends instead of creating a team. */
export function TeamStep(props: {
  finishing: boolean;
  onContinue: () => void;
  onSkip: () => void;
}) {
  const context = useOnboardingContext();
  const record = context.createOnboardingRecord();
  const ownEmail = () => {
    const viewer = context.viewer();
    return viewer.t === 'signed-in' ? viewer.viewer.email : undefined;
  };
  const directory = context.createTeamDirectory({
    domain: () => {
      const current = record();
      return current.t === 'ready'
        ? current.value.suggestedTeamDomain
        : undefined;
    },
    ownEmail,
  });
  const team = createTeamStep(context, directory);
  // Wait for bounded suggestions and the domain so the form mounts once,
  // fully formed. Keep the first settled seed so background refreshes cannot
  // replace the form, reset edits, or steal focus from an input.
  const seed = createMemo<TeamFormSeed | undefined>(
    (previous) =>
      previous ??
      teamFormSeed({
        record: record(),
        contacts: directory.contacts(),
        ownEmail: ownEmail(),
      })
  );

  const inviteLink = createTeamInviteLinkCopy(context);
  // How many teammates this step just emailed, so the confirmation can ask
  // the creator to give them a heads-up.
  const [invited, setInvited] = createSignal(0);
  // A personal address has no team to create; it refers friends instead.
  const referring = () => {
    const ready = seed();
    return team.state().t === 'create' && ready !== undefined && ready.personal;
  };

  return (
    <TeamSetup
      title={referring() ? 'Пригласите друзей.' : undefined}
      subtitle={
        referring()
          ? 'Получите AI-кредиты на $10 за каждого, кто зарегистрируется.'
          : undefined
      }
    >
      <Switch>
        <Match when={team.state().t === 'error'}>
          <TeamLoadError onRetry={team.retry} />
        </Match>
        <Match when={team.state().t === 'loading'}>
          <TeamStatus message="Загружаем вашу команду" />
        </Match>
        <Match when={onTeam(team.state())} keyed>
          {(name) => (
            <OnTeamPanel
              name={name}
              finishing={props.finishing}
              invited={invited()}
              copyingLink={inviteLink.copying()}
              copiedLink={inviteLink.copied()}
              onCopyLink={() => fireAndForget(inviteLink.copy(), 'onboarding')}
              onContinue={props.onContinue}
            />
          )}
        </Match>
        <Match when={pendingInvites(team.state())}>
          {(invites) => (
            <InvitesPanel
              invites={invites()}
              joining={team.joining() || props.finishing}
              onJoin={(id) => fireAndForget(team.join(id), 'onboarding')}
              onSkip={props.onSkip}
            />
          )}
        </Match>
        <Match when={team.state().t === 'create'}>
          <Show
            when={seed()}
            fallback={<TeamStatus message="Ищем ваших коллег…" />}
          >
            {(ready) => (
              <Show
                when={!ready().personal}
                fallback={
                  <ReferralForm
                    finishing={props.finishing}
                    ownEmail={ownEmail()}
                    onContinue={props.onContinue}
                    onSkip={props.onSkip}
                  />
                }
              >
                <TeamForm
                  finishing={props.finishing}
                  seed={ready()}
                  ownEmail={ownEmail()}
                  onInvited={setInvited}
                />
              </Show>
            )}
          </Show>
        </Match>
      </Switch>
    </TeamSetup>
  );
}

const onTeam = (
  state: ReturnType<ReturnType<typeof createTeamStep>['state']>
) => (state.t === 'on-team' ? state.name : undefined);

const pendingInvites = (
  state: ReturnType<ReturnType<typeof createTeamStep>['state']>
) => (state.t === 'invites' ? state.invites : undefined);

/** A full-width team option switch marked recommended, with an info button
 * between its label and control. The switch root lays its parts into the row
 * (`contents`) so the info button sits outside the label: pressing it never
 * toggles the switch or joins its accessible name. */
function RecommendedSwitch(props: {
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  info: string;
  infoLabel: string;
  children: JSX.Element;
}) {
  return (
    <div class="flex w-full items-center gap-1.5">
      <ToggleSwitch
        size="md"
        class="contents"
        labelClass="order-1 data-disabled:opacity-50"
        controlClass="order-3 ml-auto shrink-0 data-disabled:opacity-50"
        checked={props.checked}
        disabled={props.disabled}
        onChange={props.onChange}
        label={
          <span class="text-xs text-ink sm:text-sm">
            {props.children}
            <span class="ml-1 whitespace-nowrap rounded bg-ink/5 px-1 py-0.5 align-middle text-[9px] text-ink-muted opacity-60 sm:ml-2 sm:px-1.5 sm:text-[10px]">
              рекомендуется
            </span>
          </span>
        }
      />
      <div class="order-2 flex">
        <InfoHint label={props.infoLabel}>{props.info}</InfoHint>
      </div>
    </div>
  );
}

/** An (i) button explaining a setting: a tooltip on hover or focus, and on
 * touch, where tooltips are off, a popover on tap. */
function InfoHint(props: { label: string; children: string }) {
  const [trigger, setTrigger] = createSignal<HTMLButtonElement>();
  return (
    <Show
      when={isTouchDevice()}
      fallback={
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          aria-label={props.label}
          aria-description={props.children}
          class="text-ink-muted"
          tooltip={{
            content: (
              <span class="block max-w-64 text-left leading-relaxed">
                {props.children}
              </span>
            ),
            placement: 'top',
          }}
        >
          <InfoIcon class="size-3.5" aria-hidden="true" />
        </Button>
      }
    >
      <Popover placement="top" gutter={8} modal={false}>
        <Popover.Trigger
          as={Button}
          ref={setTrigger}
          type="button"
          variant="ghost"
          size="icon-xs"
          aria-label={props.label}
          class="text-ink-muted"
        >
          <InfoIcon class="size-3.5" aria-hidden="true" />
        </Popover.Trigger>
        <Popover.Portal
          mount={trigger()?.closest<HTMLElement>('.portal-scope') ?? undefined}
        >
          <Popover.Content class="menu-surface z-action-menu w-72 max-w-[min(18rem,var(--kb-popper-content-available-width),calc(100vw-2rem))] p-3 text-xs leading-relaxed whitespace-normal break-words outline-none">
            <Popover.Title class="sr-only">{props.label}</Popover.Title>
            <Popover.Description>{props.children}</Popover.Description>
          </Popover.Content>
        </Popover.Portal>
      </Popover>
    </Show>
  );
}

/** Creating the team switches the step to the on-team confirmation, where
 * the creator can copy the team's invite link before continuing. */
function TeamForm(props: {
  finishing: boolean;
  seed: TeamFormSeed;
  ownEmail: string | undefined;
  onInvited: (count: number) => void;
}) {
  const context = useOnboardingContext();
  const form = createTeamForm(context, props.seed, {
    ownEmail: props.ownEmail,
    onCreated: (sent) => props.onInvited(sent.length),
  });
  const [handleInput, setHandleInput] = createSignal('');
  const [visibility, setVisibility] = createSignal<TeamVisibility>('private');
  const [storageContributionCapBytes, setStorageContributionCapBytes] =
    createSignal<number>(0);

  const normalizedHandle = () => normalizeTeamHandleInput(handleInput());
  const handleInvalid = () =>
    normalizedHandle().length > 0 && !isAllowedHandle(normalizedHandle());
  const corporateDomain = () =>
    form.domain && form.domain.toLowerCase() !== 'rox.one'
      ? form.domain
      : undefined;

  const handleCreate = () => {
    setPendingTeamCreationOptions({
      handle: normalizedHandle() || undefined,
      visibility: visibility(),
      storageContributionCapBytes: storageContributionCapBytes(),
    });
    fireAndForget(form.create(), 'onboarding');
  };

  return (
    <div class="flex flex-col gap-3">
      <TeamSetupFields
        id="team"
        name={form.name()}
        emails={form.slots()}
        disabled={form.pending() || props.finishing}
        hint="Пригласите коллег сейчас — по $10 AI-кредитов каждому"
        onNameChange={form.setName}
        onEmailChange={form.setSlot}
        onRemoveEmail={form.removeSlot}
        onAddEmail={form.addSlot}
      >
        <div class="flex w-full flex-col gap-4 border-t border-edge-muted pt-6">
          <label class="flex flex-col gap-2 text-sm text-ink-muted">
            Публичный @handle команды
            <div class="flex items-center gap-1.5">
              <span class="text-sm text-ink-muted">@</span>
              <input
                id="team-handle"
                type="text"
                value={handleInput()}
                disabled={form.pending() || props.finishing}
                placeholder="acme"
                aria-invalid={handleInvalid()}
                onInput={(e) => setHandleInput(e.currentTarget.value)}
                class="obf-input flex-1 min-w-0 rounded-lg border border-edge bg-surface px-3 py-2 text-sm text-ink outline-none focus:border-ink"
              />
            </div>
            <Show when={normalizedHandle() && !handleInvalid()}>
              <span class="font-mono text-xs text-ink-muted">
                {formatTeamProfileUrl(normalizedHandle())}
              </span>
            </Show>
            <Show when={handleInvalid()}>
              <span class="text-xs text-failure-ink">
                Используйте 3–32 символа (a–z, 0–9, ., _, -) без системных имён
              </span>
            </Show>
          </label>

          <div class="flex flex-col gap-2">
            <span class="text-sm text-ink-muted">Приватность команды</span>
            <div class="grid grid-cols-2 gap-2">
              <Button
                type="button"
                size="sm"
                variant={visibility() === 'private' ? 'primary' : 'secondary'}
                disabled={form.pending() || props.finishing}
                onClick={() => setVisibility('private')}
              >
                Закрытая (по умолчанию)
              </Button>
              <Button
                type="button"
                size="sm"
                variant={visibility() === 'public' ? 'primary' : 'secondary'}
                disabled={form.pending() || props.finishing}
                onClick={() => setVisibility('public')}
              >
                Публичная
              </Button>
            </div>
          </div>

          <label class="flex flex-col gap-2 text-sm text-ink-muted">
            Вклад в общий диск команды
            <select
              id="team-storage-contribution"
              disabled={form.pending() || props.finishing}
              value={String(storageContributionCapBytes())}
              onChange={(e) =>
                setStorageContributionCapBytes(Number(e.currentTarget.value))
              }
              class="rounded-lg border border-edge bg-surface px-3 py-2 text-sm text-ink outline-none focus:border-ink"
            >
              <For each={TEAM_STORAGE_CONTRIBUTION_OPTIONS}>
                {(option) => (
                  <option value={String(option.bytes)}>{option.label}</option>
                )}
              </For>
            </select>
          </label>
        </div>

        <Show when={corporateDomain()}>
          {(domain) => (
            <div class="flex w-full flex-col gap-4 border-t border-edge-muted pt-6">
              <RecommendedSwitch
                checked={form.allowDomainJoin()}
                onChange={form.setAllowDomainJoin}
                infoLabel="О присоединении по домену"
                info={`Все, кто зарегистрируется с почтой @${domain()}, автоматически присоединятся к этой команде. Это можно отключить позже в настройках.`}
              >
                Разрешить присоединение с почтой @{domain()}
              </RecommendedSwitch>
              {/* The notice invites colleagues to join by domain, so it
                  reads as off and can't be turned on without domain join. */}
              <RecommendedSwitch
                checked={form.notifyDomain()}
                disabled={!form.allowDomainJoin()}
                onChange={form.setNotifyDomain}
                infoLabel="О письме для команды"
                info={`Мы напишем вашим контактам @${domain()}, которых ещё нет в Rox, чтобы сообщить о команде. Требуется присоединение по домену.`}
              >
                Сообщить команде по почте
              </RecommendedSwitch>
            </div>
          )}
        </Show>
      </TeamSetupFields>
      <ContinueButton
        label={
          props.finishing
            ? 'Открываем ваше рабочее пространство…'
            : form.pending()
              ? 'Создаём рабочее пространство…'
              : form.invites().length > 0
                ? `Создать команду и пригласить ${form.invites().length}`
                : 'Создать команду'
        }
        disabled={!form.canCreate() || handleInvalid() || props.finishing}
        onClick={handleCreate}
      />
    </div>
  );
}

function ReferralForm(props: {
  finishing: boolean;
  ownEmail: string | undefined;
  onContinue: () => void;
  onSkip: () => void;
}) {
  const context = useOnboardingContext();
  const form = createReferralForm(context, {
    ownEmail: props.ownEmail,
    onSent: props.onContinue,
  });
  const count = () => form.invites().length;
  return (
    <div class="flex flex-col gap-3">
      <fieldset
        disabled={form.sending() || props.finishing}
        class="flex min-w-0 flex-col gap-6 text-left"
      >
        <InviteEmailList
          id="referral"
          emails={form.slots()}
          person="Друг"
          placeholder="friend@example.com"
          onEmailChange={form.setSlot}
          onRemoveEmail={form.removeSlot}
          onAddEmail={form.addSlot}
        />
      </fieldset>
      <ContinueButton
        label={
          props.finishing
            ? 'Открываем ваше рабочее пространство…'
            : form.sending()
              ? 'Отправляем приглашения…'
              : count() === 0
                ? 'Отправить приглашения'
                : `Отправить приглашения: ${count()}`
        }
        disabled={count() === 0 || form.sending() || props.finishing}
        onClick={() => fireAndForget(form.send(), 'onboarding')}
        secondary={
          <SecondaryButton
            label="Скопировать реферальную ссылку"
            icon={<LinkIcon class="size-5 shrink-0" aria-hidden="true" />}
            copied={form.copied()}
            disabled={form.copying() || props.finishing}
            onClick={() => fireAndForget(form.copyLink(), 'onboarding')}
          />
        }
      />
      <SkipButton
        disabled={form.sending() || props.finishing}
        onClick={props.onSkip}
      />
    </div>
  );
}
