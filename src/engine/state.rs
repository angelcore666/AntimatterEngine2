use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::engine::scene_object::PrimitiveShape;

/// Simulation playback state in the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayMode {
    #[default]
    Edit,
    Playing,
    Paused,
}

/// Active 3D viewport gizmo manipulation tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransformTool {
    Select,
    #[default]
    Translate,
    Rotate,
    Scale,
}

impl TransformTool {
    pub fn label(self) -> &'static str {
        match self {
            TransformTool::Select => "Select (Q)",
            TransformTool::Translate => "Move (W)",
            TransformTool::Rotate => "Rotate (E)",
            TransformTool::Scale => "Scale (R)",
        }
    }
}

/// Active tab on the right-hand panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Details,
    World,
}

/// Global world lighting, atmosphere, physics, and viewport visualization settings.
#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct WorldSettings {
    pub sun_elevation_deg: f32,
    pub sun_azimuth_deg: f32,
    pub sun_illuminance: f32,
    pub exposure_ev100: f32,
    pub bloom_intensity: f32,
    pub gravity: [f32; 3],
    pub show_grid: bool,
    pub show_colliders: bool,
    pub show_gizmos: bool,
    pub snap_enabled: bool,
    pub snap_step: f32,
    pub shadow_maps: bool,
}

impl Default for WorldSettings {
    fn default() -> Self {
        Self {
            sun_elevation_deg: 28.0,
            sun_azimuth_deg: 42.0,
            sun_illuminance: 100_000.0,
            exposure_ev100: 13.0,
            bloom_intensity: 0.14,
            gravity: [0.0, -9.81, 0.0],
            show_grid: true,
            show_colliders: false,
            show_gizmos: true,
            snap_enabled: false,
            snap_step: 0.5,
            shadow_maps: true,
        }
    }
}

/// Tracks the exact logical viewport area left open by the egui panels so camera controls,
/// picking, and gizmo dragging only activate inside the 3D viewport.
#[derive(Resource, Debug, Clone)]
pub struct ViewportState {
    pub min: Vec2,
    pub max: Vec2,
    pub pointer_in_viewport: bool,
    pub egui_wants_pointer: bool,
    pub egui_wants_keyboard: bool,
    pub gizmo_dragging: bool,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            min: Vec2::ZERO,
            max: Vec2::new(1280.0, 720.0),
            pointer_in_viewport: false,
            egui_wants_pointer: false,
            egui_wants_keyboard: false,
            gizmo_dragging: false,
        }
    }
}

impl ViewportState {
    pub fn contains_point(&self, pos: Vec2) -> bool {
        pos.x >= self.min.x && pos.x <= self.max.x && pos.y >= self.min.y && pos.y <= self.max.y
    }
}

/// Decoupled editor commands triggered from UI panels or hotkeys and executed cleanly on the World.
#[derive(Debug, Clone)]
pub enum EditorAction {
    SpawnPrimitive {
        shape: PrimitiveShape,
        parent: Option<Entity>,
        name: Option<String>,
        scale: Option<Vec3>,
    },
    SpawnPointLight {
        parent: Option<Entity>,
    },
    SpawnSpotLight {
        parent: Option<Entity>,
    },
    SpawnEmpty {
        parent: Option<Entity>,
    },
    SpawnGltfModel {
        asset_rel_path: String,
    },
    DeleteEntity(Entity),
    DuplicateEntity(Entity),
    ReparentEntity {
        child: Entity,
        new_parent: Option<Entity>,
    },
    ApplyMaterialFile {
        entity: Entity,
        path: PathBuf,
    },
    ApplyTextureFile {
        entity: Entity,
        asset_rel_path: String,
    },
    SaveMaterialPreset {
        entity: Entity,
        filename: String,
    },
    SaveScene(String),
    LoadScene(PathBuf),
    NewEmptyScene,
    ResetShowcaseScene,
    EnterPlayMode,
    TogglePauseMode,
    StopPlayMode,
    FocusSelected,
    ApplyImpulse {
        entity: Entity,
        impulse: Vec3,
    },
}

/// Saved transform state of every scene entity captured when entering Play Mode.
#[derive(Debug, Clone)]
pub struct EntityTransformSnapshot {
    pub entity: Entity,
    pub transform: Transform,
}

/// Snapshot restored when pressing Stop after a Play physics simulation.
#[derive(Resource, Default)]
pub struct PlaySnapshot {
    pub transforms: Vec<EntityTransformSnapshot>,
}

/// Central editor resource shared across UI panels, camera, gizmos, and engine systems.
#[derive(Resource)]
pub struct EditorState {
    pub selected: Option<Entity>,
    pub play_mode: PlayMode,
    pub transform_tool: TransformTool,
    pub inspector_tab: InspectorTab,
    pub hierarchy_search: String,
    pub scene_name: String,
    pub save_material_name: String,
    pub status_toast: Option<(String, f32)>,
    pub spawn_counter: u32,
    pub pending_actions: Vec<EditorAction>,
    pub fps_smoothed: f32,
    pub uniform_scale_lock: bool,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            selected: None,
            play_mode: PlayMode::Edit,
            transform_tool: TransformTool::Translate,
            inspector_tab: InspectorTab::Details,
            hierarchy_search: String::new(),
            scene_name: "showcase_scene".to_string(),
            save_material_name: "custom_material".to_string(),
            status_toast: Some((
                "Welcome to AntimatterEngine! Right-click + WASD to fly, press Play to test physics."
                    .to_string(),
                6.0,
            )),
            spawn_counter: 1,
            pending_actions: Vec::new(),
            fps_smoothed: 60.0,
            uniform_scale_lock: false,
        }
    }
}

impl EditorState {
    pub fn push_action(&mut self, action: EditorAction) {
        self.pending_actions.push(action);
    }

    pub fn notify(&mut self, message: impl Into<String>) {
        self.status_toast = Some((message.into(), 3.8));
    }

    pub fn next_name(&mut self, base: &str) -> String {
        let n = self.spawn_counter;
        self.spawn_counter += 1;
        format!("{base}_{n:02}")
    }
}
