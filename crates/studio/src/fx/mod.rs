//! Effets animés du décor : fumées, vapeurs, geysers, spores, étincelles, faisceaux,
//! hologrammes… que le jeu accroche aux objets de ses cartes et à certaines zones.
//!
//! Repris du visualiseur de cartes PlanetSideLocal :
//! - [`defs`] : quel objet (ou quelle zone) joue quel effet, d'après les tables du jeu ;
//! - [`xml`] : effets `.xml` (sprites, traînées, faisceaux) ;
//! - [`fxd`] : effets `.fxd` (les mêmes, plus des forces, des maillages et des lumières) ;
//! - [`gpu`] : le dessin (`fx.wgsl`).
//!
//! La place d'une particule ne dépend que de son numéro, de l'objet et du temps de la timeline : la
//! vue, les photos et les vidéos montrent la même chose à la même image.

pub mod defs;
pub mod fxd;
pub mod gpu;
pub mod xml;

use crate::decor::DecorSettings;
use crate::render::{DecorInstance, DecorLight};
use defs::{FxDefs, LightDef};
use forgelight::zone::Zone;
use forgelight::{dds, GameData, Model};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use xml::Emitter;

/// Effets que le jeu ne montre pas : `Fog_Pocket_TechDemo.xml`, joué par des objets invisibles au
/// ras de l'eau d'Hossin, y ferait des nappes blanches absentes du jeu.
const HIDDEN_EFFECTS: &[&str] = &["fog_pocket_techdemo.xml"];

/// Sommets au plus d'une particule-maillage.
const MAX_MESH_VERTS: usize = 30_000;

/// Objet qui joue un effet : repère dans le studio (avant le relèvement du sol) ; la colonne 0
/// porte en w la graine de ses tirages.
pub type Anchor = [[f32; 4]; 4];

/// Un fichier d'effet et les objets du décor qui le jouent.
pub struct EffectFile {
    pub file: String,
    pub emitters: Vec<Emitter>,
    pub anchors: Vec<Anchor>,
}

/// Hauteur du terrain autour du lieu (repère du studio) : les effets lancés au hasard autour de la
/// caméra se posent au sol.
#[derive(Clone, Default)]
pub struct Ground {
    /// côté d'une case (m), cases par côté
    cell: f32,
    n: usize,
    /// hauteur aux nœuds, `NAN` hors du terrain chargé
    y: Vec<f32>,
}

impl Ground {
    /// `half` : demi-côté couvert (m) ; `points` : sommets du terrain.
    pub fn new(half: f32, points: impl Iterator<Item = Vec3>) -> Self {
        let cell = (half / 600.0).max(4.0);
        let n = (2.0 * half / cell).ceil() as usize + 1;
        let mut sum = vec![(0.0f32, 0u32); n * n];
        for p in points {
            let (i, j) = (((p.x + half) / cell).round(), ((p.z + half) / cell).round());
            if i >= 0.0 && j >= 0.0 && (i as usize) < n && (j as usize) < n {
                let s = &mut sum[j as usize * n + i as usize];
                *s = (s.0 + p.y, s.1 + 1);
            }
        }
        let mut y: Vec<f32> = sum.iter().map(|&(s, k)| if k > 0 { s / k as f32 } else { f32::NAN }).collect();
        // nœuds entre deux sommets du terrain grossier (un tous les 8 m) : moyenne des voisins
        for _ in 0..2 {
            let old = y.clone();
            for j in 0..n {
                for i in 0..n {
                    if !old[j * n + i].is_nan() {
                        continue;
                    }
                    let (mut s, mut k) = (0.0, 0);
                    for (a, b) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let (u, v) = (i as i32 + a, j as i32 + b);
                        if u >= 0 && v >= 0 && (u as usize) < n && (v as usize) < n && !old[v as usize * n + u as usize].is_nan() {
                            s += old[v as usize * n + u as usize];
                            k += 1;
                        }
                    }
                    if k > 0 {
                        y[j * n + i] = s / k as f32;
                    }
                }
            }
        }
        Self { cell, n, y }
    }

    /// Hauteur en un point ; `None` hors du terrain chargé. Sans terrain : la grille (y = 0).
    pub fn at(&self, x: f32, z: f32) -> Option<f32> {
        if self.n < 2 {
            return Some(0.0);
        }
        let half = (self.n - 1) as f32 * 0.5 * self.cell;
        let (u, v) = ((x + half) / self.cell, (z + half) / self.cell);
        if u < 0.0 || v < 0.0 || u >= (self.n - 1) as f32 || v >= (self.n - 1) as f32 {
            return None;
        }
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u.fract(), v.fract());
        let y = |i: usize, j: usize| self.y[j * self.n + i];
        let h = (y(i, j) * (1.0 - fu) + y(i + 1, j) * fu) * (1.0 - fv) + (y(i, j + 1) * (1.0 - fu) + y(i + 1, j + 1) * fu) * fv;
        h.is_finite().then_some(h)
    }
}

