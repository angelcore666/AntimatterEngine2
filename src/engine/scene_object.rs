use avian3d::prelude::*;
use bevy::{
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    math::Affine2,
    prelude::*,
};
use serde::{Deserialize, Serialize};

/// Supported 3D primitive shapes spawnable in the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrimitiveShape {
    Cube,
    Sphere,
    Cylinder,
    Capsule,
    Cone,
    Torus,
    Plane,
}

impl PrimitiveShape {
    pub const ALL: [PrimitiveShape; 7] = [
        PrimitiveShape::Cube,
        PrimitiveShape::Sphere,
        PrimitiveShape::Cylinder,
        PrimitiveShape::Capsule,
        PrimitiveShape::Cone,
        PrimitiveShape::Torus,
        PrimitiveShape::Plane,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            PrimitiveShape::Cube => "Cube",
            PrimitiveShape::Sphere => "Sphere",
            PrimitiveShape::Cylinder => "Cylinder",
            PrimitiveShape::Capsule => "Capsule",
            PrimitiveShape::Cone => "Cone",
            PrimitiveShape::Torus => "Torus",
            PrimitiveShape::Plane => "Plane",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            PrimitiveShape::Cube => "[C]",
            PrimitiveShape::Sphere => "(O)",
            PrimitiveShape::Cylinder => "[|]",
            PrimitiveShape::Capsule => "(|)",
            PrimitiveShape::Cone => "/_\\",
            PrimitiveShape::Torus => "(o)",
            PrimitiveShape::Plane => "___",
        }
    }

    /// Generates a high-tessellation PBR-ready mesh with proper normals and UVs.
    pub fn build_mesh(self) -> Mesh {
        match self {
            PrimitiveShape::Cube => Cuboid::new(1.0, 1.0, 1.0).mesh().build(),
            PrimitiveShape::Sphere => Sphere::new(0.5).mesh().uv(48, 24),
            PrimitiveShape::Cylinder => Cylinder::new(0.5, 1.0).mesh().resolution(40).build(),
            PrimitiveShape::Capsule => Capsule3d::new(0.4, 0.8).mesh().latitudes(16).longitudes(32).build(),
            PrimitiveShape::Cone => Cone::new(0.5, 1.0).mesh().resolution(40).build(),
            PrimitiveShape::Torus => Torus::new(0.18, 0.52).mesh().minor_resolution(28).major_resolution(48).build(),
            PrimitiveShape::Plane => Cuboid::new(1.0, 0.08, 1.0).mesh().build(),
        }
    }

    /// Builds a matching default Avian3D collider for this primitive.
    pub fn build_auto_collider(self) -> Collider {
        match self {
            PrimitiveShape::Cube => Collider::cuboid(1.0, 1.0, 1.0),
            PrimitiveShape::Sphere => Collider::sphere(0.5),
            PrimitiveShape::Cylinder => Collider::cylinder(0.5, 1.0),
            PrimitiveShape::Capsule => Collider::capsule(0.4, 0.8),
            PrimitiveShape::Cone => Collider::cone(0.5, 1.0),
            // Torus outer radius is 0.52, tube thickness is 0.34
            PrimitiveShape::Torus => Collider::cylinder(0.52, 0.34),
            PrimitiveShape::Plane => Collider::cuboid(1.0, 0.08, 1.0),
        }
    }
}

/// What kind of scene entity this object represents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneObjectKind {
    Primitive(PrimitiveShape),
    PointLight,
    SpotLight,
    DirectionalLight,
    GltfModel(String),
    Empty,
}

impl SceneObjectKind {
    pub fn badge(&self) -> &'static str {
        match self {
            SceneObjectKind::Primitive(p) => p.icon(),
            SceneObjectKind::PointLight => "(*)",
            SceneObjectKind::SpotLight => "<*>",
            SceneObjectKind::DirectionalLight => "SUN",
            SceneObjectKind::GltfModel(_) => "3D",
            SceneObjectKind::Empty => "{ }",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SceneObjectKind::Primitive(p) => p.display_name(),
            SceneObjectKind::PointLight => "Point Light",
            SceneObjectKind::SpotLight => "Spot Light",
            SceneObjectKind::DirectionalLight => "Directional Light",
            SceneObjectKind::GltfModel(_) => "3D Model",
            SceneObjectKind::Empty => "Empty Node",
        }
    }
}

