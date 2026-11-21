mod editor;
mod engine;
mod viewport;

use bevy::{
    asset::AssetPlugin,
    prelude::*,
    window::{PresentMode, WindowResolution},
};

use crate::{
    editor::EditorUiPlugin,
    engine::{EngineCorePlugin, serialization::content_root_dir},
    viewport::ViewportPlugin,
};

fn main() {
    let content_dir = content_root_dir()
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.07, 0.08, 0.10)))
        .insert_resource(GlobalAmbientLight::NONE)
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "AntimatterEngine — 3D Game Engine Editor".to_string(),
                        resolution: WindowResolution::new(1480, 880),
                        present_mode: PresentMode::AutoVsync,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: content_dir,
                    ..default()
                }),
        )
        .add_plugins((EngineCorePlugin, ViewportPlugin, EditorUiPlugin))
        .run();
}
