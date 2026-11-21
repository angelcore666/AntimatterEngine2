use std::collections::HashMap;

use bevy::prelude::*;
use bevy_egui::egui;

use crate::engine::{
    scene_object::{PrimitiveShape, SceneObjectKind},
    state::{EditorAction, EditorState},
};

pub struct HierarchyEntry {
    pub entity: Entity,
    pub name: String,
    pub kind: SceneObjectKind,
    pub visible: bool,
    pub parent: Option<Entity>,
}

/// Renders the left Scene Hierarchy (Outliner) panel with tree nesting, search, spawning,
/// visibility toggles, parenting, duplication, and deletion.
pub fn draw_hierarchy_panel(
    ui: &mut egui::Ui,
    editor: &mut EditorState,
    entries: &[HierarchyEntry],
    visibility_toggles: &mut Vec<Entity>,
) {
    // Header + Add button
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("HIERARCHY")
                .strong()
                .size(12.0)
                .color(egui::Color32::from_rgb(190, 200, 218)),
        );
        ui.label(
            egui::RichText::new(format!("({})", entries.len()))
                .size(11.0)
                .color(egui::Color32::from_rgb(120, 130, 148)),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button(
                egui::RichText::new("+ Add")
                    .strong()
                    .color(egui::Color32::from_rgb(120, 195, 255)),
                |ui| {
                    let parent = editor.selected;
                    ui.label(
                        egui::RichText::new(if parent.is_some() {
                            "Spawn at Root"
                        } else {
                            "Primitives"
                        })
                        .small()
                        .weak(),
                    );
                    for shape in PrimitiveShape::ALL {
                        if ui
                            .button(format!("{}  {}", shape.icon(), shape.display_name()))
                            .clicked()
                        {
                            editor.push_action(EditorAction::SpawnPrimitive {
                                shape,
                                parent: None,
                                name: None,
                                scale: None,
                            });
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("(*)  Point Light").clicked() {
                        editor.push_action(EditorAction::SpawnPointLight { parent: None });
                        ui.close();
                    }
                    if ui.button("<*>  Spot Light").clicked() {
                        editor.push_action(EditorAction::SpawnSpotLight { parent: None });
                        ui.close();
                    }
                    if ui.button("{ }  Empty Group").clicked() {
                        editor.push_action(EditorAction::SpawnEmpty { parent: None });
                        ui.close();
                    }
                },
            );
        });
    });

    ui.add_space(4.0);

    // Search bar
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut editor.hierarchy_search)
                .hint_text("Filter hierarchy...")
                .desired_width((ui.available_width() - 26.0).max(60.0)),
        );
        if !editor.hierarchy_search.is_empty() && ui.small_button("x").clicked() {
            editor.hierarchy_search.clear();
        }
    });

    ui.add_space(4.0);
    ui.separator();

    // Build parent -> children map
    let mut by_entity: HashMap<Entity, &HierarchyEntry> = HashMap::with_capacity(entries.len());
    let mut children_map: HashMap<Option<Entity>, Vec<Entity>> = HashMap::new();
    for entry in entries {
        by_entity.insert(entry.entity, entry);
    }
    for entry in entries {
        let key = entry.parent.filter(|p| by_entity.contains_key(p));
        children_map.entry(key).or_default().push(entry.entity);
    }
    for list in children_map.values_mut() {
        list.sort_by(|a, b| {
            let na = by_entity.get(a).map(|e| e.name.as_str()).unwrap_or("");
            let nb = by_entity.get(b).map(|e| e.name.as_str()).unwrap_or("");
            na.cmp(nb)
        });
    }

    let filter_lower = editor.hierarchy_search.trim().to_lowercase();
    let root_candidates: Vec<(Entity, String)> = entries
        .iter()
        .filter(|e| e.parent.is_none())
        .map(|e| (e.entity, e.name.clone()))
        .collect();

    // Scrollable hierarchy tree
    let avail_h = (ui.available_height() - 34.0).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("hierarchy_scroll")
        .max_height(avail_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if filter_lower.is_empty() {
                if let Some(roots) = children_map.get(&None) {
                    for &root in roots {
                        draw_hierarchy_node(
                            ui,
                            root,
                            0,
                            &by_entity,
                            &children_map,
                            &root_candidates,
                            editor,
                            visibility_toggles,
                        );
                    }
                }
            } else {
                // Flat filtered list
                for entry in entries {
                    if entry.name.to_lowercase().contains(&filter_lower)
                        || entry.kind.label().to_lowercase().contains(&filter_lower)
                    {
                        draw_hierarchy_row(
                            ui,
                            entry,
                            0,
                            false,
                            &root_candidates,
                            editor,
                            visibility_toggles,
                        );
                    }
                }
            }
        });

    ui.separator();

    // Quick-spawn footer strip
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let quick = [
            ("Cube", PrimitiveShape::Cube),
            ("Sphere", PrimitiveShape::Sphere),
            ("Cyl", PrimitiveShape::Cylinder),
            ("Cap", PrimitiveShape::Capsule),
        ];
        for (lbl, shape) in quick {
            if ui
                .small_button(format!("+{lbl}"))
                .on_hover_text(format!("Spawn a {}", shape.display_name()))
                .clicked()
            {
                editor.push_action(EditorAction::SpawnPrimitive {
                    shape,
                    parent: None,
                    name: None,
                    scale: None,
                });
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_hierarchy_node(
    ui: &mut egui::Ui,
    entity: Entity,
    depth: usize,
    by_entity: &HashMap<Entity, &HierarchyEntry>,
    children_map: &HashMap<Option<Entity>, Vec<Entity>>,
    root_candidates: &[(Entity, String)],
    editor: &mut EditorState,
    visibility_toggles: &mut Vec<Entity>,
) {
    let Some(entry) = by_entity.get(&entity) else {
        return;
    };
    let children = children_map.get(&Some(entity));
    let has_children = children.is_some_and(|c| !c.is_empty());

    let expanded = if has_children {
        let id = ui.make_persistent_id(("hier_open", entity));
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            id,
            true,
        );
        let is_open = state.is_open();

        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0);
            let arrow = if is_open { "v" } else { ">" };
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(arrow)
                            .size(10.0)
                            .color(egui::Color32::from_rgb(150, 160, 178)),
                    )
                    .frame(false)
                    .min_size(egui::vec2(14.0, 18.0)),
                )
                .clicked()
            {
                state.toggle(ui);
                state.store(ui.ctx());
            }
            draw_hierarchy_row_inner(ui, entry, root_candidates, editor, visibility_toggles);
        });

        is_open
    } else {
        draw_hierarchy_row(
            ui,
            entry,
            depth,
            true,
            root_candidates,
            editor,
            visibility_toggles,
        );
        false
    };

    if expanded
        && let Some(kids) = children
    {
        for &child in kids {
            draw_hierarchy_node(
                ui,
                child,
                depth + 1,
                by_entity,
                children_map,
                root_candidates,
                editor,
                visibility_toggles,
            );
        }
    }
}

