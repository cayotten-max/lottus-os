//! Local `AppStream` (`swcatalog` / `archlinux-appstream-data` & Flatpak `AppStream`) parser,
//! safe HTML description sanitizer, and prioritized icon resolver with persistent local caching
//! (`#![forbid(unsafe_code)]`).

use std::collections::HashMap;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use roxmltree::Document;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{StoreError, StoreResult};

/// Maximum downloaded icon file size accepted into `~/.cache/lottus-store/icons/` (2 MiB).
pub const MAX_ICON_CACHE_BYTES: usize = 2 * 1024 * 1024;

/// Maximum downloaded screenshot file size accepted into `~/.cache/lottus-store/screenshots/` (6 MiB).
pub const MAX_SCREENSHOT_CACHE_BYTES: usize = 6 * 1024 * 1024;

/// Default Arch Linux `AppStream` metadata directory (`archlinux-appstream-data`).
pub const ARCH_SWCATALOG_ROOT: &str = "/usr/share/swcatalog";

/// Parsed `AppStream` component metadata for a native Arch/CachyOS package or Flatpak app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStreamComponent {
    /// `AppStream` component ID (e.g. `com.obsproject.Studio` or `org.kde.kdenlive.desktop`).
    pub app_id: String,
    /// Associated system `pacman` package name (present in `archlinux-appstream-data`).
    pub pkgname: Option<String>,
    /// Human-readable application name.
    pub name: String,
    /// Short one-line summary.
    pub summary: String,
    /// Clean plain-text description with HTML stripped into readable paragraphs.
    pub description: String,
    /// Developer / vendor name.
    pub developer: String,
    /// SPDX project license string.
    pub license: Option<String>,
    /// Raw Freedesktop categories (`Game`, `AudioVideo`, `Graphics`, etc.).
    pub categories: Vec<String>,
    /// Resolved absolute path to a local `AppStream` cached icon (128x128 or 64x64).
    pub local_icon_path: Option<PathBuf>,
    /// Freedesktop stock icon theme name (e.g. `obs`, `kdenlive`).
    pub stock_icon: Option<String>,
    /// Remote icon URL when advertised in `AppStream` metadata.
    pub remote_icon_url: Option<String>,
    /// Screenshot URLs advertised by `AppStream`.
    pub screenshots: Vec<String>,
    /// Catalog origin (e.g. `archlinux-arch-extra`, `flathub`).
    pub origin: String,
}

/// Indexed local `AppStream` catalog allowing O(1) lookup by `pkgname` or `app_id`.
#[derive(Debug, Default, Clone)]
pub struct LocalAppStreamIndex {
    /// All parsed desktop-application components.
    pub components: Vec<AppStreamComponent>,
    /// Map from `pkgname` (lowercase) to index in `components`.
    by_pkgname: HashMap<String, usize>,
    /// Map from `app_id` (both exact and without `.desktop`, lowercase) to index in `components`.
    by_app_id: HashMap<String, usize>,
}

impl LocalAppStreamIndex {
    /// Inserts a component into the index while preserving earlier higher-priority entries.
    pub fn insert(&mut self, comp: AppStreamComponent) {
        let idx = self.components.len();
        let norm_id = comp.app_id.to_ascii_lowercase();
        let stripped = norm_id
            .strip_suffix(".desktop")
            .unwrap_or(&norm_id)
            .to_owned();
        if let Some(pkg) = &comp.pkgname {
            self.by_pkgname
                .entry(pkg.to_ascii_lowercase())
                .or_insert(idx);
        }
        self.by_app_id.entry(norm_id).or_insert(idx);
        self.by_app_id.entry(stripped).or_insert(idx);
        self.components.push(comp);
    }

    /// Looks up a component by `pacman` package name.
    pub fn find_by_pkgname(&self, pkg: &str) -> Option<&AppStreamComponent> {
        self.by_pkgname
            .get(&pkg.to_ascii_lowercase())
            .and_then(|&idx| self.components.get(idx))
    }

    /// Looks up a component by AppStream/Flatpak ID (with or without `.desktop`).
    pub fn find_by_app_id(&self, app_id: &str) -> Option<&AppStreamComponent> {
        let lower = app_id.to_ascii_lowercase();
        let stripped = lower.strip_suffix(".desktop").unwrap_or(&lower);
        self.by_app_id
            .get(&lower)
            .or_else(|| self.by_app_id.get(stripped))
            .and_then(|&idx| self.components.get(idx))
    }

