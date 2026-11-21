pub mod content_browser;
pub mod details;
pub mod hierarchy;

use avian3d::prelude::LinearVelocity;
use bevy::{
    camera::Viewport,
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

use crate::{
    editor::{
        content_browser::{ContentBrowserState, draw_content_browser_panel},
        details::draw_inspector_panel,
        hierarchy::{HierarchyEntry, draw_hierarchy_panel},
    },
    engine::{
        scene_object::{
            ColliderConfig, MaterialConfig, PhysicsConfig, PrimitiveShape, SceneObject,
        },
        state::{EditorAction, EditorState, PlayMode, TransformTool, ViewportState, WorldSettings},
    },
    viewport::camera::EditorCamera,
};

pub struct EditorUiPlugin;

impl Plugin for EditorUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .init_resource::<ContentBrowserState>()
            .add_systems(EguiPrimaryContextPass, editor_ui_system);
    }
}

#[derive(Default)]
struct ThemeInit(bool);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn editor_ui_system(
    mut contexts: EguiContexts,
    mut theme_init: Local<ThemeInit>,
    mut editor: ResMut<EditorState>,
    mut world_settings: ResMut<WorldSettings>,
    mut viewport_state: ResMut<ViewportState>,
    mut content_browser: ResMut<ContentBrowserState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera_3d: Single<&mut Camera, With<EditorCamera>>,
    mut scene_query: Query<(
        Entity,
        &mut Name,
        &mut SceneObject,
        &mut Transform,
        &mut Visibility,
        Option<&mut MaterialConfig>,
        Option<&mut PhysicsConfig>,
        Option<&mut ColliderConfig>,
        Option<&mut PointLight>,
        Option<&mut SpotLight>,
        Option<&mut DirectionalLight>,
        Option<&LinearVelocity>,
    )>,
    parents_query: Query<&ChildOf>,
) -> Result {
    let ctx = contexts.ctx_mut()?;

    if !theme_init.0 {
        configure_antimatter_theme(ctx);
        theme_init.0 = true;
    }

    let screen_rect = ctx.viewport_rect();
    let mut root_ui = egui::Ui::new(
        ctx.clone(),
        egui::Id::new("antimatter_root_dock"),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(screen_rect),
    );

    let panel_frame = egui::Frame::NONE
        .fill(egui::Color32::from_rgb(22, 25, 31))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(40, 46, 56)))
        .inner_margin(egui::Margin::same(8));

    // === 1. TOP MENU & TOOLBAR ===
    let top_h = egui::Panel::top("top_toolbar_panel")
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(18, 20, 26))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 44, 54)))
                .inner_margin(egui::Margin::symmetric(8, 4)),
        )
        .show(&mut root_ui, |ui| {
            draw_top_bar(ui, &mut editor, &mut world_settings, &mut content_browser);
        })
        .response
        .rect
        .height();

    // Collect hierarchy entries cleanly before drawing left & right panels
    let hierarchy_entries: Vec<HierarchyEntry> = scene_query
        .iter()
        .map(|(entity, name, obj, _, vis, ..)| HierarchyEntry {
            entity,
            name: name.as_str().to_string(),
            kind: obj.kind.clone(),
            visible: *vis != Visibility::Hidden,
            parent: parents_query.get(entity).ok().map(|p| p.parent()),
        })
        .collect();
    let mut visibility_toggles: Vec<Entity> = Vec::new();

    // === 2. LEFT PANEL: SCENE HIERARCHY ===
    let left_w = egui::Panel::left("hierarchy_panel")
        .resizable(true)
        .default_size(255.0)
        .min_size(190.0)
        .max_size(440.0)
        .frame(panel_frame)
        .show(&mut root_ui, |ui| {
            draw_hierarchy_panel(ui, &mut editor, &hierarchy_entries, &mut visibility_toggles);
        })
        .response
        .rect
        .width();

    for entity in visibility_toggles {
        if let Ok((_, _, _, _, mut vis, ..)) = scene_query.get_mut(entity) {
            *vis = if *vis == Visibility::Hidden {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }

    // === 3. RIGHT PANEL: DETAILS & WORLD SETTINGS ===
    let right_w = egui::Panel::right("details_panel")
        .resizable(true)
        .default_size(315.0)
        .min_size(240.0)
        .max_size(520.0)
        .frame(panel_frame)
        .show(&mut root_ui, |ui| {
            draw_inspector_panel(ui, &mut editor, &mut world_settings, &mut scene_query);
        })
        .response
        .rect
        .width();

    // === 4. BOTTOM PANEL: CONTENT BROWSER ===
    let bottom_h = egui::Panel::bottom("content_browser_panel")
        .resizable(true)
        .default_size(205.0)
        .min_size(130.0)
        .max_size(380.0)
        .frame(panel_frame)
        .show(&mut root_ui, |ui| {
            draw_content_browser_panel(ui, &mut content_browser, &mut editor);
        })
        .response
        .rect
        .height();

    // === 5. SYNC 3D CAMERA VIEWPORT TO EXACT CENTRAL AREA ===
    let logical_w = window.width();
    let logical_h = window.height();
    let vp_min = Vec2::new(left_w, top_h);
    let vp_max = Vec2::new((logical_w - right_w).max(vp_min.x + 16.0), (logical_h - bottom_h).max(vp_min.y + 16.0));

    let scale = window.scale_factor();
    let phys_w = window.physical_width();
    let phys_h = window.physical_height();
    let pos_x = ((left_w * scale).round() as u32).min(phys_w.saturating_sub(2));
    let pos_y = ((top_h * scale).round() as u32).min(phys_h.saturating_sub(2));
    let right_px = (right_w * scale).round() as u32;
    let bottom_px = (bottom_h * scale).round() as u32;
    let size_x = phys_w.saturating_sub(pos_x).saturating_sub(right_px).max(2);
    let size_y = phys_h.saturating_sub(pos_y).saturating_sub(bottom_px).max(2);

    if phys_w > 4
        && phys_h > 4
        && pos_x + size_x <= phys_w
        && pos_y + size_y <= phys_h
    {
        camera_3d.viewport = Some(Viewport {
            physical_position: UVec2::new(pos_x, pos_y),
            physical_size: UVec2::new(size_x, size_y),
            ..default()
        });
    }

    // Track pointer & focus state for 3D camera / picking / gizmos
    viewport_state.min = vp_min;
    viewport_state.max = vp_max;
    viewport_state.egui_wants_pointer = ctx.egui_wants_pointer_input();
    viewport_state.egui_wants_keyboard = ctx.egui_wants_keyboard_input();
    viewport_state.pointer_in_viewport = window
        .cursor_position()
        .is_some_and(|p| viewport_state.contains_point(p));

    // === 6. SUBTLE VIEWPORT CORNER HUD (CONTROLS HINT + STATUS TOAST) ===
    draw_viewport_hud_overlays(ctx, vp_min, vp_max, &editor);

    Ok(())
}

fn draw_top_bar(
    ui: &mut egui::Ui,
    editor: &mut EditorState,
    world: &mut WorldSettings,
    content_browser: &mut ContentBrowserState,
) {
    // Row 1: Menu Bar
    egui::MenuBar::new().ui(ui, |ui| {
        ui.label(
            egui::RichText::new("ANTIMATTER ENGINE")
                .strong()
                .size(12.0)
                .color(egui::Color32::from_rgb(100, 195, 255)),
        );
        ui.separator();

        ui.menu_button("File", |ui| {
            if ui.button("New Empty Scene").clicked() {
                editor.push_action(EditorAction::NewEmptyScene);
                ui.close();
            }
            if ui.button("Reset Realistic Showcase").clicked() {
                editor.push_action(EditorAction::ResetShowcaseScene);
                ui.close();
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Scene:");
                ui.add(egui::TextEdit::singleline(&mut editor.scene_name).desired_width(130.0));
            });
            if ui.button("Save Scene to content/Scenes (Ctrl+S)").clicked() {
                let name = editor.scene_name.clone();
                editor.push_action(EditorAction::SaveScene(name));
                content_browser.needs_refresh = true;
                ui.close();
            }
        });

        ui.menu_button("Create", |ui| {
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
        });

        ui.menu_button("View", |ui| {
            ui.checkbox(&mut world.show_grid, "World Grid");
            ui.checkbox(&mut world.show_colliders, "Physics Collider Wireframes");
            ui.checkbox(&mut world.show_gizmos, "Selection & Transform Gizmos");
            ui.checkbox(&mut world.shadow_maps, "Shadow Maps");
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{:.0} FPS", editor.fps_smoothed))
                    .monospace()
                    .size(11.0)
                    .color(egui::Color32::from_rgb(130, 215, 155)),
            );
            ui.separator();
            ui.label(
                egui::RichText::new(format!("Scene: {}.scene.json", editor.scene_name))
                    .small()
                    .weak(),
            );
        });
    });

    ui.separator();

    // Row 2: Main Editor Toolbar (Transform Tools | Play/Pause/Stop | Quick View Toggles)
    ui.horizontal(|ui| {
        // Left: Transform Gizmo Tools
        for tool in [
            TransformTool::Select,
            TransformTool::Translate,
            TransformTool::Rotate,
            TransformTool::Scale,
        ] {
            let active = editor.transform_tool == tool;
            let btn = egui::Button::new(
                egui::RichText::new(tool.label()).size(11.5).color(if active {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_rgb(185, 195, 210)
                }),
            )
            .fill(if active {
                egui::Color32::from_rgb(45, 108, 195)
            } else {
                egui::Color32::from_rgb(32, 36, 45)
            });
            if ui.add(btn).clicked() {
                editor.transform_tool = tool;
            }
        }

        ui.separator();
        ui.toggle_value(&mut world.snap_enabled, "Snap");

        // Center-ish: Play / Pause / Stop Physics Simulation
        ui.add_space(24.0);
        ui.separator();

        let is_playing = editor.play_mode == PlayMode::Playing;
        let is_paused = editor.play_mode == PlayMode::Paused;
        let is_edit = editor.play_mode == PlayMode::Edit;

        let play_btn = egui::Button::new(
            egui::RichText::new(if is_paused { "Resume" } else { "Play" })
                .strong()
                .color(egui::Color32::WHITE),
        )
        .fill(if is_playing {
            egui::Color32::from_rgb(38, 150, 82)
        } else {
            egui::Color32::from_rgb(34, 112, 66)
        });
        if ui
            .add_enabled(!is_playing, play_btn)
            .on_hover_text("Start / Resume 3D Physics Simulation")
            .clicked()
        {
            editor.push_action(EditorAction::EnterPlayMode);
        }

        let pause_btn = egui::Button::new(egui::RichText::new("Pause").strong()).fill(if is_paused {
            egui::Color32::from_rgb(190, 140, 35)
        } else {
            egui::Color32::from_rgb(45, 50, 60)
        });
        if ui
            .add_enabled(!is_edit, pause_btn)
            .on_hover_text("Pause / Resume Physics")
            .clicked()
        {
            editor.push_action(EditorAction::TogglePauseMode);
        }

        let stop_btn = egui::Button::new(
            egui::RichText::new("Stop")
                .strong()
                .color(egui::Color32::WHITE),
        )
        .fill(if !is_edit {
            egui::Color32::from_rgb(185, 56, 56)
        } else {
            egui::Color32::from_rgb(45, 50, 60)
        });
        if ui
            .add_enabled(!is_edit, stop_btn)
            .on_hover_text("Stop Simulation and Restore Pre-Play Transforms")
            .clicked()
        {
            editor.push_action(EditorAction::StopPlayMode);
        }

        let (mode_label, mode_col) = match editor.play_mode {
            PlayMode::Edit => ("EDIT MODE", egui::Color32::from_rgb(140, 175, 225)),
            PlayMode::Playing => ("SIMULATING", egui::Color32::from_rgb(80, 230, 130)),
            PlayMode::Paused => ("PAUSED", egui::Color32::from_rgb(245, 195, 75)),
        };
        ui.label(egui::RichText::new(mode_label).strong().size(11.0).color(mode_col));

        // Right: Quick View toggles + Save
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Save Scene").clicked() {
                let name = editor.scene_name.clone();
                editor.push_action(EditorAction::SaveScene(name));
                content_browser.needs_refresh = true;
            }
            ui.toggle_value(&mut world.show_colliders, "Colliders");
            ui.toggle_value(&mut world.show_grid, "Grid");
        });
    });
}

