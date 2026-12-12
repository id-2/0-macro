import type { JSX } from 'solid-js';
import { StoryStage } from '../components/story-stage';
import type { StoryStep } from '../core/steps';
import type { Welcome } from '../core/team';
import { createWorkspaceAccent } from '../primitives/workspace-accent';

/** The opening slides with the persisted workspace accent. */
export function StoryStageView(props: {
  step: StoryStep;
  onNext: (features?: string[]) => void;
  onWorkspaceContinue: (color: string) => void;
  /** How the first slide greets the viewer. */
  welcome?: Welcome;
  children?: JSX.Element;
}) {
  const workspaceAccent = createWorkspaceAccent();
  return (
    <StoryStage
      step={props.step}
      accent={workspaceAccent.accent()}
      onSelectAccent={workspaceAccent.select}
      onWorkspaceContinue={props.onWorkspaceContinue}
      welcome={props.welcome}
    >
      {props.children}
    </StoryStage>
  );
}
