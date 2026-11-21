use bevy::{
    light::{SunDisk, light_consts::lux},
    prelude::*,
};

use crate::engine::{
    scene_object::{
        ColliderConfig, ColliderShapeKind, MaterialConfig, PhysicsBodyType, PhysicsConfig,
        PrimitiveShape, SceneObject, SceneObjectKind, SunLightMarker,
    },
    state::WorldSettings,
};

/// Compute the directional light transform from sun elevation and azimuth angles (degrees).
pub fn sun_transform_from_angles(elevation_deg: f32, azimuth_deg: f32) -> Transform {
    let elev = elevation_deg.clamp(1.0, 89.0).to_radians();
    let azim = azimuth_deg.to_radians();
    let dir = Vec3::new(
        elev.cos() * azim.sin(),
        elev.sin(),
        elev.cos() * azim.cos(),
    );
    Transform::from_translation(dir * 30.0).looking_at(Vec3::ZERO, Vec3::Y)
}

/// Spawns a PBR primitive mesh entity with editable material, physics, and collider components.
#[allow(clippy::too_many_arguments)]
pub fn spawn_primitive_entity(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    name: String,
    shape: PrimitiveShape,
    transform: Transform,
    material_cfg: MaterialConfig,
    physics_cfg: PhysicsConfig,
    collider_cfg: ColliderConfig,
    parent: Option<Entity>,
) -> Entity {
    let mesh_handle = meshes.add(shape.build_mesh());
    let mat_handle = materials.add(material_cfg.to_standard_material(asset_server));

    let mut entity_cmds = commands.spawn((
        Name::new(name),
        SceneObject::new(SceneObjectKind::Primitive(shape)),
        Mesh3d(mesh_handle),
        MeshMaterial3d(mat_handle),
        transform,
        Visibility::Inherited,
        material_cfg,
        physics_cfg,
        collider_cfg,
    ));

    if let Some(parent_entity) = parent {
        entity_cmds.insert(ChildOf(parent_entity));
    }

    entity_cmds.id()
}

/// Spawns an editable Point Light entity.
pub fn spawn_point_light_entity(
    commands: &mut Commands,
    name: String,
    transform: Transform,
    color: Color,
    intensity: f32,
    range: f32,
    shadows: bool,
    parent: Option<Entity>,
) -> Entity {
    let mut entity_cmds = commands.spawn((
        Name::new(name),
        SceneObject::new(SceneObjectKind::PointLight),
        PointLight {
            color,
            intensity,
            range,
            radius: 0.15,
            shadow_maps_enabled: shadows,
            ..default()
        },
        transform,
        Visibility::Inherited,
    ));

    if let Some(parent_entity) = parent {
        entity_cmds.insert(ChildOf(parent_entity));
    }

    entity_cmds.id()
}

/// Spawns an editable Spot Light entity.
pub fn spawn_spot_light_entity(
    commands: &mut Commands,
    name: String,
    transform: Transform,
    color: Color,
    intensity: f32,
    range: f32,
    inner_angle: f32,
    outer_angle: f32,
    shadows: bool,
    parent: Option<Entity>,
) -> Entity {
    let mut entity_cmds = commands.spawn((
        Name::new(name),
        SceneObject::new(SceneObjectKind::SpotLight),
        SpotLight {
            color,
            intensity,
            range,
            radius: 0.15,
            inner_angle,
            outer_angle,
            shadow_maps_enabled: shadows,
            ..default()
        },
        transform,
        Visibility::Inherited,
    ));

    if let Some(parent_entity) = parent {
        entity_cmds.insert(ChildOf(parent_entity));
    }

    entity_cmds.id()
}

/// Spawns the world directional sun light with physical `SunDisk`.
pub fn spawn_sun_entity(commands: &mut Commands, settings: &WorldSettings) -> Entity {
    commands
        .spawn((
            Name::new("Directional Sun"),
            SceneObject::new(SceneObjectKind::DirectionalLight),
            SunLightMarker,
            DirectionalLight {
                color: Color::WHITE,
                illuminance: settings.sun_illuminance,
                shadow_maps_enabled: settings.shadow_maps,
                ..default()
            },
            sun_transform_from_angles(settings.sun_elevation_deg, settings.sun_azimuth_deg),
            SunDisk::EARTH,
            Visibility::Inherited,
        ))
        .id()
}

/// Spawns an empty transform node (folder/group in the Scene Hierarchy).
pub fn spawn_empty_entity(
    commands: &mut Commands,
    name: String,
    transform: Transform,
    parent: Option<Entity>,
) -> Entity {
    let mut entity_cmds = commands.spawn((
        Name::new(name),
        SceneObject::new(SceneObjectKind::Empty),
        transform,
        Visibility::Inherited,
    ));

    if let Some(parent_entity) = parent {
        entity_cmds.insert(ChildOf(parent_entity));
    }

    entity_cmds.id()
}

