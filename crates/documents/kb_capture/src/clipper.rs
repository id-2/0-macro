//! Web Clipper readable article extractor with noise stripping and SSRF URL enforcement.

#[cfg(test)]
mod test;

use std::collections::HashSet;

use email_utils::bounded_html;
use scraper::{ElementRef, Html, Node, Selector};
use url::Url;

use crate::models::{
    ClippedArticle, KbCaptureError, collapse_whitespace, normalize_markdown, sha256_hex,
};
use crate::ssrf::{SafeCaptureHttpClient, validate_public_capture_url};

const NOISE_TAGS: &[&str] = &[
    "script", "style", "noscript", "template", "svg", "canvas", "iframe", "nav", "footer", "aside",
    "form", "button", "select", "input", "textarea", "dialog", "menu",
];

const NOISE_ROLES: &[&str] = &[
    "navigation",
    "banner",
    "contentinfo",
    "complementary",
    "search",
    "menubar",
    "toolbar",
];

/// Extract a clean [`ClippedArticle`] (title, canonical URL, author, published metadata,
/// outbound links, readable Markdown, and plain text) from raw HTML.
///
/// The page is parsed within [`bounded_html`]'s limits, as its author decides how deep it
/// nests and the renderer below recurses: what follows a passed limit is left out.
///
/// Rejects `source_url` immediately if it points at a non-HTTP(S) scheme or an internal/private
/// SSRF target.
pub fn extract_readable_article(
    html: &str,
    source_url: &str,
) -> Result<ClippedArticle, KbCaptureError> {
    let validated_source = validate_public_capture_url(source_url)?;
    let document = bounded_html::parse_document(html).html;

    let canonical_url = resolve_canonical_url(&document, &validated_source);
    let title = extract_title(&document, &canonical_url);
    let author = extract_author(&document);
    let published_at = extract_published_at(&document);

    let content_root = select_content_root(&document);
    let mut ctx = RenderContext {
        base_url: &canonical_url,
        outbound_links: Vec::new(),
        seen_links: HashSet::new(),
        inside_article_tag: content_root
            .map(|el| el.value().name().eq_ignore_ascii_case("article"))
            .unwrap_or(false),
    };

    let raw_markdown = match content_root {
        Some(root) => render_children_block(root, &mut ctx),
        None => String::new(),
    };

    let markdown_body = normalize_markdown(&raw_markdown);
    let plain_text = match content_root {
        Some(root) => normalize_markdown(&render_plain_text(root, ctx.inside_article_tag)),
        None => String::new(),
    };
    let content_sha256 = sha256_hex(markdown_body.as_bytes());

    Ok(ClippedArticle {
        title,
        canonical_url: canonical_url.to_string(),
        author,
        published_at,
        outbound_links: ctx.outbound_links,
        markdown_body,
        plain_text,
        content_sha256,
    })
}

/// Convert an HTML fragment (such as an RSS `<description>` or `<content:encoded>`) into clean Markdown.
pub(crate) fn html_fragment_to_markdown(html: &str, base_url: Option<&Url>) -> String {
    let fallback_base = Url::parse("https://example.invalid/").expect("static fallback URL");
    let effective_base = base_url.unwrap_or(&fallback_base);
    let document = bounded_html::parse_document(html).html;
    let mut ctx = RenderContext {
        base_url: effective_base,
        outbound_links: Vec::new(),
        seen_links: HashSet::new(),
        inside_article_tag: true,
    };
    let rendered = render_children_block(document.root_element(), &mut ctx);
    normalize_markdown(&rendered)
}

impl SafeCaptureHttpClient {
    /// Fetch `raw_url` over SSRF-guarded HTTP(S) and extract a [`ClippedArticle`].
    pub fn clip_url<'a>(
        &'a self,
        raw_url: &'a str,
    ) -> impl std::future::Future<Output = Result<ClippedArticle, KbCaptureError>> + Send + 'a {
        async move {
            let (final_url, html) = self.get_text(raw_url).await?;
            extract_readable_article(&html, final_url.as_str())
        }
    }
}

struct RenderContext<'a> {
    base_url: &'a Url,
    outbound_links: Vec<String>,
    seen_links: HashSet<String>,
    inside_article_tag: bool,
}

