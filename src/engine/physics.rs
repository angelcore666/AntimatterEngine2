use avian3d::prelude::*;
use bevy::{
    camera::Exposure,
    post_process::bloom::Bloom,
    prelude::*,
};

use crate::engine::{
    scene_object::{
        ColliderConfig, ColliderShapeKind, MaterialConfig, PhysicsBodyType, PhysicsConfig,
        PrimitiveShape, SceneObject, SceneObjectKind, SunLightMarker,
    },
    serialization::{
        SerializedEntity, SerializedLight, load_material_preset, load_scene_from_disk,
        save_material_preset, write_scene_to_disk,
    },
    spawner::{
        spawn_empty_entity, spawn_gltf_entity, spawn_minimal_scene, spawn_point_light_entity,
        spawn_primitive_entity, spawn_showcase_scene, spawn_spot_light_entity,
        sun_transform_from_angles,
    },
    state::{
        EditorAction, EditorState, EntityTransformSnapshot, PlayMode, PlaySnapshot, WorldSettings,
    },
};
use crate::editor::content_browser::ContentBrowserState;
use crate::viewport::camera::EditorCamera;

/// Pause Avian3D physics on startup so Edit Mode stays completely still until Play is clicked.
pub fn init_physics_paused(mut physics_time: ResMut<Time<Physics>>) {
    physics_time.pause();
}

/// Synchronizes `PhysicsConfig` changes to Avian3D rigid body components.
pub fn sync_physics_components(
    mut commands: Commands,
    mut query: Query<(Entity, &mut PhysicsConfig)>,
) {
    for (entity, mut cfg) in &mut query {
        if !cfg.dirty {
            continue;
        }
        cfg.dirty = false;

        let mut ecmd = commands.entity(entity);
        if cfg.enabled {
            ecmd.insert((
                cfg.body_type.to_avian(),
                GravityScale(cfg.gravity_scale),
                LinearDamping(cfg.linear_damping.max(0.0)),
                AngularDamping(cfg.angular_damping.max(0.0)),
                cfg.to_locked_axes(),
            ));

            if cfg.body_type == PhysicsBodyType::Dynamic {
                ecmd.insert(Mass(cfg.mass.max(0.01)));
            } else {
                ecmd.remove::<Mass>();
            }
        } else {
            ecmd.remove::<(
                RigidBody,
                Mass,
                GravityScale,
                LinearDamping,
                AngularDamping,
                LockedAxes,
                LinearVelocity,
                AngularVelocity,
            )>();
        }
    }
}

/// Synchronizes `ColliderConfig` changes to Avian3D collider / material / sensor components.
pub fn sync_collider_components(
    mut commands: Commands,
    mut query: Query<(Entity, &SceneObject, &mut ColliderConfig)>,
) {
    for (entity, scene_obj, mut cfg) in &mut query {
        if !cfg.dirty {
            continue;
        }
        cfg.dirty = false;

        let mut ecmd = commands.entity(entity);
        if cfg.enabled {
            let collider = cfg.build_collider(&scene_obj.kind);
            ecmd.insert((
                collider,
                Restitution::new(cfg.restitution.clamp(0.0, 1.0)),
                Friction::new(cfg.friction.max(0.0)),
            ));
            if cfg.is_sensor {
                ecmd.insert(Sensor);
            } else {
                ecmd.remove::<Sensor>();
            }
        } else {
            ecmd.remove::<(Collider, Restitution, Friction, Sensor)>();
        }
    }
}

/// Rebuilds primitive meshes when shape changes and updates `StandardMaterial` assets in-place.
#[allow(clippy::type_complexity)]
pub fn sync_materials_and_shapes(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    mut query: Query<(
        &mut SceneObject,
        Option<&mut Mesh3d>,
        Option<&MeshMaterial3d<StandardMaterial>>,
        Option<&mut MaterialConfig>,
        Option<&mut ColliderConfig>,
    )>,
) {
    for (mut scene_obj, mesh_opt, mat_handle_opt, mat_cfg_opt, coll_cfg_opt) in &mut query {
        if scene_obj.shape_dirty {
            scene_obj.shape_dirty = false;
            if let (SceneObjectKind::Primitive(shape), Some(mut mesh3d)) =
                (&scene_obj.kind, mesh_opt)
            {
                mesh3d.0 = meshes.add(shape.build_mesh());
                if let Some(mut coll) = coll_cfg_opt
                    && coll.shape == ColliderShapeKind::Auto
                {
                    coll.dirty = true;
                }
            }
        }

        if let (Some(mat_handle), Some(mut mat_cfg)) = (mat_handle_opt, mat_cfg_opt)
            && mat_cfg.dirty
        {
            mat_cfg.dirty = false;
            let updated = mat_cfg.to_standard_material(&asset_server);
            if let Some(mut existing) = materials.get_mut(&mat_handle.0) {
                *existing = updated;
            }
        }
    }
}

