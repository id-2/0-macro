use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt;

/// Canonical package id matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.animation";
/// Declared server handler name for `validate`.
pub const HANDLER_VALIDATE: &str = "toolValidate";
/// Declared server handler name for `export-html`.
pub const HANDLER_EXPORT_HTML: &str = "toolExportHtml";

pub const MAX_SCENE_BYTES: usize = 65536;
pub const MAX_NODES: usize = 64;
pub const MAX_EDGES: usize = 128;
pub const MAX_STEPS: usize = 32;

/// Visual highlight tone for a diagram node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SceneTone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

/// One positioned node in a `.scene.json` diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneNode {
    pub id: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub tone: SceneTone,
}

/// One directed edge connecting two nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: Option<String>,
}

/// One explainer playback step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneStep {
    pub id: String,
    pub title: String,
    pub caption: String,
    pub active_node_ids: Vec<String>,
    pub active_edge_ids: Vec<String>,
}

/// Validated `.scene.json` document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneDocument {
    pub version: u32,
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<SceneNode>,
    pub edges: Vec<SceneEdge>,
    pub steps: Vec<SceneStep>,
}

/// Structured validation error returned by `rox.animation` handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnimationError {
    InvalidInput(String),
    ValidationFailed(Vec<String>),
}

impl fmt::Display for AnimationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::ValidationFailed(errors) => {
                write!(f, "scene validation failed: {}", errors.join("; "))
            }
        }
    }
}

impl std::error::Error for AnimationError {}

fn is_safe_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && raw
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn has_control_chars(value: &str) -> bool {
    value.chars().any(|ch| ch.is_control())
}

fn is_finite_in_range(val: f64, min: f64, max: f64) -> bool {
    val.is_finite() && (min..=max).contains(&val)
}