/// Effets du décor, prêts à envoyer au rendu.
#[derive(Default)]
pub struct Effects {
    pub files: Vec<EffectFile>,
    /// zones qui lancent des effets autour de la caméra (centre dans le repère du studio)
    pub random: Vec<defs::RandomArea>,
    /// sol où ils se posent
    pub ground: Ground,
    /// textures : nom en minuscules, données (et non couleur), image
    pub textures: Vec<(String, bool, dds::Image)>,
    /// lumières des effets
    pub lights: Vec<DecorLight>,
    /// objets et maillages posés par les effets (hologrammes, liquides…)
    pub models: Vec<(String, Arc<Model>)>,
    pub instances: Vec<DecorInstance>,
    /// vent des particules de la carte (m/s)
    pub wind: [f32; 3],
    /// pièces des `.fxd` que le décodeur ne sait pas dessiner
    pub skipped: usize,
}

/// Graine d'un objet : sa place dans le jeu, réduite à 23 bits (exacts dans un `f32`).
fn seed(p: Vec3) -> f32 {
    let mut h = 0x9e37_79b9u32;
    for v in p.to_array() {
        h = (h ^ v.to_bits()).wrapping_mul(0x0100_0193);
        h ^= h >> 15;
    }
    (h >> 9) as f32
}

/// Effet joué une seule fois (tir) : `m` son repère au départ, `age` le temps écoulé depuis (s),
/// `span` la durée pendant laquelle il émet, `speed` sa vitesse le long de son axe Z (m/s). Le
/// shader les lit dans la dernière ligne de la matrice, qui ne sert pas (voir `vs_fx`).
pub fn once(m: Mat4, seed: f32, age: f32, span: f32, speed: f32) -> Anchor {
    let mut a = anchor(m, seed);
    a[1][3] = age;
    a[2][3] = span.max(1e-3);
    a[3][3] = speed;
    a
}

fn anchor(m: Mat4, seed: f32) -> Anchor {
    let mut a = m.to_cols_array_2d();
    a[0][3] = seed;
    a
}

/// Définitions des effets du jeu, lues une fois par installation (une à deux secondes).
pub fn definitions(game: &GameData) -> Arc<FxDefs> {
    // (deux jeux peuvent être ouverts : celui des armes et celui de la carte)
    static CACHE: Mutex<Vec<(Vec<PathBuf>, Arc<FxDefs>)>> = Mutex::new(Vec::new());
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, d)) = c.iter().find(|(packs, _)| *packs == game.index.packs) {
        return d.clone();
    }
    let d = Arc::new(FxDefs::load(game));
    if d.is_empty() {
        eprintln!("effets : définitions du jeu introuvables, fichiers devinés d'après leur nom");
    }
    if c.len() >= 2 {
        c.remove(0);
    }
    c.push((game.index.packs.clone(), d.clone()));
    d
}

