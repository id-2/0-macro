//! WCAG-validated extension themes and active theme persistence model (U20).
//!
//! Intentionally decoupled from `extension_manifest::Contribution::Theme` so
//! Phase 3 binds directly to W0-F's enum via [`ThemeContributionSpec`].

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::models::{PackageId, ProfileId};

/// Minimum WCAG 2.1 AA contrast ratio for normal text tokens.
pub const MIN_CONTRAST_RATIO: f64 = 4.5;

/// Semantic foreground/background pairs validated when present in a theme map.
pub const DEFAULT_CONTRAST_PAIRS: &[(&str, &str)] = &[
    ("--ink", "--panel"),
    ("--ink", "--surface"),
    ("--ink-muted", "--panel"),
    ("--ink-muted", "--surface"),
    ("--accent-ink", "--accent"),
];

/// Map of CSS custom property name (e.g. `--ink`) to color value (`#rgb`, `#rrggbb`, `rgb(...)`, or `oklch(...)`).
pub type ThemeTokenMap = BTreeMap<String, String>;

/// Decoupled representation of a theme contribution for Phase 3 binding to
/// `extension_manifest::Contribution::Theme`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeContributionSpec {
    /// Contribution id inside the package.
    pub id: String,
    /// Human-readable theme label.
    pub label: String,
    /// Semantic token overrides keyed by CSS custom property name.
    pub tokens: ThemeTokenMap,
}

/// One persisted row of `extension_active_theme`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveThemeRecord {
    /// Profile owning the selection (at most one active theme per profile).
    pub profile_id: ProfileId,
    /// Package supplying the active theme.
    pub package_id: PackageId,
    /// Contribution id of the selected theme.
    pub theme_id: String,
    /// Validated CSS token overrides.
    pub tokens: ThemeTokenMap,
    /// User id that activated the theme.
    pub updated_by: String,
    /// Timestamp of last update.
    pub updated_at: DateTime<Utc>,
}

/// Contrast check result for one foreground/background token pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionThemeContrastPair)]
pub struct ThemeContrastPair {
    /// Foreground token name.
    pub foreground_token: String,
    /// Background token name.
    pub background_token: String,
    /// Computed WCAG 2.1 contrast ratio (`1.0..=21.0`).
    pub ratio: f64,
    /// Whether `ratio >= MIN_CONTRAST_RATIO`.
    pub passes: bool,
}

/// Outcome of validating a theme token map against WCAG AA contrast rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeValidationReport {
    /// True when every checked pair passes and every token name/value is safe.
    pub valid: bool,
    /// Individual pair contrast checks.
    pub pairs: Vec<ThemeContrastPair>,
    /// Invalid token names, unsafe values, or unparseable color strings.
    pub errors: Vec<String>,
}

/// Parse a `#rgb`, `#rrggbb`, `rgb(r, g, b)`, or `oklch(L C H)` color into linear sRGB `[0.0, 1.0]`.
#[must_use]
pub fn parse_color_linear_srgb(raw: &str) -> Option<(f64, f64, f64)> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if let Some(hex) = trimmed.strip_prefix('#') {
        return parse_hex_srgb(hex)
            .map(|(r, g, b)| (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b)));
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() != 3 {
            return None;
        }
        let r = parts[0].parse::<f64>().ok()?.clamp(0.0, 255.0) / 255.0;
        let g = parts[1].parse::<f64>().ok()?.clamp(0.0, 255.0) / 255.0;
        let b = parts[2].parse::<f64>().ok()?.clamp(0.0, 255.0) / 255.0;
        return Some((srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b)));
    }
    if let Some(inner) = trimmed
        .strip_prefix("oklch(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split('/').next()?.split_whitespace().collect();
        if parts.len() != 3 {
            return None;
        }
        let l = parse_percent_or_unit(parts[0])?;
        let c = parts[1].parse::<f64>().ok()?;
        let h_deg = parse_hue_degrees(parts[2])?;
        if !l.is_finite() || !c.is_finite() || !h_deg.is_finite() || c < 0.0 {
            return None;
        }
        return Some(oklch_to_linear_srgb(l.clamp(0.0, 1.0), c, h_deg));
    }
    None
}

