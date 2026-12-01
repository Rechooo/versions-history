wit_bindgen::generate!({ path: "wit", world: "panel-plugin" });

use craft::plugin::types::{Datum, FieldFailure, PluginError, Value as Cell};
use craft::plugin::ui::{
    self, ButtonSpec, Column, Declarations, DockZone, Layout, Node, PanelSpec, SelectionMode,
    SplitSpec, TableSpec, UiEvent, Widget,
};
use craft::plugin::{clock, commands, files, forms, user_storage};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const PANEL_ID: &str = "versions";
const GRANT_NAME: &str = "versions";
const TZ_OFFSET_KEY: &str = "tz_offset_minutes";
const MAX_NAME_CHARS: usize = 120;
const MAX_NOTE_CHARS: usize = 500;
const NOTE_WRAP_WIDTH: usize = 26;
const MAX_NOTE_LINES: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VersionEntry {
    id: String,
    version_number: u64,
    name: String,
    note: String,
    saved_at_unix_s: u64,
    saved_at: String,
    file: String,
    #[serde(default)]
    hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VersionIndex {
    product_name: String,
    folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_path: Option<String>,
    next_version: u64,
    versions: Vec<VersionEntry>,
}

struct ProductInfo {
    display_name: String,
    folder: String,
    source_path: Option<String>,
}

struct Plugin;

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value =
            serde_json::from_str(&params).map_err(|e| invalid("params", e))?;

        match entry.as_str() {
            "open-panel" => {
                let product = resolve_product()?;
                let index = load_index(&product)?;
                populate_panel(&index, None)?;
                ui::show_panel(PANEL_ID, true)?;
                Ok(json!({
                    "product": product.display_name,
                    "folder": product.folder,
                    "count": visible_count(&index),
                })
                .to_string())
            }
            "refresh" => {
                let product = resolve_product()?;
                let index = load_index(&product)?;
                populate_panel(&index, None)?;
                Ok(json!({
                    "product": product.display_name,
                    "folder": product.folder,
                    "count": visible_count(&index),
                })
                .to_string())
            }
            "select-version" => {
                let product = resolve_product()?;
                let index = load_index(&product)?;
                let row_id = params["row"]
                    .as_str()
                    .or_else(|| params["id"].as_str())
                    .filter(|s| !s.trim().is_empty());
                let selected = row_id
                    .and_then(|id| index.versions.iter().find(|v| !v.hidden && v.id == id));
                let note_text = selected.map(|v| v.note.clone()).unwrap_or_default();

                // Update ONLY /note_lines via set_data (NEVER clear_data!) so SolidCraft's
                // table row selection stays intact for Open and Edit buttons.
                let mut cells = Vec::with_capacity(MAX_NOTE_LINES * 2);
                push_note_line_cells(&mut cells, selected, true);
                ui::set_data(PANEL_ID, &cells)?;

                Ok(json!({
                    "row": row_id,
                    "note": note_text,
                })
                .to_string())
            }
            "prompt-save" => {
                let product = resolve_product()?;
                let index = load_index(&product)?;
                let next_v = next_safe_version_number(&index);
                let default_name = format!("{} v{}", product.display_name, next_v);
                forms::open(
                    "save-version",
                    &json!({
                        "name": "",
                        "note": ""
                    })
                    .to_string(),
                )?;
                Ok(json!({
                    "product": product.display_name,
                    "suggested_name": default_name,
                })
                .to_string())
            }
            "quick-save" => {
                if is_preview()? {
                    return Ok(json!({"preview": true}).to_string());
                }
                do_save_version("", "")
            }
            "save-version" => {
                if is_preview()? {
                    return Ok(json!({"preview": true}).to_string());
                }
                let raw_name = params["name"].as_str().unwrap_or("");
                let raw_note = params["note"].as_str().unwrap_or("");
                do_save_version(raw_name, raw_note)
            }
            "open-version" => {
                if is_preview()? {
                    return Ok(json!({"preview": true}).to_string());
                }
                let product = resolve_product()?;
                let index = load_index(&product)?;

                let row_id = selected_row_id(&params)?;
                let found = index
                    .versions
                    .iter()
                    .find(|v| !v.hidden && v.id == row_id)
                    .ok_or_else(|| {
                        invalid("row", format!("Saved version `{row_id}` was not found."))
                    })?;

                let grant_path = format!("grant:{GRANT_NAME}/{}", found.file);
                commands::run(
                    "doc.open",
                    &json!({
                        "path": grant_path,
                        "read_only": true
                    })
                    .to_string(),
                )?;

                populate_panel(&index, Some(&found.id))?;
                ui::show_panel(PANEL_ID, true)?;

                Ok(json!({
                    "opened": true,
                    "read_only": true,
                    "id": found.id,
                    "name": found.name,
                    "file": found.file,
                })
                .to_string())
            }
            "edit-version" => {
                let product = resolve_product()?;
                let index = load_index(&product)?;

                let row_id = selected_row_id(&params)?;
                let found = index
                    .versions
                    .iter()
                    .find(|v| !v.hidden && v.id == row_id)
                    .ok_or_else(|| {
                        invalid("row", format!("Saved version `{row_id}` was not found."))
                    })?;

                forms::open(
                    "update-version",
                    &json!({
                        "id": found.id,
                        "name": found.name,
                        "note": found.note,
                        "remove": false,
                    })
                    .to_string(),
                )?;

                Ok(json!({
                    "editing": found.id,
                })
                .to_string())
            }
            "update-version" => {
                if is_preview()? {
                    return Ok(json!({"preview": true}).to_string());
                }
                let product = resolve_product()?;
                let mut index = load_index(&product)?;

                let id = selected_row_id(&params)?;
                let remove = params["remove"].as_bool().unwrap_or(false);
                let entry_mut = index
                    .versions
                    .iter_mut()
                    .find(|v| !v.hidden && v.id == id)
                    .ok_or_else(|| invalid("id", format!("Saved version `{id}` was not found.")))?;

                if remove {
                    // Soft-hide: never deletes the .sc file or destroys metadata.
                    entry_mut.hidden = true;
                    save_index(&index)?;
                    populate_panel(&index, None)?;
                    return Ok(json!({
                        "removed": id,
                        "count": visible_count(&index),
                    })
                    .to_string());
                }

                let clean_name = sanitize_single_line(
                    params["name"].as_str().unwrap_or(""),
                    MAX_NAME_CHARS,
                );
                entry_mut.name = if clean_name.is_empty() {
                    format!("{} v{}", product.display_name, entry_mut.version_number)
                } else {
                    clean_name
                };
                entry_mut.note = sanitize_single_line(
                    params["note"].as_str().unwrap_or(""),
                    MAX_NOTE_CHARS,
                );

                let updated_id = entry_mut.id.clone();
                let updated_name = entry_mut.name.clone();
                let updated_note = entry_mut.note.clone();

                save_index(&index)?;
                populate_panel(&index, Some(&updated_id))?;

                Ok(json!({
                    "id": updated_id,
                    "name": updated_name,
                    "note": updated_note,
                })
                .to_string())
            }
            "set-timezone" => {
                if is_preview()? {
                    return Ok(json!({"preview": true}).to_string());
                }
                let hours = params["tz_offset_hours"]
                    .as_f64()
                    .ok_or_else(|| invalid("tz_offset_hours", "Enter a number between -12 and 14."))?;
                if !(-12.0..=14.0).contains(&hours) {
                    return Err(invalid(
                        "tz_offset_hours",
                        "Timezone offset must be between -12 and 14 hours.",
                    ));
                }
                let minutes = (hours * 60.0).round() as i64;
                user_storage::set(TZ_OFFSET_KEY, &json!(minutes).to_string())?;

                let product = resolve_product()?;
                let index = load_index(&product)?;
                populate_panel(&index, None)?;

                Ok(json!({
                    "tz_offset_hours": (minutes as f64) / 60.0,
                    "tz_offset_minutes": minutes,
                })
                .to_string())
            }
            _ => Err(invalid("entry", format!("no entry `{entry}`"))),
        }
    }
}

