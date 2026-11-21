# AntimatterEngine

Base d'un moteur de jeu **3D réaliste** en **Rust**, propulsé par **Bevy 0.20** (ECS, PBR, atmosphère physique, ombres dynamiques, Bloom, ACES Tonemapping), **Avian3D 0.8** (physique rigide 3D & collisions) et **egui (`bevy_egui` 0.43)** pour l'interface d'édition.

## Fonctionnalités incluses

### Environnement 3D réaliste (Viewport central)
- **Rendu PBR (Physically Based Rendering)** : Metallic, Roughness, Reflectance, Clearcoat, Emissive (compatible Bloom), textures PNG/JPG/WebP.
- **Atmosphère physique & Ciel dynamique** : Diffusion de Rayleigh/Mie (`Atmosphere::earth`), disque solaire (`SunDisk`), éclairage ambiant/reflets IBL calculés en temps réel (`AtmosphereEnvironmentMapLight`), ombres en cascade, exposition EV100 et tonemapping `AcesFitted`.
- **Formes primitives intégrées** : `Cube`, `Sphere`, `Cylinder`, `Capsule`, `Cone`, `Torus`, `Plane`, ainsi que `Point Light`, `Spot Light`, `Empty Group` et modèles 3D `.glb` / `.gltf`.
- **Sélection & Gizmos 3D interactifs** : Clic gauche dans le viewport pour sélectionner un objet, gizmos 3D RGB interactifs pour **Déplacer (W)**, **Tourner (E)** et **Redimensionner (R)** directement sur les axes X/Y/Z (avec option Snap).
- **Simulation Play / Pause / Stop** : En mode *Edit*, la physique est en pause. Cliquez sur **Play** pour lancer la simulation physique 3D en temps réel, **Pause** pour inspecter les vitesses/collisions, et **Stop** pour restaurer automatiquement les positions d'origine.

### Hiérarchie (Panneau gauche)
- Arborescence complète des entités de la scène avec support parent/enfant.
- Filtre de recherche, boutons `+ Add` et ajout rapide en pied de panneau.
- Visibilité par entité, renommage, focalisation caméra (`F`), duplication (`Ctrl+D`), suppression (`Delete`) et menu contextuel (clic droit : ajouter enfant, reparenter, déplacer à la racine).

