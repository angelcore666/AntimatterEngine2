use std::{
    fs,
    path::{Path, PathBuf},
};

use bevy::prelude::*;
use bevy_egui::egui;
use serde::Deserialize;

use crate::engine::{
    scene_object::PrimitiveShape,
    serialization::content_root_dir,
    state::{EditorAction, EditorState},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Folder,
    Primitive,
    Material,
    Model3D,
    Texture,
    Scene,
    Other,
}

impl AssetKind {
    pub fn accent_color(self) -> egui::Color32 {
        match self {
            AssetKind::Folder => egui::Color32::from_rgb(235, 180, 72),
            AssetKind::Primitive => egui::Color32::from_rgb(80, 165, 250),
            AssetKind::Material => egui::Color32::from_rgb(185, 115, 250),
            AssetKind::Model3D => egui::Color32::from_rgb(72, 215, 200),
            AssetKind::Texture => egui::Color32::from_rgb(85, 205, 120),
            AssetKind::Scene => egui::Color32::from_rgb(245, 130, 75),
            AssetKind::Other => egui::Color32::from_rgb(135, 145, 162),
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            AssetKind::Folder => "DIR",
            AssetKind::Primitive => "MESH",
            AssetKind::Material => "MAT",
            AssetKind::Model3D => "GLTF",
            AssetKind::Texture => "TEX",
            AssetKind::Scene => "SCENE",
            AssetKind::Other => "FILE",
        }
    }

    pub fn action_hint(self) -> &'static str {
        match self {
            AssetKind::Folder => "Double-click to open folder",
            AssetKind::Primitive => "Double-click to spawn primitive in 3D scene",
            AssetKind::Material => "Double-click to apply PBR material to selected object",
            AssetKind::Model3D => "Double-click to spawn 3D model into scene",
            AssetKind::Texture => "Double-click to apply texture to selected object",
            AssetKind::Scene => "Double-click to load scene",
            AssetKind::Other => "Asset file in content folder",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContentEntry {
    pub name: String,
    pub path: PathBuf,
    pub rel_to_content: String,
    pub kind: AssetKind,
    pub size_bytes: u64,
}

#[derive(Deserialize)]
struct PrimitivePresetFile {
    shape: PrimitiveShape,
    default_name: Option<String>,
    scale: Option<[f32; 3]>,
}

/// Cached state for the Content Folder browser panel mounted to `content/`.
#[derive(Resource)]
pub struct ContentBrowserState {
    pub root_dir: PathBuf,
    pub current_dir: PathBuf,
    pub search: String,
    pub new_folder_name: String,
    pub creating_folder: bool,
    pub top_folders: Vec<PathBuf>,
    pub entries: Vec<ContentEntry>,
    pub selected_path: Option<PathBuf>,
    pub needs_refresh: bool,
}

impl Default for ContentBrowserState {
    fn default() -> Self {
        let root = content_root_dir();
        let _ = fs::create_dir_all(&root);
        Self {
            root_dir: root.clone(),
            current_dir: root,
            search: String::new(),
            new_folder_name: String::new(),
            creating_folder: false,
            top_folders: Vec::new(),
            entries: Vec::new(),
            selected_path: None,
            needs_refresh: true,
        }
    }
}

impl ContentBrowserState {
    pub fn refresh(&mut self) {
        self.needs_refresh = false;
        let _ = fs::create_dir_all(&self.root_dir);
        if !self.current_dir.exists() {
            self.current_dir = self.root_dir.clone();
        }

        // Top-level folder tree under content/
        self.top_folders.clear();
        if let Ok(rd) = fs::read_dir(&self.root_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    self.top_folders.push(p);
                }
            }
        }
        self.top_folders.sort();

        // Entries inside current_dir
        self.entries.clear();
        if let Ok(rd) = fs::read_dir(&self.current_dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let is_dir = path.is_dir();
                let size_bytes = if is_dir {
                    0
                } else {
                    entry.metadata().map(|m| m.len()).unwrap_or(0)
                };
                let kind = classify_asset(&path, is_dir);
                let rel_to_content = path
                    .strip_prefix(&self.root_dir)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");

                self.entries.push(ContentEntry {
                    name,
                    path,
                    rel_to_content,
                    kind,
                    size_bytes,
                });
            }
        }