/// Applies `WorldSettings` to Gravity, Physics Debug Gizmos, Sun orientation, Exposure, and Bloom.
pub fn sync_world_settings(
    world_settings: Res<WorldSettings>,
    mut gravity: ResMut<Gravity>,
    mut gizmo_store: ResMut<GizmoConfigStore>,
    mut sun_query: Query<(&mut DirectionalLight, &mut Transform), With<SunLightMarker>>,
    mut cam_query: Query<(&mut Exposure, &mut Bloom), With<EditorCamera>>,
) {
    // Always sync collider wireframe visibility cleanly
    gizmo_store.config_mut::<PhysicsGizmos>().0.enabled = world_settings.show_colliders;

    if !world_settings.is_changed() {
        return;
    }

    gravity.0 = Vec3::from_array(world_settings.gravity);

    for (mut sun_light, mut sun_tf) in &mut sun_query {
        sun_light.illuminance = world_settings.sun_illuminance;
        sun_light.shadow_maps_enabled = world_settings.shadow_maps;
        *sun_tf = sun_transform_from_angles(
            world_settings.sun_elevation_deg,
            world_settings.sun_azimuth_deg,
        );
    }

    for (mut exposure, mut bloom) in &mut cam_query {
        exposure.ev100 = world_settings.exposure_ev100;
        bloom.intensity = world_settings.bloom_intensity;
    }
}

/// Ticks status toast timer and smooth FPS display.
pub fn update_editor_telemetry(time: Res<Time>, mut editor: ResMut<EditorState>) {
    let dt = time.delta_secs();
    if dt > 0.0001 {
        let inst_fps = 1.0 / dt;
        editor.fps_smoothed = editor.fps_smoothed * 0.92 + inst_fps * 0.08;
    }

    if let Some((_, ttl)) = &mut editor.status_toast {
        *ttl -= dt;
        if *ttl <= 0.0 {
            editor.status_toast = None;
        }
    }
}

/// Checks whether `candidate_ancestor` is an ancestor of `entity` (prevents hierarchy cycles).
fn is_descendant(
    mut current: Entity,
    potential_ancestor: Entity,
    parents: &Query<&ChildOf>,
) -> bool {
    for _ in 0..64 {
        if current == potential_ancestor {
            return true;
        }
        if let Ok(child_of) = parents.get(current) {
            current = child_of.parent();
        } else {
            break;
        }
    }
    false
}