### Détails & World Settings (Panneau droit)
- **Transform** : Position, Rotation (degrés), Scale (avec verrouillage d'échelle uniforme et Reset).
- **Geometry** : Changement dynamique de la forme primitive à la volée.
- **PBR Material** : Base Color, Metallic, Roughness, Reflectance, Clearcoat, Emissive, presets rapides (`Chrome`, `Gold`, `Matte`, `Car Paint`, `Neon`), gestion de texture et sauvegarde en `.mat.json` dans `content/Materials/`.
- **Physics (RigidBody)** : Activation/désactivation, type (`Dynamic`, `Kinematic`, `Static`), Masse (kg), Gravity Scale, Linear/Angular Damping, verrouillage des axes de translation/rotation (`X/Y/Z`), affichage de la vélocité live et boutons d'impulsion en mode Play.
- **Collisions (Collider)** : Activation/désactivation, forme (`Auto`, `Box`, `Sphere`, `Cylinder`, `Capsule`, `Cone`), dimensions manuelles, `Restitution` (rebond), `Friction`, mode `Sensor / Trigger` et affichage des wireframes de collision.
- **Lumières** : Propriétés complètes pour `PointLight`, `SpotLight` et `DirectionalLight`.
- **Onglet World & Sky** : Élévation/Azimut du soleil (lever de soleil, midi, coucher doré, crépuscule en temps réel), Exposition, Bloom, Gravité globale (Terre / Lune / Zéro-G) et overlays du viewport.

### Content Browser (Panneau bas — dossier `content/`)
- Explorateur connecté au vrai dossier `content/` sur le disque (`Materials/`, `Models/`, `Primitives/`, `Scenes/`, `Textures/`).
- Navigation par arborescence et fil d'Ariane, recherche, création de dossiers (`+ Folder`), rafraîchissement et ouverture dans l'Explorateur Windows.
- Double-clic intelligent selon le type d'asset :
  - **Dossier** : ouvre le dossier.
  - **Primitive (`.prim.json`)** ou **Modèle 3D (`.glb` / `.gltf`)** : instancie dans la scène 3D.
  - **Matériau (`.mat.json`)** ou **Texture (`.png` / `.jpg` / `.webp`)** : applique directement à l'objet sélectionné.
  - **Scène (`.scene.json`)** : charge la scène sauvegardée.

## Contrôles du Viewport 3D

| Action | Contrôle |
| --- | --- |
| Vol libre (Regarder + Déplacer) | **Clic Droit maintenu** + souris + `WASD` / `Q` / `E` (`Shift` pour accélérer, molette pour vitesse) |
| Orbiter autour de la cible | **Clic Molette** ou **`Alt` + Clic Gauche** |
| Déplacement latéral (Pan) | **`Shift` + Clic Molette** |
| Zoom | **Molette souris** |
| Sélectionner un objet / Tirer un axe Gizmo | **Clic Gauche** |
| Outils Gizmo | `Q` (Select) · `W` (Move) · `E` (Rotate) · `R` (Scale) |
| Focaliser l'objet sélectionné | `F` (ou double-clic dans la Hiérarchie) |
| Dupliquer / Supprimer / Sauvegarder | `Ctrl+D` · `Delete` · `Ctrl+S` |

## Architecture du projet

```text
AntimatterEngine/
├── Cargo.toml
├── content/                  # Dossier d'assets monté par le Content Browser et Bevy AssetServer
│   ├── Materials/            # Presets PBR (.mat.json)
│   ├── Models/               # Vos modèles .glb / .gltf
│   ├── Primitives/           # Primitives spawnables (.prim.json)
│   ├── Scenes/               # Scènes sauvegardées (.scene.json)
│   └── Textures/             # Textures PBR (.png / .jpg / .webp)
└── src/
    ├── main.rs               # Point d'entrée, configuration Bevy & plugins
    ├── engine/
    │   ├── mod.rs            # EngineCorePlugin (Atmosphère, Physique, Synchronisation ECS)
    │   ├── state.rs          # EditorState, PlayMode, WorldSettings, EditorAction
    │   ├── scene_object.rs   # Composants SceneObject, MaterialConfig, PhysicsConfig, ColliderConfig
    │   ├── spawner.rs        # Création des primitives, lumières, GLTF et scène de démo
    │   ├── physics.rs        # Synchronisation Avian3D, Play/Pause/Stop snapshots, actions
    │   └── serialization.rs  # Sauvegarde/Chargement JSON des scènes et matériaux
    ├── viewport/
    │   ├── mod.rs            # ViewportPlugin
    │   ├── camera.rs         # Caméra éditeur Fly/Orbit/Pan/Focus + raccourcis clavier
    │   ├── picking.rs        # Raycast 3D dans le viewport
    │   └── gizmos.rs         # Grille 3D, icônes lumières et gizmos interactifs X/Y/Z
    └── editor/
        ├── mod.rs            # EditorUiPlugin, thème sombre, docking egui & viewport rect dynamique
        ├── hierarchy.rs      # Panneau gauche : Hiérarchie de scène
        ├── details.rs        # Panneau droit : Inspecteur Détails & World/Sky
        └── content_browser.rs# Panneau bas : Explorateur du dossier content/
```

## Lancer le moteur

Double-cliquez sur `run.bat` ou exécutez dans un terminal PowerShell :

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;C:\msys64\ucrt64\bin;$env:PATH"
cargo run
```

> Les profils dans `Cargo.toml` compilent les dépendances (`bevy`, `avian3d`, `egui`) avec `opt-level = 2` et `debug = false` afin de garantir un binaire compact sur Windows GNU et un viewport 3D fluide dès le mode `dev`.
