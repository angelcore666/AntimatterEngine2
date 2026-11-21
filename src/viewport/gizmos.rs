use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    engine::{
        scene_object::{SceneObject, SceneObjectKind},
        state::{EditorState, TransformTool, ViewportState, WorldSettings},
    },
    viewport::camera::EditorCamera,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoAxis {
    X,
    Y,
    Z,
}

impl GizmoAxis {
    pub const ALL: [GizmoAxis; 3] = [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z];

    pub fn dir(self) -> Vec3 {
        match self {
            GizmoAxis::X => Vec3::X,
            GizmoAxis::Y => Vec3::Y,
            GizmoAxis::Z => Vec3::Z,
        }
    }

    pub fn color(self, highlighted: bool) -> Color {
        if highlighted {
            return Color::srgb(1.0, 0.92, 0.25);
        }
        match self {
            GizmoAxis::X => Color::srgb(0.95, 0.26, 0.26),
            GizmoAxis::Y => Color::srgb(0.28, 0.88, 0.36),
            GizmoAxis::Z => Color::srgb(0.25, 0.56, 0.98),
        }
    }
}

/// Tracks hover and live drag state for the 3D transform gizmo.
#[derive(Resource, Default)]
pub struct GizmoDragState {
    pub hovered_axis: Option<GizmoAxis>,
    pub active_axis: Option<GizmoAxis>,
    pub drag_origin_world: Vec3,
    pub drag_start_axis_t: f32,
    pub drag_start_cursor: Vec2,
    pub start_transform: Transform,
}

/// Closest parameter `t` along axis line `(origin + axis_dir * t)` to a 3D mouse ray.
fn ray_axis_closest_t(ray: Ray3d, origin: Vec3, axis_dir: Vec3) -> Option<(f32, f32)> {
    let d1 = *ray.direction;
    let d2 = axis_dir;
    let r = ray.origin - origin;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let b = d1.dot(d2);
    let c = d1.dot(r);
    let denom = a * e - b * b;
    if denom.abs() < 1e-5 {
        return None;
    }
    let s = (b * f - c * e) / denom;
    if s < 0.0 {
        return None;
    }
    let t = (a * f - b * c) / denom;
    let pt_ray = ray.origin + d1 * s;
    let pt_axis = origin + d2 * t;
    Some((t, pt_ray.distance(pt_axis)))
}

