use super::*;
use crate::models::CaptureSourceKind;

#[test]
fn normalizes_rss2_and_atom_feeds_with_cdata_and_content_hash_deduplication() {
    let rss_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
    <rss version="2.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:content="http://purl.org/rss/1.0/modules/content/">
      <channel>
        <title>Systems Engineering Feed</title>
        <item>
          <title>Deterministic Storage Engines &amp; WAL</title>
          <link>https://blog.example.org/posts/wal</link>
          <guid>post-wal-1</guid>
          <dc:creator>Storage Team</dc:creator>
          <pubDate>Mon, 15 Jun 2026 12:00:00 GMT</pubDate>
          <category>Storage</category>
          <category>Rust</category>
          <content:encoded><![CDATA[<p>Write-ahead logging guarantees <strong>durability</strong>.</p>]]></content:encoded>
        </item>
        <item>
          <title>Deterministic Storage Engines &amp; WAL</title>
          <link>https://blog.example.org/posts/wal?utm_source=dup</link>
          <guid>post-wal-duplicate</guid>
          <content:encoded><![CDATA[<p>Write-ahead logging guarantees <strong>durability</strong>.</p>]]></content:encoded>
        </item>
      </channel>
    </rss>"#;

    let rss_items = parse_feed_xml(rss_xml, Some("https://blog.example.org/rss.xml")).unwrap();
    assert_eq!(
        rss_items.len(),
        1,
        "identical content hash items must deduplicate"
    );
    let first = &rss_items[0];
    assert_eq!(first.source_kind, CaptureSourceKind::RssAtom);
    assert_eq!(first.external_id, "post-wal-1");
    assert_eq!(first.canonical_url, "https://blog.example.org/posts/wal");
    assert_eq!(first.title, "Deterministic Storage Engines & WAL");
    assert_eq!(first.author.as_deref(), Some("Storage Team"));
    assert_eq!(first.tags, vec!["rss", "storage", "rust"]);
    assert!(first.markdown_body.contains("**durability**"));

    let atom_xml = r#"<?xml version="1.0" encoding="utf-8"?>
    <feed xmlns="http://www.w3.org/2005/Atom">
      <title>Distributed Notes</title>
      <entry>
        <id>urn:uuid:11111111-2222-3333-4444-555555555555</id>
        <title>CRDT Convergence Proofs</title>
        <link rel="alternate" href="/notes/crdt-proofs" />
        <published>2026-05-01T08:30:00Z</published>
        <author><name> Distributed Lab </name></author>
        <category term="CRDT" />
        <summary type="html">&lt;p&gt;Commutative state merges without coordination.&lt;/p&gt;</summary>
      </entry>
    </feed>"#;

    let atom_items = parse_feed_xml(atom_xml, Some("https://notes.example.org/atom.xml")).unwrap();
    assert_eq!(atom_items.len(), 1);
    let atom = &atom_items[0];
    assert_eq!(
        atom.canonical_url,
        "https://notes.example.org/notes/crdt-proofs"
    );
    assert_eq!(atom.author.as_deref(), Some("Distributed Lab"));
    assert_eq!(atom.published_at.as_deref(), Some("2026-05-01T08:30:00Z"));
    assert_eq!(atom.tags, vec!["atom", "crdt"]);
    assert!(
        atom.markdown_body
            .contains("Commutative state merges without coordination.")
    );
}

#[test]
fn normalizes_x_twitter_fxembed_json_payload_and_builds_api_url() {
    let api_url =
        fxembed_api_url("https://x.com/rustlang/status/1899001122334455667?s=20").unwrap();
    assert_eq!(
        api_url.as_str(),
        "https://api.fxtwitter.com/rustlang/status/1899001122334455667"
    );

    let fx_json = r#"{
      "code": 200,
      "message": "OK",
      "tweet": {
        "id": "1899001122334455667",
        "url": "https://x.com/rustlang/status/1899001122334455667",
        "text": "Async traits and zero-cost abstractions in #RustLang #Systems\nFull release notes online.",
        "created_timestamp": 1775001600,
        "author": {
          "name": "Rust Language",
          "screen_name": "rustlang"
        },
        "quote": {
          "text": "Compiler latency dropped by 18%.",
          "author": { "screen_name": "compiler_team" }
        },
        "media": {
          "photos": [{ "url": "https://pbs.twimg.com/media/chart1.png" }]
        }
      }
    }"#;

    let item = parse_fxembed_json(fx_json).unwrap();
    assert_eq!(item.source_kind, CaptureSourceKind::XTwitter);
    assert_eq!(item.external_id, "1899001122334455667");
    assert_eq!(
        item.canonical_url,
        "https://x.com/rustlang/status/1899001122334455667"
    );
    assert_eq!(item.author.as_deref(), Some("Rust Language (@rustlang)"));
    assert_eq!(item.tags, vec!["x", "rustlang", "systems"]);
    assert!(
        item.markdown_body
            .contains("Compiler latency dropped by 18%.")
    );
    assert!(
        item.markdown_body
            .contains("[Photo](https://pbs.twimg.com/media/chart1.png)")
    );
}