    /// Returns the total number of indexed desktop applications.
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Returns `true` when the index contains no components.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

/// Maps raw Freedesktop / `AppStream` categories into one of the 9 Lottus Store category slugs.
pub fn map_freedesktop_categories_to_slug(categories: &[String]) -> &'static str {
    for raw in categories {
        match raw.trim().to_ascii_lowercase().as_str() {
            "emulator" => return "emulation",
            "game" | "games" => return "games",
            "audio" | "music" | "midi" | "mixer" | "sequencer" => return "audio",
            "audiovideo" | "video" | "player" | "recorder" | "tv" => return "media",
            "graphics" | "2dgraphics" | "3dgraphics" | "photography" | "rastergraphics"
            | "vectorgraphics" => return "creative",
            "webbrowser" => return "browsers",
            "chat" | "instantmessaging" | "email" | "ircclient" | "telephony" | "network" => {
                return "communication";
            }
            "development" | "ide" | "science" | "education" | "artificialintelligence" => {
                return "dev_ai";
            }
            _ => {}
        }
    }
    "utilities"
}

/// Sanitizes AppStream/Flathub HTML descriptions into clean multi-paragraph plain text with
/// bullet points (`•`) and ZERO raw HTML tags or unescaped entities.
pub fn sanitize_appstream_html(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut normalized = String::with_capacity(trimmed.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in trimmed.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag_name = tag_buf
                    .trim()
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let is_closing = tag_buf.trim().starts_with('/');
                match (is_closing, tag_name.as_str()) {
                    (false, "li") => {
                        if !normalized.ends_with('\n') && !normalized.is_empty() {
                            normalized.push('\n');
                        }
                        normalized.push_str("• ");
                    }
                    (true, "p" | "div" | "ul" | "ol" | "h1" | "h2" | "h3" | "h4") => {
                        normalized.push_str("\n\n");
                    }
                    (false, "br") | (true, "li") => {
                        normalized.push('\n');
                    }
                    _ => {}
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else {
            normalized.push(ch);
        }
    }

    let decoded = decode_basic_entities(&normalized);

    // Clean whitespace line-by-line while preserving intentional paragraph breaks.
    let mut out_lines: Vec<String> = Vec::new();
    let mut blank_streak = 0usize;
    for line in decoded.lines() {
        let collapsed: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            blank_streak += 1;
            if blank_streak == 1 && !out_lines.is_empty() {
                out_lines.push(String::new());
            }
        } else {
            blank_streak = 0;
            out_lines.push(collapsed);
        }
    }
    while out_lines.last().is_some_and(String::is_empty) {
        out_lines.pop();
    }
    out_lines.join("\n")
}

fn decode_basic_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
}

fn preferred_localized_text(parent: roxmltree::Node<'_, '_>, tag: &str) -> Option<String> {
    let mut fallback: Option<String> = None;
    let mut pt_match: Option<String> = None;
    for child in parent
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == tag)
    {
        let lang = child
            .attribute(("http://www.w3.org/XML/1998/namespace", "lang"))
            .or_else(|| child.attribute("lang"));
        let Some(value) = child.text().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        match lang {
            Some("pt_BR" | "pt-BR") => return Some(value.to_owned()),
            Some("pt") if pt_match.is_none() => pt_match = Some(value.to_owned()),
            None if fallback.is_none() => fallback = Some(value.to_owned()),
            _ => {}
        }
    }
    pt_match.or(fallback)
}

fn extract_description_text(comp: roxmltree::Node<'_, '_>) -> String {
    let mut fallback_node = None;
    let mut pt_node = None;
    for child in comp
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "description")
    {
        let lang = child
            .attribute(("http://www.w3.org/XML/1998/namespace", "lang"))
            .or_else(|| child.attribute("lang"));
        match lang {
            Some("pt_BR" | "pt-BR") => return flatten_xml_description(child),
            Some("pt") if pt_node.is_none() => pt_node = Some(child),
            None if fallback_node.is_none() => fallback_node = Some(child),
            _ => {}
        }
    }
    pt_node
        .or(fallback_node)
        .map(flatten_xml_description)
        .unwrap_or_default()
}