impl exports::craft::plugin::ui_provider::Guest for Plugin {
    fn describe() -> Declarations {
        let button = |label: &str, entry: &str| ButtonSpec {
            label: label.into(),
            icon: None,
            entry: entry.into(),
        };
        let column = |key: &str, label: &str| Column {
            key: key.into(),
            label: label.into(),
            unit: None,
        };
        let versions_table = TableSpec {
            bind: "/versions".into(),
            row_id: "id".into(),
            columns: vec![
                column("name", "Version"),
                column("saved_at", "Saved"),
            ],
            select: SelectionMode::Single,
            on_select: Some("select-version".into()),
            on_edit: Some("open-version".into()),
        };
        let note_table = TableSpec {
            bind: "/note_lines".into(),
            row_id: "id".into(),
            columns: vec![column("text", "Note")],
            select: SelectionMode::None,
            on_select: None,
            on_edit: None,
        };
        let nodes = vec![
            Node {
                widget: Widget::Group(vec![1, 2]),
            },
            Node {
                widget: Widget::Toolbar(vec![
                    button("Save", "prompt-save"),
                    button("Open", "open-version"),
                    button("Edit", "edit-version"),
                ]),
            },
            Node {
                widget: Widget::Split(SplitSpec {
                    vertical: true,
                    first: 3,
                    second: 4,
                }),
            },
            Node {
                widget: Widget::Table(versions_table),
            },
            Node {
                widget: Widget::Table(note_table),
            },
        ];
        let panel = PanelSpec {
            id: PANEL_ID.into(),
            title: "Versions".into(),
            zones: vec![DockZone::Right, DockZone::Left, DockZone::Bottom],
            layout: Layout { root: 0, nodes },
        };
        Declarations {
            ui_version: 1,
            panels: vec![panel],
            workspaces: vec![],
        }
    }