impl RenderContext<'_> {
    fn resolve_and_record_link(&mut self, raw_href: &str) -> Option<String> {
        let trimmed = raw_href.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("javascript:") {
            return None;
        }
        let resolved = if self.base_url.domain() == Some("example.invalid") {
            Url::parse(trimmed).ok()?
        } else {
            self.base_url.join(trimmed).ok()?
        };
        let public = validate_public_capture_url(resolved.as_str()).ok()?;
        let as_str = public.to_string();
        if self.seen_links.insert(as_str.clone()) {
            self.outbound_links.push(as_str.clone());
        }
        Some(as_str)
    }
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("static CSS selector must parse")
}

fn first_meta_content(doc: &Html, selectors: &[&str]) -> Option<String> {
    for css in selectors {
        let sel = selector(css);
        for el in doc.select(&sel) {
            if let Some(content) = el.value().attr("content") {
                let cleaned = collapse_whitespace(content);
                if !cleaned.is_empty() {
                    return Some(cleaned);
                }
            }
        }
    }
    None
}

fn resolve_canonical_url(doc: &Html, source_url: &Url) -> Url {
    let link_sel = selector(r#"link[rel="canonical"][href]"#);
    if let Some(href) = doc
        .select(&link_sel)
        .find_map(|el| el.value().attr("href"))
        .map(str::trim)
        .filter(|h| !h.is_empty())
        && let Ok(joined) = source_url.join(href)
        && let Ok(valid) = validate_public_capture_url(joined.as_str())
    {
        return valid;
    }

    if let Some(og_url) = first_meta_content(doc, &[r#"meta[property="og:url"]"#])
        && let Ok(joined) = source_url.join(&og_url)
        && let Ok(valid) = validate_public_capture_url(joined.as_str())
    {
        return valid;
    }

    source_url.clone()
}

fn extract_title(doc: &Html, canonical_url: &Url) -> String {
    if let Some(meta_title) = first_meta_content(
        doc,
        &[
            r#"meta[property="og:title"]"#,
            r#"meta[name="twitter:title"]"#,
        ],
    ) {
        return meta_title;
    }

    for css in ["article h1", "main h1", "title", "h1"] {
        let sel = selector(css);
        if let Some(el) = doc.select(&sel).next() {
            let text = collapse_whitespace(&el.text().collect::<Vec<_>>().join(" "));
            if !text.is_empty() {
                return text;
            }
        }
    }

    canonical_url
        .host_str()
        .unwrap_or("Untitled article")
        .to_string()
}

fn extract_author(doc: &Html) -> Option<String> {
    if let Some(meta_author) = first_meta_content(
        doc,
        &[
            r#"meta[name="author"]"#,
            r#"meta[property="article:author"]"#,
            r#"meta[name="twitter:creator"]"#,
        ],
    ) {
        return Some(meta_author);
    }

    for css in [r#"[rel="author"]"#, r#"[itemprop="author"]"#] {
        let sel = selector(css);
        if let Some(el) = doc.select(&sel).next() {
            let text = collapse_whitespace(&el.text().collect::<Vec<_>>().join(" "));
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn extract_published_at(doc: &Html) -> Option<String> {
    if let Some(meta_date) = first_meta_content(
        doc,
        &[
            r#"meta[property="article:published_time"]"#,
            r#"meta[name="article:published_time"]"#,
            r#"meta[name="pubdate"]"#,
            r#"meta[name="publish-date"]"#,
            r#"meta[name="date"]"#,
        ],
    ) {
        return Some(meta_date);
    }

    let time_sel = selector("time[datetime]");
    doc.select(&time_sel)
        .find_map(|el| el.value().attr("datetime"))
        .map(str::trim)
        .filter(|val| !val.is_empty())
        .map(str::to_string)
}

fn select_content_root(doc: &Html) -> Option<ElementRef<'_>> {
    for css in ["article", "main", r#"[role="main"]"#, "body"] {
        let sel = selector(css);
        if let Some(found) = doc
            .select(&sel)
            .max_by_key(|candidate| readable_char_score(*candidate))
            && readable_char_score(found) > 0
        {
            return Some(found);
        }
    }
    Some(doc.root_element())
}

fn readable_char_score(element: ElementRef<'_>) -> usize {
    if is_noise_element(element, false) {
        return 0;
    }
    let mut total = 0usize;
    for child in element.children() {
        match child.value() {
            Node::Text(text) => {
                total += text.trim().len();
            }
            Node::Element(_) => {
                if let Some(el) = ElementRef::wrap(child) {
                    total += readable_char_score(el);
                }
            }
            _ => {}
        }
    }
    total
}

fn is_noise_element(element: ElementRef<'_>, inside_article: bool) -> bool {
    let tag = element.value().name().to_ascii_lowercase();
    if NOISE_TAGS.contains(&tag.as_str()) {
        return true;
    }
    // Page-level `<header>` elements outside `<article>` are site navigation banners.
    if tag == "header" && !inside_article {
        return true;
    }
    if element
        .value()
        .attr("aria-hidden")
        .is_some_and(|val| val.eq_ignore_ascii_case("true"))
    {
        return true;
    }
    if element.value().attr("hidden").is_some() {
        return true;
    }
    if let Some(role) = element.value().attr("role") {
        let lower_role = role.trim().to_ascii_lowercase();
        if NOISE_ROLES.contains(&lower_role.as_str()) {
            return true;
        }
    }
    false
}

fn render_children_block(parent: ElementRef<'_>, ctx: &mut RenderContext<'_>) -> String {
    let mut out = String::new();
    for child in parent.children() {
        match child.value() {
            Node::Text(text) => {
                let collapsed = collapse_whitespace(text);
                if !collapsed.is_empty() {
                    if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                        out.push(' ');
                    }
                    out.push_str(&collapsed);
                }
            }
            Node::Element(_) => {
                if let Some(el) = ElementRef::wrap(child) {
                    render_element_block(el, ctx, &mut out);
                }
            }
            _ => {}
        }
    }
    out
}

fn render_element_block(el: ElementRef<'_>, ctx: &mut RenderContext<'_>, out: &mut String) {
    if is_noise_element(el, ctx.inside_article_tag) {
        return;
    }

    let tag = el.value().name().to_ascii_lowercase();
    match tag.as_str() {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = tag[1..].parse::<usize>().unwrap_or(2);
            let text = collapse_whitespace(&render_inline(el, ctx));
            if !text.is_empty() {
                ensure_blank_line(out);
                out.push_str(&"#".repeat(level));
                out.push(' ');
                out.push_str(&text);
                out.push_str("\n\n");
            }
        }
        "p" => {
            let text = collapse_whitespace(&render_inline(el, ctx));
            if !text.is_empty() {
                ensure_blank_line(out);
                out.push_str(&text);
                out.push_str("\n\n");
            }
        }
        "pre" => {
            let raw_code = el.text().collect::<Vec<_>>().join("");
            let trimmed = raw_code.trim_matches('\n');
            if !trimmed.trim().is_empty() {
                ensure_blank_line(out);
                out.push_str("```\n");
                out.push_str(trimmed);
                out.push_str("\n```\n\n");
            }
        }
        "blockquote" => {
            let inner = normalize_markdown(&render_children_block(el, ctx));
            if !inner.is_empty() {
                ensure_blank_line(out);
                for line in inner.lines() {
                    if line.is_empty() {
                        out.push_str(">\n");
                    } else {
                        out.push_str("> ");
                        out.push_str(line);
                        out.push('\n');
                    }
                }
                out.push('\n');
            }
        }
        "ul" | "ol" => {
            let ordered = tag == "ol";
            ensure_blank_line(out);
            let mut item_index = 1usize;
            for child in el.children().filter_map(ElementRef::wrap) {
                if child.value().name().eq_ignore_ascii_case("li")
                    && !is_noise_element(child, ctx.inside_article_tag)
                {
                    let item_text = collapse_whitespace(&render_inline(child, ctx));
                    if !item_text.is_empty() {
                        if ordered {
                            out.push_str(&format!("{item_index}. {item_text}\n"));
                            item_index += 1;
                        } else {
                            out.push_str("- ");
                            out.push_str(&item_text);
                            out.push('\n');
                        }
                    }
                }
            }
            out.push('\n');
        }
        "hr" => {
            ensure_blank_line(out);
            out.push_str("---\n\n");
        }
        "br" => {
            out.push('\n');
        }
        "a" | "strong" | "b" | "em" | "i" | "code" | "span" | "small" | "mark" | "time" => {
            let inline = collapse_whitespace(&render_inline(el, ctx));
            if !inline.is_empty() {
                if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                    out.push(' ');
                }
                out.push_str(&inline);
            }
        }
        "article" => {
            let prev = ctx.inside_article_tag;
            ctx.inside_article_tag = true;
            let inner = render_children_block(el, ctx);
            ctx.inside_article_tag = prev;
            if !inner.trim().is_empty() {
                ensure_blank_line(out);
                out.push_str(inner.trim());
                out.push_str("\n\n");
            }
        }
        _ => {
            let inner = render_children_block(el, ctx);
            if !inner.trim().is_empty() {
                ensure_blank_line(out);
                out.push_str(inner.trim());
                out.push_str("\n\n");
            }
        }
    }
}

fn render_inline(el: ElementRef<'_>, ctx: &mut RenderContext<'_>) -> String {
    if is_noise_element(el, ctx.inside_article_tag) {
        return String::new();
    }
    let tag = el.value().name().to_ascii_lowercase();
    match tag.as_str() {
        "br" => "\n".to_string(),
        "code" => {
            let text = collapse_whitespace(&el.text().collect::<Vec<_>>().join(" "));
            if text.is_empty() {
                String::new()
            } else {
                format!("`{text}`")
            }
        }
        "strong" | "b" => {
            let inner = collapse_whitespace(&render_inline_children(el, ctx));
            if inner.is_empty() {
                String::new()
            } else {
                format!("**{inner}**")
            }
        }
        "em" | "i" => {
            let inner = collapse_whitespace(&render_inline_children(el, ctx));
            if inner.is_empty() {
                String::new()
            } else {
                format!("*{inner}*")
            }
        }
        "a" => {
            let label = collapse_whitespace(&render_inline_children(el, ctx));
            let resolved = el
                .value()
                .attr("href")
                .and_then(|href| ctx.resolve_and_record_link(href));
            match (label.is_empty(), resolved) {
                (true, Some(url)) => url,
                (false, Some(url)) => format!("[{label}]({url})"),
                (false, None) => label,
                (true, None) => String::new(),
            }
        }
        _ => render_inline_children(el, ctx),
    }
}

fn render_inline_children(parent: ElementRef<'_>, ctx: &mut RenderContext<'_>) -> String {
    let mut parts = Vec::new();
    for child in parent.children() {
        match child.value() {
            Node::Text(text) => {
                let collapsed = collapse_whitespace(text);
                if !collapsed.is_empty() {
                    parts.push(collapsed);
                }
            }
            Node::Element(_) => {
                if let Some(el) = ElementRef::wrap(child) {
                    let rendered = render_inline(el, ctx);
                    if !rendered.is_empty() {
                        parts.push(rendered);
                    }
                }
            }
            _ => {}
        }
    }
    parts.join(" ")
}

fn render_plain_text(el: ElementRef<'_>, inside_article: bool) -> String {
    if is_noise_element(el, inside_article) {
        return String::new();
    }
    let tag = el.value().name().to_ascii_lowercase();
    let child_in_article = inside_article || tag == "article";
    let mut out = String::new();
    for child in el.children() {
        match child.value() {
            Node::Text(text) => {
                let collapsed = collapse_whitespace(text);
                if !collapsed.is_empty() {
                    if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                        out.push(' ');
                    }
                    out.push_str(&collapsed);
                }
            }
            Node::Element(_) => {
                if let Some(child_el) = ElementRef::wrap(child) {
                    let sub = render_plain_text(child_el, child_in_article);
                    if !sub.is_empty() {
                        let is_block = matches!(
                            child_el.value().name().to_ascii_lowercase().as_str(),
                            "p" | "div"
                                | "section"
                                | "article"
                                | "li"
                                | "blockquote"
                                | "pre"
                                | "h1"
                                | "h2"
                                | "h3"
                                | "h4"
                                | "h5"
                                | "h6"
                        );
                        if is_block {
                            ensure_blank_line(&mut out);
                            out.push_str(sub.trim());
                            out.push('\n');
                        } else {
                            if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                                out.push(' ');
                            }
                            out.push_str(sub.trim());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn ensure_blank_line(out: &mut String) {
    if out.is_empty() {
        return;
    }
    if !out.ends_with('\n') {
        out.push_str("\n\n");
    } else if !out.ends_with("\n\n") {
        out.push('\n');
    }
}