/// Lumière d'un effet joué une seule fois, `age` secondes après son départ : elle s'éteint au bout
/// de sa durée, en fondu sur `easeOutTime`.
pub fn once_light(l: &LightDef, m: Mat4, age: f32) -> Option<DecorLight> {
    let mut out = light(l, m)?;
    if l.duration > 0.0 {
        let left = l.duration - age;
        if left <= 0.0 {
            return None;
        }
        out.color *= (left / l.ease_out.max(1e-3)).min(1.0);
    }
    Some(out)
}

/// Lumière d'effet posée par le repère `m` (studio), aux valeurs du jeu de 2019.
fn light(l: &LightDef, m: Mat4) -> Option<DecorLight> {
    if l.range <= 0.0 || l.intensity <= 0.0 {
        return None;
    }
    let color = Vec3::from(l.color.map(|c| crate::sky::srgb_to_linear(c * 255.0))) * l.intensity;
    let power = l.spot.map_or(1.0, |(_, _, p)| p.clamp(0.1, 16.0));
    let spot = l.spot.map(|(inner, outer, _)| {
        let inner = (inner * 0.5).min(1.55);
        let outer = (outer * 0.5).clamp(inner + 0.02, 1.57);
        (m.transform_vector3(Vec3::Z).normalize_or(Vec3::NEG_Y), inner.cos(), outer.cos())
    });
    Some(DecorLight { pos: m.transform_point3(Vec3::ZERO), range: l.range.max(0.1), color, spot, game_law: Some(power), placed: false })
}

/// Lumière d'un effet du décor : dans le jeu actuel, un seul shader (`pointLight`, `spotLight`) sert aux
/// lampes de la carte et à celles des effets. Elle suit donc la même loi, à la même force, et sa
/// couleur est prise telle quelle, sans décodage sRGB (voir [`DecorLight::from_zone`]). Vérifié la nuit
/// sur les bâtons lumineux d'Hossin, orange et bleus.
fn placed_light(l: &LightDef, m: Mat4) -> Option<DecorLight> {
    let out = light(l, m)?;
    Some(DecorLight { color: Vec3::from(l.color) * l.intensity, placed: true, ..out })
}

/// Lumière d'un `.fxd` du décor.
fn fxd_light(l: &fxd::FxdLight, m: Mat4) -> Option<DecorLight> {
    let def = LightDef {
        bone: None,
        local: Mat4::IDENTITY,
        color: l.color,
        intensity: l.intensity,
        range: l.range,
        spot: l.spot.map(|(inner, outer)| (inner, outer, 1.0)),
        duration: 0.0,
        ease_out: 0.0,
    };
    placed_light(&def, m)
}

/// Ce qui joue un effet : un acteur de la carte (ses instances) ou une zone.
struct Player {
    fx: defs::Resolved,
    models: Vec<String>,
    /// repère dans le studio, graine
    at: Vec<(Mat4, f32)>,
    /// objet que le jeu cache : seules ses lumières jouent
    lights_only: bool,
}

struct Loader<'a> {
    game: &'a GameData,
    out: Effects,
    files: BTreeMap<String, usize>,
    fxd: HashMap<String, Option<Arc<fxd::Fxd>>>,
    models: HashMap<String, bool>,
}

