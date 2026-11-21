use bevy::{
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    engine::{
        scene_object::{SceneObject, SceneObjectKind},
        state::{EditorState, ViewportState},
    },
    viewport::{camera::EditorCamera, gizmos::GizmoDragState},
};

/// Click objects directly in the 3D viewport to select them.
#[allow(clippy::too_many_arguments)]
pub fn viewport_picking_system(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    camera_query: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    mut ray_cast: MeshRayCast,
    scene_objects: Query<(Entity, &SceneObject, &GlobalTransform)>,
    parents_query: Query<&ChildOf>,
    viewport: Res<ViewportState>,
    gizmo_state: Res<GizmoDragState>,
    mut editor: ResMut<EditorState>,
) {
    if !mouse_buttons.just_pressed(MouseButton::Left) {
        return;
    }

    // Do not pick when hovering UI, holding Alt (orbit), or interacting with a 3D gizmo handle
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt
        || viewport.egui_wants_pointer
        || !viewport.pointer_in_viewport
        || gizmo_state.active_axis.is_some()
        || gizmo_state.hovered_axis.is_some()
    {
        return;
    }

    let Ok(window) = window_query.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    let Ok((camera, cam_gtf)) = camera_query.single() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(cam_gtf, cursor_pos) else {
        return;
    };

    // 1. Mesh raycast (handles both primitives and nested GLTF child meshes)
    let hits = ray_cast.cast_ray(ray, &MeshRayCastSettings::default());
    for (hit_entity, _hit_data) in hits {
        if let Some(root_scene_entity) = resolve_scene_object(*hit_entity, &scene_objects, &parents_query)
        {
            editor.selected = Some(root_scene_entity);
            return;
        }
    }

    // 2. Fallback sphere pick for PointLight / SpotLight / Empty gizmo icons
    let mut closest_non_mesh: Option<(Entity, f32)> = None;
    for (entity, obj, gtf) in &scene_objects {
        if !matches!(
            obj.kind,
            SceneObjectKind::PointLight | SceneObjectKind::SpotLight | SceneObjectKind::Empty
        ) {
            continue;
        }
        let center = gtf.translation();
        let to_center = center - ray.origin;
        let t = to_center.dot(*ray.direction);
        if t <= 0.0 {
            continue;
        }
        let closest_pt = ray.origin + *ray.direction * t;
        let dist_to_ray = closest_pt.distance(center);
        let pick_radius = (t * 0.045).clamp(0.25, 0.75);
        if dist_to_ray <= pick_radius
            && closest_non_mesh.is_none_or(|(_, best_t)| t < best_t)
        {
            closest_non_mesh = Some((entity, t));
        }
    }

    if let Some((entity, _)) = closest_non_mesh {
        editor.selected = Some(entity);
    } else {
        editor.selected = None;
    }
}

/// Walks up the hierarchy (`ChildOf`) from a hit mesh to its owning `SceneObject`.
fn resolve_scene_object(
    mut current: Entity,
    scene_objects: &Query<(Entity, &SceneObject, &GlobalTransform)>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    for _ in 0..32 {
        if scene_objects.get(current).is_ok() {
            return Some(current);
        }
        if let Ok(parent) = parents.get(current) {
            current = parent.parent();
        } else {
            break;
        }
    }
    None
}