    fn on_event(_event: UiEvent) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}

fn do_save_version(raw_name: &str, raw_note: &str) -> Result<String, PluginError> {
    let product = resolve_product()?;
    let mut index = load_index(&product)?;

    let version_number = next_safe_version_number(&index);
    let clean_name = sanitize_single_line(raw_name, MAX_NAME_CHARS);
    let name = if clean_name.is_empty() {
        format!("{} v{}", product.display_name, version_number)
    } else {
        clean_name
    };
    let note = sanitize_single_line(raw_note, MAX_NOTE_CHARS);

    let raw_now = clock::now();
    let unix_s = normalize_unix_seconds(raw_now);
    let tz_mins = read_tz_offset_minutes();
    let saved_at = format_utc_datetime(unix_s, tz_mins);

    let id = format!("v{version_number}");
    // Include UTC timestamp in the filename so a new snapshot can NEVER collide with or
    // overwrite an older .sc file on disk even if versions.json were ever recreated.
    let file = if unix_s > 0 {
        let stamp = format_filename_stamp(unix_s);
        format!("{}__v{:03}__{stamp}.sc", product.folder, version_number)
    } else {
        format!("{}__v{:03}.sc", product.folder, version_number)
    };
    let grant_path = format!("grant:{GRANT_NAME}/{file}");

    // Deliberately omit `overwrite: true` so SolidCraft refuses to clobber an existing file.
    commands::run(
        "file.save",
        &json!({
            "path": grant_path
        })
        .to_string(),
    )?;

    let entry_record = VersionEntry {
        id: id.clone(),
        version_number,
        name: name.clone(),
        note: note.clone(),
        saved_at_unix_s: unix_s,
        saved_at: saved_at.clone(),
        file: file.clone(),
        hidden: false,
    };

    index.product_name = product.display_name.clone();
    index.folder = product.folder.clone();
    if index.source_path.is_none() {
        index.source_path = product.source_path.clone();
    }
    index.versions.push(entry_record);
    index.next_version = version_number + 1;

    save_index(&index)?;
    populate_panel(&index, Some(&id))?;
    ui::show_panel(PANEL_ID, true)?;

    Ok(json!({
        "id": id,
        "version_number": version_number,
        "name": name,
        "note": note,
        "saved_at": saved_at,
        "file": file,
        "count": visible_count(&index),
    })
    .to_string())
}

