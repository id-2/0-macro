import { interfaceLanguage } from '@app/lib/i18n';
import PlayIcon from '@icon/system/regular/play.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import type { ViewTourVideo as Video } from '../core/view-tour';

/** Load the third-party player only after an explicit play action. */
export function ViewTourVideo(props: { video: Video }) {
  const [playing, setPlaying] = createSignal(false);
  return (
    <div class="mt-4 border-t border-edge-muted pt-3">
      <Show
        when={playing()}
        fallback={
          <button
            type="button"
            onClick={() => setPlaying(true)}
            class="flex w-full items-center gap-3 rounded-lg p-2 text-left hover:bg-hover"
            aria-label={
              interfaceLanguage() === 'en'
                ? `Watch ${props.video.title}`
                : `Смотреть: ${props.video.title}`
            }
          >
            <PlayIcon class="size-4 shrink-0" />
            <span class="min-w-0 flex-1">
              <span class="block text-xs text-ink">{props.video.title}</span>
              <span class="mt-0.5 block text-xs text-ink-muted">
                {interfaceLanguage() === 'en'
                  ? 'Watch video'
                  : 'Смотреть видео'}{' '}
                · {props.video.duration}
              </span>
            </span>
          </button>
        }
      >
        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="min-w-0 truncate text-xs text-ink">
            {props.video.title}
          </span>
          <Button
            aria-label={
              interfaceLanguage() === 'en' ? 'Close video' : 'Закрыть видео'
            }
            tooltip={
              interfaceLanguage() === 'en' ? 'Close video' : 'Закрыть видео'
            }
            variant="ghost"
            size="icon-sm"
            onClick={() => setPlaying(false)}
          >
            <XIcon class="size-3.5 touch:size-6 shrink-0 pointer-events-none" />
          </Button>
        </div>
        <iframe
          class="aspect-video w-full rounded-lg border-0 bg-surface"
          src={`https://www.youtube-nocookie.com/embed/${props.video.youtubeId}?autoplay=1&rel=0`}
          title={props.video.title}
          allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
          allowfullscreen
          referrerpolicy="strict-origin-when-cross-origin"
        />
      </Show>
    </div>
  );
}