impl Loader<'_> {
    fn add_file(&mut self, key: &str, emitters: Vec<Emitter>) {
        if !emitters.is_empty() {
            self.files.insert(key.to_string(), self.out.files.len());
            self.out.files.push(EffectFile { file: key.to_string(), emitters, anchors: Vec::new() });
        }
    }

    /// Lit un effet `.xml` au besoin ; vrai s'il a quelque chose à dessiner.
    fn xml(&mut self, file: &str, tried: &mut HashSet<String>) -> bool {
        let key = file.to_ascii_lowercase();
        if HIDDEN_EFFECTS.contains(&key.as_str()) || !key.ends_with(".xml") {
            return false;
        }
        if tried.insert(key.clone()) {
            if let Ok(d) = self.game.read(file) {
                let emitters = xml::parse(&String::from_utf8_lossy(&d));
                self.add_file(&key, emitters);
            }
        }
        self.files.contains_key(&key)
    }

    /// Lit un effet `.fxd` au besoin (ses particules rejoignent les fichiers d'effet).
    fn fxd(&mut self, file: &str) -> Option<Arc<fxd::Fxd>> {
        let key = file.to_ascii_lowercase();
        // effets des fêtes (`…_Auraximas_…`) : saisonniers
        if key.contains("auraximas") {
            return None;
        }
        if let Some(f) = self.fxd.get(&key) {
            return f.clone();
        }
        let f = self.game.read(file).ok().and_then(|d| fxd::payload(&d)).map(|d| {
            let mut x = fxd::parse(&d);
            let mut emitters = std::mem::take(&mut x.particles);
            // particules-maillages : triangles et texture du `.dme`
            emitters.retain_mut(|em| {
                let Some(name) = em.mesh.clone() else { return true };
                match self.mesh_particle(&name) {
                    Some((verts, tex)) => {
                        em.verts = verts.len() as u32;
                        em.mesh_verts = verts;
                        em.color_tex = tex;
                        true
                    }
                    None => {
                        x.emitters += 1;
                        false
                    }
                }
            });
            self.out.skipped += x.emitters;
            self.add_file(&key, emitters);
            Arc::new(x)
        });
        if f.is_none() {
            eprintln!("effet {file} : illisible");
        }
        self.fxd.insert(key, f.clone());
        f
    }

    /// Triangles déroulés d'un `.dme` (position, u, normale, v) et sa texture de couleur.
    fn mesh_particle(&self, dme: &str) -> Option<(Vec<[f32; 8]>, String)> {
        let model = self.game.load_dme(dme).inspect_err(|e| eprintln!("particules {dme} : {e:#}")).ok()?;
        Self::unroll(&model)
    }

    /// Triangles déroulés d'un modèle et sa texture de couleur.
    fn unroll(model: &Model) -> Option<(Vec<[f32; 8]>, String)> {
        let mut verts = Vec::new();
        let mut tex = None;
        for mesh in model.meshes.iter().filter(|m| !m.vertices.is_empty()) {
            if tex.is_none() {
                tex = mesh.diffuse.clone().or_else(|| mesh.textures.first().cloned());
            }
            for tri in mesh.indices.chunks_exact(3) {
                if verts.len() + 3 > MAX_MESH_VERTS {
                    break;
                }
                if tri.iter().any(|&i| i as usize >= mesh.vertices.len()) {
                    continue;
                }
                verts.extend(tri.iter().map(|&i| {
                    let v = &mesh.vertices[i as usize];
                    [v.position[0], v.position[1], v.position[2], v.uv[0], v.normal[0], v.normal[1], v.normal[2], v.uv[1]]
                }));
            }
        }
        (verts.len() >= 3).then(|| (verts, tex.unwrap_or_else(|| "white.dds".into())))
    }

    /// Pose un modèle d'effet (acteur `.adr` ou maillage `.dme`) sur ses objets.
    fn object(&mut self, name: &str, local: Mat4, at: &[(Mat4, f32)]) {
        let key = name.to_ascii_lowercase();
        let known = match self.models.get(&key) {
            Some(&k) => k,
            None => {
                let r = if key.ends_with(".dme") { self.game.load_dme(name) } else { self.game.load_model(name) };
                let ok = match r {
                    Ok(m) => {
                        self.out.models.push((name.to_string(), Arc::new(m)));
                        true
                    }
                    Err(e) => {
                        eprintln!("objet d'effet {name} : {e:#}");
                        false
                    }
                };
                self.models.insert(key.clone(), ok);
                ok
            }
        };
        if known {
            // (le nom tel qu'il a été chargé : c'est la clé du modèle dans le rendu)
            let asset = self.out.models.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or(name, |(n, _)| n).to_string();
            self.out
                .instances
                .extend(at.iter().map(|(m, _)| DecorInstance { asset: asset.clone(), matrix: *m * local, cast_shadow: false, tint: None }));
        }
    }

    fn anchors(&mut self, file: &str, local: Mat4, at: &[(Mat4, f32)]) {
        if let Some(&i) = self.files.get(&file.to_ascii_lowercase()) {
            self.out.files[i].anchors.extend(at.iter().map(|(m, s)| anchor(*m * local, *s)));
        }
    }

    fn play(&mut self, d: &FxDefs, p: &Player, tried: &mut HashSet<String>) {
        let models: Vec<&str> = p.models.iter().map(String::as_str).collect();
        let bone = |b: &Option<String>| d.socket(&models, b.as_deref());
        for l in &p.fx.lights {
            let local = bone(&l.bone) * l.local;
            self.out.lights.extend(p.at.iter().filter_map(|(m, _)| placed_light(l, *m * local)));
        }
        for x in &p.fx.fxd {
            let Some(f) = self.fxd(&x.file) else { continue };
            let local = bone(&x.bone) * x.local;
            for l in &f.lights {
                self.out.lights.extend(p.at.iter().filter_map(|(m, _)| fxd_light(l, *m * local * l.local)));
            }
            if p.lights_only {
                continue;
            }
            for (dme, m) in &f.meshes {
                self.object(dme, local * *m, &p.at);
            }
            self.anchors(&x.file, local, &p.at);
        }
        if p.lights_only {
            return;
        }
        for x in &p.fx.particles {
            if self.xml(&x.file, tried) {
                self.anchors(&x.file, bone(&x.bone) * x.local, &p.at);
            }
        }
        for o in &p.fx.meshes {
            self.object(&o.actor, bone(&o.bone) * o.local, &p.at);
        }
    }
}