fn draw_hierarchy_row(
    ui: &mut egui::Ui,
    entry: &HierarchyEntry,
    depth: usize,
    indent_leaf: bool,
    root_candidates: &[(Entity, String)],
    editor: &mut EditorState,
    visibility_toggles: &mut Vec<Entity>,
) {
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 14.0 + if indent_leaf { 18.0 } else { 2.0 });
        draw_hierarchy_row_inner(ui, entry, root_candidates, editor, visibility_toggles);
    });
}

fn draw_hierarchy_row_inner(
    ui: &mut egui::Ui,
    entry: &HierarchyEntry,
    root_candidates: &[(Entity, String)],
    editor: &mut EditorState,
    visibility_toggles: &mut Vec<Entity>,
) {
    let is_selected = editor.selected == Some(entry.entity);

    let badge_color = match entry.kind {
        SceneObjectKind::Primitive(_) => egui::Color32::from_rgb(100, 175, 245),
        SceneObjectKind::PointLight | SceneObjectKind::SpotLight | SceneObjectKind::DirectionalLight => {
            egui::Color32::from_rgb(245, 200, 90)
        }
        SceneObjectKind::GltfModel(_) => egui::Color32::from_rgb(105, 225, 195),
        SceneObjectKind::Empty => egui::Color32::from_rgb(165, 175, 195),
    };

    // Eye visibility toggle button
    let eye_text = if entry.visible { "o" } else { "-" };
    let eye_color = if entry.visible {
        egui::Color32::from_rgb(155, 165, 180)
    } else {
        egui::Color32::from_rgb(80, 85, 95)
    };
    if ui
        .add(
            egui::Button::new(egui::RichText::new(eye_text).monospace().size(11.0).color(eye_color))
                .frame(false)
                .min_size(egui::vec2(14.0, 18.0)),
        )
        .on_hover_text("Toggle Visibility")
        .clicked()
    {
        visibility_toggles.push(entry.entity);
    }

    ui.label(
        egui::RichText::new(entry.kind.badge())
            .monospace()
            .size(10.5)
            .color(badge_color),
    );

    let name_color = if !entry.visible {
        egui::Color32::from_rgb(110, 115, 125)
    } else if is_selected {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_rgb(215, 222, 232)
    };

    let response = ui.selectable_label(
        is_selected,
        egui::RichText::new(&entry.name).color(name_color),
    );

    if response.clicked() {
        editor.selected = Some(entry.entity);
    }
    if response.double_clicked() {
        editor.selected = Some(entry.entity);
        editor.push_action(EditorAction::FocusSelected);
    }

    // Context menu on right-click
    response.context_menu(|ui| {
        if ui.button("Focus Camera (F)").clicked() {
            editor.selected = Some(entry.entity);
            editor.push_action(EditorAction::FocusSelected);
            ui.close();
        }
        ui.menu_button("Add Child", |ui| {
            for shape in PrimitiveShape::ALL {
                if ui.button(shape.display_name()).clicked() {
                    editor.push_action(EditorAction::SpawnPrimitive {
                        shape,
                        parent: Some(entry.entity),
                        name: None,
                        scale: None,
                    });
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Point Light").clicked() {
                editor.push_action(EditorAction::SpawnPointLight {
                    parent: Some(entry.entity),
                });
                ui.close();
            }
            if ui.button("Empty Group").clicked() {
                editor.push_action(EditorAction::SpawnEmpty {
                    parent: Some(entry.entity),
                });
                ui.close();
            }
        });
        if entry.parent.is_some() && ui.button("Move to Root").clicked() {
            editor.push_action(EditorAction::ReparentEntity {
                child: entry.entity,
                new_parent: None,
            });
            ui.close();
        }
        ui.menu_button("Parent Under...", |ui| {
            for (cand_entity, cand_name) in root_candidates {
                if *cand_entity != entry.entity && ui.button(cand_name).clicked() {
                    editor.push_action(EditorAction::ReparentEntity {
                        child: entry.entity,
                        new_parent: Some(*cand_entity),
                    });
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui.button("Duplicate (Ctrl+D)").clicked() {
            editor.push_action(EditorAction::DuplicateEntity(entry.entity));
            ui.close();
        }
        if ui
            .button(egui::RichText::new("Delete (Del)").color(egui::Color32::from_rgb(240, 105, 105)))
            .clicked()
        {
            editor.push_action(EditorAction::DeleteEntity(entry.entity));
            ui.close();
        }
    });
}
