use std::collections::{BTreeMap, BTreeSet};

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::{Deserialize, Serialize};

use crate::archive::resolve_epub_path;
use crate::error::{EpubError, Result};

const PATH_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'`')
    .add(b'#')
    .add(b'?')
    .add(b'%');

/// Bloque editable detectado dentro de un capítulo XHTML, con offsets exactos en bytes
/// para reemplazo quirúrgico sin alterar el resto del archivo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditableBlock {
    pub id: String,
    pub tag: String,
    pub class_attr: Option<String>,
    /// Posición en bytes justo después del `>` de apertura (o del `<tag.../>` si autocerrado).
    pub inner_start: usize,
    /// Posición en bytes justo antes del `</tag>` (o igual a `close_end` si autocerrado).
    pub inner_end: usize,
    /// Posición en bytes del `<` de apertura.
    pub open_start: usize,
    /// Posición en bytes después del `>` de cierre (`</tag>` o `/>`).
    pub close_end: usize,
    pub self_closing: bool,
    pub in_box: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoxStyle {
    pub tag: String,
    pub class_name: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct ParsedChapter {
    pub blocks: Vec<EditableBlock>,
    pub boxes: Vec<BoxStyle>,
}

/// Contexto para reescribir URLs relativas de vista hacia el protocolo local aislado.
type AssetCtx<'a> = Option<(&'a str, &'a str, &'a str)>; // (origin, session_id, chapter_path)

const BLOCK_TAGS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "blockquote",
    "td",
    "th",
    "figcaption",
    "dt",
    "dd",
];
const BOX_CONTAINER_TAGS: &[&str] = &["div", "aside", "blockquote", "section", "article"];
const DANGEROUS_ELEMENTS: &[&str] = &[
    "script", "iframe", "frame", "frameset", "object", "embed", "applet", "base", "noscript",
];
const ALLOWED_INLINE_TAGS: &[&str] = &[
    "b", "strong", "i", "em", "u", "s", "span", "sup", "sub", "code", "small", "mark", "a", "br",
    "img", "abbr", "cite", "q",
];

fn is_block_tag(name: &str) -> bool {
    let local = local_name(name);
    BLOCK_TAGS.contains(&local)
        || matches!(
            local,
            "div"
                | "aside"
                | "section"
                | "article"
                | "ul"
                | "ol"
                | "table"
                | "tr"
                | "thead"
                | "tbody"
                | "tfoot"
                | "figure"
                | "pre"
                | "hr"
        )
}

fn is_editable_candidate(name: &str) -> bool {
    BLOCK_TAGS.contains(&local_name(name))
}

fn is_box_tag(name: &str) -> bool {
    BOX_CONTAINER_TAGS.contains(&local_name(name))
}

fn local_name(tag: &str) -> &str {
    tag.rsplit(':').next().unwrap_or(tag)
}

fn is_valid_xml_char(c: char) -> bool {
    let u = c as u32;
    u == 0x9
        || u == 0xA
        || u == 0xD
        || (0x20..=0xD7FF).contains(&u)
        || (0xE000..=0xFFFD).contains(&u)
        || (0x10000..=0x10FFFF).contains(&u)
}

fn strip_ws_and_controls(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect()
}

/// Parsea el XHTML de un capítulo y localiza sus bloques editables y clases de cuadro.
pub fn parse_chapter_blocks(xhtml: &str) -> Result<ParsedChapter> {
    let doc = crate::archive::parse_xml_safe(xhtml)
        .map_err(|e| EpubError::XmlError(format!("XHTML inválido: {e}")))?;

    let mut blocks = Vec::new();
    let mut box_set: BTreeSet<(String, String)> = BTreeSet::new();

    if let Some(body) = doc
        .descendants()
        .find(|n| n.is_element() && local_name(n.tag_name().name()).eq_ignore_ascii_case("body"))
    {
        walk_blocks(body, xhtml, false, &mut blocks, &mut box_set);
    }

    let boxes = box_set
        .into_iter()
        .map(|(tag, class_name)| BoxStyle {
            label: format!("{tag}.{class_name}"),
            tag,
            class_name,
        })
        .collect();

    Ok(ParsedChapter { blocks, boxes })
}

fn has_child_block_element(node: roxmltree::Node<'_, '_>) -> bool {
    node.children().any(|c| {
        if !c.is_element() {
            return false;
        }
        let nm = c.tag_name().name();
        is_block_tag(nm) || has_child_block_element(c)
    })
}

fn has_non_ws_direct_text(node: roxmltree::Node<'_, '_>) -> bool {
    node.children()
        .any(|c| c.is_text() && c.text().is_some_and(|t| !t.trim().is_empty()))
}