/// Core tag component for every user-editable entity visible in the Hierarchy.
#[derive(Component, Debug, Clone)]
pub struct SceneObject {
    pub kind: SceneObjectKind,
    pub shape_dirty: bool,
}

impl SceneObject {
    pub fn new(kind: SceneObjectKind) -> Self {
        Self {
            kind,
            shape_dirty: false,
        }
    }
}

/// Marker on the primary world sun so World Settings and Hierarchy stay synchronized.
#[derive(Component, Debug, Default)]
pub struct SunLightMarker;

fn default_uv_scale() -> f32 {
    1.0
}

/// Editable & serializable PBR Material configuration mirroring Bevy's `StandardMaterial`.
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct MaterialConfig {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub perceptual_roughness: f32,
    pub reflectance: f32,
    pub clearcoat: f32,
    pub clearcoat_roughness: f32,
    pub emissive_color: [f32; 3],
    pub emissive_intensity: f32,
    pub texture_path: Option<String>,
    #[serde(default = "default_uv_scale")]
    pub uv_scale: f32,
    #[serde(skip)]
    pub dirty: bool,
}

impl Default for MaterialConfig {
    fn default() -> Self {
        Self {
            name: "Default PBR".to_string(),
            base_color: [0.78, 0.80, 0.84, 1.0],
            metallic: 0.15,
            perceptual_roughness: 0.42,
            reflectance: 0.5,
            clearcoat: 0.0,
            clearcoat_roughness: 0.1,
            emissive_color: [0.0, 0.0, 0.0],
            emissive_intensity: 0.0,
            texture_path: None,
            uv_scale: 1.0,
            dirty: false,
        }
    }
}

impl MaterialConfig {
    pub fn to_standard_material(&self, asset_server: &AssetServer) -> StandardMaterial {
        let base_color_texture = self
            .texture_path
            .as_ref()
            .filter(|p| !p.is_empty())
            .map(|p| {
                asset_server
                    .load_builder()
                    .with_settings(|settings: &mut ImageLoaderSettings| {
                        settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                            address_mode_u: ImageAddressMode::Repeat,
                            address_mode_v: ImageAddressMode::Repeat,
                            mag_filter: ImageFilterMode::Linear,
                            min_filter: ImageFilterMode::Linear,
                            mipmap_filter: ImageFilterMode::Linear,
                            anisotropy_clamp: 16,
                            ..default()
                        });
                    })
                    .load(p.replace('\\', "/"))
            });

        StandardMaterial {
            base_color: Color::srgba(
                self.base_color[0],
                self.base_color[1],
                self.base_color[2],
                self.base_color[3],
            ),
            base_color_texture,
            uv_transform: Affine2::from_scale(Vec2::splat(self.uv_scale.max(0.05))),
            metallic: self.metallic.clamp(0.0, 1.0),
            perceptual_roughness: self.perceptual_roughness.clamp(0.04, 1.0),
            reflectance: self.reflectance.clamp(0.0, 1.0),
            clearcoat: self.clearcoat.clamp(0.0, 1.0),
            clearcoat_perceptual_roughness: self.clearcoat_roughness.clamp(0.04, 1.0),
            emissive: LinearRgba::rgb(
                self.emissive_color[0] * self.emissive_intensity,
                self.emissive_color[1] * self.emissive_intensity,
                self.emissive_color[2] * self.emissive_intensity,
            ),
            ..default()
        }
    }
}

/// Rigid body mode configurable in the Details panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicsBodyType {
    Dynamic,
    Kinematic,
    Static,
}

impl PhysicsBodyType {
    pub const ALL: [PhysicsBodyType; 3] = [
        PhysicsBodyType::Dynamic,
        PhysicsBodyType::Kinematic,
        PhysicsBodyType::Static,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PhysicsBodyType::Dynamic => "Dynamic",
            PhysicsBodyType::Kinematic => "Kinematic",
            PhysicsBodyType::Static => "Static",
        }
    }

    pub fn to_avian(self) -> RigidBody {
        match self {
            PhysicsBodyType::Dynamic => RigidBody::Dynamic,
            PhysicsBodyType::Kinematic => RigidBody::Kinematic,
            PhysicsBodyType::Static => RigidBody::Static,
        }
    }
}

