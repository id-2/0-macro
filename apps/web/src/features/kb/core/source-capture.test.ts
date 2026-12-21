import { describe, expect, it } from 'vitest';
import { detectCaptureSourceKind } from './source-capture';

describe('detectCaptureSourceKind', () => {
  it('routes known hosts to their connectors', () => {
    expect(detectCaptureSourceKind('https://www.youtube.com/watch?v=abc')).toBe(
      'youtube'
    );
    expect(detectCaptureSourceKind('https://youtu.be/abc')).toBe('youtube');
    expect(detectCaptureSourceKind('https://x.com/rox/status/1')).toBe(
      'x_post'
    );
    expect(
      detectCaptureSourceKind('https://mobile.twitter.com/a/status/2')
    ).toBe('x_post');
    expect(detectCaptureSourceKind('https://arxiv.org/abs/2401.00001')).toBe(
      'arxiv'
    );
    expect(
      detectCaptureSourceKind('https://old.reddit.com/r/rust/comments/x/y')
    ).toBe('reddit');
  });

  it('reads feed-looking paths as feeds and everything else as web pages', () => {
    expect(detectCaptureSourceKind('https://blog.example.com/feed')).toBe(
      'feed'
    );
    expect(detectCaptureSourceKind('https://example.com/rss.xml')).toBe('feed');
    expect(detectCaptureSourceKind('https://example.com/posts/atom/')).toBe(
      'feed'
    );
    expect(detectCaptureSourceKind('https://example.com/feedback')).toBe(
      'web_page'
    );
    expect(detectCaptureSourceKind(' https://example.com/article ')).toBe(
      'web_page'
    );
    expect(detectCaptureSourceKind('https://notyoutube.com/watch')).toBe(
      'web_page'
    );
  });

  it('rejects non-http input', () => {
    expect(detectCaptureSourceKind('not a url')).toBeNull();
    expect(detectCaptureSourceKind('file:///etc/hosts')).toBeNull();
    expect(detectCaptureSourceKind('')).toBeNull();
  });
});
