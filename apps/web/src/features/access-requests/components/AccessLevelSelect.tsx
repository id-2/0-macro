import { OptionSelect } from '@ui';
import type { AccessLevel } from '../core/types';

const LEVEL_LABELS: Record<AccessLevel, string> = {
  view: 'View',
  comment: 'Comment',
  edit: 'Edit',
  owner: 'Owner',
};

export function AccessLevelSelect(props: {
  value: AccessLevel;
  levels: readonly AccessLevel[];
  disabled?: boolean;
  label: string;
  onChange(level: AccessLevel): void;
}) {
  return (
    <OptionSelect
      label={props.label}
      trigger="button"
      options={props.levels.map((level) => ({
        value: level,
        label: LEVEL_LABELS[level],
      }))}
      value={props.value}
      // The current level may not be one the item offers.
      placeholder={LEVEL_LABELS[props.value]}
      onChange={(level) => props.onChange(level)}
      disabled={props.disabled}
    />
  );
}