/// Executes queued `EditorAction`s cleanly against the ECS World.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn process_editor_actions(
    mut commands: Commands,
    mut editor: ResMut<EditorState>,
    mut world_settings: ResMut<WorldSettings>,
    mut play_snapshot: ResMut<PlaySnapshot>,
    mut content_browser: ResMut<ContentBrowserState>,
    mut physics_time: ResMut<Time<Physics>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    mut all_scene_query: Query<(
        Entity,
        &Name,
        &SceneObject,
        &mut Transform,
        &Visibility,
        Option<&ChildOf>,
        Option<&mut MaterialConfig>,
        Option<&PhysicsConfig>,
        Option<&ColliderConfig>,
        Option<&PointLight>,
        Option<&SpotLight>,
        Option<&DirectionalLight>,
    )>,
    mut velocities_query: Query<(&mut LinearVelocity, &mut AngularVelocity)>,
    global_transforms: Query<&GlobalTransform>,
    parents_query: Query<&ChildOf>,
    mut camera_query: Query<(&mut EditorCamera, &Transform), Without<SceneObject>>,
) {
    if editor.pending_actions.is_empty() {
        return;
    }

    let actions: Vec<EditorAction> = editor.pending_actions.drain(..).collect();

    for action in actions {
        match action {
            EditorAction::SpawnPrimitive {
                shape,
                parent,
                name,
                scale,
            } => {
                let spawn_pos = camera_spawn_position(&camera_query);
                let final_name = name.unwrap_or_else(|| editor.next_name(shape.display_name()));
                let mut tf = Transform::from_translation(spawn_pos);
                if let Some(s) = scale {
                    tf.scale = s;
                }
                let physics = if shape == PrimitiveShape::Plane {
                    PhysicsConfig::static_body()
                } else {
                    PhysicsConfig::default()
                };
                let entity = spawn_primitive_entity(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &asset_server,
                    final_name.clone(),
                    shape,
                    tf,
                    MaterialConfig::default(),
                    physics,
                    ColliderConfig::default(),
                    parent,
                );
                editor.selected = Some(entity);
                editor.notify(format!("Spawned {}", final_name));
            }

            EditorAction::SpawnPointLight { parent } => {
                let pos = camera_spawn_position(&camera_query) + Vec3::Y * 1.2;
                let name = editor.next_name("Point Light");
                let entity = spawn_point_light_entity(
                    &mut commands,
                    name.clone(),
                    Transform::from_translation(pos),
                    Color::srgb(1.0, 0.94, 0.84),
                    1_200_000.0,
                    18.0,
                    true,
                    parent,
                );
                editor.selected = Some(entity);
                editor.notify(format!("Spawned {}", name));
            }

            EditorAction::SpawnSpotLight { parent } => {
                let pos = camera_spawn_position(&camera_query) + Vec3::Y * 2.5;
                let name = editor.next_name("Spot Light");
                let entity = spawn_spot_light_entity(
                    &mut commands,
                    name.clone(),
                    Transform::from_translation(pos).looking_at(Vec3::ZERO, Vec3::Y),
                    Color::srgb(1.0, 0.96, 0.90),
                    2_400_000.0,
                    26.0,
                    0.35,
                    0.65,
                    true,
                    parent,
                );
                editor.selected = Some(entity);
                editor.notify(format!("Spawned {}", name));
            }

            EditorAction::SpawnEmpty { parent } => {
                let name = editor.next_name("Group");
                let entity = spawn_empty_entity(
                    &mut commands,
                    name.clone(),
                    Transform::IDENTITY,
                    parent,
                );
                editor.selected = Some(entity);
                editor.notify(format!("Created empty node {}", name));
            }

            EditorAction::SpawnGltfModel { asset_rel_path } => {
                let pos = camera_spawn_position(&camera_query);
                let stem = std::path::Path::new(&asset_rel_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Model");
                let name = editor.next_name(stem);
                let entity = spawn_gltf_entity(
                    &mut commands,
                    &asset_server,
                    name.clone(),
                    asset_rel_path,
                    Transform::from_translation(pos),
                    PhysicsConfig::default(),
                    ColliderConfig {
                        shape: ColliderShapeKind::Cuboid,
                        ..default()
                    },
                    None,
                );
                editor.selected = Some(entity);
                editor.notify(format!("Spawned 3D model {}", name));
            }

            EditorAction::DeleteEntity(entity) => {
                if editor.selected == Some(entity) {
                    editor.selected = None;
                }
                if all_scene_query.get(entity).is_ok() {
                    commands.entity(entity).despawn();
                    editor.notify("Deleted entity");
                }
            }

            EditorAction::DuplicateEntity(entity) => {
                let clone_data = all_scene_query.get(entity).ok().map(
                    |(
                        _,
                        name,
                        scene_obj,
                        tf,
                        vis,
                        child_of,
                        mat,
                        phys,
                        coll,
                        point_l,
                        spot_l,
                        _,
                    )| {
                        (
                            name.as_str().to_string(),
                            scene_obj.kind.clone(),
                            *tf,
                            *vis,
                            child_of.map(|c| c.parent()),
                            mat.as_deref().cloned(),
                            phys.cloned(),
                            coll.cloned(),
                            point_l.cloned(),
                            spot_l.cloned(),
                        )
                    },
                );

                if let Some((
                    name,
                    kind,
                    mut tf,
                    vis,
                    parent,
                    mat,
                    phys,
                    coll,
                    point_l,
                    spot_l,
                )) = clone_data
                {
                    tf.translation += Vec3::new(0.75, 0.0, 0.75);
                    let new_name = format!("{name} Copy");
                    let mut phys_cfg = phys.unwrap_or_else(PhysicsConfig::disabled);
                    phys_cfg.dirty = true;
                    let mut coll_cfg = coll.unwrap_or_else(ColliderConfig::disabled);
                    coll_cfg.dirty = true;

                    let new_entity = match kind {
                        SceneObjectKind::Primitive(shape) => spawn_primitive_entity(
                            &mut commands,
                            &mut meshes,
                            &mut materials,
                            &asset_server,
                            new_name.clone(),
                            shape,
                            tf,
                            mat.unwrap_or_default(),
                            phys_cfg,
                            coll_cfg,
                            parent,
                        ),
                        SceneObjectKind::PointLight => {
                            let pl = point_l.unwrap_or_default();
                            spawn_point_light_entity(
                                &mut commands,
                                new_name.clone(),
                                tf,
                                pl.color,
                                pl.intensity,
                                pl.range,
                                pl.shadow_maps_enabled,
                                parent,
                            )
                        }
                        SceneObjectKind::SpotLight => {
                            let sl = spot_l.unwrap_or_default();
                            spawn_spot_light_entity(
                                &mut commands,
                                new_name.clone(),
                                tf,
                                sl.color,
                                sl.intensity,
                                sl.range,
                                sl.inner_angle,
                                sl.outer_angle,
                                sl.shadow_maps_enabled,
                                parent,
                            )
                        }
                        SceneObjectKind::GltfModel(path) => spawn_gltf_entity(
                            &mut commands,
                            &asset_server,
                            new_name.clone(),
                            path,
                            tf,
                            phys_cfg,
                            coll_cfg,
                            parent,
                        ),
                        SceneObjectKind::Empty | SceneObjectKind::DirectionalLight => {
                            spawn_empty_entity(&mut commands, new_name.clone(), tf, parent)
                        }
                    };

                    if vis == Visibility::Hidden {
                        commands.entity(new_entity).insert(Visibility::Hidden);
                    }
                    editor.selected = Some(new_entity);
                    editor.notify(format!("Duplicated {}", new_name));
                }
            }

            EditorAction::ReparentEntity { child, new_parent } => {
                if let Some(target_parent) = new_parent {
                    if target_parent != child && !is_descendant(target_parent, child, &parents_query)
                    {
                        commands.entity(child).insert(ChildOf(target_parent));
                        editor.notify("Reparented entity");
                    }
                } else {
                    commands.entity(child).remove::<ChildOf>();
                    editor.notify("Moved entity to scene root");
                }
            }

            EditorAction::ApplyMaterialFile { entity, path } => match load_material_preset(&path) {
                Ok(preset) => {
                    let preset_name = preset.name.clone();
                    if let Ok((_, _, _, _, _, _, Some(mut mat_cfg), ..)) =
                        all_scene_query.get_mut(entity)
                    {
                        *mat_cfg = preset;
                        editor.notify(format!("Applied material '{}'", preset_name));
                    } else {
                        editor.notify("Selected object does not have a PBR material");
                    }
                }
                Err(err) => editor.notify(err),
            },

            EditorAction::ApplyTextureFile {
                entity,
                asset_rel_path,
            } => {
                if let Ok((_, _, _, _, _, _, Some(mut mat_cfg), ..)) =
                    all_scene_query.get_mut(entity)
                {
                    mat_cfg.texture_path = Some(asset_rel_path.clone());
                    mat_cfg.dirty = true;
                    editor.notify(format!("Applied texture '{}'", asset_rel_path));
                } else {
                    editor.notify("Select a 3D mesh first to apply a texture");
                }
            }

            EditorAction::SaveMaterialPreset { entity, filename } => {
                if let Ok((_, _, _, _, _, _, Some(mat_cfg), ..)) = all_scene_query.get(entity) {
                    match save_material_preset(&mat_cfg, &filename) {
                        Ok(path) => {
                            content_browser.needs_refresh = true;
                            editor.notify(format!("Saved material: {}", path.display()));
                        }
                        Err(err) => editor.notify(err),
                    }
                }
            }

            EditorAction::SaveScene(name) => {
                let result = save_scene_from_mut_query(&name, &world_settings, &all_scene_query);
                match result {
                    Ok(path) => {
                        content_browser.needs_refresh = true;
                        editor.notify(format!("Scene saved to {}", path.display()));
                    }
                    Err(err) => editor.notify(err),
                }
            }

            EditorAction::LoadScene(path) => {
                // Stop physics first
                physics_time.pause();
                editor.play_mode = PlayMode::Edit;
                play_snapshot.transforms.clear();
                editor.selected = None;

                // Despawn existing scene root objects
                for (entity, _, _, _, _, child_of, ..) in &all_scene_query {
                    if child_of.is_none() {
                        commands.entity(entity).despawn();
                    }
                }

                match load_scene_from_disk(
                    &path,
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &asset_server,
                    &mut world_settings,
                ) {
                    Ok(sel) => {
                        editor.selected = sel;
                        if let Some(stem) = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(|s| s.trim_end_matches(".scene.json"))
                        {
                            editor.scene_name = stem.to_string();
                        }
                        editor.notify(format!("Loaded scene {}", path.display()));
                    }
                    Err(err) => editor.notify(err),
                }
            }

            EditorAction::NewEmptyScene => {
                physics_time.pause();
                editor.play_mode = PlayMode::Edit;
                play_snapshot.transforms.clear();
                editor.selected = None;
                for (entity, _, _, _, _, child_of, ..) in &all_scene_query {
                    if child_of.is_none() {
                        commands.entity(entity).despawn();
                    }
                }
                let floor = spawn_minimal_scene(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &asset_server,
                    &world_settings,
                );
                editor.selected = Some(floor);
                editor.scene_name = "untitled_scene".to_string();
                editor.notify("Created new empty scene");
            }

            EditorAction::ResetShowcaseScene => {
                physics_time.pause();
                editor.play_mode = PlayMode::Edit;
                play_snapshot.transforms.clear();
                editor.selected = None;
                for (entity, _, _, _, _, child_of, ..) in &all_scene_query {
                    if child_of.is_none() {
                        commands.entity(entity).despawn();
                    }
                }
                *world_settings = WorldSettings::default();
                let focus = spawn_showcase_scene(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &asset_server,
                    &world_settings,
                );
                editor.selected = Some(focus);
                editor.scene_name = "showcase_scene".to_string();
                editor.notify("Reset to realistic showcase scene");
            }

            EditorAction::EnterPlayMode => {
                if editor.play_mode == PlayMode::Edit {
                    play_snapshot.transforms = all_scene_query
                        .iter()
                        .map(|(entity, _, _, tf, ..)| EntityTransformSnapshot {
                            entity,
                            transform: *tf,
                        })
                        .collect();
                    for (mut lin, mut ang) in &mut velocities_query {
                        lin.0 = Vec3::ZERO;
                        ang.0 = Vec3::ZERO;
                    }
                }
                physics_time.unpause();
                editor.play_mode = PlayMode::Playing;
                editor.notify("Physics simulation RUNNING");
            }

            EditorAction::TogglePauseMode => match editor.play_mode {
                PlayMode::Playing => {
                    physics_time.pause();
                    editor.play_mode = PlayMode::Paused;
                    editor.notify("Simulation PAUSED");
                }
                PlayMode::Paused => {
                    physics_time.unpause();
                    editor.play_mode = PlayMode::Playing;
                    editor.notify("Simulation RESUMED");
                }
                PlayMode::Edit => {}
            },

            EditorAction::StopPlayMode => {
                physics_time.pause();
                if editor.play_mode != PlayMode::Edit {
                    for snap in &play_snapshot.transforms {
                        if let Ok((_, _, _, mut tf, ..)) = all_scene_query.get_mut(snap.entity) {
                            *tf = snap.transform;
                        }
                    }
                    for (mut lin, mut ang) in &mut velocities_query {
                        lin.0 = Vec3::ZERO;
                        ang.0 = Vec3::ZERO;
                    }
                    play_snapshot.transforms.clear();
                    editor.play_mode = PlayMode::Edit;
                    editor.notify("Stopped simulation & restored editor transforms");
                }
            }

            EditorAction::FocusSelected => {
                if let Some(sel) = editor.selected
                    && let Ok(gtf) = global_transforms.get(sel)
                {
                    let target = gtf.translation();
                    for (mut cam, _) in &mut camera_query {
                        cam.focus_target = Some(target);
                    }
                }
            }

            EditorAction::ApplyImpulse { entity, impulse } => {
                if let Ok((mut lin_vel, _)) = velocities_query.get_mut(entity) {
                    let mass = all_scene_query
                        .get(entity)
                        .ok()
                        .and_then(|(_, _, _, _, _, _, _, phys, ..)| phys.map(|p| p.mass.max(0.1)))
                        .unwrap_or(1.0);
                    lin_vel.0 += impulse / mass;
                    editor.notify(format!("Applied impulse {:?}", impulse));
                }
            }
        }
    }
}

fn camera_spawn_position(
    camera_query: &Query<(&mut EditorCamera, &Transform), Without<SceneObject>>,
) -> Vec3 {
    if let Ok((_, cam_tf)) = camera_query.single() {
        let pos = cam_tf.translation + cam_tf.forward().as_vec3() * 4.5;
        Vec3::new(pos.x, pos.y.max(0.8), pos.z)
    } else {
        Vec3::new(0.0, 1.5, 0.0)
    }
}

/// Helper bridging mutable query into our scene serializer cleanly without duplicating logic.
#[allow(clippy::type_complexity)]
fn save_scene_from_mut_query(
    scene_name: &str,
    world_settings: &WorldSettings,
    query: &Query<(
        Entity,
        &Name,
        &SceneObject,
        &mut Transform,
        &Visibility,
        Option<&ChildOf>,
        Option<&mut MaterialConfig>,
        Option<&PhysicsConfig>,
        Option<&ColliderConfig>,
        Option<&PointLight>,
        Option<&SpotLight>,
        Option<&DirectionalLight>,
    )>,
) -> Result<std::path::PathBuf, String> {
    use std::collections::HashMap;

    let all_entities: Vec<Entity> = query.iter().map(|(e, ..)| e).collect();
    let mut ordered: Vec<Entity> = Vec::with_capacity(all_entities.len());
    let mut index_map: HashMap<Entity, usize> = HashMap::new();

    let mut remaining = all_entities;
    for _ in 0..32 {
        if remaining.is_empty() {
            break;
        }
        let mut next_remaining = Vec::new();
        let mut progressed = false;
        for entity in remaining {
            let parent = query
                .get(entity)
                .ok()
                .and_then(|(_, _, _, _, _, child_of, ..)| child_of.map(|c| c.parent()));
            let parent_ready = match parent {
                None => true,
                Some(p) => index_map.contains_key(&p) || query.get(p).is_err(),
            };
            if parent_ready {
                let idx = ordered.len();
                ordered.push(entity);
                index_map.insert(entity, idx);
                progressed = true;
            } else {
                next_remaining.push(entity);
            }
        }
        if !progressed {
            for entity in next_remaining {
                let idx = ordered.len();
                ordered.push(entity);
                index_map.insert(entity, idx);
            }
            break;
        }
        remaining = next_remaining;
    }

    let mut serialized_entities = Vec::with_capacity(ordered.len());
    for entity in ordered {
        let Ok((
            _,
            name,
            scene_obj,
            transform,
            visibility,
            child_of,
            material,
            physics,
            collider,
            point_light,
            spot_light,
            dir_light,
        )) = query.get(entity)
        else {
            continue;
        };

        let parent_index = child_of.and_then(|c| index_map.get(&c.parent()).copied());

        let light = if let Some(pl) = point_light {
            let rgba = pl.color.to_srgba();
            Some(SerializedLight {
                color: [rgba.red, rgba.green, rgba.blue, rgba.alpha],
                intensity: pl.intensity,
                range: pl.range,
                inner_angle: 0.0,
                outer_angle: 0.0,
                shadows: pl.shadow_maps_enabled,
            })
        } else if let Some(sl) = spot_light {
            let rgba = sl.color.to_srgba();
            Some(SerializedLight {
                color: [rgba.red, rgba.green, rgba.blue, rgba.alpha],
                intensity: sl.intensity,
                range: sl.range,
                inner_angle: sl.inner_angle,
                outer_angle: sl.outer_angle,
                shadows: sl.shadow_maps_enabled,
            })
        } else if let Some(dl) = dir_light {
            let rgba = dl.color.to_srgba();
            Some(SerializedLight {
                color: [rgba.red, rgba.green, rgba.blue, rgba.alpha],
                intensity: dl.illuminance,
                range: 0.0,
                inner_angle: 0.0,
                outer_angle: 0.0,
                shadows: dl.shadow_maps_enabled,
            })
        } else {
            None
        };

        serialized_entities.push(SerializedEntity {
            name: name.as_str().to_string(),
            kind: scene_obj.kind.clone(),
            parent_index,
            translation: transform.translation.to_array(),
            rotation_quat: transform.rotation.to_array(),
            scale: transform.scale.to_array(),
            visible: *visibility != Visibility::Hidden,
            material: material.cloned(),
            physics: physics.cloned(),
            collider: collider.cloned(),
            light,
        });
    }

    write_scene_to_disk(scene_name, world_settings, serialized_entities)
}