/// Effets que joue un acteur ; pour un effet que les définitions ne connaissent pas, le fichier
/// deviné d'après son nom.
fn actor_effects(d: &FxDefs, adr: &[u8]) -> defs::Resolved {
    let mut out = defs::Resolved::default();
    for (kind, id, name) in defs::adr_effects(adr) {
        let r = d.actor_effect(&kind, id, &name);
        if r.particles.is_empty() && r.fxd.is_empty() && r.lights.is_empty() && r.meshes.is_empty() {
            if !kind.eq_ignore_ascii_case("sound") {
                let local = Mat4::from_translation(forgelight::fx::composite_offset(&name));
                out.particles.push(defs::ParticleDef { file: xml::effect_file(&name), bone: None, local, first_person: false });
            }
            continue;
        }
        out.particles.extend(r.particles);
        out.fxd.extend(r.fxd);
        out.lights.extend(r.lights);
        out.meshes.extend(r.meshes);
    }
    out
}

/// Effets du décor chargé autour du lieu choisi : ceux des objets posés, et ceux des zones de la
/// carte.
pub fn load(game: &GameData, zone: &Zone, s: &DecorSettings) -> Effects {
    let d = definitions(game);
    let origin = s.origin();
    let to_studio = Mat4::from_translation(-origin);
    let near = |p: Vec3| (p.x - origin.x).hypot(p.z - origin.z) <= s.radius;

    // objets posés, par acteur
    let mut by_actor: BTreeMap<&str, Vec<(Mat4, f32)>> = BTreeMap::new();
    for o in &zone.objects {
        let at: Vec<(Mat4, f32)> =
            o.instances.iter().filter(|i| near(i.position)).map(|i| (to_studio * i.matrix(), seed(i.position))).collect();
        if !at.is_empty() && (s.flora || !crate::decor::is_flora(&o.actor)) {
            by_actor.entry(&o.actor).or_default().extend(at);
        }
    }
    let by_actor: Vec<_> = by_actor.into_iter().collect();
    let mut players: Vec<Player> = by_actor
        .into_par_iter()
        .filter_map(|(actor, at)| {
            let adr = game.read(actor).ok()?;
            let fx = actor_effects(&d, &adr);
            if fx.particles.is_empty() && fx.fxd.is_empty() && fx.lights.is_empty() && fx.meshes.is_empty() {
                return None;
            }
            let low = actor.to_ascii_lowercase();
            let lights_only = crate::decor::is_hidden_in_game(actor) || low.contains("collision") || low.contains("invisible");
            Some(Player { fx, models: defs::socket_models(actor, &adr), at, lights_only })
        })
        .collect();

    // zones de la carte
    let (fixed, random) = defs::areas(game, &d, &s.zone);
    players.extend(fixed.into_iter().filter(|a| near(a.world.w_axis.truncate())).map(|a| Player {
        at: vec![(to_studio * a.world, seed(a.world.w_axis.truncate()))],
        fx: a.fx,
        models: Vec::new(),
        lights_only: false,
    }));

    let mut l = Loader {
        game,
        out: Effects { wind: crate::sky::particle_wind(game, &s.zone), ..Default::default() },
        files: BTreeMap::new(),
        fxd: HashMap::new(),
        models: HashMap::new(),
    };
    let mut tried = HashSet::new();
    for p in &players {
        l.play(&d, p, &mut tried);
    }
    for mut a in random {
        // (la zone doit pouvoir contenir la caméra : elle reste près du décor chargé)
        if (a.center.x - origin.x).hypot(a.center.z - origin.z) > a.radius + s.radius {
            continue;
        }
        a.effects.retain(|(f, _)| l.xml(f, &mut tried));
        if !a.effects.is_empty() {
            a.center -= origin;
            l.out.random.push(a);
        }
    }

    let mut out = l.out;
    let kept: HashSet<String> = out.random.iter().flat_map(|a| a.effects.iter().map(|e| e.0.clone())).collect();
    out.files.retain(|f| !f.anchors.is_empty() || kept.contains(&f.file));

    load_textures(game, &mut out);
    out
}

