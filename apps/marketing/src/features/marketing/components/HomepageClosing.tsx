import { useLocation } from '@solidjs/router';
import { Show } from 'solid-js';
import { FEATURE_PAGES } from '../core/navigation';
import { FeaturePageCta } from './FeaturePage';
import { forwardGuideHash } from '../primitives/forwardGuideHash';
import './workspace-story.css';

/** Static signup ending for product and marketing pages. */
export function HomepageClosing() {
  const location = useLocation();
  const feature = () =>
    FEATURE_PAGES.find(
      (page) => page.href === location.pathname.replace(/\/$/, '')
    );
  forwardGuideHash(() => feature()?.guide);
  return (
    <div class="homepage-feature-end workspace-demo">
      <Show when={feature()}>
        {(page) => (
          <p class="homepage-feature-guide">
            <a href={page().guide}>Setup and reference in the documentation</a>
          </p>
        )}
      </Show>
      <hr class="homepage-closing-rule" />
      <div class="homepage-closing-signup">
        <FeaturePageCta name="page_bottom_signup" label="Sign Up" />
      </div>
    </div>
  );
}