/// Validate a relative `.scene.json` path for inline `::scene` directives.
pub fn validate_scene_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 256
        || has_control_chars(trimmed)
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains(':')
        || !trimmed.to_ascii_lowercase().ends_with(".scene.json")
    {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Parse and strictly validate a `.scene.json` payload.
pub fn validate_scene_json(raw: &str) -> Result<SceneDocument, Vec<String>> {
    if raw.is_empty() || raw.len() > MAX_SCENE_BYTES {
        return Err(vec![format!(
            "sceneJson must be 1 to {MAX_SCENE_BYTES} bytes"
        )]);
    }
    let root: Value =
        serde_json::from_str(raw).map_err(|_| vec!["invalid JSON syntax".to_owned()])?;
    let Some(obj) = root.as_object() else {
        return Err(vec!["scene root must be a JSON object".to_owned()]);
    };

    let mut errors = Vec::new();
    let version = obj.get("version").and_then(Value::as_u64);
    if version != Some(1) {
        errors.push("version must be 1".to_owned());
    }
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if title.is_empty() || title.len() > 160 || has_control_chars(title) {
        errors.push("title must be 1 to 160 printable bytes".to_owned());
    }

    let width = obj.get("width").and_then(Value::as_f64).unwrap_or(640.0);
    let height = obj.get("height").and_then(Value::as_f64).unwrap_or(360.0);
    if !is_finite_in_range(width, 160.0, 2400.0) {
        errors.push("width must be between 160 and 2400".to_owned());
    }
    if !is_finite_in_range(height, 120.0, 1600.0) {
        errors.push("height must be between 120 and 1600".to_owned());
    }

    let mut nodes = Vec::new();
    let mut node_ids = BTreeSet::new();
    match obj.get("nodes").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() && arr.len() <= MAX_NODES => {
            for (idx, entry) in arr.iter().enumerate() {
                let Some(n) = entry.as_object() else {
                    errors.push(format!("nodes[{idx}] must be an object"));
                    continue;
                };
                let id = n.get("id").and_then(Value::as_str).unwrap_or_default();
                if !is_safe_id(id) {
                    errors.push(format!("nodes[{idx}].id is invalid"));
                    continue;
                }
                if !node_ids.insert(id.to_owned()) {
                    errors.push(format!("nodes[{idx}].id is duplicated"));
                    continue;
                }
                let label = n
                    .get("label")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or_default();
                if label.is_empty() || label.len() > 120 || has_control_chars(label) {
                    errors.push(format!("nodes[{idx}].label is invalid"));
                    continue;
                }
                let x = n.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let y = n.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let nw = n.get("width").and_then(Value::as_f64).unwrap_or(120.0);
                let nh = n.get("height").and_then(Value::as_f64).unwrap_or(52.0);
                if !is_finite_in_range(x, -10000.0, 10000.0)
                    || !is_finite_in_range(y, -10000.0, 10000.0)
                    || !is_finite_in_range(nw, 24.0, 800.0)
                    || !is_finite_in_range(nh, 20.0, 400.0)
                {
                    errors.push(format!("nodes[{idx}] geometry out of range"));
                    continue;
                }
                let tone = match n.get("tone").and_then(Value::as_str) {
                    None | Some("neutral") => SceneTone::Neutral,
                    Some("accent") => SceneTone::Accent,
                    Some("success") => SceneTone::Success,
                    Some("warning") => SceneTone::Warning,
                    Some("danger") => SceneTone::Danger,
                    Some(_) => {
                        errors.push(format!("nodes[{idx}].tone is invalid"));
                        continue;
                    }
                };
                nodes.push(SceneNode {
                    id: id.to_owned(),
                    label: label.to_owned(),
                    x,
                    y,
                    width: nw,
                    height: nh,
                    tone,
                });
            }
        }
        _ => errors.push(format!("nodes must contain 1 to {MAX_NODES} entries")),
    }

    let mut edges = Vec::new();
    let mut edge_ids = BTreeSet::new();
    if let Some(raw_edges) = obj.get("edges") {
        match raw_edges.as_array() {
            Some(arr) if arr.len() <= MAX_EDGES => {
                for (idx, entry) in arr.iter().enumerate() {
                    let Some(e) = entry.as_object() else {
                        errors.push(format!("edges[{idx}] must be an object"));
                        continue;
                    };
                    let id = e.get("id").and_then(Value::as_str).unwrap_or_default();
                    if !is_safe_id(id) || !edge_ids.insert(id.to_owned()) {
                        errors.push(format!("edges[{idx}].id is invalid or duplicated"));
                        continue;
                    }
                    let from = e.get("from").and_then(Value::as_str).unwrap_or_default();
                    let to = e.get("to").and_then(Value::as_str).unwrap_or_default();
                    if !node_ids.contains(from) || !node_ids.contains(to) {
                        errors.push(format!("edges[{idx}] references unknown node"));
                        continue;
                    }
                    let label = e
                        .get("label")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if label.is_some_and(|s| s.len() > 80 || has_control_chars(s)) {
                        errors.push(format!("edges[{idx}].label is invalid"));
                        continue;
                    }
                    edges.push(SceneEdge {
                        id: id.to_owned(),
                        from: from.to_owned(),
                        to: to.to_owned(),
                        label: label.map(str::to_owned),
                    });
                }
            }
            _ => errors.push(format!(
                "edges must be an array of at most {MAX_EDGES} entries"
            )),
        }
    }

    let mut steps = Vec::new();
    let mut step_ids = BTreeSet::new();
    match obj.get("steps").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() && arr.len() <= MAX_STEPS => {
            for (idx, entry) in arr.iter().enumerate() {
                let Some(s) = entry.as_object() else {
                    errors.push(format!("steps[{idx}] must be an object"));
                    continue;
                };
                let id = s.get("id").and_then(Value::as_str).unwrap_or_default();
                if !is_safe_id(id) || !step_ids.insert(id.to_owned()) {
                    errors.push(format!("steps[{idx}].id is invalid or duplicated"));
                    continue;
                }
                let step_title = s
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or_default();
                let caption = s
                    .get("caption")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or_default();
                if step_title.is_empty()
                    || step_title.len() > 120
                    || has_control_chars(step_title)
                    || caption.len() > 600
                    || has_control_chars(caption)
                {
                    errors.push(format!("steps[{idx}] title or caption invalid"));
                    continue;
                }
                let mut active_node_ids = Vec::new();
                if let Some(arr) = s.get("activeNodeIds").and_then(Value::as_array) {
                    for item in arr {
                        match item.as_str() {
                            Some(nid) if node_ids.contains(nid) => {
                                active_node_ids.push(nid.to_owned())
                            }
                            _ => errors.push(format!("steps[{idx}] references unknown node")),
                        }
                    }
                }
                let mut active_edge_ids = Vec::new();
                if let Some(arr) = s.get("activeEdgeIds").and_then(Value::as_array) {
                    for item in arr {
                        match item.as_str() {
                            Some(eid) if edge_ids.contains(eid) => {
                                active_edge_ids.push(eid.to_owned())
                            }
                            _ => errors.push(format!("steps[{idx}] references unknown edge")),
                        }
                    }
                }
                steps.push(SceneStep {
                    id: id.to_owned(),
                    title: step_title.to_owned(),
                    caption: caption.to_owned(),
                    active_node_ids,
                    active_edge_ids,
                });
            }
        }
        _ => errors.push(format!("steps must contain 1 to {MAX_STEPS} entries")),
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(SceneDocument {
        version: 1,
        title: title.to_owned(),
        width,
        height,
        nodes,
        edges,
        steps,
    })
}