fn parse_hex_srgb(hex: &str) -> Option<(f64, f64, f64)> {
    match hex.len() {
        3 => {
            let mut chars = hex.chars();
            let expand = |ch: char| -> Option<f64> {
                let nibble = ch.to_digit(16)?;
                Some(f64::from(nibble * 17) / 255.0)
            };
            Some((
                expand(chars.next()?)?,
                expand(chars.next()?)?,
                expand(chars.next()?)?,
            ))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((
                f64::from(r) / 255.0,
                f64::from(g) / 255.0,
                f64::from(b) / 255.0,
            ))
        }
        _ => None,
    }
}

fn parse_percent_or_unit(raw: &str) -> Option<f64> {
    if let Some(pct) = raw.strip_suffix('%') {
        Some(pct.parse::<f64>().ok()? / 100.0)
    } else {
        raw.parse::<f64>().ok()
    }
}

fn parse_hue_degrees(raw: &str) -> Option<f64> {
    if let Some(deg) = raw.strip_suffix("deg") {
        deg.parse::<f64>().ok()
    } else if let Some(turn) = raw.strip_suffix("turn") {
        turn.parse::<f64>().ok().map(|v| v * 360.0)
    } else if let Some(rad) = raw.strip_suffix("rad") {
        rad.parse::<f64>().ok().map(f64::to_degrees)
    } else {
        raw.parse::<f64>().ok()
    }
}

fn srgb_to_linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn oklch_to_linear_srgb(l: f64, c: f64, h_deg: f64) -> (f64, f64, f64) {
    let h_rad = h_deg.to_radians();
    let a = c * h_rad.cos();
    let b = c * h_rad.sin();

    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r = (4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3).clamp(0.0, 1.0);
    let g = (-1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3).clamp(0.0, 1.0);
    let bl = (-0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701 * s3).clamp(0.0, 1.0);
    (r, g, bl)
}

/// Compute WCAG 2.1 relative luminance from linear sRGB.
#[must_use]
pub fn relative_luminance(rgb: (f64, f64, f64)) -> f64 {
    0.2126 * rgb.0 + 0.7152 * rgb.1 + 0.0722 * rgb.2
}

/// Compute WCAG 2.1 contrast ratio between two color strings (`#rgb`, `#rrggbb`, `rgb(...)`, `oklch(...)`).
#[must_use]
pub fn contrast_ratio(foreground: &str, background: &str) -> Option<f64> {
    let fg = relative_luminance(parse_color_linear_srgb(foreground)?);
    let bg = relative_luminance(parse_color_linear_srgb(background)?);
    let (light, dark) = if fg >= bg { (fg, bg) } else { (bg, fg) };
    Some((light + 0.05) / (dark + 0.05))
}

/// Validate a CSS custom property name and ensure its value contains no injection tokens.
#[must_use]
pub fn is_safe_theme_token(name: &str, value: &str) -> bool {
    let name_ok = name.starts_with("--")
        && name.len() > 2
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let lower = value.to_ascii_lowercase();
    let value_ok = !value.trim().is_empty()
        && value.len() <= 128
        && !value.contains([';', '{', '}', '\n', '\r'])
        && !lower.contains("url(")
        && !lower.contains("expression(");
    name_ok && value_ok
}

/// Validate all token names/values and WCAG `>= 4.5:1` contrast on every present pair.
#[must_use]
pub fn validate_theme_contrast(
    tokens: &ThemeTokenMap,
    pairs: &[(&str, &str)],
) -> ThemeValidationReport {
    let mut errors = Vec::new();
    for (name, value) in tokens {
        if !is_safe_theme_token(name, value) {
            errors.push(format!("unsafe or invalid theme token: {name}"));
        }
    }

    let mut checked = Vec::new();
    for &(fg_key, bg_key) in pairs {
        let (Some(fg), Some(bg)) = (tokens.get(fg_key), tokens.get(bg_key)) else {
            continue;
        };
        match contrast_ratio(fg, bg) {
            Some(ratio) => {
                let passes = ratio >= MIN_CONTRAST_RATIO;
                if !passes {
                    errors.push(format!(
                        "contrast between {fg_key} and {bg_key} is {ratio:.2}:1 (minimum {MIN_CONTRAST_RATIO:.1}:1)"
                    ));
                }
                checked.push(ThemeContrastPair {
                    foreground_token: fg_key.to_owned(),
                    background_token: bg_key.to_owned(),
                    ratio,
                    passes,
                });
            }
            None => errors.push(format!(
                "unparseable color value in pair {fg_key} / {bg_key}"
            )),
        }
    }

    ThemeValidationReport {
        valid: errors.is_empty(),
        pairs: checked,
        errors,
    }
}

