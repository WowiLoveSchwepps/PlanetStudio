//! Décor : bâtiments, props, rochers et végétation placés par le jeu sur ses cartes (`.zone`),
//! chargés dans un rayon autour d'un point choisi.
//!
//! Le point choisi devient l'origine du studio : les personnages et la grille (y = 0) s'y
//! retrouvent, posés sur le sol. Le terrain du jeu (chunks `.cnk`, voir [`load_terrain`]) donne
//! la hauteur du sol ; sans lui, elle est estimée d'après les objets posés près du point. Elle
//! se corrige à la main.

use crate::relief::SolidMesh;
use crate::render::DecorInstance;
use anyhow::{Context, Result};
use forgelight::zone::Zone;
use forgelight::{dds, GameData, Model};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Plus grand côté des textures décompressées (RGBA, 4 octets par pixel) : terrain, détails,
/// et décor quand le GPU ne lit pas les formats BC. Les niveaux de mip au-dessus sont ignorés :
/// des centaines de textures en pleine résolution ne tiendraient pas en mémoire.
pub const MAX_TEXTURE: u32 = 1024;

/// Plus grand côté des textures du décor gardées compressées (BC, 0,5 à 1 octet par pixel) :
/// la pleine résolution du jeu (2048 pour la plupart des bâtiments).
pub const MAX_COMPRESSED_TEXTURE: u32 = 4096;

/// Cartes proposées si le jeu ouvert les a (voir [`has_zone`]) : (nom du fichier sans `.zone`, nom affiché).
pub const ZONES: &[(&str, &str)] = &[
    ("Indar", "Indar"),
    ("Amerish", "Amerish"),
    ("Esamir", "Esamir"),
    ("Hossin", "Hossin"),
    ("Oshur", "Oshur"),
    ("Nexus", "Nexus"),
    ("Sanctuary", "Sanctuaire"),
    ("OutfitWars", "Outfit Wars"),
    ("VR", "Réalité virtuelle (VR)"),
    ("Tutorial", "Tutoriel"),
    ("quickload", "quickload"),
];

/// Nom affiché d'une carte de `ZONES`.
pub fn zone_label(label: &'static str) -> &'static str {
    match label {
        "Réalité virtuelle (VR)" => tr!(label, "Virtual reality (VR)"),
        "Tutoriel" => tr!(label, "Tutorial"),
        "Sanctuaire" => tr!(label, "Sanctuary"),
        l => l,
    }
}

/// Un des jeux ouverts a-t-il cette carte ? (Oshur et suivantes : après 2019.)
pub fn has_zone(game: &GameData, zone: &str) -> bool {
    let file = format!("{zone}.zone");
    game.index.contains(&file) || game.recent().is_some_and(|r| r.index.contains(&file))
}

/// Lit une carte, avec le jeu qui la donne : ses terrains, modèles, textures et effets sont à y
/// prendre aussi. C'est le jeu récent s'il est ouvert ([`GameData::set_recent`]), sauf avec
/// `old_map` ; l'autre sert si la carte y manque ou n'y est pas lisible.
fn read_zone<'a>(game: &'a GameData, zone: &str, old_map: bool) -> Result<(&'a GameData, Zone)> {
    let file = format!("{zone}.zone");
    let mut games: Vec<&GameData> = game.recent().into_iter().chain([game]).collect();
    if old_map {
        games.reverse();
    }
    games.retain(|g| g.index.contains(&file));
    let mut error = None;
    for g in games {
        match g.read(&file).and_then(|d| Zone::parse(&d)) {
            Ok(z) => return Ok((g, z)),
            Err(e) => {
                eprintln!("carte {file} ({}) : {e:#}", g.root.display());
                error.get_or_insert(e);
            }
        }
    }
    Err(error.unwrap_or_else(|| anyhow::anyhow!("asset introuvable : {file}"))).with_context(|| trf!("lecture de {file}", "reading {file}"))
}

fn yes() -> bool {
    true
}

fn one() -> f32 {
    1.0
}

fn sky_hour() -> f32 {
    crate::sky::DEFAULT_HOUR
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecorSettings {
    /// carte (nom du fichier sans `.zone`)
    pub zone: String,
    /// point choisi, coordonnées du jeu : (x, z)
    pub center: [f32; 2],
    /// rayon de chargement (m)
    pub radius: f32,
    /// végétation (arbustes, arbres, herbes)
    #[serde(default = "yes")]
    pub flora: bool,
    /// hauteur du jeu ramenée à y = 0 ; `None` : estimée au chargement
    #[serde(default)]
    pub ground: Option<f32>,
    #[serde(default = "yes")]
    pub visible: bool,
    /// terrain (relief et sol du jeu)
    #[serde(default = "yes")]
    pub terrain: bool,
    /// ciel de la carte (dôme du jeu) derrière le décor
    #[serde(default = "yes")]
    pub sky: bool,
    /// heure du ciel (0 à 24), qui choisit le dôme de la carte
    #[serde(default = "sky_hour")]
    pub sky_hour: f32,
    /// le soleil et l'ambiance suivent l'heure du ciel
    #[serde(default = "yes")]
    pub sun_follows: bool,
    /// brouillard de la carte (et fondu du décor lointain dans le ciel)
    #[serde(default = "yes")]
    pub fog: bool,
    /// multiplicateur de la densité du brouillard (1 = celle du jeu)
    #[serde(default = "one")]
    pub fog_density: f32,
    /// rayons du soleil : l'air éclairé par le soleil le long du regard, coupé par les ombres
    /// (« Fog Shadows » du jeu)
    #[serde(default = "yes")]
    pub sun_rays: bool,
    /// force des rayons du soleil (1 = réglage d'origine)
    #[serde(default = "one")]
    pub sun_rays_strength: f32,
    /// lampes et projecteurs placés de la carte : ils éclairent le décor et les personnages
    #[serde(default = "yes")]
    pub lamps: bool,
    /// force des lampes (1 = réglage d'origine)
    #[serde(default = "one")]
    pub lamps_strength: f32,
    /// l'ambiance de la scène vient du ciel de la carte à son heure (voir
    /// `environment::from_sky`), à la place du panorama choisi. Absent des anciens projets, qui
    /// gardent leur éclairage.
    #[serde(default)]
    pub sky_light: bool,
    /// part de la brume dans cette ambiance et dans la couleur du brouillard (1 = comme le jeu)
    #[serde(default = "one")]
    pub fog_sky: f32,
    /// multiplicateurs des nuages (1 = ceux du jeu) : cumulus, stratus, clarté
    #[serde(default = "one")]
    pub cumulus: f32,
    #[serde(default = "one")]
    pub stratus: f32,
    #[serde(default = "one")]
    pub clouds_light: f32,
    /// saturation du terrain (1 = celle du jeu)
    #[serde(default = "one")]
    pub ground_saturation: f32,
    /// effets animés des objets et des zones de la carte (voir [`crate::fx`]) et leurs lumières.
    /// Absent des anciens projets, qui gardent leur image (balises et bâtons lumineux simplifiés).
    #[serde(default)]
    pub effects: bool,
    /// carte du jeu de 2019 même si un jeu plus récent est ouvert
    #[serde(default)]
    pub old_map: bool,
    /// Biolabs gardés sous la neige d'Auraximas : centre de leur dôme, coordonnées du jeu (x, z)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auraximas: Vec<[f32; 2]>,
}

/// Fin du nom des modèles dans leur version d'Auraximas.
const AURAXIMAS: &str = "#auraximas";

/// Rayon (m) d'un Biolab autour du centre de son dôme.
const BIOLAB_RADIUS: f32 = 130.0;

/// Biolab (centre de son dôme) où se trouve ce point du jeu (x, z).
pub fn biolab_at(biolabs: &[[f32; 2]], x: f32, z: f32) -> Option<[f32; 2]> {
    biolabs.iter().copied().find(|b| (b[0] - x).hypot(b[1] - z) <= BIOLAB_RADIUS)
}

/// Vrai si cet objet du décor est une pièce de Biolab : dôme, plateforme, pieds, bacs et rochers de
/// l'intérieur… Le jeu les nomme tous ainsi ; le terrain et les rochers autour des pieds, eux, n'en
/// sont pas.
pub fn is_biolab_part(actor: &str) -> bool {
    actor.to_ascii_lowercase().contains("biolab")
}

/// Ambiance d'Indar de PlanetSideLocal, réglée à la main sur des captures du jeu (à 11 h 12) : un
/// préréglage au choix, le rendu du jeu restant celui par défaut.
pub mod indar_look {
    /// exposition en plus (diaphragmes) : × 1,88
    pub const EXPOSURE: f32 = 0.91;
    /// balance des blancs : la plus chaude du studio, un peu moins que l'original
    pub const TEMPERATURE: f32 = 1.0;
}

impl Default for DecorSettings {
    fn default() -> Self {
        Self {
            zone: "Indar".into(),
            center: [0.0, 0.0],
            radius: 250.0,
            flora: true,
            ground: None,
            visible: true,
            terrain: true,
            sky: true,
            sky_hour: crate::sky::DEFAULT_HOUR,
            sun_follows: true,
            fog: true,
            fog_density: 1.0,
            sun_rays: true,
            sun_rays_strength: 1.0,
            lamps: true,
            lamps_strength: 1.0,
            sky_light: true,
            fog_sky: 1.0,
            cumulus: 1.0,
            stratus: 1.0,
            clouds_light: 1.0,
            ground_saturation: 1.0,
            effects: true,
            old_map: false,
            auraximas: Vec::new(),
        }
    }
}

impl DecorSettings {
    /// Brume de la sonde du ciel, d'après les réglages du brouillard.
    pub fn probe_fog(&self) -> crate::environment::ProbeFog {
        crate::environment::ProbeFog { density: if self.fog { self.fog_density } else { 0.0 }, strength: self.fog_sky }
    }

    /// Réglages du ciel de l'ambiance d'Indar de PlanetSideLocal (voir [`indar_look`]).
    pub fn set_indar_look(&mut self) {
        (self.sky, self.sky_light, self.fog) = (true, true, true);
        (self.fog_density, self.fog_sky) = (3.33, 0.75);
        (self.cumulus, self.stratus, self.clouds_light) = (5.0, 1.1, 1.14);
        self.ground_saturation = 1.39;
    }

    /// Ciel, brouillard, nuages et terrain comme dans le jeu.
    pub fn set_game_look(&mut self) {
        (self.fog_density, self.fog_sky) = (1.0, 1.0);
        (self.cumulus, self.stratus, self.clouds_light) = (1.0, 1.0, 1.0);
        self.ground_saturation = 1.0;
    }

    /// Origine du studio dans le monde du jeu.
    pub fn origin(&self) -> Vec3 {
        Vec3::new(self.center[0], self.ground.unwrap_or(0.0), self.center[1])
    }
}

pub struct DecorData {
    /// réglages, avec la hauteur du sol renseignée
    pub settings: DecorSettings,
    pub models: Vec<(String, Arc<Model>)>,
    pub textures: Vec<(String, dds::Image)>,
    pub instances: Vec<DecorInstance>,
    /// acteurs illisibles (ignorés)
    pub failed: Vec<String>,
    /// le terrain a été chargé
    pub has_terrain: bool,
    /// ciel de la carte (dôme, brouillard, soleil), si demandé et trouvé
    pub sky: Option<crate::sky::Sky>,
    /// lumières placées dans le rayon (lampes, projecteurs)
    pub lights: Vec<crate::render::DecorLight>,
    /// lampes des bâtons lumineux, approchées : remplacées par celles des effets du jeu quand ils
    /// sont affichés
    pub stick_lights: Vec<crate::render::DecorLight>,
    /// effets animés du décor
    pub effects: crate::fx::Effects,
    /// balises lumineuses des antennes et des tours (position, échelle), voir [`beacons`]
    pub beacons: Vec<(Vec3, f32)>,
    /// balancement des plantes de la carte (`<Sway>` de son ciel)
    pub sway: crate::sky::Sway,
    /// bruit 3D du jeu (vent des plantes, nuages), voir `sky::noise_volume`
    pub noise: Option<Vec<u8>>,
    /// flore du sol, posée ensuite autour de la caméra (`None` : végétation désactivée)
    pub ground_flora: Option<GroundFlora>,
    /// relief du terrain, pour poser les personnages au sol (`None` sans terrain)
    pub relief: Option<std::sync::Arc<crate::relief::Relief>>,
    /// Biolabs chargés qui peuvent passer sous la neige d'Auraximas (centre du dôme, jeu)
    pub biolabs: Vec<[f32; 2]>,
}

pub fn is_flora(actor: &str) -> bool {
    let a = actor.to_ascii_lowercase();
    a.contains("flora") || a.contains("_grass")
}

/// Vrai si l'emprise au sol d'un modèle posé (boîte `lo`..`hi` × `m`) touche le cercle autour de `center`.
fn reaches(m: &Mat4, lo: Vec3, hi: Vec3, center: [f32; 2], radius: f32) -> bool {
    let corners = (0..8).map(|k| m.transform_point3(Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z })));
    let (a, b) = corners.fold((Vec3::MAX, Vec3::MIN), |(a, b), c| (a.min(c), b.max(c)));
    let (dx, dz) = (center[0] - center[0].clamp(a.x, b.x), center[1] - center[1].clamp(a.z, b.z));
    dx * dx + dz * dz <= radius * radius
}

/// Objets de la carte que le jeu ne montre pas : les bâtons lumineux des marais d'Hossin
/// (`Hossin_Props_Lightstick_Orange/Blue/Red`). Leur maillage, une tige blanche de 1,80 m au bout
/// en losange (`white.dds`, sans couleur), ne sert qu'à porter l'effet `EFX_Hossin_Lightstick_*` :
/// dans le jeu on ne voit pas la tige.
pub fn is_hidden_in_game(actor: &str) -> bool {
    actor.to_ascii_lowercase().starts_with("hossin_props_lightstick_")
}

