import { CONNECTION_GATEWAY_HTTP_HOST } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import type { TeamPresence } from './generated/schemas/teamPresence';

/** Who on the caller's team is online, and when the others were last seen. */
export function getTeamPresence() {
  return fetchWithToken<TeamPresence>(
    `${CONNECTION_GATEWAY_HTTP_HOST}/team/presence`,
    { method: 'GET' }
  );
}