fn walk_blocks(
    node: roxmltree::Node<'_, '_>,
    src: &str,
    in_box: bool,
    blocks: &mut Vec<EditableBlock>,
    box_set: &mut BTreeSet<(String, String)>,
) {
    for child in node.children() {
        if !child.is_element() {
            continue;
        }
        let raw_tag = child.tag_name().name();
        let lname = local_name(raw_tag).to_ascii_lowercase();
        if DANGEROUS_ELEMENTS.contains(&lname.as_str()) {
            continue;
        }
        let class_attr = child.attribute("class").map(str::to_owned);
        let child_is_box =
            is_box_tag(&lname) && class_attr.as_ref().is_some_and(|c| !c.trim().is_empty());
        if child_is_box && let Some(ref c) = class_attr {
            for cls in c.split_whitespace() {
                if !cls.is_empty() {
                    box_set.insert((lname.clone(), cls.to_owned()));
                }
            }
        }
        let now_in_box = in_box || child_is_box;

        let is_leaf_block = !has_child_block_element(child)
            && (is_editable_candidate(&lname)
                || ((lname == "div" || lname == "aside") && has_non_ws_direct_text(child)));

        if is_leaf_block
            && let Some(block) =
                compute_block_span(child, src, raw_tag, class_attr, now_in_box, blocks.len())
        {
            blocks.push(block);
            continue;
        }

        walk_blocks(child, src, now_in_box, blocks, box_set);
    }
}

fn compute_block_span(
    node: roxmltree::Node<'_, '_>,
    src: &str,
    raw_tag: &str,
    class_attr: Option<String>,
    in_box: bool,
    seq: usize,
) -> Option<EditableBlock> {
    let range = node.range();
    let slice = src.get(range.start..range.end)?;
    let open_end_rel = find_tag_end(slice)?;
    let open_tag = &slice[..=open_end_rel];
    let self_closing = open_tag.trim_end().ends_with("/>");

    let (inner_start, inner_end) = if self_closing {
        (range.end, range.end)
    } else {
        let close_start_rel = find_matching_close_tag(slice, open_end_rel + 1, raw_tag)?;
        let inner_start = range.start + open_end_rel + 1;
        let inner_end = range.start + close_start_rel;
        if inner_start > inner_end {
            return None;
        }
        (inner_start, inner_end)
    };

    Some(EditableBlock {
        id: format!("b{seq}"),
        tag: raw_tag.to_owned(),
        class_attr,
        inner_start,
        inner_end,
        open_start: range.start,
        close_end: range.end,
        self_closing,
        in_box,
    })
}

/// Busca el `</tag>` de cierre correspondiente saltando comentarios, CDATA y comillas.
fn find_matching_close_tag(slice: &str, from: usize, target_tag: &str) -> Option<usize> {
    let mut i = from;
    let mut depth = 1usize;
    let len = slice.len();

    while i < len {
        let rest = &slice[i..];
        let lt_rel = rest.find('<')?;
        let pos = i + lt_rel;
        let tag_rest = &slice[pos..];

        if tag_rest.starts_with("<!--") {
            i = tag_rest.find("-->").map(|o| pos + o + 3).unwrap_or(len);
            continue;
        }
        if tag_rest.starts_with("<![CDATA[") {
            i = tag_rest.find("]]>").map(|o| pos + o + 3).unwrap_or(len);
            continue;
        }
        if tag_rest.starts_with("<?") {
            i = tag_rest.find("?>").map(|o| pos + o + 2).unwrap_or(len);
            continue;
        }
        let gt_rel = find_tag_end(tag_rest)?;
        let body = tag_rest[1..gt_rel].trim();
        if let Some(after_slash) = body.strip_prefix('/') {
            let name = after_slash.split_whitespace().next().unwrap_or("");
            if name == target_tag {
                depth -= 1;
                if depth == 0 {
                    return Some(pos);
                }
            }
        } else if !body.ends_with('/') {
            let name = body
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            if name == target_tag {
                depth += 1;
            }
        }
        i = pos + gt_rel + 1;
    }
    None
}

/// Encuentra el índice relativo del `>` que cierra la etiqueta de apertura, respetando comillas.
fn find_tag_end(slice: &str) -> Option<usize> {
    let bytes = slice.as_bytes();
    let mut quote: Option<u8> = None;
    for (i, &b) in bytes.iter().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
    }
    None
}