fn next_safe_version_number(index: &VersionIndex) -> u64 {
    let max_seen = index
        .versions
        .iter()
        .map(|v| v.version_number)
        .max()
        .unwrap_or(0);
    index.next_version.max(max_seen + 1).max(1)
}

fn visible_count(index: &VersionIndex) -> usize {
    index.versions.iter().filter(|v| !v.hidden).count()
}

fn selected_row_id<'a>(params: &'a Value) -> Result<&'a str, PluginError> {
    params["row"]
        .as_str()
        .or_else(|| params["id"].as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| invalid("row", "Select a saved version in the table first."))
}

fn is_preview() -> Result<bool, PluginError> {
    let raw = commands::run("plugin.preview", "{}")?;
    let val: Value = serde_json::from_str(&raw).map_err(|e| invalid("plugin.preview", e))?;
    Ok(val["preview"].as_bool().unwrap_or(false))
}

fn read_tz_offset_minutes() -> i64 {
    match user_storage::get(TZ_OFFSET_KEY) {
        Ok(Some(raw)) => serde_json::from_str::<i64>(&raw)
            .unwrap_or(0)
            .clamp(-720, 840),
        _ => 0,
    }
}

fn resolve_product() -> Result<ProductInfo, PluginError> {
    let info_raw = commands::run("doc.info", "{}")?;
    let info: Value = serde_json::from_str(&info_raw).map_err(|e| invalid("doc.info", e))?;

    if let Some(full_path) = info["path"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        let stem = extract_stem(full_path);

        // Case 1: User opened one of our own snapshots (`<folder>__v001...sc`).
        if let Some(snapshot_folder) = extract_snapshot_folder(&stem) {
            let display_name = peek_product_name(&snapshot_folder)
                .unwrap_or_else(|| snapshot_folder.clone());
            return Ok(ProductInfo {
                display_name,
                folder: snapshot_folder,
                source_path: None,
            });
        }

        // Case 2: Normal saved design file.
        let display_name = if stem.is_empty() {
            "Untitled".to_string()
        } else {
            stem
        };
        let norm_path = normalize_path_for_compare(full_path);
        let base_slug = sanitize_folder_name(&display_name);
        let dir_hash = short_hash(&parent_dir_normalized(full_path));
        let scoped_slug = format!("{base_slug}-{dir_hash}");

        let folder = if index_exists(&scoped_slug)? {
            scoped_slug
        } else if let Some(legacy) = try_read_index_file(&base_slug)? {
            match legacy.source_path.as_deref() {
                None => base_slug,
                Some(p) if normalize_path_for_compare(p) == norm_path => base_slug,
                Some(_) => scoped_slug,
            }
        } else {
            scoped_slug
        };

        return Ok(ProductInfo {
            display_name,
            folder,
            source_path: Some(norm_path),
        });
    }

    // Case 3: Unsaved design (no path yet).
    let inspect_raw = commands::run(
        "document.inspect",
        &json!({"timeline": false, "bodies": false}).to_string(),
    )?;
    let inspect: Value =
        serde_json::from_str(&inspect_raw).map_err(|e| invalid("document.inspect", e))?;
    let doc_name = inspect["name"].as_str().unwrap_or("").trim();
    let display_name = if !doc_name.is_empty() {
        extract_snapshot_folder(doc_name).unwrap_or_else(|| doc_name.to_string())
    } else {
        "Untitled".to_string()
    };
    let folder = sanitize_folder_name(&display_name);

    Ok(ProductInfo {
        display_name,
        folder,
        source_path: None,
    })
}

