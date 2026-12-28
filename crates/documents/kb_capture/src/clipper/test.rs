use super::*;
use crate::models::CaptureSourceKind;

#[test]
fn extracts_clean_readable_article_and_strips_script_style_nav_footer_noise() {
    let html = r#"
    <!doctype html>
    <html>
      <head>
        <title>Fallback Browser Title</title>
        <link rel="canonical" href="/posts/local-first-indexing#section-2" />
        <meta property="og:title" content="Local-First Knowledge Indexing" />
        <meta name="author" content="Research Engineering" />
        <meta property="article:published_time" content="2026-04-10T09:15:00Z" />
        <style>.banner { display: none; }</style>
        <script>window.__SECRET__ = "do not leak";</script>
      </head>
      <body>
        <header>
          <a href="/home">Site Home</a>
        </header>
        <nav>
          <a href="/pricing">Pricing Nav Link</a>
        </nav>
        <article>
          <h1>Local-First Knowledge Indexing</h1>
          <p>Incremental indexing tracks <strong>SHA-256</strong> digests and <a href="/docs/deltas">delta scans</a>.</p>
          <ul>
            <li>Zero file duplication on disk</li>
            <li>Deterministic <a href="https://arxiv.org/abs/2402.00001">reference papers</a></li>
          </ul>
          <pre><code>let hash = sha256_hex(bytes);</code></pre>
          <script>console.log("inline tracker");</script>
          <div aria-hidden="true">Hidden decorative noise</div>
        </article>
        <aside>Related sidebar promo</aside>
        <footer>Copyright notice and footer links</footer>
      </body>
    </html>
    "#;

    let clipped = extract_readable_article(html, "https://docs.example.org/blog/raw").unwrap();

    assert_eq!(clipped.title, "Local-First Knowledge Indexing");
    assert_eq!(
        clipped.canonical_url,
        "https://docs.example.org/posts/local-first-indexing"
    );
    assert_eq!(clipped.author.as_deref(), Some("Research Engineering"));
    assert_eq!(
        clipped.published_at.as_deref(),
        Some("2026-04-10T09:15:00Z")
    );
    assert_eq!(
        clipped.outbound_links,
        vec![
            "https://docs.example.org/docs/deltas".to_string(),
            "https://arxiv.org/abs/2402.00001".to_string(),
        ]
    );
    assert!(
        clipped
            .markdown_body
            .contains("# Local-First Knowledge Indexing")
    );
    assert!(clipped.markdown_body.contains("**SHA-256**"));
    assert!(
        clipped
            .markdown_body
            .contains("[delta scans](https://docs.example.org/docs/deltas)")
    );
    assert!(
        clipped
            .markdown_body
            .contains("- Zero file duplication on disk")
    );
    assert!(
        clipped
            .markdown_body
            .contains("```\nlet hash = sha256_hex(bytes);\n```")
    );

    for banned in [
        "__SECRET__",
        "inline tracker",
        "Pricing Nav Link",
        "Site Home",
        "Hidden decorative noise",
        "Related sidebar promo",
        "Copyright notice",
    ] {
        assert!(
            !clipped.markdown_body.contains(banned),
            "markdown body leaked noise `{banned}`: {}",
            clipped.markdown_body
        );
        assert!(
            !clipped.plain_text.contains(banned),
            "plain text leaked noise `{banned}`: {}",
            clipped.plain_text
        );
    }

    let item = clipped.into_captured_item();
    assert_eq!(item.source_kind, CaptureSourceKind::WebClipper);
    assert_eq!(item.tags, vec!["web-clip".to_string()]);
    assert_eq!(item.content_sha256.len(), 64);
}

#[test]
fn clipper_rejects_private_ip_and_loopback_urls() {
    let html = "<html><body><article><p>Internal admin panel</p></article></body></html>";
    for blocked in [
        "http://127.0.0.1:8080/admin",
        "http://localhost:3000/internal",
        "http://169.254.169.254/latest/meta-data/",
        "http://192.168.0.10/config",
        "http://10.1.2.3/dashboard",
        "file:///etc/hosts",
    ] {
        assert!(
            extract_readable_article(html, blocked).is_err(),
            "{blocked} should fail SSRF check"
        );
    }
}

#[test]
fn ignores_canonical_link_pointing_at_private_ip() {
    let html = r#"
    <html>
      <head><link rel="canonical" href="http://127.0.0.1/private" /></head>
      <body><article><p>Public content body</p></article></body>
    </html>
    "#;
    let clipped = extract_readable_article(html, "https://example.org/post").unwrap();
    assert_eq!(clipped.canonical_url, "https://example.org/post");
}

#[test]
fn deeply_nested_markup_neither_exhausts_the_stack_nor_takes_long() {
    let levels = 100_000;
    let started = std::time::Instant::now();
    for tag in ["div", "span", "blockquote", "article"] {
        let html = format!(
            "<html><body><article><p>Before</p>{}Deep</article></body></html>",
            format!("<{tag}>").repeat(levels),
        );
        let article = extract_readable_article(&html, "https://example.com/deep").expect("clip");
        assert!(article.markdown_body.contains("Before"), "{tag}");
        assert!(article.plain_text.contains("Before"), "{tag}");
        assert!(
            html_fragment_to_markdown(&html, None).contains("Before"),
            "{tag}"
        );
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}
