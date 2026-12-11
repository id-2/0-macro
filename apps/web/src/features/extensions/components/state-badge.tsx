import { Badge, type BadgeVariant } from '@ui';
import { Show } from 'solid-js';
import type { CardState } from '../core/card-state';
import { stateLabel } from './labels';

const VARIANTS: Record<CardState, BadgeVariant> = {
  revoked: 'outline',
  'no-access': 'outline',
  unsupported: 'outline',
  'not-installed': 'ghost',
  faulty: 'outline',
  'restart-pending': 'secondary',
  'needs-connection': 'secondary',
  'update-available': 'accent',
  'installed-off': 'secondary',
  active: 'success',
};

/** The state in words; colour only adds to the text (S3). `not-installed` has no badge. */
export function StateBadge(props: { state: CardState }) {
  return (
    <Show when={props.state !== 'not-installed'}>
      <Badge size="xs" variant={VARIANTS[props.state]} data-state={props.state}>
        {stateLabel(props.state)}
      </Badge>
    </Show>
  );
}