/// Spawns a `.glb`/`.gltf` model asset located under `content/`.
pub fn spawn_gltf_entity(
    commands: &mut Commands,
    asset_server: &AssetServer,
    name: String,
    asset_rel_path: String,
    transform: Transform,
    physics_cfg: PhysicsConfig,
    collider_cfg: ColliderConfig,
    parent: Option<Entity>,
) -> Entity {
    let normalized = asset_rel_path.replace('\\', "/");
    let scene_handle: Handle<WorldAsset> =
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(normalized.clone()));

    let mut entity_cmds = commands.spawn((
        Name::new(name),
        SceneObject::new(SceneObjectKind::GltfModel(normalized)),
        WorldAssetRoot(scene_handle),
        transform,
        Visibility::Inherited,
        physics_cfg,
        collider_cfg,
    ));

    if let Some(parent_entity) = parent {
        entity_cmds.insert(ChildOf(parent_entity));
    }

    entity_cmds.id()
}

/// Spawns a clean empty scene containing only the directional sun and a static ground floor.
pub fn spawn_minimal_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    settings: &WorldSettings,
) -> Entity {
    spawn_sun_entity(commands, settings);

    let floor_mat = MaterialConfig {
        name: "Studio Floor".to_string(),
        base_color: [0.85, 0.87, 0.90, 1.0],
        metallic: 0.05,
        perceptual_roughness: 0.65,
        reflectance: 0.45,
        texture_path: Some("Textures/studio_grid.png".to_string()),
        uv_scale: 13.0,
        ..default()
    };

    let floor_collider = ColliderConfig {
        enabled: true,
        shape: ColliderShapeKind::Auto,
        restitution: 0.25,
        friction: 0.75,
        ..default()
    };

    spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Ground Floor".to_string(),
        PrimitiveShape::Plane,
        Transform::from_xyz(0.0, -0.04, 0.0).with_scale(Vec3::new(26.0, 1.0, 26.0)),
        floor_mat,
        PhysicsConfig::static_body(),
        floor_collider,
        None,
    )
}

