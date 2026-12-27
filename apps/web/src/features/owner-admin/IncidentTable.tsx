import { For, Show } from 'solid-js';
import { OwnerEmpty, OwnerUnknown, useOwnerAdmin } from './OwnerAdmin';
import { formatCount, OwnerSource, OwnerTime } from './present';
import {
  codeLabel,
  type Incidents,
  reasonLabel,
  scenarioLabel,
} from './service-map';

/** Errors people ran into: where, what, whose and when. */
export function IncidentTable(props: { incidents: Incidents }) {
  const owner = useOwnerAdmin();
  return (
    <Show
      when={!props.incidents.unknown}
      fallback={
        <p class="owner-note">
          <OwnerUnknown label="Нет данных." />{' '}
          {reasonLabel(props.incidents.unknown)}
        </p>
      }
    >
      <Show
        when={props.incidents.items.length > 0}
        fallback={<OwnerEmpty label="Записанных ошибок за период нет" />}
      >
        <div class="owner-table-scroll">
          <table class="owner-table">
            <thead>
              <tr>
                <th>Где</th>
                <th>Что случилось</th>
                <th>У кого</th>
                <th>Команда</th>
                <th class="owner-num">Раз</th>
                <th>Последний раз</th>
              </tr>
            </thead>
            <tbody>
              <For each={props.incidents.items}>
                {(item) => (
                  <tr>
                    <td>{scenarioLabel(item.place)}</td>
                    <td>
                      {codeLabel(item.code)}
                      <OwnerSource value={item.code} />
                    </td>
                    <td>
                      <Show
                        when={item.username}
                        fallback={
                          <OwnerUnknown
                            label={
                              item.account_id
                                ? 'аккаунт без username'
                                : 'не записан'
                            }
                            note="Источник не связал ошибку с именем"
                          />
                        }
                      >
                        {(name) => <>@{name()}</>}
                      </Show>
                      <Show when={item.account_id}>
                        {(id) => (
                          <>
                            {' '}
                            <button
                              type="button"
                              class="owner-chip"
                              onClick={() => owner.openPerson(id())}
                            >
                              Открыть
                            </button>
                          </>
                        )}
                      </Show>
                      <OwnerSource value={item.account_id} />
                    </td>
                    <td>
                      <Show
                        when={item.team_name}
                        fallback={
                          <OwnerUnknown
                            label="не записана"
                            note="Источник не хранит команду для этой ошибки"
                          />
                        }
                      >
                        {(name) => <>{name()}</>}
                      </Show>
                      <OwnerSource value={item.team_id} />
                    </td>
                    <td class="owner-num">{formatCount(item.errors)}</td>
                    <td>
                      <OwnerTime value={item.last_at} />
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
      <Show when={props.incidents.truncated}>
        <p class="owner-note">
          Показаны только последние группы ошибок. Выберите период короче, чтобы
          увидеть остальные.
        </p>
      </Show>
      <Show when={props.incidents.covered_places.length > 0}>
        <details class="owner-note">
          <summary>Где ошибки записываются</summary>
          <p>
            {props.incidents.covered_places.map(scenarioLabel).join(', ')}. В
            остальных местах ошибки в базу не попадают, поэтому их отсутствие
            здесь ничего не доказывает.
          </p>
        </details>
      </Show>
    </Show>
  );
}