/// Lumière d'un bâton lumineux d'Hossin, d'après sa variante : couleur, intensité et portée (m) de
/// `ENV_Hossin_lightstick_*` dans les définitions d'effets du jeu. Sert quand les effets du décor
/// sont coupés ; sinon, c'est l'effet lui-même qui l'allume.
fn lightstick_values(actor: &str) -> Option<([f32; 3], f32, f32)> {
    let a = actor.to_ascii_lowercase();
    let v = a.strip_prefix("hossin_props_lightstick_")?;
    Some(if v.starts_with("orange") {
        ([0.992, 0.671, 0.0], 0.22, 20.0)
    } else if v.starts_with("blue") {
        ([0.110, 0.8, 1.0], 0.25, 25.0)
    } else if v.starts_with("red") {
        ([1.0, 0.392, 0.408], 0.15, 20.0)
    } else {
        return None;
    })
}

/// Hauteur de cette lumière au-dessus du pied (m, le losange au bout de la tige).
const LIGHTSTICK_HEIGHT: f32 = 1.7;

/// Lampe colorée d'un bâton lumineux posé sur la carte, dans le repère du studio.
fn lightstick_light(actor: &str, inst: &forgelight::zone::Instance, origin: Vec3) -> Option<crate::render::DecorLight> {
    let (color, intensity, range) = lightstick_values(actor)?;
    let tip = inst.matrix().transform_point3(Vec3::new(0.0, LIGHTSTICK_HEIGHT, 0.0));
    Some(crate::render::DecorLight {
        pos: tip - origin,
        range,
        color: Vec3::from(color) * intensity,
        spot: None,
        game_law: Some(1.0),
        placed: true,
    })
}

/// Balises lumineuses des objets posés : les points de leurs effets `Lights_*_red` (antennes,
/// tours d'avant-poste), lus dans les `.xml` (voir [`forgelight::fx`]) et placés comme l'objet.
/// Échelle : côté de la balise rapporté à [`crate::particles::BEACON_SIZE`], fois celle de l'objet.
fn beacons(game: &GameData, models: &[(String, Arc<Model>)], instances: &[DecorInstance]) -> Vec<(Vec3, f32)> {
    let mut by_effect: std::collections::HashMap<String, Vec<forgelight::fx::Beacon>> = Default::default();
    let mut by_actor: std::collections::HashMap<&str, Vec<(Vec3, f32)>> = Default::default();
    for (a, m) in models {
        let mut pts = Vec::new();
        for e in &m.effects {
            let Some(file) = forgelight::fx::beacon_file(e) else { continue };
            let list = by_effect.entry(file.to_ascii_lowercase()).or_insert_with(|| {
                game.read(&file)
                    .and_then(|d| forgelight::fx::parse_beacons(&d))
                    .inspect_err(|err| eprintln!("balises {file} : {err:#}"))
                    .unwrap_or_default()
            });
            let offset = forgelight::fx::composite_offset(e);
            pts.extend(list.iter().map(|b| (offset + b.pos, b.size / crate::particles::BEACON_SIZE)));
        }
        if !pts.is_empty() {
            by_actor.insert(a.as_str(), pts);
        }
    }
    let mut out = Vec::new();
    for i in instances {
        let Some(pts) = by_actor.get(i.asset.as_str()) else { continue };
        let scale = i.matrix.x_axis.truncate().length();
        out.extend(pts.iter().map(|&(p, s)| (i.matrix.transform_point3(p), s * scale)));
    }
    out
}

/// Estime la hauteur du sol près du point : les objets y sont posés, on prend le 10e centile
/// de leurs hauteurs (les toits et passerelles sont plus haut, rien n'est sous le sol).
pub fn estimate_ground(zone: &Zone, center: [f32; 2]) -> Option<f32> {
    for r in [40.0f32, 100.0, 250.0, 600.0] {
        let mut ys: Vec<f32> = zone
            .objects
            .iter()
            .flat_map(|o| &o.instances)
            .filter(|i| {
                let (dx, dz) = (i.position.x - center[0], i.position.z - center[1]);
                dx * dx + dz * dz <= r * r
            })
            .map(|i| i.position.y)
            .collect();
        if ys.len() >= 5 {
            ys.sort_by(f32::total_cmp);
            return Some(ys[ys.len() / 10]);
        }
    }
    None
}

/// Retire les niveaux de mip plus grands que `max` pixels de côté.
pub fn limit_mips(img: &mut dds::Image, max: u32) {
    while img.mips.len() > 1 && (img.width > max || img.height > max) {
        img.mips.remove(0);
        img.width = (img.width / 2).max(1);
        img.height = (img.height / 2).max(1);
    }
}

/// Lit la carte et charge le décor autour du point. `skip_textures` : textures déjà en
/// mémoire (noms en minuscules). `progress` / `total` comptent les fichiers lus.
pub fn load(
    game: &GameData,
    settings: &DecorSettings,
    skip_textures: &HashSet<String>,
    progress: &AtomicUsize,
    total: &AtomicUsize,
) -> Result<DecorData> {
    let (map, zone) = read_zone(game, &settings.zone, settings.old_map)?;
    let mut settings = settings.clone();
    let mut terrain = if settings.terrain { load_terrain(map, &zone, &settings)? } else { TerrainParts::default() };
    if settings.ground.is_none() {
        settings.ground = Some(terrain.ground.or_else(|| estimate_ground(&zone, settings.center)).unwrap_or(0.0));
    }
    let origin = settings.origin();
    let to_studio = Mat4::from_translation(-origin);
    let r2 = settings.radius * settings.radius;

    // instances retenues
    // (acteur, matrice, ombre portée, teinte de la flore du sol)
    let mut placed: Vec<(String, Mat4, bool, Option<[f32; 3]>)> = Vec::new();
    // lampes des bâtons lumineux (leur tige, invisible dans le jeu, n'est pas posée)
    let mut stick_lights = Vec::new();
    for o in &zone.objects {
        if is_hidden_in_game(&o.actor) {
            for i in &o.instances {
                let (dx, dz) = (i.position.x - settings.center[0], i.position.z - settings.center[1]);
                if dx * dx + dz * dz <= r2 {
                    stick_lights.extend(lightstick_light(&o.actor, i, origin));
                }
            }
            continue;
        }
        if !settings.flora && is_flora(&o.actor) {
            continue;
        }
        let decorated = !settings.auraximas.is_empty() && forgelight::auraximas::is_decorated(&o.actor);
        for i in &o.instances {
            let (dx, dz) = (i.position.x - settings.center[0], i.position.z - settings.center[1]);
            if dx * dx + dz * dz <= r2 {
                let snowy = decorated && biolab_at(&settings.auraximas, i.position.x, i.position.z).is_some();
                let actor = if snowy { format!("{}{AURAXIMAS}", o.actor) } else { o.actor.clone() };
                placed.push((actor, to_studio * i.matrix(), !i.no_shadow, None));
            }
        }
    }
    // nappes d'eau : une seule plaque peut couvrir toute la carte (Esamir), son centre loin d'ici
    for o in zone.objects.iter().filter(|o| o.actor.to_ascii_lowercase().contains("water") && !is_hidden_in_game(&o.actor)) {
        let out = |i: &&forgelight::zone::Instance| {
            let (dx, dz) = (i.position.x - settings.center[0], i.position.z - settings.center[1]);
            dx * dx + dz * dz > r2
        };
        if !o.instances.iter().any(|i| out(&i)) {
            continue;
        }
        let Ok(m) = map.load_model(&o.actor) else { continue };
        for i in o.instances.iter().filter(out) {
            if reaches(&i.matrix(), m.bounds_min, m.bounds_max, settings.center, settings.radius) {
                placed.push((o.actor.clone(), to_studio * i.matrix(), !i.no_shadow, None));
            }
        }
    }
    let ground_flora = settings.flora.then(|| GroundFlora::new(&zone, &settings, !std::ptr::eq(map, game), terrain.fine.clone()));
    let mut actors: BTreeSet<&String> = placed.iter().map(|p| &p.0).collect();
    // modèles de la flore du sol : tous ceux de la carte, la caméra pouvant aller partout
    actors.extend(ground_flora.iter().flat_map(|g| &g.models));
    total.store(actors.len(), Ordering::Relaxed);
    progress.store(0, Ordering::Relaxed);

    // modèles (en parallèle)
    let loaded: Vec<(String, Result<Model>)> = actors
        .par_iter()
        .map(|a| {
            // (la décoration n'est plus que dans le jeu de 2019)
            let r = match a.strip_suffix(AURAXIMAS) {
                Some(a) => game.load_model_auraximas(a),
                None => map.load_model(a),
            };
            progress.fetch_add(1, Ordering::Relaxed);
            ((*a).clone(), r)
        })
        .collect();
    let mut models = Vec::new();
    let mut failed = Vec::new();
    for (a, r) in loaded {
        match r {
            Ok(m) => models.push((a, Arc::new(m))),
            Err(e) => {
                eprintln!("décor : {a} : {e:#}");
                failed.push(a);
            }
        }
    }

    // effets : leurs objets (hologrammes…) sont des modèles comme les autres
    let mut effects = crate::fx::load(map, &zone, &settings);
    // (table des impacts du jeu des armes, si la carte vient de l'autre : lue ici, en arrière-plan,
    // plutôt qu'au premier clic droit sur le décor)
    crate::fx::definitions(game);
    // (le ciel, donc son vent, ne suit pas toujours le jeu de la carte : voir `sky`)
    effects.wind = crate::sky::particle_wind(game, &settings.zone);
    let force = crate::render::DecorLight::textures_force(game.recent().is_some());
    for l in effects.lights.iter_mut().chain(&mut stick_lights) {
        l.color *= force;
    }
    for (n, m) in std::mem::take(&mut effects.models) {
        if !models.iter().any(|(k, _)| *k == n) {
            models.push((n, m));
        }
    }

    let snowy = !settings.auraximas.is_empty();
    let mut biolabs: Vec<[f32; 2]> = Vec::new();
    for o in zone.objects.iter().filter(|o| o.actor.eq_ignore_ascii_case(forgelight::auraximas::DOME)) {
        let near = |b: &[f32; 2]| (b[0] - settings.center[0]).hypot(b[1] - settings.center[1]) <= settings.radius;
        biolabs.extend(o.instances.iter().map(|i| [i.position.x, i.position.z]).filter(near));
    }
    if !biolabs.is_empty() && !forgelight::auraximas::available(game) {
        biolabs.clear();
    }

    // textures (en parallèle), réduites à MAX_COMPRESSED_TEXTURE (MAX_TEXTURE si décompressées)
    let mut names: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for (_, m) in &models {
        for t in m.meshes.iter().flat_map(|m| m.render_textures()) {
            let key = t.to_ascii_lowercase();
            if !skip_textures.contains(&key) && seen.insert(key) {
                names.push(t.clone());
            }
        }
    }
    total.store(actors.len() + names.len(), Ordering::Relaxed);
    let textures: Vec<(String, dds::Image)> = names
        .par_iter()
        .filter_map(|t| {
            let r = map.load_texture_gpu(t).or_else(|e| if snowy { game.load_texture_gpu(t) } else { Err(e) });
            progress.fetch_add(1, Ordering::Relaxed);
            match r {
                Ok(mut img) => {
                    let max = if img.encoding == dds::Encoding::Rgba8 { MAX_TEXTURE } else { MAX_COMPRESSED_TEXTURE };
                    limit_mips(&mut img, max);
                    Some((t.clone(), img))
                }
                Err(e) => {
                    eprintln!("texture {t} : {e:#}");
                    None
                }
            }
        })
        .collect();

    let ok: HashSet<&String> = models.iter().map(|(a, _)| a).collect();
    // une plante de la carte sans modèle lisible n'est pas posée (et pas signalée : la plupart
    // ne servent pas près du lieu)
    let mut ground_flora = ground_flora;
    if let Some(g) = ground_flora.as_mut() {
        g.keep_models(&ok);
        failed.retain(|a| !g.models.contains(a));
    }
    let mut instances: Vec<DecorInstance> = placed
        .into_iter()
        .filter(|p| ok.contains(&p.0))
        .map(|(asset, matrix, cast_shadow, tint)| DecorInstance { asset, matrix, cast_shadow, tint })
        .collect();

    // terrain : un modèle par quart, une instance chacun
    let mut textures = textures;
    let mut models = models;
    let has_terrain = !terrain.quads.is_empty();
    if has_terrain && !effects.random.is_empty() {
        let pts = terrain.quads.iter().flat_map(|q| &q.model.meshes).flat_map(|m| &m.vertices);
        effects.ground = crate::fx::Ground::new(settings.radius.max(200.0), pts.map(|v| Vec3::from(v.position) - origin));
    }
    // (les instances ne sont encore que les objets : le terrain n'y est pas)
    let soil = crate::relief::Soil { origin: glam::Vec2::new(origin.x, origin.z), ..std::mem::take(&mut terrain.soil) };
    let relief = terrain_relief(&terrain.quads, origin, solid_triangles(&models, &instances, origin)).map(|r| std::sync::Arc::new(r.with_soil(soil)));
    textures.extend(terrain.details);
    for t in terrain.quads {
        // le terrain lointain aussi fait de l'ombre : au soleil rasant, celle d'une montagne porte loin
        instances.push(DecorInstance { asset: t.name.clone(), matrix: to_studio, cast_shadow: true, tint: None });
        textures.push((t.texture_name, t.texture));
        textures.extend(t.normal);
        textures.extend(t.blend);
        models.push((t.name, Arc::new(t.model)));
    }
    let sky = if settings.sky { load_sky(game, &settings) } else { None };
    let lights: Vec<crate::render::DecorLight> = zone
        .lights
        .iter()
        .filter(|l| {
            let (dx, dz) = (l.position.x - settings.center[0], l.position.z - settings.center[1]);
            l.range > 0.0 && dx * dx + dz * dz <= r2
        })
        .map(|l| crate::render::DecorLight::from_zone(l, origin, game.recent().is_some()))
        .collect();
    let beacons = beacons(map, &models, &instances);
    let sway = crate::sky::sway(game, &settings.zone);
    let noise = crate::sky::noise_volume(game);
    Ok(DecorData { settings, models, textures, instances, failed, has_terrain, sky, lights, stick_lights, effects, beacons, sway, noise, ground_flora, relief, biolabs })
}

