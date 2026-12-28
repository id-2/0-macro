import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { getAllowedHttpUrl } from '@core/util/url';
import {
  type FeedCategory,
  useCreateFeedPost,
} from '@queries/rox-feed/rox-feed';
import { Button, OptionSelect, TextField } from '@ui';
import { Show } from 'solid-js';
import { useFeed } from '../context/feed-context';
import { feedCategoryLabel } from '../core/categories';

function CategorySelect(props: {
  categories: readonly FeedCategory[];
  value: string | undefined;
  onChange: (slug: string) => void;
}) {
  return (
    <OptionSelect
      label={t('feed.composerCategory')}
      placeholder={t('feed.composerCategory')}
      size="row"
      options={props.categories.map(({ slug }) => ({
        value: slug,
        label: feedCategoryLabel(slug, props.categories),
      }))}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

/** Write a community post. The text is kept until it has been published. */
export function PostComposer(props: { categories: readonly FeedCategory[] }) {
  const feed = useFeed();
  const create = useCreateFeedPost(feed.api);
  const draft = () => feed.session().place.postDraft;
  const link = () => draft().url.trim();
  const linkIsWrong = () => link() !== '' && !getAllowedHttpUrl(link());
  // Editors can retire the category a draft was started in.
  const category = () =>
    props.categories.find(({ slug }) => slug === draft().categorySlug) ??
    props.categories[0];
  const canPublish = () =>
    draft().title.trim() !== '' && !linkIsWrong() && category() !== undefined;

  const publish = async () => {
    const session = feed.session();
    const { title, summary } = draft();
    const chosen = category();
    if (!canPublish() || !chosen || create.isPending) return;
    // The server signs the post with the person's own profile name.
    await create.mutateAsync({
      sourceType: 'user',
      sourceName: '',
      authorName: '',
      categoryGroup: chosen.group,
      categorySlug: chosen.slug,
      title: title.trim(),
      summary: summary.trim(),
      url: link() || undefined,
    });
    session.clearPostDraft();
    session.setComposerOpen(false);
    if (session.settings.tab === 'rox') session.setTab('community');
    toast.success(t('feed.composerPublished'));
  };

  return (
    <form
      aria-label={t('feed.composerTitle')}
      class="mb-3 flex flex-col gap-2 rounded-xl border border-edge-muted/70 bg-surface p-3"
      onSubmit={(event) => {
        event.preventDefault();
        fireAndForget(publish(), 'feed.publish');
      }}
    >
      <TextField
        value={draft().title}
        onChange={(title) => feed.session().setPostDraft({ title })}
        disabled={create.isPending}
      >
        <TextField.Input
          aria-label={t('feed.composerHeadline')}
          size="sm"
          maxLength={300}
          placeholder={t('feed.composerHeadline')}
        />
      </TextField>
      <TextField
        value={draft().summary}
        onChange={(summary) => feed.session().setPostDraft({ summary })}
        disabled={create.isPending}
      >
        <TextField.TextArea
          aria-label={t('feed.composerText')}
          autoResize
          rows={3}
          maxLength={5000}
          class="text-[13px]"
          placeholder={t('feed.composerText')}
        />
      </TextField>
      <div class="grid grid-cols-1 gap-2 @md:grid-cols-2">
        <TextField
          value={draft().url}
          onChange={(url) => feed.session().setPostDraft({ url })}
          validationState={linkIsWrong() ? 'invalid' : 'valid'}
          disabled={create.isPending}
        >
          <TextField.Input
            aria-label={t('feed.composerLink')}
            size="sm"
            inputMode="url"
            placeholder={t('feed.composerLink')}
          />
          <Show when={linkIsWrong()}>
            <TextField.ErrorMessage class="text-xs text-failure">
              {t('feed.composerLinkWrong')}
            </TextField.ErrorMessage>
          </Show>
        </TextField>
        <CategorySelect
          categories={props.categories}
          value={category()?.slug}
          onChange={(categorySlug) =>
            feed.session().setPostDraft({ categorySlug })
          }
        />
      </div>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <p
          class="text-[11px] text-ink-extra-muted"
          classList={{ 'text-failure': create.isError }}
          role={create.isError ? 'alert' : undefined}
        >
          {t(create.isError ? 'feed.composerFailed' : 'feed.composerHint')}
        </p>
        <div class="flex gap-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={() => feed.session().setComposerOpen(false)}
          >
            {t('feed.composerClose')}
          </Button>
          <Button
            type="submit"
            variant="primary"
            size="sm"
            loading={create.isPending}
            disabled={!canPublish()}
          >
            {t('feed.composerPublish')}
          </Button>
        </div>
      </div>
    </form>
  );
}