/// Editable & serializable Rigid Body Physics properties.
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsConfig {
    pub enabled: bool,
    pub body_type: PhysicsBodyType,
    pub mass: f32,
    pub gravity_scale: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub lock_translation: [bool; 3],
    pub lock_rotation: [bool; 3],
    #[serde(skip)]
    pub dirty: bool,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            body_type: PhysicsBodyType::Dynamic,
            mass: 1.0,
            gravity_scale: 1.0,
            linear_damping: 0.05,
            angular_damping: 0.08,
            lock_translation: [false; 3],
            lock_rotation: [false; 3],
            dirty: true,
        }
    }
}

impl PhysicsConfig {
    pub fn static_body() -> Self {
        Self {
            enabled: true,
            body_type: PhysicsBodyType::Static,
            mass: 0.0,
            gravity_scale: 1.0,
            linear_damping: 0.0,
            angular_damping: 0.0,
            lock_translation: [false; 3],
            lock_rotation: [false; 3],
            dirty: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            dirty: true,
            ..default()
        }
    }

    pub fn to_locked_axes(&self) -> LockedAxes {
        let mut axes = LockedAxes::new();
        if self.lock_translation[0] {
            axes = axes.lock_translation_x();
        }
        if self.lock_translation[1] {
            axes = axes.lock_translation_y();
        }
        if self.lock_translation[2] {
            axes = axes.lock_translation_z();
        }
        if self.lock_rotation[0] {
            axes = axes.lock_rotation_x();
        }
        if self.lock_rotation[1] {
            axes = axes.lock_rotation_y();
        }
        if self.lock_rotation[2] {
            axes = axes.lock_rotation_z();
        }
        axes
    }
}

/// Collider geometry mode configurable in the Details panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColliderShapeKind {
    Auto,
    Cuboid,
    Sphere,
    Cylinder,
    Capsule,
    Cone,
}

impl ColliderShapeKind {
    pub const ALL: [ColliderShapeKind; 6] = [
        ColliderShapeKind::Auto,
        ColliderShapeKind::Cuboid,
        ColliderShapeKind::Sphere,
        ColliderShapeKind::Cylinder,
        ColliderShapeKind::Capsule,
        ColliderShapeKind::Cone,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ColliderShapeKind::Auto => "Auto (Match Mesh)",
            ColliderShapeKind::Cuboid => "Box (Cuboid)",
            ColliderShapeKind::Sphere => "Sphere",
            ColliderShapeKind::Cylinder => "Cylinder",
            ColliderShapeKind::Capsule => "Capsule",
            ColliderShapeKind::Cone => "Cone",
        }
    }
}

/// Editable & serializable Collision configuration.
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct ColliderConfig {
    pub enabled: bool,
    pub shape: ColliderShapeKind,
    pub box_size: [f32; 3],
    pub radius: f32,
    pub height: f32,
    pub restitution: f32,
    pub friction: f32,
    pub is_sensor: bool,
    #[serde(skip)]
    pub dirty: bool,
}

impl Default for ColliderConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            shape: ColliderShapeKind::Auto,
            box_size: [1.0, 1.0, 1.0],
            radius: 0.5,
            height: 1.0,
            restitution: 0.35,
            friction: 0.55,
            is_sensor: false,
            dirty: true,
        }
    }
}

impl ColliderConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            dirty: true,
            ..default()
        }
    }

    pub fn build_collider(&self, kind: &SceneObjectKind) -> Collider {
        match self.shape {
            ColliderShapeKind::Auto => match kind {
                SceneObjectKind::Primitive(p) => p.build_auto_collider(),
                _ => Collider::cuboid(
                    self.box_size[0].max(0.01),
                    self.box_size[1].max(0.01),
                    self.box_size[2].max(0.01),
                ),
            },
            ColliderShapeKind::Cuboid => Collider::cuboid(
                self.box_size[0].max(0.01),
                self.box_size[1].max(0.01),
                self.box_size[2].max(0.01),
            ),
            ColliderShapeKind::Sphere => Collider::sphere(self.radius.max(0.01)),
            ColliderShapeKind::Cylinder => {
                Collider::cylinder(self.radius.max(0.01), self.height.max(0.01))
            }
            ColliderShapeKind::Capsule => {
                Collider::capsule(self.radius.max(0.01), self.height.max(0.01))
            }
            ColliderShapeKind::Cone => {
                Collider::cone(self.radius.max(0.01), self.height.max(0.01))
            }
        }
    }
}
