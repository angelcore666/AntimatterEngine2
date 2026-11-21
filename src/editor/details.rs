use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_egui::egui;

use crate::engine::{
    scene_object::{
        ColliderConfig, ColliderShapeKind, MaterialConfig, PhysicsBodyType, PhysicsConfig,
        PrimitiveShape, SceneObject, SceneObjectKind,
    },
    state::{EditorAction, EditorState, InspectorTab, PlayMode, WorldSettings},
};

/// Renders the right Details / World Settings inspector panel.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw_inspector_panel(
    ui: &mut egui::Ui,
    editor: &mut EditorState,
    world_settings: &mut WorldSettings,
    selected_query: &mut Query<(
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
) {
    // Tab selector bar
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut editor.inspector_tab,
            InspectorTab::Details,
            egui::RichText::new("DETAILS").strong().size(11.5),
        );
        ui.selectable_value(
            &mut editor.inspector_tab,
            InspectorTab::World,
            egui::RichText::new("WORLD & SKY").strong().size(11.5),
        );
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| match editor.inspector_tab {
            InspectorTab::Details => {
                draw_details_tab(ui, editor, world_settings, selected_query);
            }
            InspectorTab::World => {
                draw_world_tab(ui, world_settings);
            }
        });
}

#[allow(clippy::type_complexity)]
fn draw_details_tab(
    ui: &mut egui::Ui,
    editor: &mut EditorState,
    world_settings: &mut WorldSettings,
    selected_query: &mut Query<(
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
) {
    let Some(selected) = editor.selected else {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("No object selected")
                    .strong()
                    .color(egui::Color32::from_rgb(150, 160, 175)),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Click any object in the 3D Viewport or Hierarchy to edit its Transform, PBR Material, Physics, and Collisions.")
                    .small()
                    .weak(),
            );
        });
        return;
    };

    let Ok((
        entity,
        mut name,
        mut scene_obj,
        mut transform,
        mut visibility,
        mat_opt,
        phys_opt,
        coll_opt,
        point_light_opt,
        spot_light_opt,
        dir_light_opt,
        lin_vel_opt,
    )) = selected_query.get_mut(selected)
    else {
        editor.selected = None;
        return;
    };

    // === OBJECT IDENTITY HEADER ===
    ui.horizontal(|ui| {
        let mut name_buf = name.as_str().to_string();
        let resp = ui.add(
            egui::TextEdit::singleline(&mut name_buf)
                .desired_width((ui.available_width() - 62.0).max(80.0))
                .font(egui::TextStyle::Body),
        );
        if resp.changed() {
            name.set(name_buf);
        }

        let mut is_vis = *visibility != Visibility::Hidden;
        if ui
            .checkbox(&mut is_vis, "")
            .on_hover_text("Toggle Object Visibility")
            .changed()
        {
            *visibility = if is_vis {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }

        if ui
            .small_button("Del")
            .on_hover_text("Delete Object (Delete)")
            .clicked()
        {
            editor.push_action(EditorAction::DeleteEntity(entity));
        }
    });

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{}  {}", scene_obj.kind.badge(), scene_obj.kind.label()))
                .small()
                .color(egui::Color32::from_rgb(115, 185, 250)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Duplicate").clicked() {
                editor.push_action(EditorAction::DuplicateEntity(entity));
            }
            if ui.small_button("Focus").clicked() {
                editor.push_action(EditorAction::FocusSelected);
            }
        });
    });

    ui.add_space(6.0);

    // === 1. TRANSFORM ===
    egui::CollapsingHeader::new(egui::RichText::new("Transform").strong())
        .default_open(true)
        .show(ui, |ui| {
            draw_vec3_row(ui, "Position", &mut transform.translation, 0.05, None);

            let (rx, ry, rz) = transform.rotation.to_euler(EulerRot::XYZ);
            let mut euler_deg = Vec3::new(rx.to_degrees(), ry.to_degrees(), rz.to_degrees());
            if draw_vec3_row(ui, "Rotation", &mut euler_deg, 0.5, Some("°")) {
                transform.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    euler_deg.x.to_radians(),
                    euler_deg.y.to_radians(),
                    euler_deg.z.to_radians(),
                );
            }

            let prev_scale = transform.scale;
            if draw_vec3_row(ui, "Scale", &mut transform.scale, 0.02, None) {
                transform.scale = transform.scale.max(Vec3::splat(0.05));
                if editor.uniform_scale_lock {
                    let ratio = if (transform.scale.x - prev_scale.x).abs() > 1e-4 {
                        transform.scale.x / prev_scale.x.max(0.01)
                    } else if (transform.scale.y - prev_scale.y).abs() > 1e-4 {
                        transform.scale.y / prev_scale.y.max(0.01)
                    } else {
                        transform.scale.z / prev_scale.z.max(0.01)
                    };
                    transform.scale = (prev_scale * ratio).max(Vec3::splat(0.05));
                }
            }

            ui.horizontal(|ui| {
                ui.checkbox(&mut editor.uniform_scale_lock, "Uniform Scale");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Reset").clicked() {
                        transform.translation = Vec3::new(0.0, 1.0, 0.0);
                        transform.rotation = Quat::IDENTITY;
                        transform.scale = Vec3::ONE;
                    }
                });
            });
        });

    ui.add_space(4.0);

    // === 2. GEOMETRY / MESH (PRIMITIVES) ===
    if let SceneObjectKind::Primitive(current_shape) = scene_obj.kind {
        egui::CollapsingHeader::new(egui::RichText::new("Geometry (Mesh)").strong())
            .default_open(true)
            .show(ui, |ui| {
                let mut chosen = current_shape;
                ui.horizontal(|ui| {
                    ui.label("Shape");
                    egui::ComboBox::from_id_salt("primitive_shape_combo")
                        .selected_text(chosen.display_name())
                        .show_ui(ui, |ui| {
                            for shape in PrimitiveShape::ALL {
                                ui.selectable_value(&mut chosen, shape, shape.display_name());
                            }
                        });
                });
                if chosen != current_shape {
                    scene_obj.kind = SceneObjectKind::Primitive(chosen);
                    scene_obj.shape_dirty = true;
                }
            });
        ui.add_space(4.0);
    } else if let SceneObjectKind::GltfModel(ref path) = scene_obj.kind {
        egui::CollapsingHeader::new(egui::RichText::new("3D Model Asset").strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.label(egui::RichText::new(path).monospace().small());
            });
        ui.add_space(4.0);
    }

    // === 3. PBR MATERIAL ===
    if let Some(mut mat) = mat_opt {
        egui::CollapsingHeader::new(egui::RichText::new("PBR Material").strong())
            .default_open(true)
            .show(ui, |ui| {
                let mut changed = false;

                // Quick Material Presets
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    if ui.small_button("Chrome").clicked() {
                        mat.base_color = [0.95, 0.96, 0.98, 1.0];
                        mat.metallic = 1.0;
                        mat.perceptual_roughness = 0.05;
                        mat.clearcoat = 0.2;
                        mat.emissive_intensity = 0.0;
                        changed = true;
                    }
                    if ui.small_button("Gold").clicked() {
                        mat.base_color = [0.98, 0.78, 0.32, 1.0];
                        mat.metallic = 1.0;
                        mat.perceptual_roughness = 0.14;
                        mat.clearcoat = 0.1;
                        mat.emissive_intensity = 0.0;
                        changed = true;
                    }
                    if ui.small_button("Matte").clicked() {
                        mat.metallic = 0.0;
                        mat.perceptual_roughness = 0.82;
                        mat.clearcoat = 0.0;
                        mat.emissive_intensity = 0.0;
                        changed = true;
                    }
                    if ui.small_button("Car Paint").clicked() {
                        mat.metallic = 0.35;
                        mat.perceptual_roughness = 0.22;
                        mat.clearcoat = 1.0;
                        mat.clearcoat_roughness = 0.05;
                        mat.emissive_intensity = 0.0;
                        changed = true;
                    }
                    if ui.small_button("Neon").clicked() {
                        mat.emissive_color = [mat.base_color[0], mat.base_color[1], mat.base_color[2]];
                        mat.emissive_intensity = 8.0;
                        changed = true;
                    }
                });

                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label("Base Color");
                    if ui.color_edit_button_rgba_unmultiplied(&mut mat.base_color).changed() {
                        changed = true;
                    }
                });

                changed |= ui
                    .add(egui::Slider::new(&mut mat.metallic, 0.0..=1.0).text("Metallic"))
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut mat.perceptual_roughness, 0.04..=1.0)
                            .text("Roughness"),
                    )
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(&mut mat.reflectance, 0.0..=1.0).text("Reflectance"))
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(&mut mat.clearcoat, 0.0..=1.0).text("Clearcoat"))
                    .changed();
                if mat.clearcoat > 0.01 {
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut mat.clearcoat_roughness, 0.04..=1.0)
                                .text("Coat Rough."),
                        )
                        .changed();
                }

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Emissive");
                    if ui.color_edit_button_rgb(&mut mat.emissive_color).changed() {
                        changed = true;
                    }
                    if ui
                        .add(
                            egui::DragValue::new(&mut mat.emissive_intensity)
                                .range(0.0..=40.0)
                                .speed(0.1)
                                .prefix("x"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });

                // Texture display + UV tiling
                ui.horizontal(|ui| {
                    ui.label("Texture");
                    let tex_label = mat
                        .texture_path
                        .as_deref()
                        .unwrap_or("None (double-click PNG in Content)");
                    ui.label(egui::RichText::new(tex_label).small().weak());
                    if mat.texture_path.is_some() && ui.small_button("Clear").clicked() {
                        mat.texture_path = None;
                        changed = true;
                    }
                });
                if mat.texture_path.is_some() {
                    changed |= ui
                        .add(egui::Slider::new(&mut mat.uv_scale, 0.1..=32.0).text("UV Tiling"))
                        .changed();
                }

                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut editor.save_material_name)
                            .hint_text("material_name")
                            .desired_width(120.0),
                    );
                    if ui.small_button("Save .mat").clicked() {
                        let fname = editor.save_material_name.clone();
                        editor.push_action(EditorAction::SaveMaterialPreset {
                            entity,
                            filename: fname,
                        });
                    }
                });

                if changed {
                    mat.dirty = true;
                }
            });
        ui.add_space(4.0);
    }

    // === 4. PHYSICS (RIGID BODY) ===
    if let Some(mut phys) = phys_opt {
        egui::CollapsingHeader::new(egui::RichText::new("Physics (RigidBody)").strong())
            .default_open(true)
            .show(ui, |ui| {
                let mut changed = false;

                changed |= ui
                    .checkbox(&mut phys.enabled, "Enable Physics Simulation")
                    .changed();

                if phys.enabled {
                    ui.horizontal(|ui| {
                        ui.label("Body Type");
                        egui::ComboBox::from_id_salt("physics_body_type")
                            .selected_text(phys.body_type.label())
                            .show_ui(ui, |ui| {
                                for mode in PhysicsBodyType::ALL {
                                    if ui
                                        .selectable_value(&mut phys.body_type, mode, mode.label())
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });

                    let hint = match phys.body_type {
                        PhysicsBodyType::Dynamic => "Affected by gravity, forces & collisions.",
                        PhysicsBodyType::Kinematic => "Moved by script/transform, pushes dynamic bodies.",
                        PhysicsBodyType::Static => "Immovable geometry (floors, walls, ramps).",
                    };
                    ui.label(egui::RichText::new(hint).small().weak());

                    if phys.body_type == PhysicsBodyType::Dynamic {
                        ui.horizontal(|ui| {
                            ui.label("Mass (kg)");
                            if ui
                                .add(
                                    egui::DragValue::new(&mut phys.mass)
                                        .range(0.05..=10_000.0)
                                        .speed(0.1),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });

                        changed |= ui
                            .add(
                                egui::Slider::new(&mut phys.gravity_scale, -3.0..=5.0)
                                    .text("Gravity Scale"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut phys.linear_damping, 0.0..=5.0)
                                    .text("Linear Damping"),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut phys.angular_damping, 0.0..=5.0)
                                    .text("Angular Damping"),
                            )
                            .changed();

                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.label("Lock Move:");
                            changed |= ui.checkbox(&mut phys.lock_translation[0], "X").changed();
                            changed |= ui.checkbox(&mut phys.lock_translation[1], "Y").changed();
                            changed |= ui.checkbox(&mut phys.lock_translation[2], "Z").changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Lock Rot:  ");
                            changed |= ui.checkbox(&mut phys.lock_rotation[0], "X").changed();
                            changed |= ui.checkbox(&mut phys.lock_rotation[1], "Y").changed();
                            changed |= ui.checkbox(&mut phys.lock_rotation[2], "Z").changed();
                        });

                        // Live velocity & impulse testers during Play mode
                        if editor.play_mode != PlayMode::Edit {
                            ui.separator();
                            if let Some(vel) = lin_vel_opt {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Velocity: ({:.2}, {:.2}, {:.2}) m/s",
                                        vel.0.x, vel.0.y, vel.0.z
                                    ))
                                    .monospace()
                                    .small(),
                                );
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button("Impulse +Y").clicked() {
                                    editor.push_action(EditorAction::ApplyImpulse {
                                        entity,
                                        impulse: Vec3::new(0.0, 9.0 * phys.mass.max(1.0), 0.0),
                                    });
                                }
                                if ui.small_button("Push +X").clicked() {
                                    editor.push_action(EditorAction::ApplyImpulse {
                                        entity,
                                        impulse: Vec3::new(8.0 * phys.mass.max(1.0), 1.5, 0.0),
                                    });
                                }
                            });
                        }
                    }
                }

                if changed {
                    phys.dirty = true;
                }
            });
        ui.add_space(4.0);
    }

    // === 5. COLLISIONS (COLLIDER) ===
    if let Some(mut coll) = coll_opt {
        egui::CollapsingHeader::new(egui::RichText::new("Collisions (Collider)").strong())
            .default_open(true)
            .show(ui, |ui| {
                let mut changed = false;

                changed |= ui
                    .checkbox(&mut coll.enabled, "Enable Collision")
                    .changed();

                if coll.enabled {
                    ui.horizontal(|ui| {
                        ui.label("Collider Shape");
                        egui::ComboBox::from_id_salt("collider_shape_combo")
                            .selected_text(coll.shape.label())
                            .show_ui(ui, |ui| {
                                for shape in ColliderShapeKind::ALL {
                                    if ui
                                        .selectable_value(&mut coll.shape, shape, shape.label())
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });

                    match coll.shape {
                        ColliderShapeKind::Auto => {
                            ui.label(
                                egui::RichText::new("Matches primitive geometry & Transform scale.")
                                    .small()
                                    .weak(),
                            );
                        }
                        ColliderShapeKind::Cuboid => {
                            let mut sz = Vec3::from_array(coll.box_size);
                            if draw_vec3_row(ui, "Box Size", &mut sz, 0.05, None) {
                                coll.box_size = sz.max(Vec3::splat(0.05)).to_array();
                                changed = true;
                            }
                        }
                        ColliderShapeKind::Sphere => {
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut coll.radius, 0.05..=10.0)
                                        .text("Radius"),
                                )
                                .changed();
                        }
                        ColliderShapeKind::Cylinder
                        | ColliderShapeKind::Capsule
                        | ColliderShapeKind::Cone => {
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut coll.radius, 0.05..=10.0)
                                        .text("Radius"),
                                )
                                .changed();
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut coll.height, 0.05..=20.0)
                                        .text("Height"),
                                )
                                .changed();
                        }
                    }

                    ui.add_space(3.0);
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut coll.restitution, 0.0..=1.0)
                                .text("Restitution (Bounce)"),
                        )
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut coll.friction, 0.0..=2.0).text("Friction"))
                        .changed();
                    changed |= ui
                        .checkbox(&mut coll.is_sensor, "Is Trigger / Sensor (No solid blocking)")
                        .changed();

                    ui.checkbox(
                        &mut world_settings.show_colliders,
                        "Show Collider Wireframes",
                    );
                }

                if changed {
                    coll.dirty = true;
                }
            });
        ui.add_space(4.0);
    }

    // === 6. LIGHT PROPERTIES ===
    if let Some(mut pl) = point_light_opt {
        egui::CollapsingHeader::new(egui::RichText::new("Point Light").strong())
            .default_open(true)
            .show(ui, |ui| {
                let mut rgb = [
                    pl.color.to_srgba().red,
                    pl.color.to_srgba().green,
                    pl.color.to_srgba().blue,
                ];
                ui.horizontal(|ui| {
                    ui.label("Color");
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        pl.color = Color::srgb(rgb[0], rgb[1], rgb[2]);
                    }
                });
                ui.add(
                    egui::Slider::new(&mut pl.intensity, 0.0..=10_000_000.0)
                        .logarithmic(true)
                        .text("Intensity (lm)"),
                );
                ui.add(egui::Slider::new(&mut pl.range, 0.5..=80.0).text("Range (m)"));
                ui.add(egui::Slider::new(&mut pl.radius, 0.0..=2.0).text("Radius"));
                ui.checkbox(&mut pl.shadow_maps_enabled, "Cast Shadows");
            });
    }

    if let Some(mut sl) = spot_light_opt {
        egui::CollapsingHeader::new(egui::RichText::new("Spot Light").strong())
            .default_open(true)
            .show(ui, |ui| {
                let mut rgb = [
                    sl.color.to_srgba().red,
                    sl.color.to_srgba().green,
                    sl.color.to_srgba().blue,
                ];
                ui.horizontal(|ui| {
                    ui.label("Color");
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        sl.color = Color::srgb(rgb[0], rgb[1], rgb[2]);
                    }
                });
                ui.add(
                    egui::Slider::new(&mut sl.intensity, 0.0..=20_000_000.0)
                        .logarithmic(true)
                        .text("Intensity (lm)"),
                );
                ui.add(egui::Slider::new(&mut sl.range, 1.0..=100.0).text("Range (m)"));
                let mut inner_deg = sl.inner_angle.to_degrees();
                let mut outer_deg = sl.outer_angle.to_degrees();
                if ui
                    .add(egui::Slider::new(&mut inner_deg, 1.0..=85.0).text("Inner Cone (°)"))
                    .changed()
                {
                    sl.inner_angle = inner_deg.min(outer_deg).to_radians();
                }
                if ui
                    .add(egui::Slider::new(&mut outer_deg, 2.0..=89.0).text("Outer Cone (°)"))
                    .changed()
                {
                    sl.outer_angle = outer_deg.max(inner_deg).to_radians();
                }
                ui.checkbox(&mut sl.shadow_maps_enabled, "Cast Shadows");
            });
    }

    if let Some(mut dl) = dir_light_opt {
        egui::CollapsingHeader::new(egui::RichText::new("Directional Sun Light").strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Synced with realistic Rayleigh/Mie Atmospheric Sky.")
                        .small()
                        .weak(),
                );
                ui.add(
                    egui::Slider::new(&mut world_settings.sun_elevation_deg, 1.0..=89.0)
                        .text("Elevation (°)"),
                );
                ui.add(
                    egui::Slider::new(&mut world_settings.sun_azimuth_deg, 0.0..=360.0)
                        .text("Azimuth (°)"),
                );
                if ui
                    .add(
                        egui::Slider::new(&mut world_settings.sun_illuminance, 1_000.0..=200_000.0)
                            .logarithmic(true)
                            .text("Illuminance"),
                    )
                    .changed()
                {
                    dl.illuminance = world_settings.sun_illuminance;
                }
                if ui
                    .checkbox(&mut world_settings.shadow_maps, "Cascaded Shadows")
                    .changed()
                {
                    dl.shadow_maps_enabled = world_settings.shadow_maps;
                }
            });
    }
}