#[test]
fn normalizes_youtube_oembed_with_xml_and_json3_transcripts() {
    assert_eq!(
        extract_youtube_video_id("https://youtu.be/dQw4w9WgXcQ?t=42").unwrap(),
        "dQw4w9WgXcQ"
    );
    assert_eq!(
        extract_youtube_video_id("https://www.youtube.com/shorts/AbCdEfGh123").unwrap(),
        "AbCdEfGh123"
    );

    let oembed = r#"{
      "title": "Incremental Indexing Deep Dive",
      "author_name": "Systems Channel",
      "author_url": "https://www.youtube.com/@systemschannel",
      "thumbnail_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"
    }"#;

    let xml_transcript = r#"<?xml version="1.0" encoding="utf-8" ?>
    <transcript>
      <text start="0.5" dur="3.2">Welcome to today&#39;s architecture lecture &amp; walkthrough.</text>
      <text start="65.0" dur="4.0">First we hash each file in place.</text>
    </transcript>"#;

    let item = parse_youtube_capture(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        oembed,
        Some(xml_transcript),
    )
    .unwrap();
    assert_eq!(item.source_kind, CaptureSourceKind::YouTube);
    assert_eq!(item.external_id, "dQw4w9WgXcQ");
    assert_eq!(
        item.canonical_url,
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
    );
    assert_eq!(item.title, "Incremental Indexing Deep Dive");
    assert_eq!(item.author.as_deref(), Some("Systems Channel"));
    assert_eq!(item.tags, vec!["youtube", "video", "transcript"]);
    assert!(
        item.markdown_body
            .contains("[00:00] Welcome to today's architecture lecture & walkthrough.")
    );
    assert!(
        item.markdown_body
            .contains("[01:05] First we hash each file in place.")
    );

    let json3_transcript = r#"{
      "events": [
        { "tStartMs": 3661000, "dDurationMs": 2500, "segs": [{ "utf8": "One hour " }, { "utf8": "summary." }] }
      ]
    }"#;
    let json_segments = parse_youtube_transcript(json3_transcript).unwrap();
    assert_eq!(json_segments.len(), 1);
    assert_eq!(json_segments[0].timestamp_label(), "[01:01:01]");
    assert_eq!(json_segments[0].text, "One hour summary.");
}

#[test]
fn normalizes_arxiv_atom_api_metadata_and_abstract() {
    let api_url = arxiv_api_url("https://arxiv.org/abs/2403.09876v2").unwrap();
    assert_eq!(
        api_url.as_str(),
        "https://export.arxiv.org/api/query?id_list=2403.09876v2"
    );

    let arxiv_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
    <feed xmlns="http://www.w3.org/2005/Atom" xmlns:arxiv="http://arxiv.org/schemas/atom">
      <entry>
        <id>http://arxiv.org/abs/2403.09876v2</id>
        <updated>2026-03-22T00:00:00Z</updated>
        <published>2026-03-10T18:00:00Z</published>
        <title>
          Hybrid Vector and Lexical Retrieval
          for Personal Knowledge Bases
        </title>
        <summary>
          We present a single-query CTE ranking architecture combining
          tsvector lexical scoring with cosine vector similarity.
        </summary>
        <author><name>A. Researcher</name></author>
        <author><name>B. Engineer</name></author>
        <arxiv:doi>10.1000/xyz123</arxiv:doi>
        <link title="pdf" href="http://arxiv.org/pdf/2403.09876v2" rel="related" type="application/pdf"/>
        <arxiv:primary_category term="cs.IR"/>
        <category term="cs.IR"/>
        <category term="cs.DB"/>
      </entry>
    </feed>"#;

    let papers = parse_arxiv_atom_xml(arxiv_xml).unwrap();
    assert_eq!(papers.len(), 1);
    let paper = &papers[0];
    assert_eq!(paper.source_kind, CaptureSourceKind::Arxiv);
    assert_eq!(paper.external_id, "2403.09876v2");
    assert_eq!(paper.canonical_url, "https://arxiv.org/abs/2403.09876v2");
    assert_eq!(
        paper.title,
        "Hybrid Vector and Lexical Retrieval for Personal Knowledge Bases"
    );
    assert_eq!(paper.author.as_deref(), Some("A. Researcher, B. Engineer"));
    assert_eq!(paper.tags, vec!["arxiv", "paper", "cs.ir", "cs.db"]);
    assert!(paper.markdown_body.contains("## Abstract"));
    assert!(paper.markdown_body.contains("10.1000/xyz123"));
    assert!(
        paper
            .markdown_body
            .contains("https://arxiv.org/pdf/2403.09876v2")
    );
}