/// Textures des effets (couleur en sRGB ; formes, lumières et masques tels quels).
fn load_textures(game: &GameData, out: &mut Effects) {
    let mut names: BTreeMap<(String, bool), ()> = BTreeMap::new();
    for e in out.files.iter().flat_map(|f| &f.emitters) {
        names.insert((e.color_tex.to_ascii_lowercase(), false), ());
        for t in e.bump_tex.iter().chain(&e.mask_tex) {
            names.insert((t.to_ascii_lowercase(), true), ());
        }
    }
    out.textures = names
        .into_par_iter()
        .filter_map(|((name, data), ())| {
            let img = game.load_texture_gpu(&name).inspect_err(|e| eprintln!("texture d'effet {name} : {e:#}")).ok()?;
            Some((name, data, img))
        })
        .collect();
}

/// Luminosité des traçantes (2^(x − 8) fois la texture, en luminance du jeu).
const TRACER_BRIGHTNESS: f32 = 13.0;

/// Traçante : le modèle du jeu (`Bullet_Thin…`), une lueur qui file droit devant elle.
fn tracer(model: &Model) -> Option<Emitter> {
    let (mesh_verts, color_tex) = Loader::unroll(model)?;
    let u = xml::EmitterU {
        life: [1000.0, 1000.0, 1.0, 1.0],
        pos: [0.0, 0.0, 0.0, 1.0],
        rot0: [1.0, 0.0, 0.0, 1.0],
        rot1: [0.0, 1.0, 0.0, 1.0],
        rot2: [0.0, 0.0, 1.0, 1.0],
        // (le shader prend la demi-taille)
        size: [2.0, 2.0, 1.0, 1.0],
        size2: [1.0, 0.0, 1.0, 0.0],
        col_min: [1.0; 4],
        col_max: [1.0; 4],
        light: [TRACER_BRIGHTNESS, 0.0, 1.0, 0.0],
        grow: [1.0, 0.0, 1.0, 2000.0],
        kind: [3.0, 0.0, 1.0, 1.0],
        fx4: [0.0, 1.0, 1.0, 0.0],
        ..Default::default()
    };
    let verts = mesh_verts.len() as u32;
    Some(Emitter { color_tex, bump_tex: None, mask_tex: None, verts, count: 1, visible: 2000.0, mesh: None, mesh_verts, u })
}

