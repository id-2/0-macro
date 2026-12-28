import IconGithub from '../../../assets/icons/icon-github.svg';
import {
  ANDROID_PLAY_STORE_URL,
  IOS_APP_STORE_URL,
} from '../core/desktopDownloads';
import './homepage-resources.css';

/** Homepage companion to the feature pages' section outline. */
export function HomepageResources() {
  return (
    <aside class="page-outline homepage-resources" aria-label="Resources">
      <p>Downloads</p>
      <nav aria-label="Downloads">
        <a href="/download">Download for Desktop</a>
        <a href={IOS_APP_STORE_URL} target="_blank" rel="noreferrer">
          Download for iOS
        </a>
        <a href={ANDROID_PLAY_STORE_URL} target="_blank" rel="noreferrer">
          Download for Android
        </a>
      </nav>
      <p>Links</p>
      <nav class="homepage-social-links" aria-label="Links">
        <a
          aria-label="GitHub"
          title="GitHub"
          href="https://github.com/rox-one/rox"
          target="_blank"
          rel="noreferrer"
        >
          <IconGithub aria-hidden="true" />
        </a>
      </nav>
    </aside>
  );
}