/// Aplica ediciones quirúrgicas sobre el XHTML original.
/// Si `edits` está vacío o no cambia ningún bloque, devuelve `None` para preservar copia raw ZIP.
pub fn apply_block_edits(
    original_xhtml: &str,
    edits: &BTreeMap<String, String>,
) -> Result<Option<String>> {
    if edits.is_empty() {
        return Ok(None);
    }

    let parsed = parse_chapter_blocks(original_xhtml)?;
    let by_id: BTreeMap<&str, &EditableBlock> =
        parsed.blocks.iter().map(|b| (b.id.as_str(), b)).collect();

    let mut replacements: Vec<(&EditableBlock, String)> = Vec::with_capacity(edits.len());
    for (id, raw_html) in edits {
        let block = by_id
            .get(id.as_str())
            .ok_or_else(|| EpubError::BlockNotFound(id.clone()))?;
        let clean_inner = sanitize_and_serialize_block_xhtml(raw_html);
        if !block.self_closing && original_xhtml[block.inner_start..block.inner_end] == clean_inner
        {
            continue;
        }
        replacements.push((*block, clean_inner));
    }

    if replacements.is_empty() {
        return Ok(None);
    }

    replacements.sort_by_key(|(b, _)| std::cmp::Reverse((b.open_start, b.close_end)));

    let mut out = original_xhtml.to_owned();
    for (block, clean_inner) in replacements {
        if block.self_closing {
            let open_slice = &original_xhtml[block.open_start..block.close_end];
            let without_close = open_slice
                .trim_end()
                .strip_suffix("/>")
                .unwrap_or(open_slice);
            let expanded = format!("{without_close}>{clean_inner}</{}>", block.tag);
            out.replace_range(block.open_start..block.close_end, &expanded);
        } else {
            out.replace_range(block.inner_start..block.inner_end, &clean_inner);
        }
    }

    // Validar que el capítulo parcheado siga siendo XML bien formado.
    crate::archive::parse_xml_safe(&out)
        .map_err(|e| EpubError::XmlError(format!("El capítulo editado no es XML válido: {e}")))?;

    Ok(Some(out))
}

/// Construye el HTML de **solo vista/edición** para el iframe aislado (`sandbox="allow-same-origin"`,
/// sin `allow-scripts`). Nunca se guarda de vuelta al EPUB.
pub fn build_editor_view_html(
    original_xhtml: &str,
    edits: &BTreeMap<String, String>,
    asset_ctx: AssetCtx<'_>,
) -> Result<(String, ParsedChapter)> {
    let parsed = parse_chapter_blocks(original_xhtml)?;
    let doc = crate::archive::parse_xml_safe(original_xhtml)
        .map_err(|e| EpubError::XmlError(format!("XHTML inválido: {e}")))?;

    let block_map: BTreeMap<(usize, usize), &EditableBlock> = parsed
        .blocks
        .iter()
        .map(|b| ((b.open_start, b.close_end), b))
        .collect();

    let mut head_html = String::new();
    let mut body_html = String::new();
    let mut body_attrs = String::new();

    if let Some(html_node) = doc
        .descendants()
        .find(|n| n.is_element() && local_name(n.tag_name().name()).eq_ignore_ascii_case("html"))
    {
        for child in html_node.children().filter(|n| n.is_element()) {
            let ln = local_name(child.tag_name().name()).to_ascii_lowercase();
            if ln == "head" {
                render_head_sanitized(child, asset_ctx, &mut head_html);
            } else if ln == "body" {
                for attr in child.attributes() {
                    let an = attr.name();
                    if is_safe_view_attr(an, attr.value()) {
                        body_attrs.push(' ');
                        body_attrs.push_str(an);
                        body_attrs.push_str("=\"");
                        if an.eq_ignore_ascii_case("style") {
                            push_xml_escaped_attr(
                                &mut body_attrs,
                                &sanitize_css_for_view(attr.value()),
                            );
                        } else {
                            push_xml_escaped_attr(&mut body_attrs, attr.value());
                        }
                        body_attrs.push('"');
                    }
                }
                for bc in child.children() {
                    render_node_sanitized(bc, &block_map, edits, asset_ctx, false, &mut body_html);
                }
            }
        }
    }

    let editor_css = r#"
/* Estilos solo del editor: nunca se guardan en el EPUB */
[data-rpd-id] {
  overflow-wrap: break-word !important;
  word-break: break-word !important;
  cursor: text;
  min-height: 1.1em;
}
[data-rpd-id], div, aside, section, blockquote, article, p, li, td, th {
  height: auto !important;
  max-height: none !important;
  overflow: visible !important;
  white-space: normal !important;
}
[data-rpd-id]:focus {
  outline: 2px solid #2563eb !important;
  outline-offset: 2px !important;
  border-radius: 2px;
}
body {
  padding: 16px 16px 45vh 16px !important;
  box-sizing: border-box !important;
  max-width: 100% !important;
  overflow-x: hidden !important;
}
img, svg {
  max-width: 100% !important;
  height: auto !important;
}
table {
  max-width: 100% !important;
  overflow-wrap: break-word !important;
}
"#;

    let mut out = String::with_capacity(original_xhtml.len() + 1024);
    out.push_str("<!DOCTYPE html><html><head><meta charset=\"utf-8\" />");
    if let Some((origin, _, _)) = asset_ctx {
        out.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'none'; connect-src 'none'; style-src ");
        out.push_str(origin);
        out.push_str(" 'unsafe-inline'; img-src ");
        out.push_str(origin);
        out.push_str(" data:; font-src ");
        out.push_str(origin);
        out.push_str(" data:; media-src ");
        out.push_str(origin);
        out.push_str("; frame-src 'none'; form-action 'none'; base-uri 'none';\" />");
    }
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />");
    out.push_str(&head_html);
    out.push_str("<style id=\"rpd-editor-style\">");
    out.push_str(editor_css);
    out.push_str("</style></head><body");
    out.push_str(&body_attrs);
    out.push('>');
    out.push_str(&body_html);
    out.push_str("</body></html>");
    Ok((out, parsed))
}

