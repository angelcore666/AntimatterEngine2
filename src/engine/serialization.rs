use std::{
    fs,
    path::{Path, PathBuf},
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::engine::{
    scene_object::{
        ColliderConfig, MaterialConfig, PhysicsConfig, SceneObjectKind, SunLightMarker,
    },
    spawner::{
        spawn_empty_entity, spawn_gltf_entity, spawn_point_light_entity, spawn_primitive_entity,
        spawn_spot_light_entity, spawn_sun_entity,
    },
    state::WorldSettings,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedLight {
    pub color: [f32; 4],
    pub intensity: f32,
    pub range: f32,
    pub inner_angle: f32,
    pub outer_angle: f32,
    pub shadows: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedEntity {
    pub name: String,
    pub kind: SceneObjectKind,
    pub parent_index: Option<usize>,
    pub translation: [f32; 3],
    pub rotation_quat: [f32; 4],
    pub scale: [f32; 3],
    pub visible: bool,
    pub material: Option<MaterialConfig>,
    pub physics: Option<PhysicsConfig>,
    pub collider: Option<ColliderConfig>,
    pub light: Option<SerializedLight>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedScene {
    pub version: u32,
    pub world: WorldSettings,
    pub entities: Vec<SerializedEntity>,
}

/// Resolves the absolute `content/` root folder cleanly whether launched via `cargo run`
/// or directly from `target/debug/antimatter_engine.exe`.
pub fn content_root_dir() -> PathBuf {
    let cwd_content = PathBuf::from("content");
    if cwd_content.is_dir() {
        return fs::canonicalize(&cwd_content).unwrap_or(cwd_content);
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        let beside_exe = exe_dir.join("content");
        if beside_exe.is_dir() {
            return beside_exe;
        }
    }

    let manifest_content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content");
    if manifest_content.is_dir() {
        return manifest_content;
    }

    cwd_content
}

/// Loads a `.mat.json` PBR material preset from disk.
pub fn load_material_preset(path: &Path) -> Result<MaterialConfig, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Failed to read material: {e}"))?;
    let mut cfg: MaterialConfig =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid material JSON: {e}"))?;
    cfg.dirty = true;
    Ok(cfg)
}

/// Saves a `MaterialConfig` to `content/Materials/<name>.mat.json`.
pub fn save_material_preset(cfg: &MaterialConfig, filename: &str) -> Result<PathBuf, String> {
    let clean_name = filename
        .trim()
        .trim_end_matches(".mat.json")
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    if clean_name.is_empty() {
        return Err("Material name cannot be empty".to_string());
    }
    let dir = content_root_dir().join("Materials");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create Materials folder: {e}"))?;
    let path = dir.join(format!("{clean_name}.mat.json"));
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize material: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write material: {e}"))?;
    Ok(path)
}

/// Writes a prepared `SerializedScene` to `content/Scenes/<scene_name>.scene.json`.
pub fn write_scene_to_disk(
    scene_name: &str,
    world_settings: &WorldSettings,
    entities: Vec<SerializedEntity>,
) -> Result<PathBuf, String> {
    let clean_name = scene_name
        .trim()
        .trim_end_matches(".scene.json")
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    if clean_name.is_empty() {
        return Err("Scene name cannot be empty".to_string());
    }

    let scene = SerializedScene {
        version: 1,
        world: world_settings.clone(),
        entities,
    };

    let dir = content_root_dir().join("Scenes");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create Scenes folder: {e}"))?;
    let path = dir.join(format!("{clean_name}.scene.json"));
    let json = serde_json::to_string_pretty(&scene)
        .map_err(|e| format!("Failed to serialize scene: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write scene: {e}"))?;
    Ok(path)
}

/// Loads a `.scene.json` file from disk and spawns its entire hierarchy into the active World.
pub fn load_scene_from_disk(
    path: &Path,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    world_settings: &mut WorldSettings,
) -> Result<Option<Entity>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Failed to read scene file: {e}"))?;
    let scene: SerializedScene =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid scene JSON: {e}"))?;

    *world_settings = scene.world;

    let mut spawned: Vec<Entity> = Vec::with_capacity(scene.entities.len());
    let mut has_sun = false;

    for item in scene.entities {
        let parent = item
            .parent_index
            .and_then(|idx| spawned.get(idx).copied());

        let transform = Transform {
            translation: Vec3::from_array(item.translation),
            rotation: Quat::from_array(item.rotation_quat).normalize(),
            scale: Vec3::from_array(item.scale),
        };

        let mut phys = item.physics.unwrap_or_else(PhysicsConfig::disabled);
        phys.dirty = true;
        let mut coll = item.collider.unwrap_or_else(ColliderConfig::disabled);
        coll.dirty = true;

        let entity = match item.kind {
            SceneObjectKind::Primitive(shape) => {
                let mat = item.material.unwrap_or_default();
                spawn_primitive_entity(
                    commands,
                    meshes,
                    materials,
                    asset_server,
                    item.name,
                    shape,
                    transform,
                    mat,
                    phys,
                    coll,
                    parent,
                )
            }
            SceneObjectKind::PointLight => {
                let l = item.light.unwrap_or(SerializedLight {
                    color: [1.0, 0.95, 0.88, 1.0],
                    intensity: 800_000.0,
                    range: 18.0,
                    inner_angle: 0.0,
                    outer_angle: 0.0,
                    shadows: true,
                });
                spawn_point_light_entity(
                    commands,
                    item.name,
                    transform,
                    Color::srgba(l.color[0], l.color[1], l.color[2], l.color[3]),
                    l.intensity,
                    l.range,
                    l.shadows,
                    parent,
                )
            }
            SceneObjectKind::SpotLight => {
                let l = item.light.unwrap_or(SerializedLight {
                    color: [1.0, 0.95, 0.88, 1.0],
                    intensity: 1_500_000.0,
                    range: 24.0,
                    inner_angle: 0.35,
                    outer_angle: 0.65,
                    shadows: true,
                });
                spawn_spot_light_entity(
                    commands,
                    item.name,
                    transform,
                    Color::srgba(l.color[0], l.color[1], l.color[2], l.color[3]),
                    l.intensity,
                    l.range,
                    l.inner_angle,
                    l.outer_angle,
                    l.shadows,
                    parent,
                )
            }
            SceneObjectKind::DirectionalLight => {
                has_sun = true;
                spawn_sun_entity(commands, world_settings)
            }
            SceneObjectKind::GltfModel(rel_path) => spawn_gltf_entity(
                commands,
                asset_server,
                item.name,
                rel_path,
                transform,
                phys,
                coll,
                parent,
            ),
            SceneObjectKind::Empty => spawn_empty_entity(commands, item.name, transform, parent),
        };

        if !item.visible {
            commands.entity(entity).insert(Visibility::Hidden);
        }

        spawned.push(entity);
    }

    if !has_sun {
        let _sun = spawn_sun_entity(commands, world_settings);
        let _ = SunLightMarker;
    }

    Ok(spawned.last().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::scene_object::{ColliderShapeKind, PhysicsBodyType, PrimitiveShape};

    #[test]
    fn material_preset_json_roundtrip() {
        let mat = MaterialConfig {
            name: "Test Chrome".to_string(),
            base_color: [0.9, 0.92, 0.95, 1.0],
            metallic: 1.0,
            perceptual_roughness: 0.08,
            reflectance: 0.85,
            clearcoat: 0.4,
            clearcoat_roughness: 0.05,
            emissive_color: [0.1, 0.5, 1.0],
            emissive_intensity: 2.5,
            texture_path: Some("Textures/studio_grid.png".to_string()),
            uv_scale: 4.0,
            dirty: false,
        };
        let json = serde_json::to_string_pretty(&mat).expect("serialize material");
        let parsed: MaterialConfig = serde_json::from_str(&json).expect("deserialize material");
        assert_eq!(parsed.name, "Test Chrome");
        assert!((parsed.metallic - 1.0).abs() < 1e-6);
        assert_eq!(parsed.texture_path.as_deref(), Some("Textures/studio_grid.png"));
    }

    #[test]
    fn serialized_scene_json_roundtrip() {
        let scene = SerializedScene {
            version: 1,
            world: WorldSettings::default(),
            entities: vec![SerializedEntity {
                name: "Sphere_01".to_string(),
                kind: SceneObjectKind::Primitive(PrimitiveShape::Sphere),
                parent_index: None,
                translation: [1.0, 2.5, -3.0],
                rotation_quat: [0.0, 0.0, 0.0, 1.0],
                scale: [1.5, 1.5, 1.5],
                visible: true,
                material: Some(MaterialConfig::default()),
                physics: Some(PhysicsConfig {
                    enabled: true,
                    body_type: PhysicsBodyType::Dynamic,
                    mass: 4.0,
                    ..default()
                }),
                collider: Some(ColliderConfig {
                    enabled: true,
                    shape: ColliderShapeKind::Sphere,
                    radius: 0.75,
                    restitution: 0.8,
                    friction: 0.2,
                    ..default()
                }),
                light: None,
            }],
        };

        let json = serde_json::to_string_pretty(&scene).expect("serialize scene");
        let restored: SerializedScene = serde_json::from_str(&json).expect("deserialize scene");
        assert_eq!(restored.version, 1);
        assert_eq!(restored.entities.len(), 1);
        assert_eq!(restored.entities[0].name, "Sphere_01");
        assert_eq!(
            restored.entities[0].kind,
            SceneObjectKind::Primitive(PrimitiveShape::Sphere)
        );
    }

    #[test]
    fn all_primitives_build_valid_meshes_and_colliders() {
        for shape in PrimitiveShape::ALL {
            let mesh = shape.build_mesh();
            assert!(
                mesh.count_vertices() > 0,
                "Primitive {:?} generated empty mesh",
                shape
            );
            let _collider = shape.build_auto_collider();
        }
    }
}