/// Escape HTML special characters for safe text/attribute interpolation.
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Escape JSON for safe embedding inside a `<script type="application/json">` tag.
pub fn escape_json_for_script(json: &str) -> String {
    json.replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Export a validated `SceneDocument` as a zero-CDN standalone HTML document with strict CSP.
pub fn export_scene_html(scene: &SceneDocument, title_override: Option<&str>) -> String {
    let safe_title = escape_html(title_override.unwrap_or(&scene.title).trim());
    let serialized = serde_json::to_string(scene).unwrap_or_else(|_| "{}".to_owned());
    let payload = escape_json_for_script(&serialized);
    let csp = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none';";
    format!(
        "<!doctype html>\n\
<html lang=\"en\">\n\
<head>\n\
<meta charset=\"utf-8\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<title>{safe_title}</title>\n\
<style>body{{margin:0;padding:24px;font-family:system-ui,sans-serif;background:#111318;color:#f3f4f6;}}.frame{{max-width:960px;margin:0 auto;border:1px solid #2c313c;border-radius:12px;padding:16px;background:#181b22;}}svg{{width:100%;height:auto;display:block;border-radius:8px;background:#111318;border:1px solid #2c313c;}}.controls{{display:flex;gap:8px;align-items:center;margin-top:12px;}}button{{border:1px solid #3c4252;background:#232834;color:#f3f4f6;border-radius:8px;padding:6px 12px;}}.caption{{margin-top:12px;font-size:14px;color:#cbd5e1;}}</style>\n\
</head>\n\
<body>\n\
<div class=\"frame\">\n\
<h1>{safe_title}</h1>\n\
<svg id=\"stage\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{safe_title}\"></svg>\n\
<div class=\"controls\"><button id=\"prev\" type=\"button\">Previous</button><button id=\"next\" type=\"button\">Next</button><span id=\"counter\"></span></div>\n\
<p id=\"caption\" class=\"caption\"></p>\n\
</div>\n\
<script type=\"application/json\" id=\"scene-data\">{payload}</script>\n\
<script>(function(){{var NS=\"http://www.w3.org/2000/svg\";var scene=JSON.parse(document.getElementById(\"scene-data\").textContent||\"{{}}\");var stage=document.getElementById(\"stage\");var counter=document.getElementById(\"counter\");var caption=document.getElementById(\"caption\");var idx=0;function el(tag,attrs,text){{var n=document.createElementNS(NS,tag);Object.keys(attrs||{{}}).forEach(function(k){{n.setAttribute(k,String(attrs[k]));}});if(text!==undefined)n.textContent=text;return n;}}function render(){{while(stage.firstChild)stage.removeChild(stage.firstChild);var step=scene.steps[idx]||{{title:\"\",caption:\"\",activeNodeIds:[],activeEdgeIds:[]}};var byId={{}};scene.nodes.forEach(function(n){{byId[n.id]=n;}});scene.edges.forEach(function(e){{var a=byId[e.from],b=byId[e.to];if(!a||!b)return;var active=step.activeEdgeIds.indexOf(e.id)>=0;stage.appendChild(el(\"line\",{{x1:a.x+a.width/2,y1:a.y+a.height/2,x2:b.x+b.width/2,y2:b.y+b.height/2,stroke:active?\"#60a5fa\":\"#475569\",\"stroke-width\":active?3:1.5}}));}});scene.nodes.forEach(function(n){{var active=step.activeNodeIds.indexOf(n.id)>=0;stage.appendChild(el(\"rect\",{{x:n.x,y:n.y,width:n.width,height:n.height,rx:8,fill:active?\"#1e3a5f\":\"#1e222b\",stroke:active?\"#60a5fa\":\"#475569\",\"stroke-width\":active?2.5:1}}));stage.appendChild(el(\"text\",{{x:n.x+n.width/2,y:n.y+n.height/2+4,fill:\"#f3f4f6\",\"font-size\":12,\"text-anchor\":\"middle\"}},n.label));}});counter.textContent=(idx+1)+\" / \"+scene.steps.length;caption.textContent=step.title+\": \"+step.caption;}}document.getElementById(\"prev\").addEventListener(\"click\",function(){{idx=Math.max(0,idx-1);render();}});document.getElementById(\"next\").addEventListener(\"click\",function(){{idx=Math.min(scene.steps.length-1,idx+1);render();}});render();}})();</script>\n\
</body>\n\
</html>",
        scene.width, scene.height
    )
}

/// Validate a `.scene.json` string and return stats plus optional `::scene` directive (`toolValidate`).
pub fn tool_validate(input: &Value) -> Result<Value, AnimationError> {
    let raw = input
        .get("sceneJson")
        .and_then(Value::as_str)
        .ok_or_else(|| AnimationError::InvalidInput("missing sceneJson".to_owned()))?;
    let scene = validate_scene_json(raw).map_err(AnimationError::ValidationFailed)?;
    let directive = input
        .get("file")
        .and_then(Value::as_str)
        .and_then(validate_scene_path)
        .map(|file| {
            let height = input
                .get("height")
                .and_then(Value::as_u64)
                .map(|h| h.clamp(200, 960));
            match height {
                Some(h) => format!("::scene{{file=\"{file}\" height={h}}}"),
                None => format!("::scene{{file=\"{file}\"}}"),
            }
        });
    Ok(json!({
        "valid": true,
        "title": scene.title,
        "nodeCount": scene.nodes.len(),
        "edgeCount": scene.edges.len(),
        "stepCount": scene.steps.len(),
        "directive": directive
    }))
}

/// Export a validated `.scene.json` diagram as standalone HTML (`toolExportHtml`).
pub fn tool_export_html(input: &Value) -> Result<Value, AnimationError> {
    let raw = input
        .get("sceneJson")
        .and_then(Value::as_str)
        .ok_or_else(|| AnimationError::InvalidInput("missing sceneJson".to_owned()))?;
    let scene = validate_scene_json(raw).map_err(AnimationError::ValidationFailed)?;
    let title_override = input
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 160 && !has_control_chars(s));
    let html = export_scene_html(&scene, title_override);
    Ok(json!({
        "bytes": html.len(),
        "zeroCdn": true,
        "html": html
    }))
}