        // Sort folders first, then alphabetically
        self.entries.sort_by(|a, b| {
            let a_dir = a.kind == AssetKind::Folder;
            let b_dir = b.kind == AssetKind::Folder;
            b_dir
                .cmp(&a_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }
}

fn classify_asset(path: &Path, is_dir: bool) -> AssetKind {
    if is_dir {
        return AssetKind::Folder;
    }
    let lower = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if lower.ends_with(".prim.json") {
        AssetKind::Primitive
    } else if lower.ends_with(".mat.json") {
        AssetKind::Material
    } else if lower.ends_with(".scene.json") {
        AssetKind::Scene
    } else if lower.ends_with(".glb") || lower.ends_with(".gltf") {
        AssetKind::Model3D
    } else if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
        || lower.ends_with(".hdr")
    {
        AssetKind::Texture
    } else {
        AssetKind::Other
    }
}

/// Renders the bottom Content Browser panel backed by the real `content/` folder on disk.
pub fn draw_content_browser_panel(
    ui: &mut egui::Ui,
    browser: &mut ContentBrowserState,
    editor: &mut EditorState,
) {
    if browser.needs_refresh {
        browser.refresh();
    }

    // === TOP BAR: Breadcrumbs, Navigation, New Folder, Search, Refresh ===
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("CONTENT BROWSER")
                .strong()
                .size(11.5)
                .color(egui::Color32::from_rgb(190, 200, 218)),
        );
        ui.separator();

        // Up directory button
        let can_go_up = browser.current_dir != browser.root_dir;
        if ui
            .add_enabled(can_go_up, egui::Button::new("Up").small())
            .clicked()
            && let Some(parent) = browser.current_dir.parent()
        {
            browser.current_dir = parent.to_path_buf();
            browser.needs_refresh = true;
        }

        // Breadcrumbs
        if ui.small_button("Content").clicked() {
            browser.current_dir = browser.root_dir.clone();
            browser.needs_refresh = true;
        }
        let current_snapshot = browser.current_dir.clone();
        if let Ok(rel) = current_snapshot.strip_prefix(&browser.root_dir) {
            let mut accum = browser.root_dir.clone();
            for comp in rel.components() {
                ui.label(egui::RichText::new("/").weak());
                accum.push(comp);
                let target = accum.clone();
                let label = comp.as_os_str().to_string_lossy().to_string();
                if ui.small_button(label).clicked() {
                    browser.current_dir = target;
                    browser.needs_refresh = true;
                }
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("Open Folder")
                .on_hover_text("Open current content folder in Windows Explorer")
                .clicked()
            {
                let _ = open_in_file_explorer(&browser.current_dir);
            }

            if ui.small_button("Refresh").clicked() {
                browser.needs_refresh = true;
            }

            if ui.small_button("+ Folder").clicked() {
                browser.creating_folder = !browser.creating_folder;
            }

            ui.add(
                egui::TextEdit::singleline(&mut browser.search)
                    .hint_text("Search content...")
                    .desired_width(150.0),
            );
        });
    });

    // Optional inline New Folder bar
    if browser.creating_folder {
        ui.horizontal(|ui| {
            ui.label("New Folder Name:");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut browser.new_folder_name).desired_width(180.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.small_button("Create").clicked() || enter)
                && !browser.new_folder_name.trim().is_empty()
            {
                let target = browser.current_dir.join(browser.new_folder_name.trim());
                if fs::create_dir_all(&target).is_ok() {
                    editor.notify(format!("Created folder '{}'", browser.new_folder_name.trim()));
                    browser.new_folder_name.clear();
                    browser.creating_folder = false;
                    browser.needs_refresh = true;
                }
            }
            if ui.small_button("Cancel").clicked() {
                browser.creating_folder = false;
            }
        });
    }

    ui.separator();

    // === MAIN SPLIT: Folder Sidebar + Asset Tile Grid ===
    let total_height = ui.available_height().max(70.0);
    ui.horizontal_top(|ui| {
        // Left directory sidebar
        ui.allocate_ui_with_layout(
            egui::vec2(148.0, total_height),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("content_tree_scroll")
                    .show(ui, |ui| {
                        let root_selected = browser.current_dir == browser.root_dir;
                        if ui
                            .selectable_label(root_selected, "Content/")
                            .clicked()
                        {
                            browser.current_dir = browser.root_dir.clone();
                            browser.needs_refresh = true;
                        }

                        let folders = browser.top_folders.clone();
                        for folder in folders {
                            let fname = folder
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let active = browser.current_dir == folder
                                || browser.current_dir.starts_with(&folder);
                            ui.horizontal(|ui| {
                                ui.add_space(10.0);
                                if ui.selectable_label(active, format!("[D] {fname}")).clicked() {
                                    browser.current_dir = folder;
                                    browser.needs_refresh = true;
                                }
                            });
                        }
                    });
            },
        );

        ui.separator();

        // Right tile grid
        let filter_lower = browser.search.trim().to_lowercase();
        let entries_snapshot = browser.entries.clone();
        let mut navigate_to: Option<PathBuf> = None;

        egui::ScrollArea::vertical()
            .id_salt("content_tiles_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let tile_w = 104.0;
                let tile_h = 74.0;
                let spacing = 8.0;
                let avail_w = ui.available_width().max(tile_w);
                let cols = ((avail_w + spacing) / (tile_w + spacing)).floor().max(1.0) as usize;

                let filtered: Vec<&ContentEntry> = entries_snapshot
                    .iter()
                    .filter(|e| {
                        filter_lower.is_empty() || e.name.to_lowercase().contains(&filter_lower)
                    })
                    .collect();

                if filtered.is_empty() {
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new("Empty folder — drop .glb, .png, or save scenes/materials here.")
                            .weak(),
                    );
                    return;
                }

                egui::Grid::new("content_tile_grid")
                    .spacing(egui::vec2(spacing, spacing))
                    .show(ui, |ui| {
                        for (idx, entry) in filtered.iter().enumerate() {
                            let is_selected = browser.selected_path.as_ref() == Some(&entry.path);
                            let accent = entry.kind.accent_color();
                            let bg = if is_selected {
                                egui::Color32::from_rgb(46, 62, 86)
                            } else {
                                egui::Color32::from_rgb(32, 36, 44)
                            };
                            let border = if is_selected {
                                egui::Stroke::new(1.5, accent)
                            } else {
                                egui::Stroke::new(1.0, egui::Color32::from_rgb(50, 56, 68))
                            };

                            let frame_resp = egui::Frame::NONE
                                .fill(bg)
                                .stroke(border)
                                .corner_radius(egui::CornerRadius::same(5))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.set_min_size(egui::vec2(tile_w - 12.0, tile_h - 12.0));
                                    ui.set_max_size(egui::vec2(tile_w - 12.0, tile_h - 12.0));
                                    ui.vertical_centered(|ui| {
                                        // Colored asset badge
                                        egui::Frame::NONE
                                            .fill(accent.gamma_multiply(0.22))
                                            .stroke(egui::Stroke::new(1.0, accent))
                                            .corner_radius(egui::CornerRadius::same(3))
                                            .inner_margin(egui::Margin::symmetric(8, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(entry.kind.tag())
                                                        .strong()
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(accent),
                                                );
                                            });

                                        ui.add_space(5.0);

                                        let display_name = truncate_name(&entry.name, 14);
                                        ui.label(
                                            egui::RichText::new(display_name)
                                                .size(11.0)
                                                .color(egui::Color32::from_rgb(225, 230, 240)),
                                        );

                                        if entry.kind != AssetKind::Folder {
                                            ui.label(
                                                egui::RichText::new(format_size(entry.size_bytes))
                                                    .size(9.5)
                                                    .color(egui::Color32::from_rgb(130, 140, 155)),
                                            );
                                        }
                                    });
                                });

                            let interact = ui
                                .interact(
                                    frame_resp.response.rect,
                                    ui.id().with(&entry.path),
                                    egui::Sense::click(),
                                )
                                .on_hover_text(format!(
                                    "{}\n{}",
                                    entry.name,
                                    entry.kind.action_hint()
                                ));

                            if interact.clicked() {
                                browser.selected_path = Some(entry.path.clone());
                            }

                            if interact.double_clicked() {
                                trigger_asset_entry(entry, &mut navigate_to, editor);
                            }

                            interact.context_menu(|ui| {
                                let label = match entry.kind {
                                    AssetKind::Folder => "Open Folder",
                                    AssetKind::Primitive | AssetKind::Model3D => "Spawn in Scene",
                                    AssetKind::Material | AssetKind::Texture => {
                                        "Apply to Selected Object"
                                    }
                                    AssetKind::Scene => "Load Scene",
                                    AssetKind::Other => "Reveal in Explorer",
                                };
                                if ui.button(label).clicked() {
                                    if entry.kind == AssetKind::Other {
                                        let _ = open_in_file_explorer(&browser.current_dir);
                                    } else {
                                        trigger_asset_entry(entry, &mut navigate_to, editor);
                                    }
                                    ui.close();
                                }
                            });

                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });

        if let Some(target_dir) = navigate_to {
            browser.current_dir = target_dir;
            browser.needs_refresh = true;
        }
    });
}