fn rewrite_relative_for_view(raw_url: &str, asset_ctx: AssetCtx<'_>) -> String {
    let Some((origin, session_id, chapter_path)) = asset_ctx else {
        return raw_url.to_owned();
    };
    let trimmed = raw_url.trim();
    if trimmed.starts_with('#') || trimmed.to_ascii_lowercase().starts_with("data:") {
        return trimmed.to_owned();
    }
    let (base_part, suffix) = split_url_suffix(trimmed);
    if base_part.is_empty() || !is_relative_safe_url(base_part) {
        return raw_url.to_owned();
    }
    let Ok(resolved) = resolve_epub_path(chapter_path, base_part) else {
        return raw_url.to_owned();
    };
    let encoded = resolved
        .split('/')
        .map(|seg| utf8_percent_encode(seg, PATH_ENCODE_SET).to_string())
        .collect::<Vec<_>>()
        .join("/");
    format!("{origin}/{session_id}/{encoded}{suffix}")
}

fn split_url_suffix(url: &str) -> (&str, &str) {
    let q = url.find('?');
    let h = url.find('#');
    let idx = match (q, h) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return (url, ""),
    };
    (&url[..idx], &url[idx..])
}

fn render_head_sanitized(head: roxmltree::Node<'_, '_>, asset_ctx: AssetCtx<'_>, out: &mut String) {
    for child in head.children().filter(|n| n.is_element()) {
        let ln = local_name(child.tag_name().name()).to_ascii_lowercase();
        match ln.as_str() {
            "title" => {
                out.push_str("<title>");
                if let Some(t) = child.text() {
                    push_xml_escaped_text(out, t);
                }
                out.push_str("</title>");
            }
            "link" => {
                let rel = child.attribute("rel").unwrap_or("").to_ascii_lowercase();
                let href = child.attribute("href").unwrap_or("");
                if rel.contains("stylesheet") && is_relative_safe_url(href) {
                    let view_href = rewrite_relative_for_view(href, asset_ctx);
                    out.push_str("<link rel=\"stylesheet\" href=\"");
                    push_xml_escaped_attr(out, &view_href);
                    out.push_str("\" />");
                }
            }
            "style" => {
                let css: String = child.children().filter_map(|c| c.text()).collect();
                let safe_css = sanitize_css_for_view(&css);
                out.push_str("<style>");
                out.push_str(&safe_css);
                out.push_str("</style>");
            }
            _ => {}
        }
    }
}

