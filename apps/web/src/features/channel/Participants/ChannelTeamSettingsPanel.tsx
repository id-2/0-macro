import { t } from '@app/lib/i18n';
import { Card, ToggleSwitch } from '@ui';
import { Show } from 'solid-js';

export function ChannelTeamSettingsPanel(props: {
  isTeamChannel: boolean;
  autoJoinTeam: boolean;
  canConvertToTeam: boolean;
  conversionUnavailableReason?: string;
  disabled: boolean;
  onConvertToTeam: () => void;
  onAutoJoinTeamChange: (enabled: boolean) => void;
}) {
  return (
    <section>
      <Card>
        <Card.Header>
          <Card.Title>{t('channelView.teamAccess')}</Card.Title>
        </Card.Header>
        <Card.Body>
          <div class="flex flex-col gap-4">
            <div>
              <ToggleSwitch
                checked={props.isTeamChannel}
                disabled={
                  props.disabled ||
                  props.isTeamChannel ||
                  !props.canConvertToTeam
                }
                onChange={(checked) => checked && props.onConvertToTeam()}
                label={t('channelView.teamChannel')}
              />
              <Card.Description>
                {props.isTeamChannel
                  ? t('channelView.belongsToTeam')
                  : (props.conversionUnavailableReason ??
                    t('channelView.convertToTeam'))}
              </Card.Description>
            </div>
            <Show when={props.isTeamChannel}>
              <div>
                <ToggleSwitch
                  checked={props.autoJoinTeam}
                  disabled={props.disabled}
                  onChange={props.onAutoJoinTeamChange}
                  label={t('channelView.teamAutoJoin')}
                />
                <Card.Description>
                  {t('channelView.teamAutoJoinHint')}
                </Card.Description>
              </div>
            </Show>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}