fn extract_stem(path: &str) -> String {
    let file_name = path
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .unwrap_or(path)
        .trim();
    for ext in [".solidcraft", ".sc", ".json"] {
        if let Some(stripped) = file_name.strip_suffix(ext) {
            return stripped.trim().to_string();
        }
    }
    file_name.to_string()
}

/// If `stem` matches `<folder>__v<digits>` or `<folder>__v<digits>__<stamp>`, returns `<folder>`.
fn extract_snapshot_folder(stem: &str) -> Option<String> {
    let (base, rest) = stem.split_once("__v")?;
    if base.is_empty() || rest.is_empty() {
        return None;
    }
    let digits_part = rest.split("__").next().unwrap_or("");
    if !digits_part.is_empty() && digits_part.chars().all(|c| c.is_ascii_digit()) {
        Some(base.to_string())
    } else {
        None
    }
}

fn parent_dir_normalized(path: &str) -> String {
    let norm = normalize_path_for_compare(path);
    match norm.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => String::new(),
    }
}

fn normalize_path_for_compare(path: &str) -> String {
    path.trim().replace('\\', "/").to_ascii_lowercase()
}

/// 6-hex-character FNV-1a hash (stable, zero dependencies).
fn short_hash(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in input.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:06x}", hash & 0x00ff_ffff)
}

fn sanitize_folder_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len().min(48));
    let mut last_dash = false;
    for ch in name.chars() {
        if out.len() >= 48 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if (ch == '-' || ch.is_whitespace()) && !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        if name.trim().is_empty() {
            "untitled".to_string()
        } else {
            format!("design-{}", short_hash(name.trim()))
        }
    } else {
        trimmed
    }
}

