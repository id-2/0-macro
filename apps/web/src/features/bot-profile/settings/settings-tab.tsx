import type { ProfileTabProps } from '../views/shared/tabs';
import { ApiKeySection } from './api-key-section';
import { ControlSection } from './control-section';
import { IdentityForm } from './identity-form';
import { InitiativeSection } from './initiative-section';
import { InstructionsForm } from './instructions-form';
import { PermissionsSection } from './permissions-section';
import { SkillsSection } from './skills-section';

/** Everything the owner sets about the bot. Its model isn't here: Rox chooses
 *  it and does not say which. */
export function SettingsTab(props: ProfileTabProps) {
  return (
    <>
      <InstructionsForm {...props} />
      <IdentityForm {...props} />
      <SkillsSection {...props} />
      <PermissionsSection {...props} />
      <InitiativeSection {...props} />
      <ApiKeySection {...props} />
      <ControlSection {...props} />
    </>
  );
}