#[test]
fn normalizes_reddit_thread_and_top_comments_json() {
    let reddit_json = r#"[
      {
        "kind": "Listing",
        "data": {
          "children": [
            {
              "kind": "t3",
              "data": {
                "id": "1abc99",
                "title": "How do you organize local markdown vaults?",
                "author": "vault_builder",
                "subreddit": "rust",
                "permalink": "/r/rust/comments/1abc99/how_do_you_organize_local_markdown_vaults/",
                "url": "https://www.reddit.com/r/rust/comments/1abc99/how_do_you_organize_local_markdown_vaults/",
                "selftext": "Looking for non-copying indexers with SHA-256 delta tracking.",
                "score": 142,
                "created_utc": 1774000000.0,
                "link_flair_text": "Discussion"
              }
            }
          ]
        }
      },
      {
        "kind": "Listing",
        "data": {
          "children": [
            {
              "kind": "t1",
              "data": {
                "author": "fs_watcher",
                "score": 55,
                "body": "Keep files in place and store relative paths + mtime + sha256."
              }
            },
            {
              "kind": "t1",
              "data": {
                "author": "deleted_user",
                "score": 1,
                "body": "[deleted]"
              }
            }
          ]
        }
      }
    ]"#;

    let item = parse_reddit_thread_json(reddit_json, 5).unwrap();
    assert_eq!(item.source_kind, CaptureSourceKind::Reddit);
    assert_eq!(item.external_id, "1abc99");
    assert_eq!(item.author.as_deref(), Some("u/vault_builder"));
    assert_eq!(item.tags, vec!["reddit", "r/rust", "discussion"]);
    assert!(item.markdown_body.contains("## Top Comments"));
    assert!(item.markdown_body.contains("### u/fs_watcher (55 points)"));
    assert!(!item.markdown_body.contains("[deleted]"));
}

#[test]
fn normalizes_telegram_channel_export_rich_text_and_reply_threads() {
    let tg_json = r##"{
      "name": "Engineering Digest",
      "type": "public_channel",
      "id": 998877,
      "username": "eng_digest",
      "messages": [
        {
          "id": 10,
          "type": "service",
          "action": "create_channel"
        },
        {
          "id": 11,
          "type": "message",
          "date": "2026-04-12T10:00:00",
          "from": "Channel Editor",
          "text": [
            "New benchmark results for ",
            { "type": "bold", "text": "zero-copy indexing" },
            " in ",
            { "type": "hashtag", "text": "#Rust" },
            ": ",
            { "type": "text_link", "text": "report", "href": "https://bench.example.org/r1" }
          ]
        },
        {
          "id": 12,
          "type": "message",
          "date": "2026-04-12T10:05:00",
          "from": "Reviewer",
          "reply_to_message_id": 11,
          "text": "Confirmed reproducible on macOS and Linux."
        }
      ]
    }"##;

    let items = parse_telegram_export_json(tg_json).unwrap();
    assert_eq!(items.len(), 1, "reply message must fold into root thread");
    let thread = &items[0];
    assert_eq!(thread.source_kind, CaptureSourceKind::Telegram);
    assert_eq!(thread.external_id, "998877:11");
    assert_eq!(thread.canonical_url, "https://t.me/eng_digest/11");
    assert_eq!(thread.tags, vec!["telegram", "eng_digest", "rust"]);
    assert!(thread.markdown_body.contains("**zero-copy indexing**"));
    assert!(
        thread
            .markdown_body
            .contains("[report](https://bench.example.org/r1)")
    );
    assert!(thread.markdown_body.contains("## Thread Replies"));
    assert!(
        thread
            .markdown_body
            .contains("Confirmed reproducible on macOS and Linux.")
    );
}
