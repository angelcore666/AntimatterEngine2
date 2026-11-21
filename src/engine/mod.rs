pub mod physics;
pub mod scene_object;
pub mod serialization;
pub mod spawner;
pub mod state;

use avian3d::prelude::*;
use bevy::{
    light::{Atmosphere, atmosphere::ScatteringMedium},
    prelude::*,
};

use crate::engine::{
    physics::{
        init_physics_paused, process_editor_actions, sync_collider_components,
        sync_materials_and_shapes, sync_physics_components, sync_world_settings,
        update_editor_telemetry,
    },
    spawner::spawn_showcase_scene,
    state::{EditorState, PlaySnapshot, ViewportState, WorldSettings},
};

pub struct EngineCorePlugin;

impl Plugin for EngineCorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorState>()
            .init_resource::<WorldSettings>()
            .init_resource::<ViewportState>()
            .init_resource::<PlaySnapshot>()
            .add_plugins((PhysicsPlugins::default(), PhysicsDebugPlugin))
            .add_systems(Startup, (init_physics_paused, setup_initial_world))
            .add_systems(
                Update,
                (
                    process_editor_actions,
                    sync_materials_and_shapes,
                    sync_physics_components,
                    sync_collider_components,
                    sync_world_settings,
                    update_editor_telemetry,
                )
                    .chain(),
            );
    }
}

fn setup_initial_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scattering_mediums: ResMut<Assets<ScatteringMedium>>,
    asset_server: Res<AssetServer>,
    world_settings: Res<WorldSettings>,
    mut editor: ResMut<EditorState>,
) {
    // Realistic physical Rayleigh + Mie atmospheric scattering sky (Earth preset)
    let earth_medium = scattering_mediums.add(ScatteringMedium::earth(256, 256));
    commands.spawn(Atmosphere::earth(earth_medium));

    // Spawn the starter PBR + physics showcase scene
    let initial_selected = spawn_showcase_scene(
        &mut commands,
        &mut meshes,
        &mut materials,
        &asset_server,
        &world_settings,
    );
    editor.selected = Some(initial_selected);
}
