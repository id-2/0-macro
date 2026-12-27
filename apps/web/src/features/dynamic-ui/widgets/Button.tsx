import { Button as UiButton } from '@ui';
import { useChoiceAnswer } from '../choice-answer';
import { useViewState } from '../state';
import type { ButtonTone, WidgetOf } from '../view';
import { isSafeHttpsUrl } from './helpers';

export type ButtonWidgetProps = Omit<WidgetOf<'button'>, 'type'>;

function mapVariant(variant?: ButtonTone) {
  switch (variant) {
    case 'primary':
      return 'primary' as const;
    case 'outline':
      return 'outline' as const;
    case 'ghost':
      return 'ghost' as const;
    case 'danger':
      return 'danger' as const;
    default:
      return 'secondary' as const;
  }
}

export function ButtonWidget(props: ButtonWidgetProps) {
  const viewState = useViewState();
  const choiceAnswer = useChoiceAnswer();

  const isDisabled = () => {
    const action = props.action;
    if (!action) return false;
    if (action.kind === 'submitChoice') {
      return (
        !choiceAnswer ||
        choiceAnswer.state() === 'sending' ||
        choiceAnswer.state() === 'sent'
      );
    }
    if (action.kind === 'openUrl') {
      return !isSafeHttpsUrl(action.url);
    }
    return false;
  };

  const handleClick = () => {
    const action = props.action;
    if (!action) return;
    switch (action.kind) {
      case 'setState':
        viewState?.set(action.key, action.value);
        return;
      case 'resetState':
        viewState?.reset();
        return;
      case 'submitChoice':
        choiceAnswer?.send({
          choiceId: action.choiceId,
          values: action.values,
        });
        return;
      case 'openUrl':
        if (isSafeHttpsUrl(action.url) && typeof window !== 'undefined') {
          window.open(action.url, '_blank', 'noopener,noreferrer');
        }
        return;
    }
  };

  return (
    <span class="inline-flex w-fit" data-testid="dynamic-ui-button">
      <UiButton
        size="sm"
        variant={mapVariant(props.variant)}
        disabled={isDisabled()}
        onClick={handleClick}
      >
        {props.label}
      </UiButton>
    </span>
  );
}