// ---------------------------------------------------------------- flore du sol

/// Distance (m) jusqu'où la flore du sol (herbes, fougères, nénuphars…) est posée autour de la
/// caméra. Le shader du jeu l'efface entre 45 et 60 m (voir `flora_distance` du rendu) ; la marge
/// couvre le chemin fait par la caméra avant que la flore ne soit reposée.
pub const GROUND_FLORA_RADIUS: f32 = 60.0 + GROUND_FLORA_REFRESH;

/// La flore est reposée quand une caméra s'éloigne de plus de cette distance (m) du point
/// autour duquel elle l'a été.
const GROUND_FLORA_REFRESH: f32 = 20.0;

/// Côté d'un chunk `.cnk0` (m) : 4 × 4 tuiles de 64 m.
const FLORA_CHUNK: f32 = 256.0;

/// Une plante de la flore du sol, en coordonnées du jeu.
#[derive(Clone, Copy, Debug)]
struct Plant {
    pos: [f32; 3],
    /// normale du sol sous la plante, sur laquelle elle est redressée
    up: Vec3,
    yaw: f32,
    scale: f32,
    /// rang du modèle dans [`GroundFlora::models`]
    model: u16,
    /// teinte (linéaire)
    tint: [f32; 3],
}

/// Flore du sol : les plantes que le jeu a placées dans les `.cnk0` (voir [`forgelight::flora`]).
///
/// Comme dans le jeu, elle n'est posée qu'autour de la caméra, et non du point choisi pour le
/// décor : les chunks sont lus à la demande quand la caméra se déplace, et oubliés quand elle
/// s'en éloigne. Chaque plante devient une instance de son modèle (`.dme`, donné par la section
/// flore de la carte), tournée et mise à l'échelle (bornes de sa couche) d'après sa propre valeur,
/// pour un tirage stable d'un chargement à l'autre. Pas d'ombre : trop petites, et des dizaines
/// de milliers.
pub struct GroundFlora {
    zone: String,
    /// carte du jeu récent ([`GameData::recent`])
    recent: bool,
    /// modèles des plantes de la carte
    pub models: Vec<String>,
    /// (écosystème, couche) → (modèle, échelle min, échelle max)
    layers: std::collections::HashMap<(u32, usize), (u16, f32, f32)>,
    /// point choisi pour le décor (x, z du jeu) : origine horizontale du studio
    center: [f32; 2],
    /// hauteur du jeu ramenée à y = 0 dans les matrices (celle du chargement)
    ground: f32,
    /// quarts où le sol dessiné est le maillage fin, sur lequel poser les plantes
    fine: FineQuads,
    /// plantes des chunks lus, par chunk (a, b)
    chunks: std::collections::HashMap<(i32, i32), Arc<Vec<Plant>>>,
    /// points (x, z du jeu) autour desquels la flore affichée a été posée
    centers: Vec<[f32; 2]>,
}

impl GroundFlora {
    pub fn new(zone: &Zone, settings: &DecorSettings, recent: bool, fine: FineQuads) -> Self {
        let mut models: Vec<String> = Vec::new();
        let mut layers = std::collections::HashMap::new();
        for eco in &zone.ecos {
            for (li, layer) in eco.flora.iter().enumerate() {
                let found = zone.floras.iter().find(|f| f.name.eq_ignore_ascii_case(&layer.flora));
                let Some(model) = found.map(|f| f.model.clone()).filter(|m| !m.is_empty()) else { continue };
                let k = match models.iter().position(|m| *m == model) {
                    Some(k) => k,
                    None => {
                        models.push(model);
                        models.len() - 1
                    }
                };
                layers.insert((eco.index, li), (k as u16, layer.min_scale, layer.max_scale));
            }
        }
        Self {
            zone: settings.zone.clone(),
            recent,
            models,
            layers,
            center: settings.center,
            ground: settings.ground.unwrap_or(0.0),
            fine,
            chunks: Default::default(),
            centers: Vec::new(),
        }
    }

    /// Ne garde que les couches dont le modèle a pu être chargé.
    fn keep_models(&mut self, loaded: &HashSet<&String>) {
        let models = &self.models;
        self.layers.retain(|_, l| loaded.contains(&models[l.0 as usize]));
    }

    /// Point du jeu (x, z) sous une position du studio.
    fn to_game(&self, p: Vec3) -> [f32; 2] {
        [p.x + self.center[0], p.z + self.center[1]]
    }

    /// Faut-il reposer la flore pour ces caméras (positions du studio) ?
    pub fn needs_update(&self, eyes: &[Vec3]) -> bool {
        let r2 = GROUND_FLORA_REFRESH * GROUND_FLORA_REFRESH;
        self.centers.is_empty()
            || eyes.iter().any(|e| {
                let [x, z] = self.to_game(*e);
                !self.centers.iter().any(|c| (c[0] - x).powi(2) + (c[1] - z).powi(2) <= r2)
            })
    }

    /// Flore autour de ces caméras (positions du studio), si elle doit changer : lit les chunks
    /// qui manquent, oublie ceux qui ne servent plus.
    pub fn update(&mut self, game: &GameData, eyes: &[Vec3]) -> Option<Vec<DecorInstance>> {
        if eyes.is_empty() || !self.needs_update(eyes) {
            return None;
        }
        let game = game.recent().filter(|_| self.recent).unwrap_or(game);
        let t = std::time::Instant::now();
        let centers: Vec<[f32; 2]> = eyes.iter().map(|e| self.to_game(*e)).collect();
        let r = GROUND_FLORA_RADIUS;
        // chunks de 4 × 4 tuiles de 64 m : `a` suit z, `b` suit x
        let mut wanted: BTreeSet<(i32, i32)> = BTreeSet::new();
        for [cx, cz] in &centers {
            let range = |c: f32| ((c - r) / FLORA_CHUNK).floor() as i32..=((c + r) / FLORA_CHUNK).floor() as i32;
            for a in range(*cz) {
                for b in range(*cx) {
                    wanted.insert((a * 4, b * 4));
                }
            }
        }
        self.chunks.retain(|k, _| wanted.contains(k));
        let missing: Vec<(i32, i32)> = wanted.iter().copied().filter(|k| !self.chunks.contains_key(k)).collect();
        let read: Vec<((i32, i32), Vec<Plant>)> = missing.par_iter().map(|&(a, b)| ((a, b), self.read_chunk(game, a, b))).collect();
        self.chunks.extend(read.into_iter().map(|(k, v)| (k, Arc::new(v))));

        let r2 = r * r;
        let origin = Vec3::new(self.center[0], self.ground, self.center[1]);
        let mut out = Vec::new();
        for plants in self.chunks.values() {
            for p in plants.iter() {
                let [x, y, z] = p.pos;
                if !centers.iter().any(|c| (x - c[0]).powi(2) + (z - c[1]).powi(2) <= r2) {
                    continue;
                }
                let matrix = Mat4::from_scale_rotation_translation(
                    Vec3::splat(p.scale),
                    glam::Quat::from_rotation_arc(Vec3::Y, p.up) * glam::Quat::from_rotation_y(p.yaw),
                    Vec3::new(x, y, z) - origin,
                );
                let asset = self.models[p.model as usize].clone();
                out.push(DecorInstance { asset, matrix, cast_shadow: false, tint: Some(p.tint) });
            }
        }
        self.centers = centers;
        eprintln!(
            "flore du sol : {} plantes autour de {} caméra(s), {} chunks lus ({:.0} ms)",
            out.len(),
            eyes.len(),
            missing.len(),
            t.elapsed().as_secs_f32() * 1000.0
        );
        Some(out)
    }

    /// Plantes d'un chunk `.cnk0` (vide s'il manque ou est illisible).
    fn read_chunk(&self, game: &GameData, a: i32, b: i32) -> Vec<Plant> {
        let mut out = Vec::new();
        let name = format!("{}_{a}_{b}.cnk0", self.zone);
        let mut tiles = match game.read(&name).and_then(|d| forgelight::flora::parse_cnk0(&d)) {
            Ok(t) => t,
            Err(e) => {
                if !e.to_string().contains("introuvable") {
                    eprintln!("flore du sol : {name} : {e:#}");
                }
                return out;
            }
        };
        self.fine.settle(&mut tiles);
        for t in &tiles {
            for te in &t.ecos {
                for (li, plants) in te.layers.iter().enumerate() {
                    let Some(&(model, min_scale, max_scale)) = self.layers.get(&(te.eco, li)) else { continue };
                    for p in plants {
                        let Some(pos) = t.place(p) else { continue };
                        let up = Vec3::from(t.ground_normal(p));
                        // tirage stable : cap et taille d'après la valeur de la plante
                        let h = p.packed.wrapping_mul(0x9E37_79B9) ^ (p.packed >> 15);
                        let yaw = (h & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU;
                        let k = ((h >> 16) & 0xffff) as f32 / 65536.0;
                        let scale = (min_scale + (max_scale - min_scale).max(0.0) * k).max(0.05);
                        // teinte : octets B, V, R, A (comme une couleur Direct3D)
                        let [b, g, r, _] = p.tint;
                        let tint = [r, g, b].map(|c| crate::sky::srgb_to_linear(c as f32));
                        out.push(Plant { pos, up, yaw, scale, model, tint });
                    }
                }
            }
        }
        out
    }
}

/// Ciel de la carte à l'heure réglée (`None`, avec un message, s'il est illisible).
pub fn load_sky(game: &GameData, settings: &DecorSettings) -> Option<crate::sky::Sky> {
    let mut sky = crate::sky::load(game, &settings.zone, settings.sky_hour).map_err(|e| eprintln!("ciel : {e:#}")).ok()?;
    sky.env = Some(crate::environment::from_sky(game, &sky, settings.probe_fog()));
    Some(sky)
}

// ---------------------------------------------------------------- terrain

/// Distance (m) jusqu'où le terrain est chargé autour du lieu : au-delà, il n'y a plus que le ciel.
pub fn terrain_reach(s: &DecorSettings) -> f32 {
    TERRAIN_FAR.max(s.radius + 1000.0)
}

/// Côté d'une cellule du terrain (m) : un quart de `.cnk3`, ou 2 × 2 chunks `.cnk1`.
const TERRAIN_CELL: f32 = 512.0;
/// Le terrain lointain (`.cnk3`, un sommet tous les 8 m) s'étend jusqu'à cette distance.
const TERRAIN_FAR: f32 = 2500.0;
/// Le terrain détaillé (`.cnk1`, un sommet tous les 2 m) s'arrête à cette distance même avec un
/// plus grand rayon : sur 6 km, il ferait des dizaines de millions de sommets. Au-delà, `.cnk3`.
const NEAR_TERRAIN_MAX: f32 = 1000.0;
/// Taille maximale des textures du terrain lointain.
const FAR_TEXTURE: u32 = 256;
/// Distance jusqu'où le terrain garde ses textures en pleine résolution (m).
const NEAR_FULL_TEXTURE: f32 = 400.0;

/// Côté d'un quart de `.cnk1` (m) : 2 × 2 tuiles de 64 m.
const QUAD: f32 = 128.0;

/// Largeur (m) sur laquelle le terrain fin rejoint le `.cnk1` d'un quart voisin.
const FINE_FADE: f32 = 32.0;

/// Quarts proches dessinés avec le maillage fin du jeu (`.cnk0`, un sommet par mètre), le seul
/// percé : ceux où une base s'enfonce sous terre (entrées, puits), et leurs voisins pour que le
/// sol ne change pas de relief au pied de ses murs. Rang (x, z) en quarts de 128 m.
///
/// Les autres gardent le `.cnk1`, six fois plus léger. Il est fermé partout et lisse le relief :
/// dans une tranchée ou contre une falaise il s'écarte du sol du jeu de plusieurs mètres.
#[derive(Clone, Default)]
pub struct FineQuads(HashSet<(i32, i32)>);

impl FineQuads {
    /// Cherche les trous dans les chunks proches (coins `a`, `b` en tuiles).
    fn find(game: &GameData, zone: &str, chunks: &[(i32, i32)]) -> Self {
        use forgelight::terrain::chunk_name;
        // (quart, percé) des quarts dont les quatre tuiles ont leur maillage
        let quads: std::collections::HashMap<(i32, i32), bool> = chunks
            .par_iter()
            .flat_map_iter(|&(a, b)| {
                // (un chunk absent ou illisible est signalé au chargement du terrain)
                let tiles = game.read(&chunk_name(zone, a, b, 0)).and_then(|d| forgelight::flora::parse_cnk0(&d)).unwrap_or_default();
                let mut quads: std::collections::HashMap<(i32, i32), (u32, bool)> = Default::default();
                // (une tuile sans aucun sol n'a pas de triangles)
                for t in tiles.iter().filter(|t| !t.triangles.is_empty() || !t.holes.is_empty()) {
                    let q = quads.entry((t.y.div_euclid(2), t.x.div_euclid(2))).or_default();
                    q.0 += 1;
                    q.1 |= !t.holes.is_empty();
                }
                quads.into_iter().filter(|q| q.1 .0 == 4).map(|(k, q)| (k, q.1))
            })
            .collect();
        let near_hole = |&(i, j): &(i32, i32)| (-1..=1).any(|di| (-1..=1).any(|dj| quads.get(&(i + di, j + dj)) == Some(&true)));
        FineQuads(quads.keys().copied().filter(near_hole).collect())
    }