fn render_node_sanitized(
    node: roxmltree::Node<'_, '_>,
    block_map: &BTreeMap<(usize, usize), &EditableBlock>,
    edits: &BTreeMap<String, String>,
    asset_ctx: AssetCtx<'_>,
    inside_editable: bool,
    out: &mut String,
) {
    if node.is_text() {
        if let Some(t) = node.text() {
            push_xml_escaped_text(out, t);
        }
        return;
    }
    if !node.is_element() {
        return;
    }

    let raw_tag = node.tag_name().name();
    let ln = local_name(raw_tag).to_ascii_lowercase();
    if DANGEROUS_ELEMENTS.contains(&ln.as_str()) || matches!(ln.as_str(), "meta" | "link") {
        return;
    }
    if ln == "style" {
        let css: String = node.children().filter_map(|c| c.text()).collect();
        out.push_str("<style>");
        out.push_str(&sanitize_css_for_view(&css));
        out.push_str("</style>");
        return;
    }

    let key = (node.range().start, node.range().end);
    let editable = block_map.get(&key).copied();
    let now_inside_editable = inside_editable || editable.is_some();

    out.push('<');
    out.push_str(&ln);
    for attr in node.attributes() {
        let an = attr.name();
        let an_lower = an.to_ascii_lowercase();
        let val = attr.value();

        // Preservar href/src original dentro de bloques editables para no perder rutas ni #fragment al guardar.
        if now_inside_editable && ln == "a" && an_lower == "href" {
            if is_safe_saved_link(val, false) {
                out.push_str(" data-rpd-orig-href=\"");
                push_xml_escaped_attr(out, val);
                out.push('"');
            }
            if val.trim_start().starts_with('#') || is_relative_safe_url(val) {
                let view_val = rewrite_relative_for_view(val, asset_ctx);
                out.push_str(" href=\"");
                push_xml_escaped_attr(out, &view_val);
                out.push('"');
            }
            continue;
        }
        if now_inside_editable && ln == "img" && an_lower == "src" {
            if is_safe_saved_link(val, true) {
                out.push_str(" data-rpd-orig-src=\"");
                push_xml_escaped_attr(out, val);
                out.push('"');
            }
            if is_relative_safe_url(val) {
                let view_val = rewrite_relative_for_view(val, asset_ctx);
                out.push_str(" src=\"");
                push_xml_escaped_attr(out, &view_val);
                out.push('"');
            }
            continue;
        }

        if !is_safe_view_attr(an, val) {
            continue;
        }
        out.push(' ');
        out.push_str(an);
        out.push_str("=\"");
        if an_lower == "style" {
            push_xml_escaped_attr(out, &sanitize_css_for_view(val));
        } else if matches!(an_lower.as_str(), "src" | "href" | "xlink:href" | "poster") {
            let view_val = rewrite_relative_for_view(val, asset_ctx);
            push_xml_escaped_attr(out, &view_val);
        } else {
            push_xml_escaped_attr(out, val);
        }
        out.push('"');
    }
    if let Some(b) = editable {
        out.push_str(" data-rpd-id=\"");
        out.push_str(&b.id);
        out.push_str("\" contenteditable=\"true\"");
        if b.in_box {
            out.push_str(" data-rpd-box=\"1\"");
        }
    }

    if is_void_tag(&ln) {
        out.push_str(" />");
        return;
    }
    out.push('>');

    if let Some(b) = editable
        && let Some(edited_raw) = edits.get(&b.id)
    {
        let clean = sanitize_and_serialize_block_xhtml(edited_raw);
        out.push_str(&render_saved_inline_for_view(&clean, asset_ctx));
        out.push_str("</");
        out.push_str(&ln);
        out.push('>');
        return;
    }

    for child in node.children() {
        render_node_sanitized(child, block_map, edits, asset_ctx, now_inside_editable, out);
    }
    out.push_str("</");
    out.push_str(&ln);
    out.push('>');
}

/// Cuando se recarga un capítulo con ediciones ya guardadas en el diario,
/// reescribe URLs internas de `<img>`/`<a>` para la vista preservando `data-rpd-orig-*`.
fn render_saved_inline_for_view(clean_xhtml: &str, asset_ctx: AssetCtx<'_>) -> String {
    if asset_ctx.is_none() || (!clean_xhtml.contains("src=") && !clean_xhtml.contains("href=")) {
        return clean_xhtml.to_owned();
    }
    let wrapped = format!("<rpd-wrap>{clean_xhtml}</rpd-wrap>");
    let Ok(doc) = crate::archive::parse_xml_safe(&wrapped) else {
        return clean_xhtml.to_owned();
    };
    let root = doc.root_element();
    let empty_blocks = BTreeMap::new();
    let empty_edits = BTreeMap::new();
    let mut out = String::with_capacity(clean_xhtml.len() + 64);
    for child in root.children() {
        render_node_sanitized(
            child,
            &empty_blocks,
            &empty_edits,
            asset_ctx,
            true,
            &mut out,
        );
    }
    out
}

fn is_void_tag(ln: &str) -> bool {
    matches!(
        ln,
        "br" | "hr" | "img" | "meta" | "link" | "col" | "source" | "wbr"
    )
}

fn is_safe_view_attr(name: &str, value: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("on")
        || lower == "srcdoc"
        || lower == "srcset"
        || lower == "formaction"
        || lower == "action"
        || lower == "xmlns"
        || lower.starts_with("xmlns:")
        || lower == "contenteditable"
        || lower == "data-rpd-id"
        || lower == "data-rpd-orig-href"
        || lower == "data-rpd-orig-src"
    {
        return false;
    }
    if matches!(
        lower.as_str(),
        "src" | "href" | "xlink:href" | "poster" | "background"
    ) {
        let cleaned = strip_ws_and_controls(value);
        if lower == "href" && cleaned.starts_with('#') {
            return true;
        }
        return is_relative_safe_url(value);
    }
    true
}

/// Permite solo rutas relativas internas o `data:image/{png,jpeg,jpg,gif,webp};` (sin SVG).
pub fn is_relative_safe_url(url: &str) -> bool {
    let cleaned = strip_ws_and_controls(url);
    if cleaned.is_empty() {
        return false;
    }
    let lower = cleaned.to_ascii_lowercase();
    if lower.starts_with("data:image/png;")
        || lower.starts_with("data:image/jpeg;")
        || lower.starts_with("data:image/jpg;")
        || lower.starts_with("data:image/gif;")
        || lower.starts_with("data:image/webp;")
    {
        return true;
    }
    if lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:")
        || lower.starts_with("http:")
        || lower.starts_with("https:")
        || lower.starts_with("//")
        || lower.starts_with("ftp:")
        || lower.starts_with("file:")
        || lower.starts_with("content:")
        || lower.starts_with("mailto:")
    {
        return false;
    }
    if let Some(colon) = cleaned.find(':') {
        let slash = cleaned.find('/').unwrap_or(cleaned.len());
        if colon < slash {
            return false;
        }
    }
    true
}

