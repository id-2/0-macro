import '../../browser/rich-text.css';
import {
  type Accessor,
  type Component,
  createContext,
  Show,
  useContext,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { textLayoutStyle } from '../../browser/rich-text';
import type { RichText } from '../../core/rich-text';
import type { ShapeViewProps } from '../shape-renderers';
export type TextContentView = Component<{ content: RichText }>;
/** Plain strings need no codec. Encoded content requires a host contentView. */
const PlainText: TextContentView = (props) => <>{props.content}</>;

/** Whether the text of the shape being rendered is large enough to read. */
export const TextVisibleContext = createContext<Accessor<boolean>>(() => true);

/** Lines in place of text too small to read: one element however long it is. */
function TextLines(props: { height: number }) {
  return (
    <div
      style={{
        height: `${props.height}px`,
        opacity: 0.2,
        background:
          'repeating-linear-gradient(transparent 0 .45em, currentColor .45em .9em, transparent .9em 1.35em)',
      }}
    />
  );
}

export function TextView(
  props: ShapeViewProps<'text'> & { contentView?: TextContentView }
) {
  const visible = useContext(TextVisibleContext);
  return (
    <div
      class="graphics-rich-text"
      data-graphics-text={props.item.id}
      style={{
        ...textLayoutStyle(props.item.geometry),
        color: props.item.appearance.stroke,
        opacity: props.item.appearance.opacity ?? 1,
        'pointer-events': 'none',
      }}
    >
      <Show
        when={visible()}
        fallback={<TextLines height={props.item.geometry.height} />}
      >
        <Dynamic
          component={props.contentView ?? PlainText}
          content={props.item.geometry.content}
        />
      </Show>
    </div>
  );
}