fn trigger_asset_entry(
    entry: &ContentEntry,
    navigate_to: &mut Option<PathBuf>,
    editor: &mut EditorState,
) {
    match entry.kind {
        AssetKind::Folder => {
            *navigate_to = Some(entry.path.clone());
        }
        AssetKind::Primitive => {
            if let Ok(raw) = fs::read_to_string(&entry.path)
                && let Ok(preset) = serde_json::from_str::<PrimitivePresetFile>(&raw)
            {
                let name = preset
                    .default_name
                    .map(|base| editor.next_name(&base));
                editor.push_action(EditorAction::SpawnPrimitive {
                    shape: preset.shape,
                    parent: None,
                    name,
                    scale: preset.scale.map(Vec3::from_array),
                });
            }
        }
        AssetKind::Material => {
            if let Some(sel) = editor.selected {
                editor.push_action(EditorAction::ApplyMaterialFile {
                    entity: sel,
                    path: entry.path.clone(),
                });
            } else {
                editor.notify("Select a 3D object first to apply a PBR material");
            }
        }
        AssetKind::Texture => {
            if let Some(sel) = editor.selected {
                editor.push_action(EditorAction::ApplyTextureFile {
                    entity: sel,
                    asset_rel_path: entry.rel_to_content.clone(),
                });
            } else {
                editor.notify("Select a 3D object first to apply a texture");
            }
        }
        AssetKind::Model3D => {
            editor.push_action(EditorAction::SpawnGltfModel {
                asset_rel_path: entry.rel_to_content.clone(),
            });
        }
        AssetKind::Scene => {
            editor.push_action(EditorAction::LoadScene(entry.path.clone()));
        }
        AssetKind::Other => {}
    }
}

fn truncate_name(name: &str, max_chars: usize) -> String {
    let trimmed = name
        .trim_end_matches(".mat.json")
        .trim_end_matches(".prim.json")
        .trim_end_matches(".scene.json");
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('~');
        s
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn open_in_file_explorer(dir: &Path) -> std::io::Result<()> {
    let abs = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    #[cfg(target_os = "windows")]
    {
        // Strip extended \\?\ prefix for Windows Explorer compatibility
        let cleaned = abs.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        std::process::Command::new("explorer").arg(cleaned).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(abs).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(abs).spawn()?;
    }
    Ok(())
}
