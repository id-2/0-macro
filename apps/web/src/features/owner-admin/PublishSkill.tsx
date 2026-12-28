import {
  useSkillDetailQuery,
  useSkillsListQuery,
} from '@app/features/skills/queries/use-skills';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import type { OwnerReason } from './client';
import { DefaultsCommand } from './DefaultsCommand';
import type { DefaultsDraft } from './defaults-model';
import { OwnerLoading } from './OwnerAdmin';

type PublishSkillProps = {
  /** The revision of the shared skills the change is made on. */
  revision: number;
  reason: OwnerReason;
  onApplied: () => void;
};

function PublishSkillForm(props: PublishSkillProps) {
  const [skillId, setSkillId] = createSignal('');
  const list = useSkillsListQuery();
  const detail = useSkillDetailQuery(() => skillId() || undefined);
  const own = () =>
    list.isSuccess
      ? list.data.items.filter((skill) => skill.scopeKind === 'personal')
      : [];
  const draft = (): DefaultsDraft => {
    if (!skillId()) return { ok: false, error: 'Выберите навык.' };
    if (detail.isError)
      return { ok: false, error: 'Не удалось прочитать текст навыка.' };
    if (!detail.isSuccess) return { ok: false, error: 'Читаю текст навыка…' };
    const { slug, title, description, tags, latestMarkdownBody } = detail.data;
    return {
      ok: true,
      input: {
        action: 'publish_skill',
        expected_revision: props.revision,
        slug,
        title,
        description,
        tags,
        markdown_body: latestMarkdownBody,
      },
    };
  };
  return (
    <Switch>
      <Match when={list.isPending}>
        <OwnerLoading label="Загружаю ваши навыки…" />
      </Match>
      <Match when={list.isError}>
        <p class="owner-status owner-status-error" role="alert">
          Не удалось загрузить ваши навыки. Закройте форму и откройте снова.
        </p>
      </Match>
      <Match when={own().length === 0}>
        <p class="owner-note">
          У вас нет личных навыков. Создайте навык в разделе «Навыки», затем
          добавьте его здесь.
        </p>
      </Match>
      <Match when={own().length > 0}>
        <div class="owner-form">
          <label>
            Ваш личный навык
            <select
              value={skillId()}
              onChange={(event) => setSkillId(event.currentTarget.value)}
            >
              <option value="">Выберите</option>
              <For each={own()}>
                {(skill) => <option value={skill.id}>{skill.title}</option>}
              </For>
            </select>
          </label>
        </div>
        <DefaultsCommand
          draft={draft()}
          reason={props.reason}
          consequences="Копию навыка получат все, и она будет включена. Его текст прочтёт каждый, поэтому уберите личное и секретное. Имя для вызова начнётся с shared-. Дальнейшие правки вашего навыка в копию не попадут: добавьте его снова, и выйдет новая версия."
          onApplied={props.onApplied}
        />
      </Match>
    </Switch>
  );
}

/** Gives everyone a copy of one of the owner's own skills. */
export function PublishSkill(props: PublishSkillProps) {
  const [open, setOpen] = createSignal(false);
  return (
    <div class="owner-scenario">
      <div class="owner-row-actions owner-actions-inline">
        <button
          type="button"
          class="owner-btn"
          aria-expanded={open()}
          onClick={() => setOpen((shown) => !shown)}
        >
          Добавить навык для всех
        </button>
      </div>
      <Show when={open()}>
        <PublishSkillForm {...props} />
      </Show>
    </div>
  );
}