/// Effets joués une seule fois (tirs) : fichiers `.xml` et `.fxd`, et modèles de traçantes
/// (`.adr`). Les repères où ils jouent changent à chaque image (voir [`gpu::FxRenderer::place`]).
pub fn load_files<'a>(game: &GameData, files: impl IntoIterator<Item = &'a str>, tracers: impl IntoIterator<Item = &'a str>) -> Effects {
    let mut l = Loader { game, out: Effects::default(), files: BTreeMap::new(), fxd: HashMap::new(), models: HashMap::new() };
    let mut tried = HashSet::new();
    for f in files {
        if f.to_ascii_lowercase().ends_with(".fxd") {
            l.fxd(f);
        } else {
            l.xml(f, &mut tried);
        }
    }
    for t in tracers {
        let key = t.to_ascii_lowercase();
        if l.files.contains_key(&key) {
            continue;
        }
        match game.load_model(t) {
            Ok(m) => l.add_file(&key, tracer(&m).into_iter().collect()),
            Err(e) => eprintln!("traçante {t} : {e:#}"),
        }
    }
    let mut out = l.out;
    load_textures(game, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_is_exact_and_spread() {
        let a = seed(Vec3::new(1.0, 2.0, 3.0));
        let b = seed(Vec3::new(1.0, 2.0, 3.001));
        assert!(a != b && a >= 0.0 && a < 8_388_608.0 && a.fract() == 0.0);
        assert_eq!(anchor(Mat4::IDENTITY, a)[0][3], a);
    }

    #[test]
    fn ground_height() {
        // pente y = x / 2, un sommet tous les 8 m
        let pts = (-20..=20).flat_map(|i| (-20..=20).map(move |j| Vec3::new(i as f32 * 8.0, i as f32 * 4.0, j as f32 * 8.0)));
        let g = Ground::new(100.0, pts);
        for (x, z) in [(0.0, 0.0), (33.0, -12.0), (-71.0, 50.0)] {
            assert!((g.at(x, z).unwrap() - x * 0.5).abs() < 1.5, "{x} {z} {:?}", g.at(x, z));
        }
        assert!(g.at(500.0, 0.0).is_none());
        assert_eq!(Ground::default().at(500.0, 0.0), Some(0.0));
    }

    #[test]
    fn light_follows_its_frame() {
        let def = LightDef {
            bone: None,
            local: Mat4::IDENTITY,
            color: [1.0, 0.0, 0.0],
            intensity: 2.0,
            range: 10.0,
            duration: 0.0,
            ease_out: 0.0,
            spot: Some((0.5, 1.0, 1.0)),
        };
        let m = Mat4::from_rotation_translation(glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::new(1.0, 2.0, 3.0));
        let l = light(&def, m).unwrap();
        assert_eq!(l.pos, Vec3::new(1.0, 2.0, 3.0));
        assert!((l.spot.unwrap().0 - Vec3::NEG_Y).length() < 1e-5);
        assert!((l.color - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5);
        assert!(light(&LightDef { intensity: 0.0, ..def.clone() }, m).is_none());
        // décor : loi des lampes de la carte, couleur sans décodage
        let p = placed_light(&LightDef { color: [0.5, 0.25, 0.0], ..def }, m).unwrap();
        assert!(p.placed && !l.placed);
        assert!((p.color - Vec3::new(1.0, 0.5, 0.0)).length() < 1e-5);
        assert_eq!((p.pos, p.range, p.game_law), (l.pos, l.range, l.game_law));
    }
}