/// Filter a theme token map down to safe CSS custom property `(name, value)` pairs
/// ready for application on `:root`.
#[must_use]
pub fn theme_css_vars(tokens: &ThemeTokenMap) -> Vec<(String, String)> {
    tokens
        .iter()
        .filter(|(name, value)| is_safe_theme_token(name, value))
        .map(|(name, value)| (name.clone(), value.trim().to_owned()))
        .collect()
}

/// Helper adapter converting any iterator of theme specs into a lookup keyed by `<id>`.
#[must_use]
pub fn index_theme_specs(
    specs: impl IntoIterator<Item = ThemeContributionSpec>,
) -> BTreeMap<String, ThemeContributionSpec> {
    specs
        .into_iter()
        .map(|spec| (spec.id.clone(), spec))
        .collect()
}

/// Extract WCAG-validated theme specifications from an [`extension_manifest::ExtensionManifest`].
#[must_use]
pub fn extract_theme_contributions(
    manifest: &extension_manifest::ExtensionManifest,
) -> Vec<ThemeContributionSpec> {
    manifest
        .contributions
        .iter()
        .filter_map(|contribution| match contribution {
            extension_manifest::Contribution::Theme {
                id,
                label_key,
                tokens,
                ..
            } => {
                let map: ThemeTokenMap = tokens.clone();
                validate_theme_contrast(&map, DEFAULT_CONTRAST_PAIRS)
                    .valid
                    .then(|| ThemeContributionSpec {
                        id: id.as_str().to_owned(),
                        label: label_key.as_str().to_owned(),
                        tokens: map,
                    })
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn computes_wcag_contrast_for_hex_rgb_and_oklch() {
        let bw = contrast_ratio("#000000", "#ffffff").expect("hex contrast");
        assert!((bw - 21.0).abs() < 0.01);

        let rgb_bw = contrast_ratio("rgb(0, 0, 0)", "rgb(255, 255, 255)").expect("rgb contrast");
        assert!((rgb_bw - 21.0).abs() < 0.01);

        let oklch_bw = contrast_ratio("oklch(0 0 0)", "oklch(1 0 0)").expect("oklch contrast");
        assert!((oklch_bw - 21.0).abs() < 0.01);

        let low = contrast_ratio("#777777", "#ffffff").expect("low contrast");
        assert!(low < MIN_CONTRAST_RATIO);
    }

    #[test]
    fn validates_theme_tokens_and_rejects_css_injection_or_low_contrast() {
        let mut good = ThemeTokenMap::new();
        good.insert("--ink".to_owned(), "#111111".to_owned());
        good.insert("--panel".to_owned(), "#ffffff".to_owned());
        let ok_report = validate_theme_contrast(&good, DEFAULT_CONTRAST_PAIRS);
        assert!(ok_report.valid);
        assert_eq!(ok_report.pairs.len(), 1);
        assert!(ok_report.pairs[0].passes);

        let mut bad = ThemeTokenMap::new();
        bad.insert("--ink".to_owned(), "#999999".to_owned());
        bad.insert("--panel".to_owned(), "#ffffff".to_owned());
        bad.insert(
            "--accent".to_owned(),
            "red; background:url(https://x)".to_owned(),
        );
        let bad_report = validate_theme_contrast(&bad, DEFAULT_CONTRAST_PAIRS);
        assert!(!bad_report.valid);
        assert!(bad_report.errors.len() >= 2);
        assert_eq!(theme_css_vars(&bad).len(), 2);
    }
}