/// Interactive 3D Transform Gizmo hover & drag controller (Translate / Rotate / Scale).
#[allow(clippy::too_many_arguments)]
pub fn gizmo_interaction_system(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    camera_query: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    editor: Res<EditorState>,
    world_settings: Res<WorldSettings>,
    mut viewport: ResMut<ViewportState>,
    mut gizmo_state: ResMut<GizmoDragState>,
    mut transform_query: Query<(&mut Transform, &GlobalTransform)>,
    parents_query: Query<&ChildOf>,
    parent_gtf_query: Query<&GlobalTransform, Without<EditorCamera>>,
) {
    if !world_settings.show_gizmos || editor.transform_tool == TransformTool::Select {
        gizmo_state.hovered_axis = None;
        gizmo_state.active_axis = None;
        viewport.gizmo_dragging = false;
        return;
    }

    let Some(selected) = editor.selected else {
        gizmo_state.hovered_axis = None;
        gizmo_state.active_axis = None;
        viewport.gizmo_dragging = false;
        return;
    };

    let Ok(window) = window_query.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        gizmo_state.hovered_axis = None;
        return;
    };
    let Ok((camera, cam_gtf)) = camera_query.single() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(cam_gtf, cursor_pos) else {
        return;
    };
    let Ok((mut selected_tf, selected_gtf)) = transform_query.get_mut(selected) else {
        return;
    };

    let origin = selected_gtf.translation();
    let cam_dist = cam_gtf.translation().distance(origin).max(1.0);
    let handle_len = (cam_dist * 0.16).clamp(0.6, 5.0);

    // Handle active drag release
    if !mouse_buttons.pressed(MouseButton::Left) {
        gizmo_state.active_axis = None;
        viewport.gizmo_dragging = false;
    }

    // Active drag update
    if let Some(axis) = gizmo_state.active_axis {
        viewport.gizmo_dragging = true;
        let axis_dir = axis.dir();

        // Compute parent inverse rotation/scale so dragging works smoothly even for child entities!
        let parent_inv_rot = parents_query
            .get(selected)
            .ok()
            .and_then(|p| parent_gtf_query.get(p.parent()).ok())
            .map(|pg| pg.to_scale_rotation_translation().1.inverse())
            .unwrap_or(Quat::IDENTITY);

        match editor.transform_tool {
            TransformTool::Translate => {
                if let Some((t, _)) = ray_axis_closest_t(ray, gizmo_state.drag_origin_world, axis_dir) {
                    let mut delta_scalar = t - gizmo_state.drag_start_axis_t;
                    if world_settings.snap_enabled && world_settings.snap_step > 0.001 {
                        let step = world_settings.snap_step;
                        delta_scalar = (delta_scalar / step).round() * step;
                    }
                    let world_delta = axis_dir * delta_scalar;
                    let local_delta = parent_inv_rot * world_delta;
                    selected_tf.translation = gizmo_state.start_transform.translation + local_delta;
                }
            }
            TransformTool::Rotate => {
                let pixel_dx = cursor_pos.x - gizmo_state.drag_start_cursor.x;
                let mut angle = pixel_dx * 0.012;
                if world_settings.snap_enabled {
                    let step = 15.0_f32.to_radians();
                    angle = (angle / step).round() * step;
                }
                let delta_rot = Quat::from_axis_angle(axis_dir, angle);
                selected_tf.rotation = (delta_rot * gizmo_state.start_transform.rotation).normalize();
            }
            TransformTool::Scale => {
                if let Some((t, _)) = ray_axis_closest_t(ray, gizmo_state.drag_origin_world, axis_dir) {
                    let delta = (t - gizmo_state.drag_start_axis_t) / handle_len;
                    let factor = (1.0 + delta).clamp(0.05, 50.0);
                    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                    if shift || editor.uniform_scale_lock {
                        selected_tf.scale = gizmo_state.start_transform.scale * factor;
                    } else {
                        let mut new_scale = gizmo_state.start_transform.scale;
                        match axis {
                            GizmoAxis::X => new_scale.x = (new_scale.x * factor).max(0.05),
                            GizmoAxis::Y => new_scale.y = (new_scale.y * factor).max(0.05),
                            GizmoAxis::Z => new_scale.z = (new_scale.z * factor).max(0.05),
                        }
                        selected_tf.scale = new_scale;
                    }
                }
            }
            TransformTool::Select => {}
        }
        return;
    }

    // Hover test (only when pointer is inside viewport and not Alt-orbiting)
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt || viewport.egui_wants_pointer || !viewport.pointer_in_viewport {
        gizmo_state.hovered_axis = None;
        return;
    }

    let hit_threshold = handle_len * 0.14;
    let mut best_hit: Option<(GizmoAxis, f32, f32)> = None;

    if editor.transform_tool == TransformTool::Rotate {
        let ring_radius = handle_len * 0.82;
        let ring_tol = handle_len * 0.14;
        for axis in GizmoAxis::ALL {
            let normal = axis.dir();
            let denom = ray.direction.dot(normal);
            if denom.abs() > 1e-4 {
                let s = (origin - ray.origin).dot(normal) / denom;
                if s > 0.0 {
                    let hit_pt = ray.origin + *ray.direction * s;
                    let radial_err = (hit_pt.distance(origin) - ring_radius).abs();
                    if radial_err <= ring_tol
                        && best_hit.is_none_or(|(_, _, bd)| radial_err < bd)
                    {
                        best_hit = Some((axis, 0.0, radial_err));
                    }
                }
            }
        }
    } else {
        for axis in GizmoAxis::ALL {
            let axis_dir = axis.dir();
            if let Some((t, dist)) = ray_axis_closest_t(ray, origin, axis_dir) {
                let valid_t = t >= 0.08 * handle_len && t <= handle_len * 1.18;
                if valid_t && dist <= hit_threshold && best_hit.is_none_or(|(_, _, bd)| dist < bd) {
                    best_hit = Some((axis, t, dist));
                }
            }
        }
    }

    gizmo_state.hovered_axis = best_hit.map(|(a, _, _)| a);

    // Begin dragging if LMB just pressed over a gizmo handle
    if mouse_buttons.just_pressed(MouseButton::Left)
        && let Some((axis, start_t, _)) = best_hit
    {
        gizmo_state.active_axis = Some(axis);
        gizmo_state.drag_origin_world = origin;
        gizmo_state.drag_start_axis_t = start_t;
        gizmo_state.drag_start_cursor = cursor_pos;
        gizmo_state.start_transform = *selected_tf;
        viewport.gizmo_dragging = true;
    }
}

