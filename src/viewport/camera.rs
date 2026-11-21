use bevy::{
    camera::{CameraOutputMode, Exposure, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel},
    light::AtmosphereEnvironmentMapLight,
    pbr::AtmosphereSettings,
    post_process::bloom::Bloom,
    prelude::*,
    render::render_resource::BlendState,
};
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};

use crate::engine::state::{EditorAction, EditorState, TransformTool, ViewportState, WorldSettings};

#[derive(Component, Debug)]
pub struct EditorCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub orbit_pivot: Vec3,
    pub orbit_distance: f32,
    pub fly_speed: f32,
    pub focus_target: Option<Vec3>,
}

impl Default for EditorCamera {
    fn default() -> Self {
        let initial_pos = Vec3::new(6.8, 4.6, 8.2);
        let pivot = Vec3::new(0.0, 1.2, 0.2);
        let offset = initial_pos - pivot;
        let dist = offset.length();
        let look = (pivot - initial_pos).normalize();
        let yaw = (-look.x).atan2(-look.z);
        let pitch = look.y.clamp(-0.99, 0.99).asin();
        Self {
            yaw,
            pitch,
            orbit_pivot: pivot,
            orbit_distance: dist,
            fly_speed: 6.5,
            focus_target: None,
        }
    }
}