    /// Part du relief de près (1) au point (x, z) du jeu : 0 hors des quarts fins et sur leur bord,
    /// où la hauteur de loin des sommets est exactement celle du `.cnk1` voisin.
    fn near_share(&self, x: f32, z: f32) -> f32 {
        let (i, j) = ((x / QUAD).floor() as i32, (z / QUAD).floor() as i32);
        if !self.0.contains(&(i, j)) {
            return 0.0;
        }
        let mut d = FINE_FADE;
        for (qi, qj) in (i - 1..=i + 1).flat_map(|qi| (j - 1..=j + 1).map(move |qj| (qi, qj))) {
            if !self.0.contains(&(qi, qj)) {
                let gap = |p: f32, q: i32| (q as f32 * QUAD - p).max(p - (q + 1) as f32 * QUAD).max(0.0);
                d = d.min(gap(x, qi).hypot(gap(z, qj)));
            }
        }
        let t = d / FINE_FADE;
        t * t * (3.0 - 2.0 * t)
    }

    /// Met les sommets des tuiles à la hauteur du sol dessiné par le studio : le relief de près
    /// dans les quarts fins, celui du `.cnk1` ailleurs. Le sol et ses plantes s'accordent ainsi.
    fn settle(&self, tiles: &mut [forgelight::flora::FloraTile]) {
        for t in tiles {
            t.blend_heights(|x, z| self.near_share(x, z));
        }
    }
}

/// Maillage fin du quart `q` du chunk (a, b), fait de ses quatre tuiles (déjà mises à hauteur par
/// [`FineQuads::settle`]).
fn fine_quad_mesh(tiles: &[forgelight::flora::FloraTile], a: i32, b: i32, q: usize) -> forgelight::terrain::QuadMesh {
    let (x0, z0) = forgelight::terrain::quad_origin(a, b, 1, q);
    let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for t in tiles {
        let (ox, oz) = (t.y as f32 * 64.0 - x0, t.x as f32 * 64.0 - z0);
        if !(0.0..QUAD).contains(&ox) || !(0.0..QUAD).contains(&oz) {
            continue;
        }
        let base = positions.len() as u32;
        for v in &t.vertices {
            let (x, z) = (ox + v[0], oz + v[1]);
            positions.push(Vec3::new(x0 + x, v[2], z0 + z));
            // (colonnes de la texture selon z, lignes selon x, comme `Chunk::quad_mesh`)
            uvs.push(glam::Vec2::new(z / QUAD, x / QUAD));
        }
        let count = t.vertices.len() as u32;
        indices.extend(t.triangles.iter().filter(|t| t.iter().all(|&i| i < count)).flatten().map(|i| base + i));
    }
    forgelight::terrain::QuadMesh::new(positions, uvs, indices)
}

pub struct TerrainQuad {
    pub name: String,
    /// rang (x, z) d'un quart proche, en quarts de 128 m
    pub cell: (i32, i32),
    pub model: Model,
    pub texture_name: String,
    pub texture: dds::Image,
    /// carte de normales (monde) du quart, si ses textures la contiennent
    pub normal: Option<(String, dds::Image)>,
    /// carte de mélange des écosystèmes du quart (voir [`quad_blend`])
    pub blend: Option<(String, dds::Image)>,
    /// terrain proche (`.cnk1`) : projette des ombres
    pub near: bool,
}

#[derive(Default)]
pub struct TerrainParts {
    pub quads: Vec<TerrainQuad>,
    /// textures de détail des écosystèmes (composées par [`eco_detail`])
    pub details: Vec<(String, dds::Image)>,
    /// hauteur du terrain au point choisi
    pub ground: Option<f32>,
    /// quarts proches dessinés avec le maillage fin
    pub fine: FineQuads,
    /// matières du sol du terrain proche
    pub soil: crate::relief::Soil,
}

/// Carte de normales d'un quart, rangée comme un `_N` (X dans A, Y dans G) mais en repère du
/// monde : X = x du monde (alpha de `ColorNX`), Y = z du monde (alpha de `SpecNY`). Convention
/// vérifiée contre les normales du maillage (flcli `normales`, cos moyen ≈ 0,97). Les deux canaux
/// libres portent le spéculaire (R) et le lissé (B), rouge et vert de `SpecNY` : le shader du
/// terrain lointain du jeu (`TerrainLodTile`) prend l'un tel quel et 1 − l'autre comme rugosité.
fn terrain_normals(color: &dds::Image, spec: &dds::Image) -> Option<dds::Image> {
    if (color.width, color.height) != (spec.width, spec.height) {
        return None;
    }
    let mips: Vec<Vec<u8>> = color
        .mips
        .iter()
        .zip(&spec.mips)
        .take_while(|(c, s)| c.len() == s.len())
        .map(|(c, s)| {
            c.chunks_exact(4).zip(s.chunks_exact(4)).flat_map(|(c, s)| [s[0], s[3], s[1], c[3]]).collect()
        })
        .collect();
    (!mips.is_empty()).then(|| dds::Image::rgba(color.width, color.height, mips))
}

/// Écosystème de roche (falaises, pentes) plutôt que de sol.
fn is_rock_eco(e: &forgelight::zone::Eco) -> bool {
    e.physics.to_ascii_lowercase().starts_with("rock") || e.name.to_ascii_lowercase().contains("rock")
}

/// Nom de la texture de détail composée d'un écosystème.
fn eco_texture_name(e: &forgelight::zone::Eco) -> String {
    format!("terrain/eco_{}_n.dds", e.color_nx.trim_end_matches(".dds").to_ascii_lowercase())
}

/// Détails d'un quart : l'écosystème de sol et celui de roche les plus présents sur ses tuiles
/// (les premiers de chaque liste comptent davantage), avec le côté d'une répétition (m).
fn quad_details(ecos: &[forgelight::zone::Eco], lists: &[Vec<u8>]) -> Vec<(String, f32)> {
    let pick = |rock: bool| {
        let mut score: std::collections::HashMap<u32, f32> = Default::default();
        for list in lists {
            for (k, &i) in list.iter().enumerate() {
                if ecos.iter().any(|e| e.index == i as u32 && is_rock_eco(e) == rock) {
                    *score.entry(i as u32).or_default() += 1.0 / (k as f32 + 1.0);
                }
            }
        }
        let best = score.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|s| s.0);
        best.and_then(|i| ecos.iter().find(|e| e.index == i)).or_else(|| ecos.iter().find(|e| is_rock_eco(e) == rock))
    };
    [pick(false), pick(true)]
        .into_iter()
        .flatten()
        .map(|e| (eco_texture_name(e), 64.0 / e.detail_repeat.max(1) as f32))
        .collect()
}

/// Texture de détail d'un écosystème, rangée comme un `_N` : R = luminosité relative (0,5 =
/// moyenne), G = normale Y (alpha de `_sbny`), A = normale X (alpha de `_cnx`). Seule la
/// luminosité du détail est reprise : la couleur reste celle du terrain.
fn eco_detail(game: &GameData, e: &forgelight::zone::Eco) -> Result<dds::Image> {
    let mut c = game.load_texture(&e.color_nx)?;
    let mut s = game.load_texture(&e.spec_blend_ny)?;
    limit_mips(&mut c, MAX_TEXTURE);
    limit_mips(&mut s, MAX_TEXTURE);
    anyhow::ensure!((c.width, c.height) == (s.width, s.height), "tailles différentes");
    let luma = |p: &[u8]| 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
    let mean = {
        let m = &c.mips[0];
        (m.chunks_exact(4).map(luma).sum::<f32>() / (m.len() / 4).max(1) as f32).max(1.0)
    };
    let mips = c
        .mips
        .iter()
        .zip(&s.mips)
        .take_while(|(a, b)| a.len() == b.len())
        .map(|(cm, sm)| {
            cm.chunks_exact(4)
                .zip(sm.chunks_exact(4))
                .flat_map(|(cp, sp)| [((luma(cp) / mean) * 127.5).clamp(0.0, 255.0) as u8, sp[3], 128, cp[3]])
                .collect()
        })
        .collect();
    Ok(dds::Image::rgba(c.width, c.height, mips))
}

/// Côté de l'image de la teinte du sol d'un quart, en points.
const TINT_SIDE: usize = 128;

/// Carte de mélange d'un quart (128 px, 1 m par pixel) assemblée à partir des tuiles de 64 m du
/// `.cnk0` de même nom, avec les écosystèmes de chaque tuile (numéros du `.zone`, −1 : aucun).
///
/// Chaque tuile du `.cnk0` range une image (DXT1 ou DXT5, 64 px) : ses canaux R, V, B, A sont la
/// présence des écosystèmes 1 à 4 de sa liste, peints l'un sur l'autre dans cet ordre par-dessus
/// l'écosystème 0, qui fait le fond. Vérifié avec la flore (`flcli melange`) : les plantes d'un
/// écosystème tombent là où son canal est fort (≈ 230 sur 255), les autres canaux restant bas.
/// Les lignes de l'image suivent le x du monde, les colonnes le z, comme la couleur du quart.
/// L'image rendue fait le double en hauteur : sa moitié basse est la teinte du sol (voir
/// [`quad_tint`]).
fn quad_blend(tiles: &[forgelight::flora::FloraTile], a: i32, b: i32, q: usize) -> Option<(dds::Image, Vec<i32>)> {
    const T: usize = 64;
    let (ci, cj) = ((q >> 1) as i32, (q & 1) as i32);
    let mut px = vec![0u8; 4 * T * T * 4];
    let mut ecos = vec![-1i32; 4 * 5];
    let mut found = false;
    for t in tiles {
        // rang dans le chunk : x de la tuile suit le z du monde (a), y le x (b)
        let (tz, tx) = (t.x - a, t.y - b);
        if !(0..4).contains(&tx) || !(0..4).contains(&tz) || tx / 2 != ci || tz / 2 != cj {
            continue;
        }
        let (row, col) = ((tx % 2) as usize, (tz % 2) as usize);
        let slot = row * 2 + col;
        for (k, e) in t.ecos.iter().take(5).enumerate() {
            ecos[slot * 5 + k] = e.eco as i32;
        }
        found |= !t.ecos.is_empty();
        let used = t.ecos.len().saturating_sub(1).min(4);
        let img = (!t.blend_dds.is_empty()).then(|| dds::decode(&t.blend_dds).and_then(|i| i.to_rgba())).and_then(|r| r.ok());
        let Some(img) = img.filter(|i| i.width > 0 && i.height > 0) else { continue };
        let (w, h) = (img.width as usize, img.height as usize);
        let src = &img.mips[0];
        for y in 0..T {
            for x in 0..T {
                let (sx, sy) = (x * w / T, y * h / T);
                let o = (sy * w + sx) * 4;
                let d = ((row * T + y) * 2 * T + col * T + x) * 4;
                for k in 0..4 {
                    // (canal sans écosystème : l'alpha d'une DXT1 vaut 255)
                    px[d + k] = if k < used { src[o + k] } else { 0 };
                }
            }
        }
    }
    px.extend(quad_tint(tiles, a, b, (ci, cj)));
    found.then(|| (dds::Image::rgba(2 * T as u32, 4 * T as u32, vec![px]), ecos))
}

/// Teinte du sol d'un quart (`TINT_SIDE` points de côté, RGBA) : la couleur des sommets du
/// maillage fin du `.cnk0`, sur laquelle le shader `Terrain5LayerLod` du jeu incruste le détail
/// des écosystèmes. Le premier et le dernier point tombent sur les bords du quart : deux quarts
/// voisins y lisent la même teinte. Alpha 0 : pas de sommet, teinte inconnue.
fn quad_tint(tiles: &[forgelight::flora::FloraTile], a: i32, b: i32, (ci, cj): (i32, i32)) -> Vec<u8> {
    const N: usize = TINT_SIDE;
    let step = 128.0 / (N - 1) as f32;
    let mut px = vec![0u8; N * N * 4];
    for t in tiles {
        let (tz, tx) = (t.x - a, t.y - b);
        if !(0..4).contains(&tx) || !(0..4).contains(&tz) || tx / 2 != ci || tz / 2 != cj {
            continue;
        }
        let (ox, oz) = ((tx % 2) as f32 * 64.0, (tz % 2) as f32 * 64.0);
        for tri in &t.triangles {
            let [Some(p), Some(q), Some(r)] = tri.map(|i| t.vertices.get(i as usize).map(|v| (v[0] + ox, v[1] + oz))) else { continue };
            let [cp, cq, cr] = tri.map(|i| t.colors.get(i as usize).copied().unwrap_or([128; 4]));
            let area = (q.0 - p.0) * (r.1 - p.1) - (r.0 - p.0) * (q.1 - p.1);
            if area.abs() < 1e-6 {
                continue;
            }
            let span = |lo: f32, hi: f32| ((lo / step).ceil().max(0.0) as usize, ((hi / step).floor().max(0.0) as usize).min(N - 1));
            let (y0, y1) = span(p.0.min(q.0).min(r.0) - 1e-3, p.0.max(q.0).max(r.0) + 1e-3);
            let (x0, x1) = span(p.1.min(q.1).min(r.1) - 1e-3, p.1.max(q.1).max(r.1) + 1e-3);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (wx, wz) = (y as f32 * step, x as f32 * step);
                    let u = ((wx - p.0) * (r.1 - p.1) - (r.0 - p.0) * (wz - p.1)) / area;
                    let v = ((q.0 - p.0) * (wz - p.1) - (wx - p.0) * (q.1 - p.1)) / area;
                    if u < -1e-3 || v < -1e-3 || u + v > 1.002 {
                        continue;
                    }
                    let d = (y * N + x) * 4;
                    // (octets B, V, R, A)
                    for k in 0..3 {
                        let c = 2 - k;
                        let value = cp[c] as f32 * (1.0 - u - v) + cq[c] as f32 * u + cr[c] as f32 * v;
                        px[d + k] = value.round().clamp(0.0, 255.0) as u8;
                    }
                    px[d + 3] = 255;
                }
            }
        }
    }
    px
}