/// Spawns the realistic PBR + Physics showcase scene displayed on startup.
pub fn spawn_showcase_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    settings: &WorldSettings,
) -> Entity {
    spawn_minimal_scene(commands, meshes, materials, asset_server, settings);

    // 1. Bouncing Chrome Mirror Sphere (elevated so Play drops it right away!)
    let chrome_sphere = spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Chrome Sphere".to_string(),
        PrimitiveShape::Sphere,
        Transform::from_xyz(-2.2, 3.6, 0.4).with_scale(Vec3::splat(1.25)),
        MaterialConfig {
            name: "Chrome Mirror".to_string(),
            base_color: [0.95, 0.96, 0.98, 1.0],
            metallic: 1.0,
            perceptual_roughness: 0.05,
            reflectance: 0.9,
            clearcoat: 0.2,
            clearcoat_roughness: 0.05,
            ..default()
        },
        PhysicsConfig {
            enabled: true,
            body_type: PhysicsBodyType::Dynamic,
            mass: 2.5,
            ..default()
        },
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            restitution: 0.78,
            friction: 0.25,
            ..default()
        },
        None,
    );

    // 2. Polished Gold Torus
    spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Polished Gold Torus".to_string(),
        PrimitiveShape::Torus,
        Transform::from_xyz(-0.2, 2.4, -1.6)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.65, 0.4, 0.2))
            .with_scale(Vec3::splat(1.15)),
        MaterialConfig {
            name: "Polished Gold".to_string(),
            base_color: [0.98, 0.78, 0.32, 1.0],
            metallic: 1.0,
            perceptual_roughness: 0.14,
            reflectance: 0.85,
            clearcoat: 0.15,
            clearcoat_roughness: 0.08,
            ..default()
        },
        PhysicsConfig {
            enabled: true,
            body_type: PhysicsBodyType::Dynamic,
            mass: 3.2,
            ..default()
        },
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            restitution: 0.45,
            friction: 0.4,
            ..default()
        },
        None,
    );

    // 3. Glossy Emerald Cylinder
    spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Emerald Cylinder".to_string(),
        PrimitiveShape::Cylinder,
        Transform::from_xyz(-3.4, 0.75, -1.8).with_scale(Vec3::new(1.0, 1.5, 1.0)),
        MaterialConfig {
            name: "Emerald Gloss".to_string(),
            base_color: [0.10, 0.62, 0.44, 1.0],
            metallic: 0.12,
            perceptual_roughness: 0.15,
            reflectance: 0.7,
            clearcoat: 0.85,
            clearcoat_roughness: 0.08,
            ..default()
        },
        PhysicsConfig {
            enabled: true,
            body_type: PhysicsBodyType::Dynamic,
            mass: 1.8,
            ..default()
        },
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            restitution: 0.3,
            friction: 0.55,
            ..default()
        },
        None,
    );

    // 4. Aged Copper Capsule
    spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Copper Capsule".to_string(),
        PrimitiveShape::Capsule,
        Transform::from_xyz(0.0, 1.1, 1.8)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.15, 0.0, 0.22)),
        MaterialConfig {
            name: "Aged Copper".to_string(),
            base_color: [0.85, 0.45, 0.28, 1.0],
            metallic: 0.88,
            perceptual_roughness: 0.34,
            reflectance: 0.6,
            ..default()
        },
        PhysicsConfig {
            enabled: true,
            body_type: PhysicsBodyType::Dynamic,
            mass: 1.5,
            ..default()
        },
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            restitution: 0.5,
            friction: 0.45,
            ..default()
        },
        None,
    );

    // 5. Obsidian Clearcoat Cone
    spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Obsidian Cone".to_string(),
        PrimitiveShape::Cone,
        Transform::from_xyz(-1.6, 0.65, 2.2).with_scale(Vec3::new(1.1, 1.3, 1.1)),
        MaterialConfig {
            name: "Obsidian Clearcoat".to_string(),
            base_color: [0.06, 0.07, 0.09, 1.0],
            metallic: 0.25,
            perceptual_roughness: 0.2,
            reflectance: 0.85,
            clearcoat: 1.0,
            clearcoat_roughness: 0.05,
            ..default()
        },
        PhysicsConfig {
            enabled: true,
            body_type: PhysicsBodyType::Dynamic,
            mass: 1.4,
            ..default()
        },
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            restitution: 0.25,
            friction: 0.6,
            ..default()
        },
        None,
    );

    // 6. Static Ramp for rolling physics demonstrations
    spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Physics Ramp".to_string(),
        PrimitiveShape::Cube,
        Transform::from_xyz(-2.2, 0.8, 0.4)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.0, 0.0, -0.32))
            .with_scale(Vec3::new(3.6, 0.18, 2.2)),
        MaterialConfig {
            name: "Brushed Steel".to_string(),
            base_color: [0.68, 0.72, 0.78, 1.0],
            metallic: 0.85,
            perceptual_roughness: 0.30,
            reflectance: 0.65,
            ..default()
        },
        PhysicsConfig::static_body(),
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            restitution: 0.35,
            friction: 0.25,
            ..default()
        },
        None,
    );

    // 7. Floating Emissive Energy Core + Child Point Light
    let energy_core = spawn_primitive_entity(
        commands,
        meshes,
        materials,
        asset_server,
        "Antimatter Core".to_string(),
        PrimitiveShape::Sphere,
        Transform::from_xyz(0.0, 2.5, 0.0).with_scale(Vec3::splat(0.65)),
        MaterialConfig {
            name: "Neon Cyan Core".to_string(),
            base_color: [0.12, 0.90, 1.0, 1.0],
            metallic: 0.15,
            perceptual_roughness: 0.18,
            clearcoat: 0.6,
            emissive_color: [0.15, 0.92, 1.0],
            emissive_intensity: 12.0,
            ..default()
        },
        PhysicsConfig::static_body(),
        ColliderConfig {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            is_sensor: true,
            ..default()
        },
        None,
    );

    spawn_point_light_entity(
        commands,
        "Core Glow Light".to_string(),
        Transform::from_xyz(0.0, 0.0, 0.0),
        Color::srgb(0.25, 0.90, 1.0),
        1_200_000.0,
        14.0,
        true,
        Some(energy_core),
    );

    // 8. Hierarchical Physics Tower group (demonstrating Hierarchy parenting + stacked dynamics)
    let tower_group = spawn_empty_entity(
        commands,
        "Physics Tower".to_string(),
        Transform::from_xyz(2.8, 0.0, 0.4),
        None,
    );

    let stack_colors = [
        ("Steel Crate 01", [0.76, 0.79, 0.82, 1.0], 0.88, 0.28),
        ("Terracotta Block 02", [0.82, 0.37, 0.22, 1.0], 0.0, 0.72),
        ("Carbon Crate 03", [0.22, 0.24, 0.28, 1.0], 0.35, 0.42),
        ("Amber Block 04", [0.92, 0.62, 0.18, 1.0], 0.15, 0.35),
    ];

    for (idx, (label, color, metallic, roughness)) in stack_colors.into_iter().enumerate() {
        let y = 0.52 + idx as f32 * 1.02;
        let yaw = (idx as f32) * 0.18;
        spawn_primitive_entity(
            commands,
            meshes,
            materials,
            asset_server,
            label.to_string(),
            PrimitiveShape::Cube,
            Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_y(yaw)),
            MaterialConfig {
                name: label.to_string(),
                base_color: color,
                metallic,
                perceptual_roughness: roughness,
                reflectance: 0.55,
                texture_path: if idx == 2 {
                    Some("Textures/carbon_weave.png".to_string())
                } else {
                    None
                },
                ..default()
            },
            PhysicsConfig {
                enabled: true,
                body_type: PhysicsBodyType::Dynamic,
                mass: 1.2,
                ..default()
            },
            ColliderConfig {
                enabled: true,
                shape: ColliderShapeKind::Auto,
                restitution: 0.22,
                friction: 0.65,
                ..default()
            },
            Some(tower_group),
        );
    }

    // Keep lux constant referenced cleanly
    let _ = lux::RAW_SUNLIGHT;

    chrome_sphere
}
