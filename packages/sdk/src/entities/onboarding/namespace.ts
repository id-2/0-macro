import type {
  AdvanceAgentOnboarding,
  ApplyAgentOnboardingWorkspaceRequest,
  RequestAgentOnboardingConnections,
  StartAgentOnboarding,
} from '../../../generated/cognition/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';

/**
 * Guide the user through setting up a Rox workspace with an external AI.
 *
 * @routing Use when the user asks to connect their AI or set up Rox with their existing work context. Do not start a setup run for unrelated requests.
 * @agent Read status first. Continue only with the user's approval and the active run's ID. Import only the data the user chose, never secrets. A web chat cannot read local files or an archive of the user's other conversations; point the user to the Rox export upload instead. Do not claim a connector is linked until `macro.onboarding.connections` reports it connected.
 */
export class OnboardingNamespace {
  constructor(private readonly client: RoxClient) {}

  /**
   * Read the user's setup status and the next available step. Does not open or
   * extend a run.
   *
   * @readonly
   */
  async status() {
    return unwrap(await this.client.cognition.getAgentOnboarding());
  }

  /**
   * Start or resume setup for the selected client. Use `cloud` if you cannot
   * read local files, and `local` only if the user can grant direct access.
   *
   * @write
   * @idempotent
   */
  async start(options: StartAgentOnboarding = {}) {
    return unwrap(
      await this.client.cognition.startAgentOnboarding({ body: options }),
    );
  }

  /**
   * Mark the expected step done, or skip it when the user asks. Confirm only
   * work you observed; do not mark connector consent complete for the user.
   *
   * @write
   * @idempotent
   */
  async advance(options: AdvanceAgentOnboarding) {
    return unwrap(
      await this.client.cognition.advanceAgentOnboarding({ body: options }),
    );
  }

  /**
   * Read actual connector status for the current user without connecting accounts.
   *
   * @readonly
   */
  async connections() {
    return unwrap(await this.client.cognition.getAgentOnboardingConnections());
  }

  /**
   * Record the user's requested providers and return the signed-in Rox setup
   * page. The user must open that page and complete browser consent themselves.
   * This does not return a provider consent URL or credentials.
   *
   * @write
   * @idempotent
   */
  async requestConnections(options: RequestAgentOnboardingConnections) {
    return unwrap(
      await this.client.cognition.requestAgentOnboardingConnections({
        body: options,
      }),
    );
  }

  /**
   * Create the overview and any selected starter records for this run. Use
   * stable keys across retries; never include sensitive material or invent data.
   *
   * @write
   * @idempotent
   */
  async applyWorkspace(options: ApplyAgentOnboardingWorkspaceRequest) {
    return unwrap(
      await this.client.cognition.applyAgentOnboardingWorkspace({
        body: options,
      }),
    );
  }
}