fn flatten_xml_description(node: roxmltree::Node<'_, '_>) -> String {
    let mut blocks: Vec<String> = Vec::new();
    for child in node.children() {
        if child.is_element() {
            match child.tag_name().name() {
                "ul" | "ol" => {
                    let mut items = Vec::new();
                    for li in child
                        .children()
                        .filter(|n| n.is_element() && n.tag_name().name() == "li")
                    {
                        let t = collect_node_text(li);
                        if !t.is_empty() {
                            items.push(format!("• {t}"));
                        }
                    }
                    if !items.is_empty() {
                        blocks.push(items.join("\n"));
                    }
                }
                _ => {
                    let t = collect_node_text(child);
                    if !t.is_empty() {
                        blocks.push(t);
                    }
                }
            }
        } else if let Some(raw) = child.text() {
            let clean = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            if !clean.is_empty() {
                blocks.push(clean);
            }
        }
    }
    blocks.join("\n\n")
}

fn collect_node_text(node: roxmltree::Node<'_, '_>) -> String {
    let mut buf = String::new();
    for desc in node.descendants() {
        if let Some(t) = desc.text() {
            buf.push_str(t);
            buf.push(' ');
        }
    }
    buf.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn resolve_cached_appstream_icon(icons_root: Option<&Path>, filename: &str) -> Option<PathBuf> {
    let root = icons_root?;
    let clean = Path::new(filename).file_name()?.to_str()?;
    for size in ["128x128", "64x64", "48x48"] {
        let candidate = root.join(size).join(clean);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn extract_component_icons(
    comp: roxmltree::Node<'_, '_>,
    icons_root: Option<&Path>,
) -> (Option<PathBuf>, Option<String>, Option<String>) {
    let mut local_icon_path: Option<PathBuf> = None;
    let mut stock_icon: Option<String> = None;
    let mut remote_icon_url: Option<String> = None;
    for icon in comp
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "icon")
    {
        let Some(val) = icon.text().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        match icon.attribute("type").unwrap_or("stock") {
            "cached" if local_icon_path.is_none() => {
                local_icon_path = resolve_cached_appstream_icon(icons_root, val);
            }
            "local" if local_icon_path.is_none() => {
                let p = PathBuf::from(val);
                if p.is_file() {
                    local_icon_path = Some(p);
                }
            }
            "stock" if stock_icon.is_none() => {
                stock_icon = Some(val.to_owned());
            }
            "remote" if remote_icon_url.is_none() && val.starts_with("https://") => {
                remote_icon_url = Some(val.to_owned());
            }
            _ => {}
        }
    }
    (local_icon_path, stock_icon, remote_icon_url)
}

fn extract_component_screenshots(comp: roxmltree::Node<'_, '_>) -> Vec<String> {
    let mut screenshots = Vec::new();
    if let Some(ss_parent) = comp
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "screenshots")
    {
        for ss in ss_parent
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "screenshot")
        {
            for img in ss
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "image")
            {
                if let Some(url) = img.text().map(str::trim)
                    && url.starts_with("https://")
                {
                    screenshots.push(url.to_owned());
                    break;
                }
            }
            if screenshots.len() >= 6 {
                break;
            }
        }
    }
    screenshots
}

/// Parses an `AppStream` XML string into [`AppStreamComponent`] entries, resolving cached icons
/// against `icons_root` (e.g. `/usr/share/swcatalog/icons/archlinux-arch-extra`).
pub fn parse_appstream_xml(
    xml: &str,
    icons_root: Option<&Path>,
    default_origin: &str,
) -> StoreResult<Vec<AppStreamComponent>> {
    let doc = Document::parse(xml).map_err(|err| StoreError::Parse {
        source_name: "AppStream XML",
        message: err.to_string(),
    })?;

    let root = doc.root_element();
    let origin = root
        .attribute("origin")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_origin)
        .to_owned();

    let mut out = Vec::new();
    for comp in root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "component")
    {
        let comp_type = comp.attribute("type").unwrap_or("generic");
        if !matches!(comp_type, "desktop-application" | "desktop") {
            continue;
        }
        let Some(app_id) = comp
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "id")
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let pkgname = comp
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "pkgname")
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        let name = preferred_localized_text(comp, "name").unwrap_or_else(|| app_id.to_owned());
        let summary = preferred_localized_text(comp, "summary").unwrap_or_default();
        let description = extract_description_text(comp);
        let developer = preferred_localized_text(comp, "developer_name")
            .or_else(|| {
                comp.children()
                    .find(|n| n.is_element() && n.tag_name().name() == "developer")
                    .and_then(|dev| preferred_localized_text(dev, "name"))
            })
            .unwrap_or_else(|| origin.clone());
        let license = comp
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "project_license")
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        let mut categories = Vec::new();
        if let Some(cats) = comp
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "categories")
        {
            for c in cats
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "category")
            {
                if let Some(t) = c.text().map(str::trim).filter(|s| !s.is_empty()) {
                    categories.push(t.to_owned());
                }
            }
        }

        let (local_icon_path, stock_icon, remote_icon_url) =
            extract_component_icons(comp, icons_root);
        let screenshots = extract_component_screenshots(comp);

        out.push(AppStreamComponent {
            app_id: app_id.to_owned(),
            pkgname,
            name,
            summary,
            description,
            developer,
            license,
            categories,
            local_icon_path,
            stock_icon,
            remote_icon_url,
            screenshots,
            origin: origin.clone(),
        });
    }

    Ok(out)
}