/// Neutraliza escapes `</style`, `@import`, `url(http...)`, `image-set(...)`, `expression(...)`
/// en CSS de vista. No modifica los archivos `.css` guardados dentro del EPUB.
pub fn sanitize_css_for_view(css: &str) -> String {
    // Decodificar escapes CSS (`u\72l(...)`, `@\69mport`, `<\2f style>`) primero
    // y después neutralizar cualquier `</` para impedir cerrar `<style>` en HTML5.
    let raw_decoded = decode_css_escapes(css);
    let mut deescaped = String::with_capacity(raw_decoded.len());
    let mut rest = raw_decoded.as_str();
    while let Some(idx) = rest.find("</") {
        deescaped.push_str(&rest[..idx]);
        deescaped.push_str("<\\/");
        rest = &rest[idx + 2..];
    }
    deescaped.push_str(rest);
    let lower = deescaped.to_ascii_lowercase();
    let bytes = deescaped.as_bytes();
    let lbytes = lower.as_bytes();

    let mut result = String::with_capacity(deescaped.len());
    let mut i = 0;

    while i < bytes.len() {
        if lbytes[i..].starts_with(b"@import") {
            let end = lower[i..]
                .find(';')
                .or_else(|| lower[i..].find('}'))
                .map(|off| i + off + 1)
                .unwrap_or(bytes.len());
            result.push_str("/* import bloqueado */");
            i = end;
            continue;
        }
        if lbytes[i..].starts_with(b"expression(") {
            let end = find_closing_paren(&deescaped, i + 10)
                .or_else(|| lower[i..].find(';').map(|o| i + o))
                .unwrap_or(bytes.len());
            result.push_str("none");
            i = end;
            continue;
        }
        if lbytes[i..].starts_with(b"image-set(") || lbytes[i..].starts_with(b"-webkit-image-set(")
        {
            let open_rel = lower[i..].find('(').unwrap_or(0);
            let end = find_closing_paren(&deescaped, i + open_rel)
                .or_else(|| lower[i..].find(';').map(|o| i + o))
                .unwrap_or(bytes.len());
            result.push_str("none");
            i = end;
            continue;
        }
        if lbytes[i..].starts_with(b"url(") {
            if let Some(end) = find_closing_paren(&deescaped, i + 3) {
                let inner = deescaped[i + 4..end - 1]
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'');
                if is_relative_safe_url(inner) {
                    result.push_str(&deescaped[i..end]);
                } else {
                    result.push_str("none");
                }
                i = end;
            } else {
                let end = lower[i..]
                    .find(';')
                    .or_else(|| lower[i..].find('}'))
                    .map(|o| i + o)
                    .unwrap_or(bytes.len());
                result.push_str("none");
                i = end;
            }
            continue;
        }
        let ch = deescaped[i..].chars().next().unwrap_or('\0');
        result.push(ch);
        i += ch.len_utf8();
    }

    result
}

fn decode_css_escapes(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let chars: Vec<char> = css.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            // Conservar `<\/` que evita cerrar `<style>` en HTML5.
            if i + 1 < chars.len() && chars[i + 1] == '/' {
                out.push('\\');
                out.push('/');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut hex = String::new();
            while j < chars.len() && hex.len() < 6 && chars[j].is_ascii_hexdigit() {
                hex.push(chars[j]);
                j += 1;
            }
            if !hex.is_empty() {
                if let Ok(code) = u32::from_str_radix(&hex, 16)
                    && let Some(ch) = char::from_u32(code).filter(|&c| is_valid_xml_char(c))
                {
                    out.push(ch);
                }
                if j < chars.len() && chars[j].is_ascii_whitespace() {
                    j += 1;
                }
                i = j;
                continue;
            }
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn find_closing_paren(s: &str, open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for (rel, ch) in s[open_idx..].char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '(' => depth += 1,
            None if ch == ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_idx + rel + 1);
                }
            }
            None => {}
        }
    }
    None
}