/// Spawns the realistic 3D PBR Viewport Camera (order 0) and dedicated Egui UI Overlay Camera (order 1).
pub fn setup_cameras(
    mut commands: Commands,
    mut egui_global_settings: ResMut<EguiGlobalSettings>,
    world_settings: Res<WorldSettings>,
) {
    // We attach PrimaryEguiContext manually to a dedicated overlay Camera2d so our 3D camera
    // can freely restrict its Camera.viewport to the central region between UI panels.
    egui_global_settings.auto_create_primary_context = false;

    let cam_ctrl = EditorCamera::default();
    let rotation = Quat::from_euler(EulerRot::YXZ, cam_ctrl.yaw, cam_ctrl.pitch, 0.0);
    let translation = cam_ctrl.orbit_pivot + rotation * Vec3::Z * cam_ctrl.orbit_distance;

    // 1. Main 3D Realistic PBR Camera
    commands.spawn((
        Name::new("Editor Camera 3D"),
        cam_ctrl,
        Camera3d::default(),
        Camera {
            order: 0,
            ..default()
        },
        Transform::from_translation(translation).with_rotation(rotation),
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight::default(),
        Exposure {
            ev100: world_settings.exposure_ev100,
        },
        Tonemapping::AcesFitted,
        Bloom {
            intensity: world_settings.bloom_intensity,
            ..Bloom::NATURAL
        },
        Msaa::Sample4,
    ));

    // 2. Full-window Egui Overlay Camera
    commands.spawn((
        Name::new("Editor UI Camera"),
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

/// Unreal/Blender-style 3D viewport camera navigation:
/// - RMB + Mouse: Free-look, RMB + WASD/QE (+Shift boost): Free-fly
/// - Alt + LMB or MMB + Mouse: Orbit around pivot
/// - Shift + MMB + Mouse: Pan
/// - Mouse Wheel: Zoom (or change fly speed while holding RMB)
#[allow(clippy::too_many_arguments)]
pub fn editor_camera_controller(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut motion_reader: MessageReader<MouseMotion>,
    mut wheel_reader: MessageReader<MouseWheel>,
    viewport: Res<ViewportState>,
    mut camera_query: Query<(&mut EditorCamera, &mut Transform)>,
) {
    let mut mouse_delta = Vec2::ZERO;
    for ev in motion_reader.read() {
        mouse_delta += ev.delta;
    }

    let mut scroll_y = 0.0f32;
    for ev in wheel_reader.read() {
        scroll_y += match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y * 0.02,
        };
    }

    let Ok((mut cam, mut tf)) = camera_query.single_mut() else {
        return;
    };

    let dt = time.delta_secs().min(0.05);

    // Smooth camera focus interpolation (triggered by F key)
    if let Some(target) = cam.focus_target {
        let lerp_t = (dt * 9.0).clamp(0.0, 1.0);
        cam.orbit_pivot = cam.orbit_pivot.lerp(target, lerp_t);
        cam.orbit_distance = cam.orbit_distance.lerp(4.8, lerp_t);
        let rot = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
        tf.rotation = rot;
        tf.translation = cam.orbit_pivot + rot * Vec3::Z * cam.orbit_distance;
        if cam.orbit_pivot.distance(target) < 0.02 && (cam.orbit_distance - 4.8).abs() < 0.05 {
            cam.focus_target = None;
        }
        return;
    }

    // Only interact when pointer is inside the 3D viewport (or already navigating)
    let rmb = mouse_buttons.pressed(MouseButton::Right);
    let mmb = mouse_buttons.pressed(MouseButton::Middle);
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let alt_orbit = alt && mouse_buttons.pressed(MouseButton::Left);

    if viewport.egui_wants_pointer && !rmb && !mmb && !alt_orbit {
        return;
    }
    if !viewport.pointer_in_viewport && !rmb && !mmb && !alt_orbit {
        return;
    }
    if viewport.gizmo_dragging {
        return;
    }

    let look_sensitivity = 0.0036;

    // 1. Free-fly mode (RMB held)
    if rmb {
        cam.focus_target = None;
        if mouse_delta.length_squared() > 0.0 {
            cam.yaw -= mouse_delta.x * look_sensitivity;
            cam.pitch = (cam.pitch - mouse_delta.y * look_sensitivity).clamp(-1.52, 1.52);
            tf.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
        }

        if scroll_y.abs() > 0.0 {
            cam.fly_speed = (cam.fly_speed * (1.0 + scroll_y * 0.14)).clamp(1.0, 60.0);
        }

        let mut move_dir = Vec3::ZERO;
        let forward = tf.forward().as_vec3();
        let right = tf.right().as_vec3();

        if keys.pressed(KeyCode::KeyW) {
            move_dir += forward;
        }
        if keys.pressed(KeyCode::KeyS) {
            move_dir -= forward;
        }
        if keys.pressed(KeyCode::KeyD) {
            move_dir += right;
        }
        if keys.pressed(KeyCode::KeyA) {
            move_dir -= right;
        }
        if keys.pressed(KeyCode::KeyE) || keys.pressed(KeyCode::Space) {
            move_dir += Vec3::Y;
        }
        if keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::ControlLeft) {
            move_dir -= Vec3::Y;
        }

        if move_dir.length_squared() > 0.0 {
            let speed = cam.fly_speed * if shift { 2.8 } else { 1.0 };
            tf.translation += move_dir.normalize() * speed * dt;
        }

        // Keep orbit pivot synced ahead of camera
        cam.orbit_pivot = tf.translation + tf.forward().as_vec3() * cam.orbit_distance;
        return;
    }

    // 2. Pan (Shift + MMB)
    if mmb && shift {
        if mouse_delta.length_squared() > 0.0 {
            let pan_scale = (cam.orbit_distance * 0.0014).max(0.002);
            let right = tf.right().as_vec3();
            let up = tf.up().as_vec3();
            let delta = (-right * mouse_delta.x + up * mouse_delta.y) * pan_scale;
            cam.orbit_pivot += delta;
            tf.translation += delta;
        }
        return;
    }

    // 3. Orbit (MMB or Alt + LMB)
    if mmb || alt_orbit {
        if mouse_delta.length_squared() > 0.0 {
            cam.yaw -= mouse_delta.x * look_sensitivity * 1.2;
            cam.pitch = (cam.pitch - mouse_delta.y * look_sensitivity * 1.2).clamp(-1.52, 1.52);
            let rot = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
            tf.rotation = rot;
            tf.translation = cam.orbit_pivot + rot * Vec3::Z * cam.orbit_distance;
        }
        return;
    }

    // 4. Scroll wheel zoom inside viewport
    if scroll_y.abs() > 0.0 && viewport.pointer_in_viewport && !viewport.egui_wants_pointer {
        let factor = (1.0 - scroll_y * 0.12).clamp(0.75, 1.3);
        cam.orbit_distance = (cam.orbit_distance * factor).clamp(0.8, 120.0);
        let rot = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
        tf.rotation = rot;
        tf.translation = cam.orbit_pivot + rot * Vec3::Z * cam.orbit_distance;
    }
}

/// Handles global editor keyboard shortcuts when egui text fields don't hold focus.
pub fn editor_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    viewport: Res<ViewportState>,
    mut editor: ResMut<EditorState>,
) {
    if viewport.egui_wants_keyboard || mouse_buttons.pressed(MouseButton::Right) {
        return;
    }

    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);

    if ctrl && keys.just_pressed(KeyCode::KeyD) {
        if let Some(sel) = editor.selected {
            editor.push_action(EditorAction::DuplicateEntity(sel));
        }
        return;
    }

    if ctrl && keys.just_pressed(KeyCode::KeyS) {
        let name = editor.scene_name.clone();
        editor.push_action(EditorAction::SaveScene(name));
        return;
    }

    if !ctrl {
        if keys.just_pressed(KeyCode::KeyQ) {
            editor.transform_tool = TransformTool::Select;
        } else if keys.just_pressed(KeyCode::KeyW) {
            editor.transform_tool = TransformTool::Translate;
        } else if keys.just_pressed(KeyCode::KeyE) {
            editor.transform_tool = TransformTool::Rotate;
        } else if keys.just_pressed(KeyCode::KeyR) {
            editor.transform_tool = TransformTool::Scale;
        } else if keys.just_pressed(KeyCode::KeyF) {
            editor.push_action(EditorAction::FocusSelected);
        } else if keys.just_pressed(KeyCode::Delete)
            && let Some(sel) = editor.selected
        {
            editor.push_action(EditorAction::DeleteEntity(sel));
        }
    }
}