fn draw_world_tab(ui: &mut egui::Ui, world: &mut WorldSettings) {
    egui::CollapsingHeader::new(egui::RichText::new("Atmosphere & Sunlight").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                if ui.small_button("Morning").clicked() {
                    world.sun_elevation_deg = 16.0;
                    world.sun_azimuth_deg = 65.0;
                    world.exposure_ev100 = 12.8;
                }
                if ui.small_button("Midday").clicked() {
                    world.sun_elevation_deg = 58.0;
                    world.sun_azimuth_deg = 30.0;
                    world.exposure_ev100 = 13.4;
                }
                if ui.small_button("Golden Sunset").clicked() {
                    world.sun_elevation_deg = 5.5;
                    world.sun_azimuth_deg = 245.0;
                    world.exposure_ev100 = 12.1;
                }
                if ui.small_button("Twilight").clicked() {
                    world.sun_elevation_deg = 1.8;
                    world.sun_azimuth_deg = 260.0;
                    world.exposure_ev100 = 10.6;
                }
            });

            ui.add_space(4.0);
            ui.add(
                egui::Slider::new(&mut world.sun_elevation_deg, 1.0..=89.0)
                    .text("Sun Elevation (°)"),
            );
            ui.add(
                egui::Slider::new(&mut world.sun_azimuth_deg, 0.0..=360.0).text("Sun Azimuth (°)"),
            );
            ui.add(
                egui::Slider::new(&mut world.sun_illuminance, 5_000.0..=200_000.0)
                    .logarithmic(true)
                    .text("Sun Lux"),
            );
            ui.checkbox(&mut world.shadow_maps, "Enable Sun Shadow Maps");
        });

    ui.add_space(4.0);

    egui::CollapsingHeader::new(egui::RichText::new("Camera & Post-Processing").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(&mut world.exposure_ev100, 8.0..=16.5).text("Exposure EV100"));
            ui.add(egui::Slider::new(&mut world.bloom_intensity, 0.0..=0.8).text("Bloom Intensity"));
        });

    ui.add_space(4.0);

    egui::CollapsingHeader::new(egui::RichText::new("Global Physics").strong())
        .default_open(true)
        .show(ui, |ui| {
            let mut g = Vec3::from_array(world.gravity);
            if draw_vec3_row(ui, "Gravity", &mut g, 0.1, None) {
                world.gravity = g.to_array();
            }
            ui.horizontal(|ui| {
                if ui.small_button("Earth (-9.81)").clicked() {
                    world.gravity = [0.0, -9.81, 0.0];
                }
                if ui.small_button("Moon (-1.62)").clicked() {
                    world.gravity = [0.0, -1.62, 0.0];
                }
                if ui.small_button("Zero-G").clicked() {
                    world.gravity = [0.0, 0.0, 0.0];
                }
            });
        });

    ui.add_space(4.0);

    egui::CollapsingHeader::new(egui::RichText::new("Viewport Overlays").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.checkbox(&mut world.show_grid, "Show Reference Grid");
            ui.checkbox(&mut world.show_colliders, "Show Physics Colliders");
            ui.checkbox(&mut world.show_gizmos, "Show Selection & Gizmos");
            ui.horizontal(|ui| {
                ui.checkbox(&mut world.snap_enabled, "Grid Snap");
                ui.add(
                    egui::DragValue::new(&mut world.snap_step)
                        .range(0.05..=10.0)
                        .speed(0.05)
                        .suffix(" m"),
                );
            });
        });
}

/// Renders an Unreal/Unity-style colored X / Y / Z Vec3 drag row.
fn draw_vec3_row(
    ui: &mut egui::Ui,
    label: &str,
    vec: &mut Vec3,
    speed: f32,
    suffix: Option<&str>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([58.0, 18.0], egui::Label::new(label));
        ui.spacing_mut().item_spacing.x = 4.0;

        let axes = [
            ("X", &mut vec.x, egui::Color32::from_rgb(230, 85, 85)),
            ("Y", &mut vec.y, egui::Color32::from_rgb(80, 210, 105)),
            ("Z", &mut vec.z, egui::Color32::from_rgb(80, 155, 245)),
        ];

        for (axis_lbl, val, col) in axes {
            ui.label(egui::RichText::new(axis_lbl).strong().size(11.0).color(col));
            let mut dv = egui::DragValue::new(val).speed(speed).max_decimals(2);
            if let Some(suf) = suffix {
                dv = dv.suffix(suf);
            }
            if ui.add_sized([46.0, 18.0], dv).changed() {
                changed = true;
            }
        }
    });
    changed
}