fn sanitize_single_line(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for ch in text.trim().chars() {
        let mapped = if ch.is_control() { ' ' } else { ch };
        if mapped == ' ' {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
        if out.chars().count() >= max_chars {
            break;
        }
    }
    out.trim().to_string()
}

fn index_path(folder: &str) -> String {
    format!("{folder}__versions.json")
}

fn backup_index_path(folder: &str) -> String {
    format!("{folder}__versions.json.bak")
}

fn is_not_found_error(err: &PluginError) -> bool {
    let msg = match err {
        PluginError::CommandFailed(f) => f.reason.to_ascii_lowercase(),
        PluginError::InvalidInput(f) => f.reason.to_ascii_lowercase(),
        PluginError::Unsupported(s) => s.to_ascii_lowercase(),
        _ => return false,
    };
    msg.contains("not found")
        || msg.contains("does not exist")
        || msg.contains("no such file")
        || msg.contains("os error 2")
        || msg.contains("cannot find the file")
        || msg.contains("cannot find the path")
}

fn parse_index_bytes(bytes: &[u8]) -> Result<VersionIndex, serde_json::Error> {
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    serde_json::from_slice(slice)
}

fn index_exists(folder: &str) -> Result<bool, PluginError> {
    match files::read_file(GRANT_NAME, &index_path(folder)) {
        Ok(_) => Ok(true),
        Err(e) if is_not_found_error(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

fn try_read_index_file(folder: &str) -> Result<Option<VersionIndex>, PluginError> {
    match files::read_file(GRANT_NAME, &index_path(folder)) {
        Ok(bytes) => match parse_index_bytes(&bytes) {
            Ok(idx) => Ok(Some(idx)),
            Err(_) => match files::read_file(GRANT_NAME, &backup_index_path(folder)) {
                Ok(bak) => Ok(parse_index_bytes(&bak).ok()),
                Err(_) => Ok(None),
            },
        },
        Err(e) if is_not_found_error(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

fn peek_product_name(folder: &str) -> Option<String> {
    try_read_index_file(folder)
        .ok()
        .flatten()
        .map(|i| i.product_name)
        .filter(|s| !s.trim().is_empty())
}

fn load_index(product: &ProductInfo) -> Result<VersionIndex, PluginError> {
    let primary = index_path(&product.folder);
    let backup = backup_index_path(&product.folder);

    match files::read_file(GRANT_NAME, &primary) {
        Ok(bytes) => match parse_index_bytes(&bytes) {
            Ok(idx) => Ok(idx),
            Err(primary_err) => {
                if let Ok(bak_bytes) = files::read_file(GRANT_NAME, &backup) {
                    if let Ok(idx) = parse_index_bytes(&bak_bytes) {
                        return Ok(idx);
                    }
                }
                Err(invalid(
                    "versions.json",
                    format!("Corrupted versions index ({primary_err}); .sc files on disk are safe."),
                ))
            }
        },
        Err(e) if is_not_found_error(&e) => {
            if let Ok(bak_bytes) = files::read_file(GRANT_NAME, &backup) {
                if let Ok(idx) = parse_index_bytes(&bak_bytes) {
                    return Ok(idx);
                }
            }
            Ok(VersionIndex {
                product_name: product.display_name.clone(),
                folder: product.folder.clone(),
                source_path: product.source_path.clone(),
                next_version: 1,
                versions: Vec::new(),
            })
        }
        Err(e) => Err(e),
    }
}

fn save_index(index: &VersionIndex) -> Result<(), PluginError> {
    let bytes = serde_json::to_vec_pretty(index).map_err(|e| invalid("versions.json", e))?;
    files::write_file(GRANT_NAME, &index_path(&index.folder), &bytes)?;
    files::write_file(GRANT_NAME, &backup_index_path(&index.folder), &bytes)?;
    Ok(())
}

/// Word-wraps `text` into lines of at most `width` characters so long notes stay
/// 100% readable inside narrow docked panels with zero horizontal cutoff.
fn wrap_lines(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;

    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if current_len == 0 {
            if word_len <= width {
                current.push_str(word);
                current_len = word_len;
            } else {
                // Hard-break a single very long token.
                let mut chunk = String::new();
                for ch in word.chars() {
                    chunk.push(ch);
                    if chunk.chars().count() >= width {
                        lines.push(std::mem::take(&mut chunk));
                    }
                }
                if !chunk.is_empty() {
                    current_len = chunk.chars().count();
                    current = chunk;
                }
            }
        } else if current_len + 1 + word_len <= width {
            current.push(' ');
            current.push_str(word);
            current_len += 1 + word_len;
        } else {
            lines.push(std::mem::take(&mut current));
            current_len = 0;
            if word_len <= width {
                current.push_str(word);
                current_len = word_len;
            } else {
                let mut chunk = String::new();
                for ch in word.chars() {
                    chunk.push(ch);
                    if chunk.chars().count() >= width {
                        lines.push(std::mem::take(&mut chunk));
                    }
                }
                if !chunk.is_empty() {
                    current_len = chunk.chars().count();
                    current = chunk;
                }
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn push_note_line_cells(
    cells: &mut Vec<Datum>,
    entry: Option<&VersionEntry>,
    clear_trailing: bool,
) {
    let note_lines: Vec<String> = match entry {
        Some(v) if !v.note.is_empty() => wrap_lines(&v.note, NOTE_WRAP_WIDTH),
        Some(_) => vec!["No note yet.".to_string()],
        None => vec!["Click Save to create v1.".to_string()],
    };

    for (i, line) in note_lines.iter().take(MAX_NOTE_LINES).enumerate() {
        cells.push(Datum {
            path: format!("/note_lines/{i}/id"),
            value: Cell::Text(format!("n{i}")),
        });
        cells.push(Datum {
            path: format!("/note_lines/{i}/text"),
            value: Cell::Text(line.clone()),
        });
    }

    if clear_trailing {
        for i in note_lines.len()..MAX_NOTE_LINES {
            cells.push(Datum {
                path: format!("/note_lines/{i}/id"),
                value: Cell::None,
            });
            cells.push(Datum {
                path: format!("/note_lines/{i}/text"),
                value: Cell::None,
            });
        }
    }
}

fn populate_panel(index: &VersionIndex, selected_id: Option<&str>) -> Result<(), PluginError> {
    let tz_mins = read_tz_offset_minutes();
    let mut cells = Vec::with_capacity(index.versions.len() * 3 + MAX_NOTE_LINES * 2);
    let mut selected_entry: Option<&VersionEntry> = None;
    let mut latest_entry: Option<&VersionEntry> = None;

    for (row, v) in index.versions.iter().rev().filter(|v| !v.hidden).enumerate() {
        let display_time = if v.saved_at_unix_s > 0 {
            format_compact_datetime(v.saved_at_unix_s, tz_mins)
        } else {
            v.saved_at.clone()
        };
        let display_name = if v.note.is_empty() {
            v.name.clone()
        } else {
            format!("{} •", v.name)
        };
        if row == 0 {
            latest_entry = Some(v);
        }
        if selected_id == Some(v.id.as_str()) {
            selected_entry = Some(v);
        }
        let cell = |key: &str, text: &str| Datum {
            path: format!("/versions/{row}/{key}"),
            value: Cell::Text(text.to_string()),
        };
        cells.push(cell("id", &v.id));
        cells.push(cell("name", &display_name));
        cells.push(cell("saved_at", &display_time));
    }

    push_note_line_cells(&mut cells, selected_entry.or(latest_entry), false);

    ui::clear_data(PANEL_ID)?;
    ui::set_data(PANEL_ID, &cells)
}

fn normalize_unix_seconds(raw: u64) -> u64 {
    if raw == 0 {
        0
    } else if raw >= 100_000_000_000_000 {
        raw / 1_000_000_000
    } else if raw >= 100_000_000_000 {
        raw / 1_000
    } else {
        raw
    }
}

fn format_filename_stamp(unix_s: u64) -> String {
    let (year, m, d, hour, minute, second) = civil_utc_hms(unix_s);
    format!("{year:04}{m:02}{d:02}-{hour:02}{minute:02}{second:02}")
}

/// Formats a Unix timestamp compactly as `Dec 01 08:49` using the user's timezone offset.
fn format_compact_datetime(unix_s: u64, tz_offset_minutes: i64) -> String {
    if unix_s == 0 {
        return "—".to_string();
    }
    let adjusted = (unix_s as i64).saturating_add(tz_offset_minutes * 60).max(0) as u64;
    let (_year, m, d, hour, minute, _sec) = civil_utc_hms(adjusted);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mon = MONTHS
        .get((m.saturating_sub(1)) as usize)
        .copied()
        .unwrap_or("???");
    format!("{mon} {d:02} {hour:02}:{minute:02}")
}

/// Formats a Unix timestamp as `YYYY-MM-DD HH:MM` using the user's timezone offset.
fn format_utc_datetime(unix_s: u64, tz_offset_minutes: i64) -> String {
    if unix_s == 0 {
        return "—".to_string();
    }
    let adjusted = (unix_s as i64).saturating_add(tz_offset_minutes * 60).max(0) as u64;
    let (year, m, d, hour, minute, _sec) = civil_utc_hms(adjusted);
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

fn civil_utc_hms(unix_s: u64) -> (i64, u64, u64, u64, u64, u64) {
    let days = (unix_s / 86_400) as i64;
    let secs_of_day = unix_s % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d, hour, minute, second)
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

export!(Plugin);