/// Convierte el HTML interno devuelto por `contenteditable` en XHTML estricto y seguro:
/// - Restaura `data-rpd-orig-href`/`data-rpd-orig-src` y evita filtrar URLs internas `repub.localhost`.
/// - Lista blanca de etiquetas inline y atributos seguros (`xml:lang`, `dir`, `epub:type`, `role`, `aria-label`, `style` sanitizado).
/// - Cierra etiquetas mal anidadas o huérfanas para garantizar XML 1.0 bien formado.
/// - Filtra chars ilegales XML 1.0 y convierte `&nbsp;` a `&#160;`.
pub fn sanitize_and_serialize_block_xhtml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut stack: Vec<String> = Vec::new();
    let mut skip_depth: Option<String> = None;
    let mut pos = 0;
    let len = input.len();

    while pos < len {
        let rest = &input[pos..];
        let Some(lt_rel) = rest.find('<') else {
            if skip_depth.is_none() {
                push_sanitized_html_text(&mut out, rest);
            }
            break;
        };
        if lt_rel > 0 && skip_depth.is_none() {
            push_sanitized_html_text(&mut out, &rest[..lt_rel]);
        }
        let tag_start = pos + lt_rel;
        let tag_rest = &input[tag_start..];
        if tag_rest.starts_with("<!--") {
            let end = tag_rest
                .find("-->")
                .map(|o| tag_start + o + 3)
                .unwrap_or(len);
            pos = end;
            continue;
        }
        let Some(gt_rel) = find_tag_end(tag_rest) else {
            if skip_depth.is_none() {
                push_sanitized_html_text(&mut out, tag_rest);
            }
            break;
        };
        let tag_body = &tag_rest[1..gt_rel];
        pos = tag_start + gt_rel + 1;

        let trimmed = tag_body.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(after_slash) = trimmed.strip_prefix('/') {
            let name = after_slash
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if let Some(ref sd) = skip_depth {
                if sd == &name {
                    skip_depth = None;
                }
                continue;
            }
            if let Some(idx) = stack.iter().rposition(|t| t == &name) {
                while stack.len() > idx {
                    let t = stack.pop().unwrap();
                    out.push_str("</");
                    out.push_str(&t);
                    out.push('>');
                }
            } else if matches!(name.as_str(), "div" | "p")
                && !out.is_empty()
                && !out.ends_with("<br />")
            {
                out.push_str("<br />");
            }
            continue;
        }

        let self_close = trimmed.ends_with('/');
        let core = if self_close {
            trimmed[..trimmed.len() - 1].trim_end()
        } else {
            trimmed
        };
        let mut split_idx = core.len();
        for (i, ch) in core.char_indices() {
            if ch.is_whitespace() {
                split_idx = i;
                break;
            }
        }
        let name = local_name(&core[..split_idx]).to_ascii_lowercase();
        let attrs_str = &core[split_idx..];

        if skip_depth.is_some() {
            continue;
        }
        if matches!(
            name.as_str(),
            "script" | "style" | "iframe" | "object" | "embed"
        ) {
            if !self_close {
                skip_depth = Some(name);
            }
            continue;
        }

        if !ALLOWED_INLINE_TAGS.contains(&name.as_str()) {
            if matches!(name.as_str(), "div" | "p") && !out.is_empty() && !out.ends_with("<br />") {
                out.push_str("<br />");
            }
            continue;
        }

        if is_void_tag(&name) || self_close {
            out.push('<');
            out.push_str(&name);
            append_safe_inline_attrs(&mut out, &name, attrs_str);
            out.push_str(" />");
        } else {
            out.push('<');
            out.push_str(&name);
            append_safe_inline_attrs(&mut out, &name, attrs_str);
            out.push('>');
            stack.push(name);
        }
    }

    while let Some(t) = stack.pop() {
        out.push_str("</");
        out.push_str(&t);
        out.push('>');
    }

    out
}

fn append_safe_inline_attrs(out: &mut String, tag: &str, attrs_str: &str) {
    let bytes = attrs_str.as_bytes();
    let mut i = 0;
    let mut orig_href: Option<String> = None;
    let mut orig_src: Option<String> = None;
    let mut raw_href: Option<String> = None;
    let mut raw_src: Option<String> = None;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let name = attrs_str[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vs = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let v = &attrs_str[vs..i];
                if i < bytes.len() {
                    i += 1;
                }
                v
            } else {
                let vs = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                &attrs_str[vs..i]
            }
        } else {
            ""
        };

        let decoded = decode_basic_entities(value);
        match (tag, name.as_str()) {
            ("a", "data-rpd-orig-href") => orig_href = Some(decoded),
            ("a", "href") => raw_href = Some(decoded),
            ("img", "data-rpd-orig-src") => orig_src = Some(decoded),
            ("img", "src") => raw_src = Some(decoded),
            _ => {
                let allowed = match tag {
                    "a" => matches!(
                        name.as_str(),
                        "title"
                            | "id"
                            | "class"
                            | "lang"
                            | "xml:lang"
                            | "dir"
                            | "role"
                            | "epub:type"
                            | "aria-label"
                            | "style"
                    ),
                    "img" => matches!(
                        name.as_str(),
                        "alt"
                            | "title"
                            | "width"
                            | "height"
                            | "class"
                            | "id"
                            | "role"
                            | "aria-label"
                            | "style"
                    ),
                    _ => matches!(
                        name.as_str(),
                        "class"
                            | "title"
                            | "id"
                            | "lang"
                            | "xml:lang"
                            | "dir"
                            | "role"
                            | "epub:type"
                            | "aria-label"
                            | "style"
                    ),
                };
                if !allowed {
                    continue;
                }
                let final_val = if name == "style" {
                    sanitize_css_for_view(&decoded)
                } else {
                    decoded
                };
                out.push(' ');
                out.push_str(&name);
                out.push_str("=\"");
                push_xml_escaped_attr(out, &final_val);
                out.push('"');
            }
        }
    }

    if tag == "a"
        && let Some(url) = orig_href.or(raw_href)
        && !url
            .to_ascii_lowercase()
            .starts_with("http://repub.localhost/")
        && is_safe_saved_link(&url, false)
    {
        out.push_str(" href=\"");
        push_xml_escaped_attr(out, &url);
        out.push('"');
    }
    if tag == "img"
        && let Some(url) = orig_src.or(raw_src)
        && !url
            .to_ascii_lowercase()
            .starts_with("http://repub.localhost/")
        && is_safe_saved_link(&url, true)
    {
        out.push_str(" src=\"");
        push_xml_escaped_attr(out, &url);
        out.push('"');
    }
}