/// Reads and parses a `.xml` or `.xml.gz` `AppStream` catalog file.
pub fn load_appstream_file(
    file_path: &Path,
    icons_root: Option<&Path>,
    default_origin: &str,
) -> StoreResult<Vec<AppStreamComponent>> {
    let raw_bytes = fs::read(file_path).map_err(|err| {
        StoreError::Backend(format!("Falha ao ler {}: {err}", file_path.display()))
    })?;
    let xml_str = if file_path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"))
    {
        let mut decoder = GzDecoder::new(&raw_bytes[..]);
        let mut s = String::new();
        decoder
            .read_to_string(&mut s)
            .map_err(|err| StoreError::Parse {
                source_name: "AppStream gzip",
                message: err.to_string(),
            })?;
        s
    } else {
        String::from_utf8(raw_bytes).map_err(|err| StoreError::Parse {
            source_name: "AppStream UTF-8",
            message: err.to_string(),
        })?
    };

    parse_appstream_xml(&xml_str, icons_root, default_origin)
}

/// Loads all local `AppStream` catalogs from Arch (`swcatalog`) and Flatpak (`appstream`) roots.
pub fn load_local_appstream_index(
    swcatalog_root: &Path,
    flatpak_roots: &[PathBuf],
) -> LocalAppStreamIndex {
    let mut index = LocalAppStreamIndex::default();

    // 1. Flatpak local AppStream (system & user)
    for fp_root in flatpak_roots {
        let appstream_dir = fp_root.join("appstream");
        if let Ok(remotes) = fs::read_dir(&appstream_dir) {
            for remote in remotes.flatten() {
                let remote_name = remote.file_name().to_string_lossy().to_string();
                let active = remote.path().join("x86_64/active");
                let xml_gz = active.join("appstream.xml.gz");
                let icons_dir = active.join("icons");
                if xml_gz.is_file()
                    && let Ok(comps) = load_appstream_file(&xml_gz, Some(&icons_dir), &remote_name)
                {
                    for c in comps {
                        index.insert(c);
                    }
                }
            }
        }
    }

    // 2. Arch Linux `archlinux-appstream-data` (`/usr/share/swcatalog/xml/*.xml.gz`)
    let xml_dir = swcatalog_root.join("xml");
    let icons_base = swcatalog_root.join("icons");
    if let Ok(entries) = fs::read_dir(&xml_dir) {
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        for file in files {
            let stem = file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("archlinux");
            let origin = stem
                .trim_end_matches(".gz")
                .trim_end_matches(".xml")
                .to_owned();
            let icons_root = icons_base.join(&origin);
            let icons_opt = icons_root.is_dir().then_some(icons_root.as_path());
            if let Ok(comps) = load_appstream_file(&file, icons_opt, &origin) {
                for c in comps {
                    index.insert(c);
                }
            }
        }
    }

    index
}

