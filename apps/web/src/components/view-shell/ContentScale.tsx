import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import TextSizeIcon from '@icon/system/regular/text-aa.svg';
import { type ParentProps, Show } from 'solid-js';
import { SingleSelectDropdown } from './ListDropdowns';
import {
  CONTENT_SCALES,
  type ContentScale as ContentScaleValue,
  DEFAULT_CONTENT_SCALE,
  useContentScale,
} from './primitives/content-scale';
import './content-scale.css';

/**
 * Draws a view's rows, cards or timeline at the size chosen on this device.
 * It has no box of its own, so it can wrap any part of a layout. Keep headers,
 * filters and the sidebar outside it: they keep their size.
 */
export function ContentScale(props: ParentProps) {
  const { scale } = useContentScale();
  return (
    <div
      class="contents"
      classList={{ 'content-scale': scale() !== 100 }}
      style={{ '--content-scale': scale() / 100 }}
    >
      {props.children}
    </div>
  );
}

/** The header control that sets the size. Touch has no choice to offer. */
export function ContentScaleDropdown(props: { grouped?: boolean }) {
  const { scale, setScale } = useContentScale();
  const percent = (value: ContentScaleValue) =>
    t('tasksProjects.contentScaleValue', { value });
  return (
    <Show when={!isTouchDevice()}>
      <SingleSelectDropdown
        grouped={props.grouped}
        size="icon-md"
        label={t('tasksProjects.contentScale')}
        valueLabel={percent(scale())}
        icon={<TextSizeIcon class="size-4" />}
        value={String(scale())}
        options={CONTENT_SCALES.map((value) => ({
          id: String(value),
          label:
            value === DEFAULT_CONTENT_SCALE
              ? t('tasksProjects.contentScaleDefault', { value })
              : percent(value),
        }))}
        onChange={(id) => {
          const next = CONTENT_SCALES.find((value) => String(value) === id);
          if (next) setScale(next);
        }}
      />
    </Show>
  );
}