/// Textures de détail des écosystèmes, en deux tableaux à couches de même taille (une couche
/// par texture), lus comme le shader `Terrain5LayerLod` du jeu lit `_cnx` et `_sbny` :
/// - couleur : RGB = couleur du `_cnx` telle quelle (valeurs sRGB ; 0,5 laisse la couleur du
///   terrain inchangée), A = hauteur de mélange (canal B de `_sbny`) ;
/// - relief : R = spéculaire, B = brillance (R et G de `_sbny`), normale X dans A, Y dans G
///   (comme un `_N`).
fn eco_layers(game: &GameData, ecos: &[&forgelight::zone::Eco]) -> Result<[dds::Image; 2]> {
    let loaded: Vec<Option<(dds::Image, dds::Image)>> = ecos
        .par_iter()
        .map(|e| {
            let r = (|| -> Result<_> {
                let mut c = game.load_texture(&e.color_nx)?.to_rgba()?;
                let mut s = game.load_texture(&e.spec_blend_ny)?.to_rgba()?;
                limit_mips(&mut c, MAX_TEXTURE);
                limit_mips(&mut s, MAX_TEXTURE);
                limit_mips(&mut s, c.width.max(c.height));
                limit_mips(&mut c, s.width.max(s.height));
                anyhow::ensure!((c.width, c.height) == (s.width, s.height) && c.width == c.height, "tailles différentes");
                Ok((c, s))
            })();
            r.map_err(|err| eprintln!("terrain : détail {} : {err:#}", e.name)).ok()
        })
        .collect();
    // taille commune : la plus petite
    let size = loaded.iter().flatten().map(|(c, _)| c.width).min().context(tr!("aucune texture de détail", "no detail texture"))?;
    let mut levels = usize::MAX;
    let mut layers: Vec<[Vec<Vec<u8>>; 2]> = Vec::new();
    for l in loaded {
        let (mut cm, mut nm): (Vec<Vec<u8>>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
        if let Some((mut c, mut s)) = l {
            limit_mips(&mut c, size);
            limit_mips(&mut s, size);
            for (cl, sl) in c.mips.iter().zip(&s.mips).take_while(|(a, b)| a.len() == b.len()) {
                cm.push(cl.chunks_exact(4).zip(sl.chunks_exact(4)).flat_map(|(cp, sp)| [cp[0], cp[1], cp[2], sp[2]]).collect());
                nm.push(cl.chunks_exact(4).zip(sl.chunks_exact(4)).flat_map(|(cp, sp)| [sp[0], sp[3], sp[1], cp[3]]).collect());
            }
        }
        if cm.is_empty() {
            // texture illisible : couche neutre (couleur du terrain, sol plat, spéculaire à
            // mi-chemin de ses bornes)
            let mut w = size as usize;
            loop {
                cm.push([128u8, 128, 128, 128].repeat(w * w));
                nm.push([128u8, 128, 128, 128].repeat(w * w));
                if w <= 1 {
                    break;
                }
                w /= 2;
            }
        }
        levels = levels.min(cm.len());
        layers.push([cm, nm]);
    }
    // (une seule couche serait lue comme une texture simple)
    if layers.len() == 1 {
        layers.push(layers[0].clone());
    }
    let count = layers.len() as u32;
    let build = |k: usize| {
        let mips = (0..levels).map(|lv| layers.iter().flat_map(|l| l[k][lv].iter().copied()).collect()).collect();
        let mut img = dds::Image::rgba(size, size, mips);
        img.layers = count;
        img
    };
    Ok([build(0), build(1)])
}

/// Ajoute une jupe verticale de `depth` mètres sous les arêtes de bord du maillage (celles qui
/// n'appartiennent qu'à un triangle) que `hangs` retient. Mêmes normales et UV que le bord :
/// invisible sous le sol, elle ne se voit qu'à travers une fissure, de la couleur du terrain.
fn add_skirt(mesh: &mut forgelight::terrain::QuadMesh, depth: f32, hangs: impl Fn(Vec3, Vec3) -> bool) {
    let mut edges: std::collections::HashMap<(u32, u32), u32> = Default::default();
    for t in mesh.indices.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut lowered: std::collections::HashMap<u32, u32> = Default::default();
    let mut border: Vec<(u32, u32)> = edges.into_iter().filter(|e| e.1 == 1).map(|e| e.0).collect();
    border.retain(|&(a, b)| hangs(mesh.positions[a as usize], mesh.positions[b as usize]));
    border.sort_unstable();
    for (a, b) in border {
        let mut low = |i: u32| {
            *lowered.entry(i).or_insert_with(|| {
                let k = i as usize;
                mesh.positions.push(mesh.positions[k] - Vec3::Y * depth);
                mesh.normals.push(mesh.normals[k]);
                mesh.uvs.push(mesh.uvs[k]);
                (mesh.positions.len() - 1) as u32
            })
        };
        let (la, lb) = (low(a), low(b));
        mesh.indices.extend_from_slice(&[a, b, lb, a, lb, la]);
    }
}

/// Les normales des sommets sont calculées quart par quart : sur un bord, chaque côté n'a vu que
/// ses propres triangles. On moyenne celles des sommets communs, sans quoi le décalage le long de
/// la normale des ombres diffère d'un quart à l'autre et assombrit une bande le long du bord.
fn stitch_normals(quads: &mut [TerrainQuad]) {
    // position exacte : pas de 2 m (ou plus) en x et z, hauteurs en 1/32 m
    let key = |p: [f32; 3]| ((p[0] * 4.0).round() as i64, (p[1] * 32.0).round() as i64, (p[2] * 4.0).round() as i64);
    let mut sum: std::collections::HashMap<(i64, i64, i64), (Vec3, u32)> = Default::default();
    for q in quads.iter() {
        for v in &q.model.meshes[0].vertices {
            let e = sum.entry(key(v.position)).or_insert((Vec3::ZERO, 0));
            e.0 += Vec3::from(v.normal);
            e.1 += 1;
        }
    }
    for q in quads.iter_mut() {
        for v in &mut q.model.meshes[0].vertices {
            if let Some((n, c)) = sum.get(&key(v.position)).filter(|s| s.1 > 1) {
                v.normal = n.normalize_or(Vec3::from(v.normal) / *c as f32).to_array();
            }
        }
    }
}

/// Côtés de chaque quart proche où le voisin n'a pas le même détail (autre écosystème, terrain
/// lointain sans détail, ou rien) : le shader y estompe le détail, qui passe sans marche d'un
/// quart à l'autre.
fn mark_detail_edges(quads: &mut [TerrainQuad]) {
    let details: std::collections::HashMap<(i32, i32), Vec<String>> = quads
        .iter()
        .filter(|q| q.near)
        .map(|q| {
            let m = &q.model.meshes[0];
            // (le mélange au pixel près passe tout seul d'un quart à l'autre)
            let d: Vec<String> =
                if m.terrain_blend.is_some() { vec!["#mélange".into()] } else { m.terrain_detail.iter().map(|d| d.0.clone()).collect() };
            (q.cell, d)
        })
        .collect();
    for q in quads.iter_mut().filter(|q| q.near) {
        let (i, j) = q.cell;
        let own = &details[&(i, j)];
        let mut mask = 0u8;
        for (bit, n) in [(1u8, (i - 1, j)), (2, (i + 1, j)), (4, (i, j - 1)), (8, (i, j + 1))] {
            if details.get(&n) != Some(own) {
                mask |= bit;
            }
        }
        q.model.meshes[0].terrain_edges = mask;
    }
}

/// Modèle rigide d'un quart de terrain, texturé par sa couleur.
fn terrain_model(name: &str, texture: &str, normal: Option<&str>, mesh: forgelight::terrain::QuadMesh) -> Model {
    let vertices: Vec<forgelight::Vertex> = mesh
        .positions
        .iter()
        .zip(&mesh.normals)
        .zip(&mesh.uvs)
        .map(|((p, n), uv)| forgelight::Vertex {
            position: p.to_array(),
            normal: n.to_array(),
            uv: uv.to_array(),
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
            tangent: [0.0; 4],
            uv1: uv.to_array(),
            uv2: uv.to_array(),
            color: [0.0; 4],
        })
        .collect();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &mesh.positions {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    Model {
        name: name.to_string(),
        meshes: vec![forgelight::Mesh {
            vertices,
            indices: mesh.indices,
            material_definition: "Terrain".into(),
            layout: "Terrain".into(),
            textures: vec![texture.to_string()],
            texture_slots: Vec::new(),
            diffuse: Some(texture.to_string()),
            normal_map: normal.map(String::from),
            specular: None,
            camo: None,
            decal: None,
            terrain_detail: Vec::new(),
            terrain_edges: 0,
            terrain_blend: None,
            terrain_ecos: Vec::new(),
            terrain_layers: None,
            color: None,
            detail_repeat: 1.0,
            water_tint: None,
            tread: 0.0,
            params: Vec::new(),
        }],
        skeleton: Default::default(),
        bounds_min: lo,
        bounds_max: hi,
        warnings: Vec::new(),
        equip_slot: None,
        covered_slots: Vec::new(),
        effects: Vec::new(),
        material: None,
    }
}

/// Mélange au pixel près : une couche de détail par texture d'écosystème employée, rangées dans
/// deux tableaux (voir [`eco_layers`]) ; les numéros d'écosystème des quarts deviennent des
/// numéros de couche. Sans tableaux, les quarts gardent leur détail simple.
fn blend_layers(game: &GameData, zone: &Zone, zone_name: &str, out: &mut TerrainParts) {
    let tex = |e: &forgelight::zone::Eco| e.color_nx.to_ascii_lowercase();
    let mut names: std::collections::BTreeMap<String, &forgelight::zone::Eco> = Default::default();
    for q in &out.quads {
        for e in &q.model.meshes[0].terrain_ecos {
            if let Some(eco) = zone.ecos.iter().find(|z| z.index as i32 == e.layer) {
                names.entry(tex(eco)).or_insert(eco);
            }
        }
    }
    let ecos: Vec<&forgelight::zone::Eco> = names.values().copied().collect();
    let arrays = if ecos.is_empty() { None } else { eco_layers(game, &ecos).map_err(|e| eprintln!("terrain : mélange : {e:#}")).ok() };
    let Some([color, relief]) = arrays else {
        for q in &mut out.quads {
            let m = &mut q.model.meshes[0];
            m.terrain_blend = None;
            m.terrain_ecos.clear();
            q.blend = None;
        }
        return;
    };
    let layer: std::collections::HashMap<&String, i32> = names.keys().enumerate().map(|(i, n)| (n, i as i32)).collect();
    for q in &mut out.quads {
        for e in &mut q.model.meshes[0].terrain_ecos {
            e.layer = zone.ecos.iter().find(|z| z.index as i32 == e.layer).and_then(|z| layer.get(&tex(z)).copied()).unwrap_or(-1);
        }
    }
    // nom propre à cette liste de couches (les matériaux s'y réfèrent par numéro)
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&names.keys().collect::<Vec<_>>(), &mut h);
    let id = format!("{:x}", std::hash::Hasher::finish(&h));
    let (cn, rn) = (format!("terrain/{zone_name}_eco_{id}_c_mel.dds"), format!("terrain/{zone_name}_eco_{id}_r_mel.dds"));
    for q in &mut out.quads {
        if q.model.meshes[0].terrain_blend.is_some() {
            q.model.meshes[0].terrain_layers = Some([cn.clone(), rn.clone()]);
        }
    }
    out.details.push((cn, color));
    out.details.push((rn, relief));
}

/// Charge le terrain autour du point : `.cnk1` dans le rayon (borné à [`NEAR_TERRAIN_MAX`]),
/// `.cnk3` au-delà jusqu'à [`terrain_reach`]. Le terrain est découpé en cellules de 512 m qui sont entièrement d'un
/// niveau ou de l'autre (pas de recouvrement).
pub fn load_terrain(game: &GameData, zone: &Zone, s: &DecorSettings) -> Result<TerrainParts> {
    use crate::relief::Soil;
    use forgelight::terrain::{chunk_name, chunk_tiles, Chunk};
    let h = &zone.header;
    let (x_start, z_start) = (h.start_x as f32 * h.tile_size, h.start_y as f32 * h.tile_size);
    let extent = zone.extent();
    let ncells = (extent / TERRAIN_CELL).ceil() as i32;
    let [cx, cz] = s.center;
    let far = terrain_reach(s);
    // distance du point à une cellule
    let dist = |i: i32, j: i32| {
        let (x0, z0) = (x_start + i as f32 * TERRAIN_CELL, z_start + j as f32 * TERRAIN_CELL);
        let dx = (x0 - cx).max(0.0).max(cx - (x0 + TERRAIN_CELL));
        let dz = (z0 - cz).max(0.0).max(cz - (z0 + TERRAIN_CELL));
        (dx * dx + dz * dz).sqrt()
    };
    // travaux : (niveau, a, b, quarts voulus)
    let mut jobs: std::collections::BTreeMap<(u32, i32, i32), Vec<usize>> = Default::default();
    for i in 0..ncells {
        for j in 0..ncells {
            let d = dist(i, j);
            if d > far {
                continue;
            }
            // coin minimal de la cellule, en tuiles
            let (bx, az) = (h.start_x + i * 8, h.start_y + j * 8);
            if d <= s.radius.min(NEAR_TERRAIN_MAX) {
                for (da, db) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
                    jobs.entry((1, az + da, bx + db)).or_default().extend(0..4);
                }
            } else {
                let step = chunk_tiles(3);
                let a = h.start_y + (az - h.start_y).div_euclid(step) * step;
                let b = h.start_x + (bx - h.start_x).div_euclid(step) * step;
                let ci = ((bx - b) / 8) as usize;
                let cj = ((az - a) / 8) as usize;
                jobs.entry((3, a, b)).or_default().push(ci * 2 + cj);
            }
        }
    }
    let zone_name = &s.zone;
    let near: Vec<(i32, i32)> = jobs.keys().filter(|k| k.0 == 1).map(|k| (k.1, k.2)).collect();
    let fine = FineQuads::find(game, zone_name, &near);
    // matière de chaque écosystème (celle que PhysX rend au jeu) : rang de son nom. Quelques-uns,
    // hérités d'une carte jamais sortie, n'en ont pas de vraie
    let mut soil_names: Vec<String> = Vec::new();
    let mut soil_of: std::collections::HashMap<u32, u8> = Default::default();
    for e in zone.ecos.iter().filter(|e| !e.physics.is_empty() && !e.physics.eq_ignore_ascii_case("defaultMaterial")) {
        let k = soil_names.iter().position(|n| n.eq_ignore_ascii_case(&e.physics)).unwrap_or_else(|| {
            soil_names.push(e.physics.clone());
            soil_names.len() - 1
        });
        soil_of.insert(e.index, k as u8);
    }
    let results: Vec<(TerrainParts, Option<f32>)> = jobs
        .par_iter()
        .map(|(&(lod, a, b), quads)| {
            let name = chunk_name(zone_name, a, b, lod);
            let chunk = match game.read(&name).and_then(|d| Chunk::parse(&d)) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("terrain {name} : {e:#}");
                    return (TerrainParts::default(), None);
                }
            };
            // carte de mélange des écosystèmes et maillage fin (tuiles du `.cnk0` de même nom), de
            // près seulement
            let mut tiles = if lod == 1 {
                match game.read(&chunk_name(zone_name, a, b, 0)).and_then(|d| forgelight::flora::parse_cnk0(&d)) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("terrain {zone_name}_{a}_{b}.cnk0 : {e:#}");
                        Vec::new()
                    }
                }
            } else {
                Vec::new()
            };
            fine.settle(&mut tiles);
            let mut parts = TerrainParts::default();
            for t in &tiles {
                // (`x` de la tuile suit le z du monde, `y` le x)
                let cells = t.cells.iter().map(|&c| t.eco_of(c).and_then(|e| soil_of.get(&e).copied()).unwrap_or(Soil::NONE));
                parts.soil.tiles.insert((t.y, t.x), cells.collect());
            }
            let mut ground = None;
            for &q in quads.iter().filter(|&&q| q < chunk.quads.len()) {
                let quad = &chunk.quads[q];
                if quad.indices.is_empty() {
                    continue;
                }
                let (qx, qz) = forgelight::terrain::quad_origin(a, b, lod, q);
                let cell = ((qx / QUAD).round() as i32, (qz / QUAD).round() as i32);
                // jupe sous les bords : bouche les fissures entre le terrain proche (un sommet
                // tous les 2 m) et le lointain (8 m), dont les bords ne tombent pas l'un sur l'autre
                let mesh = if lod == 1 && fine.0.contains(&cell) {
                    let mut mesh = fine_quad_mesh(&tiles, a, b, q);
                    if mesh.indices.is_empty() {
                        continue;
                    }
                    ground = ground.or_else(|| mesh.height_at(cx, cz));
                    // (pas autour des trous, qu'elle reboucherait, ni entre deux quarts fins, dont les
                    // bords coïncident et qu'un même trou peut traverser)
                    let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(i, j)| !fine.0.contains(&(cell.0 + i, cell.1 + j)));
                    add_skirt(&mut mesh, 12.0, |p, q| {
                        let on = |u: f32, v: f32, side: f32| (u - side).abs() < 1e-3 && (v - side).abs() < 1e-3;
                        (sides[0] && on(p.x, q.x, qx)) || (sides[1] && on(p.x, q.x, qx + QUAD)) || (sides[2] && on(p.z, q.z, qz)) || (sides[3] && on(p.z, q.z, qz + QUAD))
                    });
                    mesh
                } else {
                    let mut mesh = chunk.quad_mesh(a, b, q);
                    add_skirt(&mut mesh, if lod == 1 { 12.0 } else { 40.0 }, |_, _| true);
                    mesh
                };
                let base = format!("terrain/{zone_name}_{a}_{b}_lod{lod}_q{q}");
                let tex_name = format!("{base}_c.dds");
                let mut tex = match dds::decode(&quad.color_dds) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("terrain {name} : texture : {e:#}");
                        continue;
                    }
                };
                // pleine résolution (512 px pour 128 m) près du point seulement : la mémoire reste
                // raisonnable avec un grand rayon
                let qs = 64.0 * forgelight::terrain::vertex_spacing(lod);
                let (dx, dz) = ((qx - cx).max(0.0).max(cx - qx - qs), (qz - cz).max(0.0).max(cz - qz - qs));
                let near_full = lod == 1 && (dx * dx + dz * dz).sqrt() < NEAR_FULL_TEXTURE;
                let max = if near_full { MAX_TEXTURE } else { FAR_TEXTURE };
                limit_mips(&mut tex, max);
                // relief fin des textures (un texel tous les 25 cm de près), plus détaillé que le
                // maillage (un sommet tous les 2 m, 8 m au loin)
                let normal = dds::decode(&quad.spec_dds).ok().and_then(|mut s| {
                    limit_mips(&mut s, max);
                    terrain_normals(&tex, &s).map(|n| (format!("{base}_n.dds"), n))
                });
                let mut model = terrain_model(&base, &tex_name, normal.as_ref().map(|n| n.0.as_str()), mesh);
                // détail des écosystèmes : seulement de près (au loin il n'est plus visible)
                let mut blend = None;
                if lod == 1 {
                    model.meshes[0].terrain_detail = quad_details(&zone.ecos, &quad.ecos);
                    // mélange au pixel près : écosystèmes en numéros du `.zone` (couches plus tard)
                    if let Some((img, ecos)) = quad_blend(&tiles, a, b, q) {
                        let mesh = &mut model.meshes[0];
                        let name = format!("{base}_mel.dds");
                        mesh.terrain_blend = Some(name.clone());
                        mesh.terrain_ecos = ecos
                            .iter()
                            .map(|&e| {
                                let z = zone.ecos.iter().find(|z| z.index as i32 == e);
                                forgelight::TerrainEco {
                                    layer: e,
                                    size: 64.0 / z.map_or(1, |z| z.detail_repeat.max(1)) as f32,
                                    blend_strength: z.map_or(1.0, |z| z.blend_strength),
                                    spec: z.map_or([0.0, 1.0, 0.0, 1.0], |z| z.spec_min_max),
                                }
                            })
                            .collect();
                        blend = Some((name, img));
                    }
                }
                parts.quads.push(TerrainQuad { name: base, cell, model, texture_name: tex_name, texture: tex, normal, blend, near: lod == 1 });
            }
            let ground = ground.or_else(|| if lod == 1 { chunk.height_at(a, b, cx, cz) } else { None });
            (parts, ground)
        })
        .collect();
    let mut out = TerrainParts { fine, soil: Soil { names: soil_names, ..Default::default() }, ..Default::default() };
    for (p, g) in results {
        out.quads.extend(p.quads);
        out.soil.tiles.extend(p.soil.tiles);
        out.ground = out.ground.or(g);
    }
    blend_layers(game, zone, &s.zone, &mut out);
    mark_detail_edges(&mut out.quads);
    stitch_normals(&mut out.quads);
    // textures de détail des écosystèmes utilisés
    let used: BTreeSet<&String> = out.quads.iter().flat_map(|q| q.model.meshes[0].terrain_detail.iter().map(|d| &d.0)).collect();
    // (après les tableaux du mélange, déjà rangés là)
    let details: Vec<(String, dds::Image)> = zone
        .ecos
        .par_iter()
        .filter(|e| used.contains(&eco_texture_name(e)))
        .map(|e| (eco_texture_name(e), e))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_par_iter()
        .filter_map(|(name, e)| match eco_detail(game, e) {
            Ok(img) => Some((name, img)),
            Err(err) => {
                eprintln!("terrain : détail {} : {err:#}", e.name);
                None
            }
        })
        .collect();
    out.details.extend(details);
    Ok(out)
}