/// Renders the world grid, light indicators, selection highlight, and interactive 3D gizmos.
pub fn draw_viewport_gizmos(
    mut gizmos: Gizmos,
    editor: Res<EditorState>,
    world_settings: Res<WorldSettings>,
    gizmo_state: Res<GizmoDragState>,
    camera_query: Query<&GlobalTransform, With<EditorCamera>>,
    scene_objects: Query<(Entity, &SceneObject, &GlobalTransform, &Transform)>,
) {
    // 1. Reference World Grid + Origin Axes
    if world_settings.show_grid {
        let half = 12;
        let grid_color = Color::srgba(0.45, 0.50, 0.58, 0.28);
        let major_color = Color::srgba(0.62, 0.68, 0.78, 0.42);
        let y = 0.004;

        for i in -half..=half {
            let f = i as f32;
            let color = if i % 4 == 0 { major_color } else { grid_color };
            if i != 0 {
                gizmos.line(Vec3::new(f, y, -half as f32), Vec3::new(f, y, half as f32), color);
                gizmos.line(Vec3::new(-half as f32, y, f), Vec3::new(half as f32, y, f), color);
            }
        }

        // Crisp RGB World Origin Axes
        gizmos.line(
            Vec3::new(-half as f32, y + 0.002, 0.0),
            Vec3::new(half as f32, y + 0.002, 0.0),
            Color::srgba(0.90, 0.25, 0.25, 0.65),
        );
        gizmos.line(
            Vec3::new(0.0, y + 0.002, -half as f32),
            Vec3::new(0.0, y + 0.002, half as f32),
            Color::srgba(0.25, 0.55, 0.95, 0.65),
        );
    }

    if !world_settings.show_gizmos {
        return;
    }

    // 2. Subtle Light & Empty Node indicators
    for (entity, obj, gtf, _) in &scene_objects {
        let is_selected = editor.selected == Some(entity);
        let pos = gtf.translation();
        match obj.kind {
            SceneObjectKind::PointLight => {
                let col = if is_selected {
                    Color::srgb(1.0, 0.94, 0.35)
                } else {
                    Color::srgba(1.0, 0.85, 0.45, 0.8)
                };
                gizmos.sphere(Isometry3d::from_translation(pos), 0.22, col);
                for dir in [Vec3::X, Vec3::Y, Vec3::Z] {
                    gizmos.line(pos - dir * 0.35, pos + dir * 0.35, col);
                }
            }
            SceneObjectKind::SpotLight => {
                let col = if is_selected {
                    Color::srgb(1.0, 0.94, 0.35)
                } else {
                    Color::srgba(1.0, 0.80, 0.35, 0.85)
                };
                let fwd = gtf.forward().as_vec3();
                gizmos.sphere(Isometry3d::from_translation(pos), 0.18, col);
                gizmos.arrow(pos, pos + fwd * 1.4, col);
            }
            SceneObjectKind::Empty => {
                let col = if is_selected {
                    Color::srgb(0.4, 0.88, 1.0)
                } else {
                    Color::srgba(0.65, 0.72, 0.82, 0.45)
                };
                for dir in [Vec3::X, Vec3::Y, Vec3::Z] {
                    gizmos.line(pos - dir * 0.22, pos + dir * 0.22, col);
                }
            }
            _ => {}
        }
    }

    // 3. Selected Entity Highlight + Interactive Transform Gizmo
    let Some(selected) = editor.selected else {
        return;
    };
    let Ok((_, obj, gtf, _local_tf)) = scene_objects.get(selected) else {
        return;
    };

    let (scale, rot, pos) = gtf.to_scale_rotation_translation();

    // Subtle selection wireframe box around primitives
    if matches!(obj.kind, SceneObjectKind::Primitive(_) | SceneObjectKind::GltfModel(_)) {
        let box_tf = Transform::from_translation(pos)
            .with_rotation(rot)
            .with_scale(scale * 1.035);
        gizmos.cube(box_tf, Color::srgba(0.28, 0.74, 1.0, 0.75));
    }

    let cam_pos = camera_query
        .single()
        .map(|c| c.translation())
        .unwrap_or(Vec3::new(6.0, 4.0, 8.0));
    let cam_dist = cam_pos.distance(pos).max(1.0);
    let len = (cam_dist * 0.16).clamp(0.6, 5.0);

    match editor.transform_tool {
        TransformTool::Select => {}
        TransformTool::Translate => {
            for axis in GizmoAxis::ALL {
                let highlighted =
                    gizmo_state.active_axis == Some(axis) || gizmo_state.hovered_axis == Some(axis);
                let col = axis.color(highlighted);
                gizmos.arrow(pos, pos + axis.dir() * len, col);
            }
        }
        TransformTool::Rotate => {
            let radius = len * 0.82;
            let ring_specs = [
                (GizmoAxis::X, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
                (GizmoAxis::Y, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                (GizmoAxis::Z, Quat::IDENTITY),
            ];
            for (axis, ring_rot) in ring_specs {
                let highlighted =
                    gizmo_state.active_axis == Some(axis) || gizmo_state.hovered_axis == Some(axis);
                let col = axis.color(highlighted);
                gizmos.circle(Isometry3d::new(pos, ring_rot), radius, col);
                gizmos.line(pos, pos + axis.dir() * (len * 0.45), col);
            }
        }
        TransformTool::Scale => {
            for axis in GizmoAxis::ALL {
                let highlighted =
                    gizmo_state.active_axis == Some(axis) || gizmo_state.hovered_axis == Some(axis);
                let col = axis.color(highlighted);
                let tip = pos + axis.dir() * len;
                gizmos.line(pos, tip, col);
                let cap_size = len * 0.12;
                gizmos.cube(
                    Transform::from_translation(tip).with_scale(Vec3::splat(cap_size)),
                    col,
                );
            }
        }
    }
}