fn is_safe_saved_link(url: &str, is_src: bool) -> bool {
    let cleaned = strip_ws_and_controls(url);
    if cleaned.is_empty() {
        return false;
    }
    if is_src {
        return is_relative_safe_url(url);
    }
    let lower = cleaned.to_ascii_lowercase();
    if lower.starts_with('#')
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
    {
        return true;
    }
    is_relative_safe_url(url)
}

fn push_sanitized_html_text(out: &mut String, text: &str) {
    let decoded = decode_basic_entities(text);
    push_xml_escaped_text(out, &decoded);
}

fn decode_basic_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        if let Some(amp) = rest.find('&') {
            out.push_str(&rest[..amp]);
            let after = &rest[amp + 1..];
            if let Some(semi) = after.find(';').filter(|&idx| idx <= 12) {
                let ent = &after[..semi];
                let replaced = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{00A0}'),
                    "mdash" => Some('\u{2014}'),
                    "ndash" => Some('\u{2013}'),
                    "hellip" => Some('\u{2026}'),
                    "laquo" => Some('\u{00AB}'),
                    "raquo" => Some('\u{00BB}'),
                    "ldquo" => Some('\u{201C}'),
                    "rdquo" => Some('\u{201D}'),
                    "lsquo" => Some('\u{2018}'),
                    "rsquo" => Some('\u{2019}'),
                    "copy" => Some('\u{00A9}'),
                    "reg" => Some('\u{00AE}'),
                    "trade" => Some('\u{2122}'),
                    "deg" => Some('\u{00B0}'),
                    "times" => Some('\u{00D7}'),
                    "divide" => Some('\u{00F7}'),
                    "plusmn" => Some('\u{00B1}'),
                    "euro" => Some('\u{20AC}'),
                    "cent" => Some('\u{00A2}'),
                    "pound" => Some('\u{00A3}'),
                    "middot" => Some('\u{00B7}'),
                    "bull" => Some('\u{2022}'),
                    "iexcl" => Some('\u{00A1}'),
                    "iquest" => Some('\u{00BF}'),
                    "aacute" => Some('á'),
                    "eacute" => Some('é'),
                    "iacute" => Some('í'),
                    "oacute" => Some('ó'),
                    "uacute" => Some('ú'),
                    "ntilde" => Some('ñ'),
                    "uuml" => Some('ü'),
                    "Aacute" => Some('Á'),
                    "Eacute" => Some('É'),
                    "Iacute" => Some('Í'),
                    "Oacute" => Some('Ó'),
                    "Uacute" => Some('Ú'),
                    "Ntilde" => Some('Ñ'),
                    "Uuml" => Some('Ü'),
                    _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                        u32::from_str_radix(&ent[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                            .filter(|&c| is_valid_xml_char(c))
                    }
                    _ if ent.starts_with('#') => ent[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .filter(|&c| is_valid_xml_char(c)),
                    _ => None,
                };
                if let Some(ch) = replaced {
                    out.push(ch);
                    i += amp + 1 + semi + 1;
                    continue;
                }
            }
            out.push('&');
            i += amp + 1;
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}

fn push_xml_escaped_text(out: &mut String, s: &str) {
    for ch in s.chars() {
        if !is_valid_xml_char(ch) {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{00A0}' => out.push_str("&#160;"),
            _ => out.push(ch),
        }
    }
}

fn push_xml_escaped_attr(out: &mut String, s: &str) {
    for ch in s.chars() {
        if !is_valid_xml_char(ch) {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
}
