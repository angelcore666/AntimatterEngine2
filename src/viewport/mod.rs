pub mod camera;
pub mod gizmos;
pub mod picking;

use bevy::prelude::*;

use crate::viewport::{
    camera::{editor_camera_controller, editor_shortcuts, setup_cameras},
    gizmos::{GizmoDragState, draw_viewport_gizmos, gizmo_interaction_system},
    picking::viewport_picking_system,
};

pub struct ViewportPlugin;

impl Plugin for ViewportPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GizmoDragState>()
            .add_systems(Startup, setup_cameras)
            .add_systems(
                Update,
                (
                    editor_shortcuts,
                    gizmo_interaction_system,
                    viewport_picking_system,
                    editor_camera_controller,
                    draw_viewport_gizmos,
                )
                    .chain(),
            );
    }
}