/// Relief du terrain chargé : le proche (un sommet tous les 2 m), puis le lointain (8 m). x et z
/// passent dans le repère du studio, la hauteur reste celle du jeu (voir [`crate::relief`]).
fn terrain_relief(quads: &[TerrainQuad], origin: Vec3, solids: SolidMesh) -> Option<crate::relief::Relief> {
    let meshes = |near: bool| -> Vec<crate::relief::ReliefMesh> {
        quads
            .iter()
            .filter(|q| q.near == near)
            .flat_map(|q| &q.model.meshes)
            .map(|m| {
                let v = m.vertices.iter().map(|v| Vec3::new(v.position[0] - origin.x, v.position[1], v.position[2] - origin.z)).collect();
                (v, m.indices.clone())
            })
            .collect()
    };
    use forgelight::terrain::vertex_spacing;
    crate::relief::Relief::new(vec![(vertex_spacing(1), meshes(true)), (vertex_spacing(3), meshes(false))], solids)
}

/// Triangles des objets posés où un personnage peut se tenir (bâtiments, escaliers, rochers,
/// caisses ; pas la végétation), en x, z du studio et hauteur du monde (voir [`crate::relief`]),
/// et la matière de chaque objet.
fn solid_triangles(models: &[(String, Arc<Model>)], instances: &[DecorInstance], origin: Vec3) -> SolidMesh {
    let by_name: std::collections::HashMap<&str, (u16, &Model)> = models.iter().enumerate().map(|(k, (n, m))| (n.as_str(), (k as u16, m.as_ref()))).collect();
    let objects = models
        .iter()
        .map(|(n, m)| crate::relief::Object { asset: n.strip_suffix(AURAXIMAS).unwrap_or(n).to_string(), material: m.material.clone() })
        .collect();
    // la matrice d'une instance mène au studio (sol du décor à y = 0) : on remet l'altitude
    let lift = Vec3::new(0.0, origin.y, 0.0);
    let (tris, owner) = instances
        .par_iter()
        .filter(|i| !is_flora(&i.asset) && !i.asset.starts_with("terrain/"))
        .filter_map(|i| Some((i, by_name.get(i.asset.as_str())?)))
        .flat_map_iter(|(i, &(k, model))| {
            let mut out = Vec::new();
            for mesh in &model.meshes {
                let pos: Vec<Vec3> = mesh.vertices.iter().map(|v| i.matrix.transform_point3(Vec3::from(v.position)) + lift).collect();
                let tris = mesh.indices.chunks_exact(3).filter_map(|t| Some([*pos.get(t[0] as usize)?, *pos.get(t[1] as usize)?, *pos.get(t[2] as usize)?]));
                out.extend(tris.map(|t| (t, k)));
            }
            out
        })
        .unzip();
    SolidMesh { tris, owner, objects }
}

/// Envoie le décor chargé au renderer (textures, modèles, instances).
pub fn upload(renderer: &mut crate::render::Renderer, data: &DecorData) {
    renderer.forget_prefix("terrain/");
    renderer.decor_terrain = data.has_terrain;
    for (t, img) in &data.textures {
        renderer.upload_texture(t, img);
    }
    for (a, m) in &data.models {
        if !renderer.has_model(a) {
            renderer.upload_model(a, m);
        }
    }
    renderer.set_decor(&data.instances, data.settings.ground.unwrap_or(0.0));
    renderer.add_decor_beacons(&data.beacons);
    renderer.set_decor_sway(Some(data.sway));
    renderer.set_noise(data.noise.as_deref());
    renderer.set_decor_lights(&data.lights, &data.stick_lights);
    renderer.set_effects(&data.effects);
    renderer.decor_visible = data.settings.visible;
    renderer.set_sky(data.sky.as_ref());
    renderer.set_fog_settings(&data.settings);
}

/// Lit `ZONE:X,Z[,RAYON]` (option `--decor` du mode capture).
pub fn parse_arg(s: &str) -> Result<DecorSettings> {
    let (zone, rest) = s.split_once(':').context("--decor ZONE:X,Z[,RAYON]")?;
    let v: Vec<f32> = rest.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>()?;
    anyhow::ensure!(v.len() == 2 || v.len() == 3, "--decor ZONE:X,Z[,RAYON]");
    let name = ZONES
        .iter()
        .map(|z| z.0)
        .find(|z| z.eq_ignore_ascii_case(zone))
        .with_context(|| trf!("carte « {zone} » inconnue", "unknown map “{zone}”"))?;
    Ok(DecorSettings { zone: name.into(), center: [v[0], v[1]], radius: v.get(2).copied().unwrap_or(250.0), ..Default::default() })
}