/// Resolves an icon theme name (e.g. `obs`, `applications-games`, `com.obsproject.Studio`)
/// against installed Linux icon themes (`WhiteSur-purple-dark` → `hicolor` → `pixmaps`).
pub fn resolve_theme_icon_path(icon_name: &str, icon_roots: &[PathBuf]) -> Option<PathBuf> {
    let clean = icon_name.trim();
    if clean.is_empty() || clean.contains("..") || clean.contains('/') || clean.contains('\\') {
        return None;
    }
    let rel_dirs = [
        "WhiteSur-purple-dark/apps/scalable",
        "WhiteSur-purple-dark/apps/48",
        "WhiteSur-purple-dark/categories/scalable",
        "hicolor/scalable/apps",
        "hicolor/256x256/apps",
        "hicolor/128x128/apps",
        "hicolor/64x64/apps",
        "hicolor/48x48/apps",
        "breeze-dark/apps/48",
        "breeze-dark/apps/64",
    ];
    for root in icon_roots {
        for sub in rel_dirs {
            let dir = root.join(sub);
            for ext in ["svg", "png"] {
                let candidate = dir.join(format!("{clean}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        // Also check direct pixmaps directory if passed
        for ext in ["svg", "png"] {
            let candidate = root.join(format!("{clean}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Computes a safe, deterministic cache filename inside `cache_dir` for a remote icon or screenshot URL.
pub fn cache_file_path_for_url(cache_dir: &Path, key: &str, url: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    hasher.update(b"|");
    hasher.update(url.as_bytes());
    let digest = format!("{:x}", hasher.finalize());
    let short = &digest[..24];
    let lower = url.to_ascii_lowercase();
    let ext = if lower.contains(".svg") {
        "svg"
    } else if lower.contains(".webp") {
        "webp"
    } else if lower.contains(".jpg") || lower.contains(".jpeg") {
        "jpg"
    } else {
        "png"
    };
    cache_dir.join(format!("{short}.{ext}"))
}

/// Validates HTTP `Content-Type` and payload length before persisting a cached image to disk.
pub fn validate_cached_image_response(
    content_type: Option<&str>,
    bytes: &[u8],
    max_bytes: usize,
) -> StoreResult<()> {
    if bytes.is_empty() {
        return Err(StoreError::Backend("Imagem vazia recebida".to_owned()));
    }
    if bytes.len() > max_bytes {
        return Err(StoreError::Backend(format!(
            "Imagem excede o limite seguro ({} bytes > {max_bytes} bytes)",
            bytes.len()
        )));
    }
    if let Some(ct) = content_type {
        let mime = ct
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let ok = mime.starts_with("image/") || mime == "application/octet-stream";
        if !ok {
            return Err(StoreError::Backend(format!(
                "Content-Type inválido para ícone/imagem: '{ct}'"
            )));
        }
    }
    Ok(())
}

/// Converts a filesystem path into a QML-safe `file://` URL string.
pub fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

/// Checks prioritized icon resolution:
/// 1. Local `AppStream` cached icon (`swcatalog` / `flatpak` `AppStream`)
/// 2. Persistent `~/.cache/lottus-store/icons/` file (if already cached)
/// 3. Installed system icon theme (`WhiteSur-purple-dark` / `hicolor` / `pixmaps`)
/// 4. Returns `None` (caller downloads remote icon into cache or QML shows purple monogram fallback)
pub fn resolve_prioritized_local_icon(
    appstream: Option<&AppStreamComponent>,
    cache_dir: &Path,
    cache_key: &str,
    remote_url: Option<&str>,
    theme_icon_candidates: &[&str],
    icon_roots: &[PathBuf],
) -> Option<PathBuf> {
    if let Some(as_comp) = appstream
        && let Some(p) = &as_comp.local_icon_path
        && p.is_file()
    {
        return Some(p.clone());
    }

    if let Some(url) = remote_url {
        let cached = cache_file_path_for_url(cache_dir, cache_key, url);
        if cached.is_file() {
            return Some(cached);
        }
    }

    for candidate in theme_icon_candidates {
        if let Some(found) = resolve_theme_icon_path(candidate, icon_roots) {
            return Some(found);
        }
    }

    if let Some(as_comp) = appstream
        && let Some(stock) = &as_comp.stock_icon
        && let Some(found) = resolve_theme_icon_path(stock, icon_roots)
    {
        return Some(found);
    }

    None
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    #[test]
    fn html_sanitizer_strips_tags_and_preserves_readable_paragraphs_and_bullets() {
        let html = r"<p>Free &amp; open source software for <b>video</b> capturing.</p>
        <p>Features:</p>
        <ul>
            <li>High performance real time &lt;HDR&gt; mixing.</li>
            <li>Wayland &quot;PipeWire&quot; capture.<br/>Low latency.</li>
        </ul>";

        let clean = sanitize_appstream_html(html);
        assert!(!clean.contains('<') || clean.contains("<HDR>"));
        assert!(!clean.contains("<p>"));
        assert!(!clean.contains("<li>"));
        assert!(!clean.contains("<b>"));
        assert!(clean.contains("Free & open source software for video capturing."));
        assert!(clean.contains("• High performance real time <HDR> mixing."));
        assert!(clean.contains("Wayland \"PipeWire\" capture."));
    }

    #[test]
    fn gzipped_appstream_parser_resolves_arch_pkgname_icons_and_localized_text() {
        let tmp = std::env::temp_dir().join("lottus-appstream-unit-test");
        let _ = fs::remove_dir_all(&tmp);
        let xml_dir = tmp.join("xml");
        let icon_dir = tmp.join("icons/archlinux-arch-extra/128x128");
        fs::create_dir_all(&xml_dir).expect("mkdir xml");
        fs::create_dir_all(&icon_dir).expect("mkdir icons");
        fs::write(
            icon_dir.join("obs-studio_com.obsproject.Studio.png"),
            b"\x89PNG",
        )
        .expect("write icon");

        let sample_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<components version="0.14" origin="archlinux-arch-extra">
  <component type="desktop-application">
    <id>com.obsproject.Studio.desktop</id>
    <pkgname>obs-studio</pkgname>
    <name>OBS Studio</name>
    <summary>Free, open source software for live streaming</summary>
    <summary xml:lang="pt_BR">Software livre para gravação e transmissão</summary>
    <description>
      <p>Record and stream in 4K HDR.</p>
      <ul><li>NVENC support</li><li>PipeWire audio</li></ul>
    </description>
    <developer_name>OBS Project</developer_name>
    <project_license>GPL-2.0-or-later</project_license>
    <icon type="cached" width="128" height="128">obs-studio_com.obsproject.Studio.png</icon>
    <icon type="stock">com.obsproject.Studio</icon>
    <categories><category>AudioVideo</category><category>Recorder</category></categories>
    <screenshots>
      <screenshot type="default"><image>https://example.org/obs.png</image></screenshot>
    </screenshots>
  </component>
</components>"#;

        let gz_path = xml_dir.join("archlinux-arch-extra.xml.gz");
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(sample_xml.as_bytes()).expect("gzip write");
        let compressed = enc.finish().expect("gzip finish");
        fs::write(&gz_path, compressed).expect("write xml.gz");

        let index = load_local_appstream_index(&tmp, &[]);
        assert_eq!(index.len(), 1);
        let obs = index
            .find_by_pkgname("obs-studio")
            .expect("found by pkgname");
        assert_eq!(obs.summary, "Software livre para gravação e transmissão");
        assert!(obs.description.contains("• NVENC support"));
        assert!(obs.local_icon_path.as_ref().is_some_and(|p| p.is_file()));
        assert_eq!(obs.screenshots, vec!["https://example.org/obs.png"]);
        assert!(index.find_by_app_id("com.obsproject.Studio").is_some());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn icon_resolution_follows_priority_and_validates_content_type_and_size() {
        let tmp = std::env::temp_dir().join("lottus-icon-priority-test");
        let _ = fs::remove_dir_all(&tmp);
        let cache_dir = tmp.join("cache");
        let icons_dir = tmp.join("icons");
        let theme_apps = icons_dir.join("WhiteSur-purple-dark/apps/scalable");
        fs::create_dir_all(&cache_dir).expect("mkdir cache");
        fs::create_dir_all(&theme_apps).expect("mkdir theme");

        let theme_svg = theme_apps.join("vlc.svg");
        fs::write(&theme_svg, b"<svg/>").expect("write svg");

        // 1. Theme fallback when not cached
        let found = resolve_prioritized_local_icon(
            None,
            &cache_dir,
            "org.videolan.VLC",
            Some("https://dl.flathub.org/media/vlc.png"),
            &["vlc"],
            std::slice::from_ref(&icons_dir),
        );
        assert_eq!(found.as_deref(), Some(theme_svg.as_path()));

        // 2. Persistent cache beats theme icon once downloaded
        let cached = cache_file_path_for_url(
            &cache_dir,
            "org.videolan.VLC",
            "https://dl.flathub.org/media/vlc.png",
        );
        fs::write(&cached, b"\x89PNG").expect("write cached png");
        let found2 = resolve_prioritized_local_icon(
            None,
            &cache_dir,
            "org.videolan.VLC",
            Some("https://dl.flathub.org/media/vlc.png"),
            &["vlc"],
            std::slice::from_ref(&icons_dir),
        );
        assert_eq!(found2.as_deref(), Some(cached.as_path()));

        // 3. Content-Type & size validation
        assert!(validate_cached_image_response(Some("image/png"), b"\x89PNG", 1024).is_ok());
        assert!(validate_cached_image_response(Some("text/html"), b"<html>", 1024).is_err());
        assert!(validate_cached_image_response(Some("image/png"), &[0u8; 2048], 1024).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }
}
