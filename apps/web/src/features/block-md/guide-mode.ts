import { usePreference } from '@app/lib/preferences/use-preference';
import { isMobile } from '@core/mobile/isMobile';
import { useMarkdownDocument } from './context/markdown-document-context';

/**
 * Whether markdown documents open in the guide layout: contents on the left,
 * the standard reading column in the centre and margin notes on the right.
 * Like wide mode it is the reader's own preference, shared by every document
 * and every split, and it changes nothing for collaborators.
 */
export const [markdownGuideMode, setMarkdownGuideMode] = usePreference(
  'macro:pref:markdown:guide-mode',
  { default: false }
);

/**
 * Whether the current document is laid out as a guide. Tasks, snippets and
 * skills keep their own layout, and phones keep the single column.
 */
export function useGuideLayout() {
  const { kind } = useMarkdownDocument();
  return () => markdownGuideMode() && kind() === 'document' && !isMobile();
}
