use std::collections::{BTreeMap, HashMap};
use std::fs::File;

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::archive::{
    MAX_SINGLE_ENTRY_BYTES, find_opf_path, read_entry_bounded, resolve_epub_path,
};
use crate::error::{EpubError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestItem {
    pub id: String,
    pub path: String,
    pub media_type: String,
    pub properties: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterInfo {
    pub index: usize,
    pub idref: String,
    pub path: String,
    pub title: String,
    pub media_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookPackage {
    pub opf_path: String,
    pub epub_version: String,
    pub title: String,
    pub language: String,
    pub is_fixed_layout: bool,
    pub manifest: BTreeMap<String, ManifestItem>,
    pub spine: Vec<ChapterInfo>,
}

pub fn parse_package(archive: &mut ZipArchive<File>) -> Result<BookPackage> {
    let opf_path = find_opf_path(archive)?;
    let opf_bytes = read_entry_bounded(archive, &opf_path, 4 * 1024 * 1024)?;
    let opf_xml = std::str::from_utf8(&opf_bytes)
        .map_err(|e| EpubError::MissingPackage(format!("OPF no UTF-8: {e}")))?;
    let doc = crate::archive::parse_xml_safe(opf_xml)
        .map_err(|e| EpubError::MissingPackage(format!("OPF XML inválido: {e}")))?;

    let pkg = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "package")
        .ok_or_else(|| EpubError::MissingPackage("falta <package>".into()))?;

    let epub_version = pkg.attribute("version").unwrap_or("3.0").to_owned();
    let mut title = String::new();
    let mut language = String::new();
    let mut is_fixed_layout = false;
    let mut manifest_by_id: HashMap<String, ManifestItem> = HashMap::new();
    let mut manifest_by_path: BTreeMap<String, ManifestItem> = BTreeMap::new();
    let mut toc_ncx_id: Option<String> = None;
    let mut nav_path: Option<String> = None;
    let mut ncx_path: Option<String> = None;
    let mut spine_idrefs: Vec<String> = Vec::new();

    for node in pkg.children() {
        if !node.is_element() {
            continue;
        }
        match node.tag_name().name() {
            "metadata" => {
                for m in node.children().filter(|n| n.is_element()) {
                    match m.tag_name().name() {
                        "title" if title.is_empty() => {
                            if let Some(t) = m.text() {
                                title = t.trim().to_owned();
                            }
                        }
                        "language" if language.is_empty() => {
                            if let Some(l) = m.text() {
                                language = l.trim().to_owned();
                            }
                        }
                        "meta" => {
                            let prop = m.attribute("property").unwrap_or("");
                            if prop == "rendition:layout"
                                && m.text().map(str::trim) == Some("pre-paginated")
                            {
                                is_fixed_layout = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
            "manifest" => {
                for item in node
                    .children()
                    .filter(|n| n.is_element() && n.tag_name().name() == "item")
                {
                    let Some(id) = item.attribute("id") else {
                        continue;
                    };
                    let Some(href) = item.attribute("href") else {
                        continue;
                    };
                    let media_type = item.attribute("media-type").unwrap_or("").to_owned();
                    let properties = item.attribute("properties").unwrap_or("").to_owned();
                    let resolved = resolve_epub_path(&opf_path, href)?;
                    let mi = ManifestItem {
                        id: id.to_owned(),
                        path: resolved.clone(),
                        media_type: media_type.clone(),
                        properties: properties.clone(),
                    };
                    if properties.split_whitespace().any(|p| p == "nav") {
                        nav_path = Some(resolved.clone());
                    }
                    if media_type == "application/x-dtbncx+xml" {
                        ncx_path = Some(resolved.clone());
                    }
                    manifest_by_id.insert(id.to_owned(), mi.clone());
                    manifest_by_path.insert(resolved, mi);
                }
            }
            "spine" => {
                toc_ncx_id = node.attribute("toc").map(str::to_owned);
                for ir in node
                    .children()
                    .filter(|n| n.is_element() && n.tag_name().name() == "itemref")
                {
                    if let Some(idref) = ir.attribute("idref") {
                        spine_idrefs.push(idref.to_owned());
                    }
                }
            }
            _ => {}
        }
    }

    if is_fixed_layout {
        return Err(EpubError::FixedLayoutUnsupported);
    }

    if let Some(toc_id) = toc_ncx_id
        && let Some(item) = manifest_by_id.get(&toc_id)
    {
        ncx_path = Some(item.path.clone());
    }

    let mut titles_by_path: HashMap<String, String> = HashMap::new();
    if let Some(ref np) = nav_path
        && let Ok(bytes) =
            read_entry_bounded(archive, np, MAX_SINGLE_ENTRY_BYTES.min(4 * 1024 * 1024))
        && let Ok(xml) = std::str::from_utf8(&bytes)
    {
        parse_nav_titles(np, xml, &mut titles_by_path);
    }
    if titles_by_path.is_empty()
        && let Some(ref cp) = ncx_path
        && let Ok(bytes) =
            read_entry_bounded(archive, cp, MAX_SINGLE_ENTRY_BYTES.min(4 * 1024 * 1024))
        && let Ok(xml) = std::str::from_utf8(&bytes)
    {
        parse_ncx_titles(cp, xml, &mut titles_by_path);
    }

    let mut spine = Vec::with_capacity(spine_idrefs.len());
    for (idx, idref) in spine_idrefs.into_iter().enumerate() {
        let item = manifest_by_id
            .get(&idref)
            .ok_or_else(|| EpubError::MissingPackage(format!("idref no encontrado: {idref}")))?;
        let chapter_title = titles_by_path
            .get(&item.path)
            .cloned()
            .unwrap_or_else(|| format!("Capítulo {}", idx + 1));
        spine.push(ChapterInfo {
            index: idx,
            idref,
            path: item.path.clone(),
            title: chapter_title,
            media_type: item.media_type.clone(),
        });
    }

    if spine.is_empty() {
        return Err(EpubError::MissingPackage("spine vacío".into()));
    }

    Ok(BookPackage {
        opf_path,
        epub_version,
        title: if title.is_empty() {
            "Sin título".into()
        } else {
            title
        },
        language,
        is_fixed_layout,
        manifest: manifest_by_path,
        spine,
    })
}

fn parse_nav_titles(nav_path: &str, xml: &str, out: &mut HashMap<String, String>) {
    let Ok(doc) = crate::archive::parse_xml_safe(xml) else {
        return;
    };
    for a in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "a")
    {
        let Some(href) = a.attribute("href") else {
            continue;
        };
        let Ok(resolved) = resolve_epub_path(nav_path, href) else {
            continue;
        };
        let text: String = a
            .descendants()
            .filter_map(|d| d.text())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            out.entry(resolved).or_insert(text);
        }
    }
}

fn parse_ncx_titles(ncx_path: &str, xml: &str, out: &mut HashMap<String, String>) {
    let Ok(doc) = crate::archive::parse_xml_safe(xml) else {
        return;
    };
    for np in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "navPoint")
    {
        let label = np
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "navLabel")
            .and_then(|nl| {
                nl.descendants()
                    .find(|n| n.is_element() && n.tag_name().name() == "text")
            })
            .and_then(|t| t.text())
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        let src = np
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "content")
            .and_then(|c| c.attribute("src"));
        if let Some(s) = src
            && let Ok(resolved) = resolve_epub_path(ncx_path, s)
            && !label.is_empty()
        {
            out.entry(resolved).or_insert(label);
        }
    }
}
