import {
  type SkillsInitialParams,
  SkillsWorkspace,
} from './shared/skills-workspace';

export function SkillsView(props: { initial?: SkillsInitialParams }) {
  return <SkillsWorkspace initial={props.initial} />;
}