/// Vue d'ensemble d'une carte pour le choix du point, avec les objets (hors végétation)
/// marqués en clair pour repérer les bases.
pub struct OverviewImage {
    pub overview: forgelight::zone::Overview,
    /// RGBA8 avec les objets marqués
    pub rgba: Vec<u8>,
}

pub fn build_overview(game: &GameData, zone_name: &str, old_map: bool) -> Result<OverviewImage> {
    let (game, zone) = read_zone(game, zone_name, old_map)?;
    let overview = zone
        .overview(zone_name, |t| game.load_texture(t).ok())
        .with_context(|| format!("pas de vue d'ensemble pour {zone_name}"))?;
    let mut rgba = overview.rgba.clone();
    let s = overview.size as i32;
    for o in zone.objects.iter().filter(|o| !is_flora(&o.actor) && !is_hidden_in_game(&o.actor)) {
        let rock = o.actor.to_ascii_lowercase().contains("rock");
        if rock {
            continue;
        }
        for i in &o.instances {
            let [u, v] = overview.to_uv(i.position.x, i.position.z);
            let (px, py) = ((u * s as f32) as i32, (v * s as f32) as i32);
            if px >= 0 && py >= 0 && px < s && py < s {
                let k = ((py * s + px) * 4) as usize;
                // éclaircit vers l'orangé
                for (c, t) in rgba[k..k + 3].iter_mut().zip([255u8, 190, 90]) {
                    *c = ((*c as u32 + t as u32 * 3) / 4) as u8;
                }
            }
        }
    }
    Ok(OverviewImage { overview, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les pièces du Biolab (celles qui ont une décoration en font partie), pas ce qui l'entoure.
    #[test]
    fn biolab_parts() {
        for part in [
            forgelight::auraximas::DOME,
            "Common_Structures_FacilityBioLab_Platform.adr",
            "Common_Structures_BioLabVehicleBay.adr",
            "Common_Props_Biolab_GroundMound.adr",
            "Indar_Props_Rocks_BioLabFormation01.adr",
        ] {
            assert!(is_biolab_part(part), "{part}");
        }
        assert!(!is_biolab_part("Amerish_Props_Rock_Chunky08.adr"));
        assert!(!is_biolab_part("Indar_Props_MiningPlatform.adr"));
    }

    /// Deux tuiles voisines, deux teintes : chacune colore son côté, les bords compris ; hors des
    /// tuiles connues, l'alpha reste à 0.
    #[test]
    fn ground_tint_reaches_the_edges() {
        let tile = |x, y, bgra| forgelight::flora::FloraTile {
            x,
            y,
            ecos: Vec::new(),
            vertices: vec![[0.0, 0.0, 5.0], [64.0, 0.0, 5.0], [0.0, 64.0, 5.0], [64.0, 64.0, 5.0]],
            far_heights: vec![5.0; 4],
            holes: Vec::new(),
            cells: Vec::new(),
            colors: vec![bgra; 4],
            triangles: vec![[0, 1, 2], [1, 3, 2]],
            blend_dds: Vec::new(),
            palette: Vec::new(),
        };
        // `x` de la tuile suit le z du monde (colonnes), `y` le x (lignes)
        let px = quad_tint(&[tile(-12, -20, [10, 20, 30, 255]), tile(-11, -20, [40, 50, 60, 255])], -12, -20, (0, 0));
        let at = |row: usize, col: usize| &px[(row * TINT_SIDE + col) * 4..][..4];
        assert_eq!(at(0, 0), [30, 20, 10, 255]);
        assert_eq!(at(0, TINT_SIDE - 1), [60, 50, 40, 255]);
        assert_eq!(at(TINT_SIDE - 1, 0)[3], 0);
    }

    /// Le terrain fin rejoint celui des voisins sur ses bords et garde son relief ailleurs, même
    /// contre un autre quart fin.
    #[test]
    fn fine_terrain_meets_its_neighbors() {
        let fine = FineQuads([(0, 0), (1, 0)].into());
        for (x, z) in [(-5.0, 64.0), (0.0, 64.0), (64.0, 0.0), (64.0, 128.0), (128.0, 128.0), (256.0, 10.0), (300.0, 64.0)] {
            assert_eq!(fine.near_share(x, z), 0.0, "({x}, {z})");
        }
        for (x, z) in [(64.0, 64.0), (128.0, 64.0), (127.0, 40.0), (200.0, 90.0)] {
            assert_eq!(fine.near_share(x, z), 1.0, "({x}, {z})");
        }
        assert_eq!(fine.near_share(16.0, 64.0), 0.5);
        assert_eq!(FineQuads::default().near_share(64.0, 64.0), 0.0);
    }

    /// Base enterrée d'Amerish : ses entrées et ses puits sont ouverts, aucune jupe ne les barre, et
    /// le terrain fin rejoint partout le `.cnk1` (dossier du jeu pris dans la configuration du
    /// studio). `cargo test --release -- --ignored buried_base --nocapture`
    #[test]
    #[ignore]
    fn buried_base_is_open() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let zone = Zone::parse(&game.read("Amerish.zone").unwrap()).unwrap();
        let s = DecorSettings { zone: "Amerish".into(), center: [1628.0, -507.0], ..DecorSettings::default() };
        let t = std::time::Instant::now();
        let parts = load_terrain(&game, &zone, &s).unwrap();
        let near: Vec<&TerrainQuad> = parts.quads.iter().filter(|q| q.near).collect();
        let vertices = |fine: bool| near.iter().filter(|q| parts.fine.0.contains(&q.cell) == fine).map(|q| q.model.meshes[0].vertices.len()).sum::<usize>();
        println!("terrain {:?} ; {} quarts fins ({} sommets) sur {} proches ({} sommets)", t.elapsed(), parts.fine.0.len(), vertices(true), near.len(), vertices(false));

        let relief = terrain_relief(&parts.quads, Vec3::ZERO, SolidMesh::default()).unwrap();
        // entrée des véhicules, deux portes, trois paires de puits
        for (x, z) in [(1656.5, -563.5), (1599.5, -538.5), (1698.5, -519.5), (1613.0, -526.0), (1616.0, -530.0), (1680.0, -522.0), (1642.5, -473.0)] {
            assert_eq!(relief.height(x, z), None, "({x}, {z}) est bouché");
        }
        for (x, z) in [(1640.0, -510.0), (1613.0, -520.0), (1657.0, -580.0)] {
            assert!(relief.height(x, z).is_some(), "({x}, {z}) est vide");
        }

        // hauteurs du `.cnk1` par sommet, et jupes : arêtes verticales de 12 m
        let key = |p: [f32; 3]| (p[0].round() as i32, p[2].round() as i32);
        let on_edge = |c: (i32, i32), p: (i32, i32), side: (i32, i32)| match side {
            (0, j) => p.1 == (c.1 + j.max(0)) * 128,
            (i, _) => p.0 == (c.0 + i.max(0)) * 128,
        };
        let top = |q: &TerrainQuad| {
            let mut m: std::collections::HashMap<(i32, i32), f32> = Default::default();
            for v in &q.model.meshes[0].vertices {
                let h = m.entry(key(v.position)).or_insert(v.position[1]);
                *h = h.max(v.position[1]);
            }
            m
        };
        let (mut shared, mut worst, mut hanging) = (0, 0.0f32, 0);
        for q in near.iter().filter(|q| parts.fine.0.contains(&q.cell)) {
            let own = top(q);
            let coarse: Vec<(i32, i32)> = [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().filter(|s| !parts.fine.0.contains(&(q.cell.0 + s.0, q.cell.1 + s.1))).collect();
            for &side in &coarse {
                let Some(n) = near.iter().find(|n| n.cell == (q.cell.0 + side.0, q.cell.1 + side.1)) else { continue };
                for (p, h) in top(n).iter().filter(|(p, _)| on_edge(q.cell, **p, side)) {
                    worst = worst.max((own[p] - h).abs());
                    shared += 1;
                }
            }
            let m = &q.model.meshes[0];
            for t in m.indices.chunks_exact(3) {
                let p = [0, 1, 2].map(|k| m.vertices[t[k] as usize].position);
                let k = p.map(key);
                let area = (k[1].0 - k[0].0) * (k[2].1 - k[0].1) - (k[2].0 - k[0].0) * (k[1].1 - k[0].1);
                if area == 0 && !coarse.iter().any(|&s| k.iter().all(|&p| on_edge(q.cell, p, s))) {
                    hanging += 1;
                }
            }
        }
        println!("{shared} sommets communs avec le .cnk1, écart max {worst:.4} m ; {hanging} triangles de jupe mal placés");
        assert!(shared > 500 && worst < 1e-3 && hanging == 0);
    }

    /// Une grande plaque compte dès que son bord touche le cercle, même si son centre est loin ;
    /// une petite, au même endroit, non.
    #[test]
    fn wide_sheets_reach_the_circle() {
        let m = Mat4::from_translation(Vec3::new(-140.0, -6.0, -35.0));
        let reach = |half: f32| reaches(&m, Vec3::new(-half, 0.0, -half), Vec3::new(half, 0.0, half), [2387.0, 645.0], 1000.0);
        assert!(reach(4000.0));
        assert!(reach(1600.0));
        assert!(!reach(1400.0));
        // coin du cercle : à portée sur chaque axe, mais pas en diagonale
        let one = Mat4::IDENTITY;
        assert!(!reaches(&one, Vec3::splat(-1.0), Vec3::splat(1.0), [10.0, 10.0], 12.0));
        assert!(reaches(&one, Vec3::splat(-1.0), Vec3::splat(1.0), [10.0, 10.0], 13.0));
    }

    /// Relief d'un vrai décor comparé à la hauteur exacte du terrain du jeu (dossier du jeu
    /// pris dans la configuration du studio). `cargo test -- --ignored relief_real`
    #[test]
    #[ignore]
    fn relief_real_terrain() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let zone = Zone::parse(&game.read("Indar.zone").unwrap()).unwrap();
        let s = DecorSettings { zone: "Indar".into(), center: [-300.0, 250.0], radius: 500.0, ground: None, ..DecorSettings::default() };
        let t0 = std::time::Instant::now();
        let parts = load_terrain(&game, &zone, &s).unwrap();
        let t1 = std::time::Instant::now();
        let ground = parts.ground.unwrap();
        let origin = Vec3::new(s.center[0], ground, s.center[1]);
        let relief = terrain_relief(&parts.quads, origin, SolidMesh::default()).unwrap();
        println!("terrain {:?}, relief {:?}", t1 - t0, t1.elapsed());
        use forgelight::terrain::{chunk_name, Chunk};
        let (mut worst, mut n, mut slopes) = (0.0f32, 0, Vec::new());
        for i in 0..400 {
            let (x, z) = (s.center[0] - 200.0 + (i % 20) as f32 * 20.3, s.center[1] - 200.0 + (i / 20) as f32 * 20.7);
            // (les quarts percés et leurs voisins suivent le .cnk0 : voir `buried_base_is_open`)
            if parts.fine.0.contains(&((x / QUAD).floor() as i32, (z / QUAD).floor() as i32)) {
                continue;
            }
            // chunk .cnk1 qui contient le point : 4 × 4 tuiles, a suit z et b suit x
            let h = &zone.header;
            let tile = |v: f32, start: i32| start + ((v / h.tile_size).floor() as i32 - start).div_euclid(4) * 4;
            let (a, b) = (tile(z, h.start_y), tile(x, h.start_x));
            let exact = game.read(&chunk_name("Indar", a, b, 1)).and_then(|d| Chunk::parse(&d)).ok().and_then(|c| c.height_at(a, b, x, z));
            let Some(exact) = exact else { continue };
            let got = relief.height(x - origin.x, z - origin.z).unwrap();
            worst = worst.max((got - exact).abs());
            n += 1;
            slopes.push(relief.slope_deg(x - origin.x, z - origin.z).unwrap());
        }
        slopes.sort_by(f32::total_cmp);
        println!("{n} points, écart max {worst:.3} m ; pentes médiane {:.1}°, 90e centile {:.1}°, max {:.1}°", slopes[slopes.len() / 2], slopes[slopes.len() * 9 / 10], slopes[slopes.len() - 1]);
        assert!(n > 100 && worst < 0.01);
    }

    /// Marches sur le sol de vraies bases (terrain et bâtiments, comme dans le studio) : depuis un
    /// point, 20 m dans 8 directions ; hauteurs rencontrées (marches, sols) et ce qui arrête.
    /// `cargo test --release -- --ignored real_buildings --nocapture`
    #[test]
    #[ignore]
    fn real_buildings() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        // devant l'escalier métallique d'Amerish ; dans la grande salle à escalier d'Indar
        for (zone, center, start) in [("Amerish", [1112.0, 648.0], Vec3::new(7.1, -4.03, -7.0)), ("Indar", [1460.0, -1179.0], Vec3::new(0.0, 0.13, 0.0))] {
            let s = DecorSettings { zone: zone.into(), center, radius: 250.0, flora: false, ..DecorSettings::default() };
            let (p, t) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let d = load(&game, &s, &HashSet::new(), &p, &t).unwrap();
            let relief = d.relief.clone().unwrap();

            let f = crate::relief::Footing { relief, ground: d.settings.ground.unwrap(), max_slope: 35.0 };
            println!("{zone} : {} triangles d'objets, sol à {:.2}", f.relief.solid_triangles(), f.ground);
            let mut walls = 0;
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec3::new(a.sin(), 0.0, a.cos());
                let mut p = f.place(start).unwrap();
                let mut log = format!("{:>4}° : {:.2}", k * 45, p.y);
                for _ in 0..400 {
                    match f.walk(p, p + dir * 0.05) {
                        Ok(q) => {
                            if (q.y - p.y).abs() > 0.08 {
                                log += &format!(" → {:.2}", q.y);
                            }
                            p = q;
                        }
                        Err(crate::relief::Stop::Wall) => {
                            log += " ▮ mur";
                            walls += 1;
                            break;
                        }
                        Err(crate::relief::Stop::Steep(a)) => {
                            log += &format!(" ✕ pente {a:.0}°");
                            break;
                        }
                    }
                }
                println!("{log}  (à {:.1} m)", glam::Vec2::new(p.x - start.x, p.z - start.z).length());
            }
            assert!(f.relief.solid_triangles() > 100_000 && walls > 0);
        }
    }

    /// Le déplacement A → B du soldat « (5) » du projet `carre_noir_bug` (escalier d'Indar) :
    /// la racine sur les marches à chaque image, tournée vers B.
    /// `cargo test --release -- --ignored user_stairs --nocapture`
    #[test]
    #[ignore]
    fn user_stairs() {
        use crate::anim::{Interp, Key, Track};
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let s = DecorSettings { zone: "Indar".into(), center: [0.0, 0.0], radius: 250.0, ground: Some(327.25), flora: false, ..DecorSettings::default() };
        let (p, t) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let d = load(&game, &s, &HashSet::new(), &p, &t).unwrap();
        let g = crate::relief::Footing { relief: d.relief.clone().unwrap(), ground: 327.25, max_slope: 35.0 };
        let k = |f: i32, t: [f32; 3]| Key { frame: f, t, r: [0.0, 0.51171714, 0.0, 0.859154], s: [1.0; 3], interp: Interp::Smooth };
        let mut track = Track { keys: vec![k(0, [-98.51459, 23.908325, -55.656445]), k(121, [-98.53233, 23.908264, -55.214813]), k(284, [-113.26534, 27.977356, -56.328938])] };
        for key in &track.keys {
            println!("clé {} : sol {:?} (clé à {:.3})", key.frame, g.ground_y(key.t[0], key.t[2], key.t[1]), key.t[1]);
        }
        crate::scene::face_travel(&mut track, 284, 10);
        for key in &track.keys {
            let f = glam::Quat::from_array(key.r) * Vec3::Z;
            println!("clé {} : orientation {:.1}°", key.frame, f.x.atan2(f.z).to_degrees());
        }
        let mut worst = 0.0f32;
        for f in 121..=284 {
            let p = track.sample(f as f32).unwrap().translation;
            let y = crate::scene::ground_between_keys(&track, &g, f as f32, &mut Default::default()).unwrap_or(p.y);
            // le sol juste sous la racine posée (doit être elle-même)
            let under = g.ground_y(p.x, p.z, y).unwrap();
            worst = worst.max((under - y).abs());
            // l'ancienne version : le sol sous la ligne droite d'une clé à l'autre
            let old = g.ground_y(p.x, p.z, p.y).unwrap_or(p.y);
            if f % 12 == 1 || (old - y).abs() > 0.3 {
                println!("image {f} : x {:.2} z {:.2}  ligne droite {:.2}  ancienne {:.2}  sur le sol {:.2}", p.x, p.z, p.y, old, y);
            }
            // jamais sous la ligne droite de plus d'une marche : il ne passe pas sous l'escalier
            assert!(y > p.y - 0.8, "image {f} : {y:.2} sous l'escalier");
        }
        println!("écart max racine / sol sous elle : {worst:.3} m");
        assert!(worst < 0.01);
    }

    /// Marche automatique du soldat « (5) » de `carre_noir_bug` sur l'escalier d'Indar, avec le
    /// vrai squelette et le vrai cycle du jeu : il regarde où il va, le pied posé ne glisse pas.
    /// `cargo test --release -- --ignored user_walk --nocapture`
    #[test]
    #[ignore]
    fn user_walk() {
        use crate::anim::{Interp, Key};
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let s = DecorSettings { zone: "Indar".into(), center: [0.0, 0.0], radius: 250.0, ground: Some(327.25), flora: false, ..DecorSettings::default() };
        let (p, t) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let d = load(&game, &s, &HashSet::new(), &p, &t).unwrap();
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let gaits = std::sync::Arc::new(crate::walk::Gaits::load(&net, "Rifle").unwrap());
        println!("marche {} ({:.2} m/cycle), course {:?}", gaits.walk.clip.name, gaits.walk.stride, gaits.run.as_ref().map(|r| (&r.clip.name, r.stride)));
        let model = std::sync::Arc::new(game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap());
        let mut scene = crate::scene::Scene::default();
        let id = scene.add("Armor_TR_Male_HeavyAssault_Base.adr", model);
        scene.ground = Some(crate::relief::Footing { relief: d.relief.clone().unwrap(), ground: 327.25, max_slope: 35.0 });
        scene.walking = Some(crate::walk::Walking { gaits, fps: 30.0 });
        let k = |f: i32, t: [f32; 3]| Key { frame: f, t, r: [0.0, 0.51171714, 0.0, 0.859154], s: [1.0; 3], interp: Interp::Smooth };
        scene.actor_mut(id).unwrap().anim.root.keys = vec![k(0, [-98.51459, 23.908325, -55.656445]), k(121, [-98.53233, 23.908264, -55.214813]), k(284, [-113.26534, 27.977356, -56.328938])];
        let rig = crate::dance::Rig::find(&scene.actor(id).unwrap().model.skeleton).unwrap();
        let mut prev: Option<[Vec3; 2]> = None;
        let (mut slide, mut planted, mut worst_dir) = (0.0f32, 0usize, 0.0f32);
        for f in 121..=284 {
            scene.evaluate(f as f32);
            let a = scene.actor(id).unwrap();
            let feet = [a.world[rig.ankle[0]].w_axis.truncate(), a.world[rig.ankle[1]].w_axis.truncate()];
            let root = a.root_world.w_axis.truncate();
            let fwd = a.root_world.z_axis.truncate();
            // direction : vers B (le trajet va vers -x)
            if f > 140 && f < 270 {
                let dir = (Vec3::new(-113.26534, 0.0, -56.328938) - Vec3::new(root.x, 0.0, root.z)).normalize();
                worst_dir = worst_dir.max(Vec3::new(fwd.x, 0.0, fwd.z).normalize().angle_between(dir).to_degrees());
            }
            if let Some(pf) = prev {
                // pied posé = celui qui bouge le moins ; il ne doit pas avancer
                let mv = |s: usize| Vec3::new(feet[s].x - pf[s].x, 0.0, feet[s].z - pf[s].z).length();
                let m = mv(0).min(mv(1));
                slide += m;
                planted += 1;
                if f % 10 == 0 {
                    println!("image {f} : racine x {:.2} y {:.2}  pieds y {:.2} {:.2}  pied posé glisse {:.3} m/image", root.x, root.y, feet[0].y, feet[1].y, m);
                }
            }
            prev = Some(feet);
        }
        let path = Vec3::new(-113.26534 + 98.53233, 0.0, -56.328938 + 55.214813).length();
        println!("chemin {path:.2} m ; pied posé : {slide:.2} m en tout sur {planted} images ; écart de direction max {worst_dir:.1}°");
        assert!(worst_dir < 10.0);
        // le cycle du jeu glisse déjà de lui-même (44 à 56 % de sa distance, voir walk::real::gait_slide)
        assert!(slide < path * 0.65, "le pied posé glisse de {slide:.2} m");
    }

    /// Pieds d'un vrai soldat posés en travers de vraies pentes d'Indar : chaque cheville à sa
    /// hauteur de repos au-dessus du sol sous elle. `cargo test -- --ignored feet_on_real`
    #[test]
    #[ignore]
    fn feet_on_real_slopes() {
        use crate::relief::Footing;
        use glam::{Mat4, Quat};
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let sk = game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap().skeleton;
        let zone = Zone::parse(&game.read("Indar.zone").unwrap()).unwrap();
        let s = DecorSettings { zone: "Indar".into(), center: [-300.0, 250.0], radius: 300.0, ground: None, ..DecorSettings::default() };
        let parts = load_terrain(&game, &zone, &s).unwrap();
        let origin = Vec3::new(s.center[0], parts.ground.unwrap(), s.center[1]);
        let f = Footing { relief: std::sync::Arc::new(terrain_relief(&parts.quads, origin, SolidMesh::default()).unwrap()), ground: 0.0, max_slope: 90.0 };
        let bone = |n: &str| sk.bones.iter().position(|b| b.name == n).unwrap();
        let (la, ra) = (bone("L_ANKLE"), bone("R_ANKLE"));
        let rest = sk.bones[la].bind_world.w_axis.y;
        let (mut tested, mut worst) = (0, 0.0f32);
        for i in 0..2000 {
            let (x, z) = ((i % 50) as f32 * 7.3 - 180.0, (i / 50) as f32 * 7.7 - 150.0);
            let Some(slope) = f.relief.slope_deg(x, z) else { continue };
            if !(15.0..35.0).contains(&slope) {
                continue;
            }
            // en travers de la pente : le sol monte sur le côté du personnage
            let n = f.relief.normal(x, z).unwrap();
            let yaw = n.x.atan2(n.z) + std::f32::consts::FRAC_PI_2;
            let p = Vec3::new(x, f.ground_y(x, z, 0.0).unwrap(), z);
            let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), p);
            let before = sk.world_matrices(&sk.rest_pose(), root);
            let Some(w) = crate::foot_ik::plant(&sk, &sk.rest_pose(), root, &f) else { continue };
            let gap = |m: &[Mat4], b: usize| {
                let a = m[b].w_axis.truncate();
                a.y - f.ground_y(a.x, a.z, 0.0).unwrap()
            };
            let (gl, gr) = (gap(&w, la), gap(&w, ra));
            if tested < 6 {
                println!(
                    "pente {slope:4.1}° : chevilles au-dessus du sol avant {:+.3} / {:+.3}, après {gl:+.3} / {gr:+.3} (repos {rest:.3}), bassin {:+.3}",
                    gap(&before, la), gap(&before, ra), w[bone("COG")].w_axis.y - before[bone("COG")].w_axis.y
                );
            }
            worst = worst.max((gl - rest).abs()).max((gr - rest).abs());
            tested += 1;
            if tested == 20 {
                break;
            }
        }
        println!("{tested} pentes, écart max à la hauteur de repos {worst:.3} m");
        assert!(tested >= 10 && worst < 0.03);
    }

    /// Un projet enregistré avant la lumière du ciel garde son ambiance ; un nouveau décor la prend.
    #[test]
    fn old_project_light() {
        let s: DecorSettings = serde_json::from_str(r#"{"zone":"Indar","center":[1.0,2.0],"radius":250.0}"#).unwrap();
        assert!(!s.sky_light && DecorSettings::default().sky_light);
        assert_eq!((s.cumulus, s.stratus, s.clouds_light, s.fog_sky, s.ground_saturation), (1.0, 1.0, 1.0, 1.0, 1.0));
        // le préréglage d'Indar se défait
        let mut p = DecorSettings::default();
        p.set_indar_look();
        assert_eq!(p.probe_fog(), crate::environment::ProbeFog { density: 3.33, strength: 0.75 });
        p.set_game_look();
        assert_eq!(p, DecorSettings::default());
        // sans brouillard, pas de brume dans la lumière du ciel
        p.fog = false;
        assert_eq!(p.probe_fog().density, 0.0);
    }

    #[test]
    fn mips_are_limited() {
        let mut img = dds::Image::rgba(2048, 1024, vec![vec![0; 2048 * 1024 * 4], vec![0; 1024 * 512 * 4], vec![0; 512 * 256 * 4]]);
        limit_mips(&mut img, 1024);
        assert_eq!((img.width, img.height, img.mips.len()), (1024, 512, 2));
        assert_eq!(img.mips[0].len(), 1024 * 512 * 4);
    }

    #[test]
    fn decor_arg() {
        let s = parse_arg("indar:139,-2376,300").unwrap();
        assert_eq!((s.zone.as_str(), s.center, s.radius), ("Indar", [139.0, -2376.0], 300.0));
        assert!(parse_arg("Nulle:0,0").is_err());
        assert!(is_flora("Indar_Flora_Shrub_01.adr") && !is_flora("Indar_Props_Rocks_AngularLarge.adr"));
    }

    #[test]
    fn hossin_lightsticks_hidden() {
        for c in ["Orange", "Blue", "Red"] {
            assert!(is_hidden_in_game(&format!("Hossin_Props_Lightstick_{c}.adr")));
        }
        assert!(!is_hidden_in_game("Hossin_Props_SwampBulbs02.adr"));
    }

    #[test]
    fn lightstick_lamp() {
        assert_eq!(lightstick_values("Hossin_Props_Lightstick_Blue.adr").unwrap().2, 25.0);
        assert_eq!(lightstick_values("hossin_props_lightstick_red.adr").unwrap().1, 0.15);
        assert!(lightstick_values("Hossin_Props_SwampBulbs02.adr").is_none());
        let inst = forgelight::zone::Instance {
            position: Vec3::new(100.0, 7.0, -50.0),
            rotation: Vec3::ZERO,
            scale: Vec3::splat(2.0),
            id: 0,
            no_shadow: false,
            lod_mul: 1.0,
        };
        let l = lightstick_light("Hossin_Props_Lightstick_Orange.adr", &inst, Vec3::new(100.0, 5.0, -50.0)).unwrap();
        // au bout de la tige (1,7 m × 2), portée du jeu
        assert!((l.pos - Vec3::new(0.0, 2.0 + 3.4, 0.0)).length() < 1e-4);
        assert_eq!(l.range, 20.0);
        assert!(l.placed && l.spot.is_none() && l.color.x > l.color.z);
    }
}