fn draw_viewport_hud_overlays(
    ctx: &egui::Context,
    vp_min: Vec2,
    vp_max: Vec2,
    editor: &EditorState,
) {
    // Bottom-left subtle camera controls hint inside the 3D viewport
    let hint_pos = egui::pos2(vp_min.x + 10.0, (vp_max.y - 28.0).max(vp_min.y + 8.0));
    egui::Area::new(egui::Id::new("viewport_controls_hint"))
        .fixed_pos(hint_pos)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(14, 17, 22, 175))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "RMB + WASD/QE: Fly  |  MMB / Alt+LMB: Orbit  |  Wheel: Zoom  |  LMB: Pick & Gizmo  |  F: Focus",
                        )
                        .size(10.5)
                        .color(egui::Color32::from_rgb(185, 198, 215)),
                    );
                });
        });

    // Top-center status toast inside viewport
    if let Some((msg, _)) = &editor.status_toast {
        let toast_pos = egui::pos2(vp_min.x + 12.0, vp_min.y + 10.0);
        egui::Area::new(egui::Id::new("viewport_status_toast"))
            .fixed_pos(toast_pos)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(22, 30, 44, 215))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(70, 145, 225)))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(msg)
                                .size(11.5)
                                .color(egui::Color32::from_rgb(225, 238, 255)),
                        );
                    });
            });
    }
}

fn configure_antimatter_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgb(22, 25, 31);
    visuals.panel_fill = egui::Color32::from_rgb(22, 25, 31);
    visuals.extreme_bg_color = egui::Color32::from_rgb(15, 17, 22);
    visuals.faint_bg_color = egui::Color32::from_rgb(28, 32, 40);
    visuals.selection.bg_fill = egui::Color32::from_rgb(46, 108, 192);
    visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(105, 180, 255));
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(26, 30, 38);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(35, 40, 50);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(48, 56, 70);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(56, 98, 158);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);
    ctx.set_visuals(visuals);
}
