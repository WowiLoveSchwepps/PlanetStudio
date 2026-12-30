//! Définitions des effets du jeu : ce qu'un effet d'acteur (`<Effect type="compositeEffect"
//! id="…">` d'un `.adr`) ou d'une zone de la carte joue vraiment.
//!
//! Les tables sont dans `data_x64_0.pack2`, sans nom connu (l'exécutable du jeu est chiffré) : on
//! les reconnaît à leur contenu, des XML `<Definitions>` d'`EffectDefinition` :
//! - effets composites (`effectCount`) : liste de sous-effets typés (`PARTICLE` → particules
//!   `.xml`, `FX` → particules `.fxd`, `LIGHT`, `SOUND`, `MESH`…) ;
//! - particules `.xml` (`definitionName`) et `.fxd` (`definitionName` + `continuous`) : fichier,
//!   os (`boneName`), décalage, cap / tangage, échelle ;
//! - lumières (`gelName`) : couleur, intensité, portée (`falloff`), cônes (degrés), exposant
//!   (`power`), type (`lightType` 1 : projecteur), ombre ;
//! - sons (`SubDef_Default`) : voir [`crate::sound`].
//!
//! Les os des effets sont des sockets d'`ActorSockets.xml` (par modèle : décalage en m, cap /
//! tangage / roulis en degrés). Les zones de chaque carte (`<Carte>Areas.xml`) posent aussi des
//! effets composites fixes (`CompositeEffect`) et des effets relancés au hasard autour de la
//! caméra (`RandomEffect`).

use forgelight::GameData;
use glam::{Mat4, Quat, Vec3};
use roxmltree::Node;
use std::collections::HashMap;

/// Sous-effet d'un composite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SubKind {
    Particle,
    Fxd,
    Light,
    Mesh,
    Decal,
    Sound,
    Other,
}

/// Particules (`.xml` ou `.fxd`) jouées par un effet.
#[derive(Clone, Debug)]
pub struct ParticleDef {
    pub file: String,
    pub bone: Option<String>,
    /// décalage, rotation et échelle de l'effet dans le repère de l'os
    pub local: Mat4,
    /// réservé à la vue à la première personne du tireur
    pub first_person: bool,
}

/// Lumière jouée par un effet.
#[derive(Clone, Debug)]
pub struct LightDef {
    pub bone: Option<String>,
    pub local: Mat4,
    /// couleur sRGB 0..1
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    /// projecteur : angles entiers intérieur et extérieur (rad), exposant de la chute
    pub spot: Option<(f32, f32, f32)>,
    /// durée (s, 0 : tant que l'effet joue), dont l'extinction (`easeOutTime`)
    pub duration: f32,
    pub ease_out: f32,
}

/// Objet posé par un effet (`MESH` : un acteur `.adr` entier, comme l'enseigne holographique
/// des dépôts de munitions).
#[derive(Clone, Debug)]
pub struct MeshDef {
    pub actor: String,
    pub bone: Option<String>,
    pub local: Mat4,
}

/// Ce que joue un effet, une fois résolu.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    pub particles: Vec<ParticleDef>,
    pub fxd: Vec<ParticleDef>,
    pub lights: Vec<LightDef>,
    pub meshes: Vec<MeshDef>,
    /// décalcomanies d'impact (noms de la table `ProjDecal`, une au hasard)
    pub decals: Vec<String>,
    /// événements sonores (voir [`crate::sound::Events`])
    pub sounds: Vec<u32>,
}

/// Condition (`requirementSetId`) des particules que seul le tireur voit, à la première personne.
const FIRST_PERSON: &str = "5";

#[derive(Default)]
pub struct FxDefs {
    composites: HashMap<u32, Vec<(SubKind, u32)>>,
    composite_names: HashMap<String, u32>,
    particles: HashMap<u32, ParticleDef>,
    fxd: HashMap<u32, ParticleDef>,
    lights: HashMap<u32, LightDef>,
    meshes: HashMap<u32, MeshDef>,
    decals: HashMap<u32, String>,
    pub sounds: crate::sound::Events,
    /// effets d'impact d'un projectile (minuscules) : matière touchée → composite
    impacts: HashMap<String, HashMap<String, u32>>,
    /// modèle (minuscules) → socket (minuscules) → repère du socket
    sockets: HashMap<String, HashMap<String, Mat4>>,
}

fn f(n: Node, a: &str) -> f32 {
    n.attribute(a).and_then(|v| v.trim().parse().ok()).unwrap_or(0.0)
}

fn floats(s: Option<&str>) -> Vec<f32> {
    s.unwrap_or_default().split_whitespace().filter_map(|v| v.parse().ok()).collect()
}

/// Rotation du moteur : cap autour de Y, puis tangage autour de X, puis roulis autour de Z
/// (comme les instances du `.zone`).
fn hpr(h: f32, p: f32, r: f32) -> Quat {
    Quat::from_rotation_y(h) * Quat::from_rotation_x(p) * Quat::from_rotation_z(r)
}

/// Repère local d'une définition : `offsetX/Y/Z`, `heading` / `pitch` (radians), `scale`.
fn local(n: Node) -> Mat4 {
    let s = n.attribute("scale").and_then(|v| v.trim().parse::<f32>().ok()).filter(|s| *s > 0.0).unwrap_or(1.0);
    Mat4::from_scale_rotation_translation(
        Vec3::splat(s),
        hpr(f(n, "heading"), f(n, "pitch"), f(n, "roll")),
        Vec3::new(f(n, "offsetX"), f(n, "offsetY"), f(n, "offsetZ")),
    )
}

fn bone(n: Node) -> Option<String> {
    n.attribute("boneName").filter(|b| !b.is_empty()).map(|b| b.to_ascii_lowercase())
}

fn defs<'a, 'i>(n: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(|c| c.has_tag_name("EffectDefinition"))
}

fn id(n: Node) -> Option<u32> {
    n.attribute("id")?.trim().parse().ok()
}

impl FxDefs {
    /// Lit les tables de définitions (archives `data_x64_*`) et `ActorSockets.xml`.
    pub fn load(game: &GameData) -> FxDefs {
        let mut d = FxDefs::default();
        let idx = &game.index;
        let data_packs: Vec<u16> = idx
            .packs
            .iter()
            .enumerate()
            .filter(|(_, p)| p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("data_x64")))
            .map(|(i, _)| i as u16)
            .collect();
        for e in idx.entries.values().filter(|e| data_packs.contains(&e.pack) && e.length < 32 << 20) {
            let Ok(raw) = idx.read_entry(e) else { continue };
            let head = String::from_utf8_lossy(&raw[..raw.len().min(32)]);
            if !head.trim_start_matches('\u{feff}').trim_start().starts_with("<Definitions") {
                continue;
            }
            let text = String::from_utf8_lossy(&raw);
            let Ok(doc) = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')) else { continue };
            d.add_table(doc.root_element());
        }
        // `ActorSockets.xml` répète parfois un attribut (`offsetX` deux fois) : lu à la main, la
        // première valeur compte
        if let Ok(raw) = game.read("ActorSockets.xml") {
            let text = String::from_utf8_lossy(&raw);
            let mut model: Option<String> = None;
            for tag in text.split('<').skip(1) {
                let tag = tag.split('>').next().unwrap_or_default();
                let attr = |k: &str| -> Option<&str> {
                    let pat = format!(" {k}=\"");
                    let i = tag.find(&pat)? + pat.len();
                    tag[i..].split('"').next()
                };
                let num = |k: &str| attr(k).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0);
                if tag.starts_with("Model ") || tag.starts_with("Skeleton ") {
                    model = attr("name").map(|n| n.to_ascii_lowercase());
                } else if tag.starts_with("Socket ") {
                    let (Some(m), Some(sn)) = (&model, attr("name")) else { continue };
                    let r = hpr(num("heading").to_radians(), num("pitch").to_radians(), num("roll").to_radians());
                    let t = Vec3::new(num("offsetX"), num("offsetY"), num("offsetZ"));
                    d.sockets.entry(m.clone()).or_default().entry(sn.to_ascii_lowercase()).or_insert(Mat4::from_rotation_translation(r, t));
                }
            }
        }
        d
    }

    fn add_table(&mut self, root: Node) {
        let Some(first) = defs(root).next() else { return };
        let has = |a: &str| first.attribute(a).is_some();
        if has("effectCount") {
            for n in defs(root) {
                let Some(i) = id(n) else { continue };
                let subs = n
                    .children()
                    .filter(|c| c.has_tag_name("Effect"))
                    .filter_map(|c| {
                        let kind = match c.attribute("effectType")? {
                            "PARTICLE" => SubKind::Particle,
                            "FX" => SubKind::Fxd,
                            "LIGHT" => SubKind::Light,
                            "MESH" => SubKind::Mesh,
                            "DECAL" => SubKind::Decal,
                            "SOUND" => SubKind::Sound,
                            _ => SubKind::Other,
                        };
                        Some((kind, c.attribute("effectId")?.trim().parse().ok()?))
                    })
                    .collect();
                self.composites.insert(i, subs);
                if let Some(name) = n.attribute("name") {
                    self.composite_names.insert(name.to_ascii_lowercase(), i);
                }
            }
        } else if first.children().any(|c| c.has_tag_name("CompositeEffect") && c.attribute("materialType").is_some()) {
            for n in defs(root) {
                let Some(name) = n.attribute("name") else { continue };
                let by_material = n
                    .children()
                    .filter(|c| c.has_tag_name("CompositeEffect"))
                    .filter_map(|c| Some((c.attribute("materialType")?.to_ascii_uppercase(), id(c)?)))
                    .collect();
                self.impacts.insert(name.to_ascii_lowercase(), by_material);
            }
        } else if crate::sound::Events::is_table(first) {
            self.sounds.add_table(root);
        } else if has("frameMin") {
            for n in defs(root) {
                if let (Some(i), Some(name)) = (id(n), n.attribute("name")) {
                    self.decals.insert(i, name.to_string());
                }
            }
        } else if has("definitionName") {
            let fxd = has("continuous");
            for n in defs(root) {
                let (Some(i), Some(file)) = (id(n), n.attribute("definitionName").filter(|s| !s.is_empty())) else { continue };
                let p = ParticleDef { file: file.to_string(), bone: bone(n), local: local(n), first_person: n.attribute("requirementSetId") == Some(FIRST_PERSON) };
                if fxd { self.fxd.insert(i, p) } else { self.particles.insert(i, p) };
            }
        } else if has("actorDefinition") {
            for n in defs(root) {
                let (Some(i), Some(actor)) = (id(n), n.attribute("actorDefinition").filter(|s| !s.is_empty())) else { continue };
                // objets passagers (traçantes, débris : `duration` > 0) ou sous condition
                // (`requirementSetId`) : pas d'objet permanent à poser
                if f(n, "duration") > 0.0 || n.attribute("requirementSetId").is_some() {
                    continue;
                }
                self.meshes.insert(i, MeshDef { actor: actor.to_string(), bone: bone(n), local: local(n) });
            }
        } else if has("gelName") {
            for n in defs(root) {
                let Some(i) = id(n) else { continue };
                // les variantes saisonnières (`…_AURAXIMAS`) ne jouent que sous condition
                if n.attribute("name").is_some_and(|s| s.to_ascii_uppercase().contains("AURAXIMAS")) {
                    continue;
                }
                let c = floats(n.attribute("color"));
                let spot = (n.attribute("lightType") == Some("1"))
                    .then(|| (f(n, "inner").to_radians(), f(n, "outer").to_radians(), f(n, "power").max(0.1)));
                self.lights.insert(
                    i,
                    LightDef {
                        bone: bone(n),
                        local: local(n),
                        color: [c.first().copied().unwrap_or(1.0), c.get(1).copied().unwrap_or(1.0), c.get(2).copied().unwrap_or(1.0)],
                        intensity: f(n, "intensity"),
                        range: f(n, "falloff"),
                        spot,
                        duration: f(n, "duration").max(0.0),
                        ease_out: f(n, "easeOutTime").max(0.0),
                    },
                );
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.composites.is_empty()
    }

    /// Effet composite par son id (et, si l'id ne correspond pas, par son nom).
    pub fn composite(&self, id: Option<u32>, name: &str) -> Resolved {
        let key = id
            .filter(|i| self.composites.contains_key(i))
            .or_else(|| self.composite_names.get(&name.to_ascii_lowercase()).copied());
        let mut r = Resolved::default();
        let Some(subs) = key.and_then(|k| self.composites.get(&k)) else { return r };
        for &(kind, sid) in subs {
            match kind {
                SubKind::Particle => r.particles.extend(self.particles.get(&sid).cloned()),
                SubKind::Fxd => r.fxd.extend(self.fxd.get(&sid).cloned()),
                SubKind::Light => r.lights.extend(self.lights.get(&sid).cloned()),
                SubKind::Mesh => r.meshes.extend(self.meshes.get(&sid).cloned()),
                SubKind::Decal => r.decals.extend(self.decals.get(&sid).cloned()),
                SubKind::Sound => r.sounds.push(sid),
                SubKind::Other => {}
            }
        }
        r
    }

    /// L'effet composite de ce nom existe-t-il ?
    pub fn has_composite(&self, name: &str) -> bool {
        self.composite_names.contains_key(&name.to_ascii_lowercase())
    }

    /// Ce que joue le projectile `name` (`Bullet_Light`…) quand il touche la matière `material`
    /// (`METAL`, `SNOW`… ; inconnue : celle par défaut).
    pub fn impact(&self, name: &str, material: &str) -> Resolved {
        let Some(m) = self.impacts.get(&name.to_ascii_lowercase()) else { return Resolved::default() };
        let id = m.get(&material.to_ascii_uppercase()).or_else(|| m.get("DEFAULT"));
        id.map(|&i| self.composite(Some(i), "")).unwrap_or_default()
    }

    /// Matières qui ont leur propre ligne pour ce projectile (les autres prennent `DEFAULT`).
    pub fn impact_materials(&self, name: &str) -> impl Iterator<Item = &str> {
        self.impacts.get(&name.to_ascii_lowercase()).into_iter().flat_map(|m| m.keys()).map(String::as_str)
    }

    /// Socket `bone` (minuscules) d'un modèle, s'il existe.
    pub fn find_socket(&self, models: &[&str], bone: &str) -> Option<Mat4> {
        models.iter().find_map(|m| self.sockets.get(&m.to_ascii_lowercase())?.get(bone)).copied()
    }

    /// Effet d'un `.adr` : composite, ou particules directes (`type="particle"`).
    pub fn actor_effect(&self, kind: &str, id: Option<u32>, name: &str) -> Resolved {
        if kind.eq_ignore_ascii_case("particle") {
            let mut r = Resolved::default();
            r.particles.extend(id.and_then(|i| self.particles.get(&i)).cloned());
            r
        } else if kind.eq_ignore_ascii_case("compositeEffect") {
            self.composite(id, name)
        } else {
            Resolved::default()
        }
    }

    /// Repère d'un os dans le modèle (socket d'`ActorSockets.xml`), identité s'il est inconnu.
    pub fn socket(&self, models: &[&str], bone: Option<&str>) -> Mat4 {
        let Some(b) = bone else { return Mat4::IDENTITY };
        models
            .iter()
            .find_map(|m| self.sockets.get(&m.to_ascii_lowercase()).and_then(|s| s.get(b)))
            .copied()
            .unwrap_or(Mat4::IDENTITY)
    }
}

/// Effets d'un `.adr` : (type, id, nom) de chaque `<Effect>` de son `<EffectList>`.
pub fn adr_effects(adr: &[u8]) -> Vec<(String, Option<u32>, String)> {
    let text = String::from_utf8_lossy(adr);
    let Ok(doc) = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')) else { return Vec::new() };
    doc.descendants()
        .filter(|n| n.has_tag_name("Effect") && n.parent().is_some_and(|p| p.has_tag_name("EffectList")))
        .filter_map(|n| {
            let name = n.attribute("name").filter(|s| !s.is_empty())?;
            Some((n.attribute("type").unwrap_or("").to_string(), id(n), name.to_string()))
        })
        .collect()
}

/// Noms possibles du modèle d'un acteur dans `ActorSockets.xml` : l'acteur sans `.adr`, puis son
/// `.dme` sans `_LOD0.dme`.
pub fn socket_models(actor: &str, adr: &[u8]) -> Vec<String> {
    let mut v = vec![actor.trim_end_matches(".adr").trim_end_matches(".ADR").to_string()];
    if let Some(m) = forgelight::adr::Adr::parse(adr).ok().and_then(|a| a.base_model) {
        let l = m.to_ascii_lowercase();
        let cut = l.find("_lod").unwrap_or(l.len().saturating_sub(4));
        v.push(m[..cut].to_string());
    }
    v
}

/// Effet relancé au hasard autour de la caméra dans une zone de la carte (`RandomEffect`).
#[derive(Clone, Debug)]
pub struct RandomArea {
    pub center: Vec3,
    /// rayon horizontal de la zone (sphère, ou demi-diagonale d'une boîte)
    pub radius: f32,
    pub min_dist: f32,
    pub max_dist: f32,
    /// lancements par seconde. `MinFrequency` et `MaxFrequency` sont lus comme des secondes entre
    /// deux lancements : les rafales de neige d'Esamir (3 à 15) en feraient sinon neuf par seconde,
    /// un brouillard que les captures du jeu ne montrent pas.
    pub freq: f32,
    /// distances comptées depuis le centre de la zone (`AreaRelative`), pas depuis la caméra
    pub at_center: bool,
    pub in_front: bool,
    pub on_ground: bool,
    /// fichiers `.xml` joués (minuscules) et leur repère local
    pub effects: Vec<(String, Mat4)>,
}

/// Effet fixe d'une zone de la carte (`CompositeEffect`) : repère monde.
pub struct AreaEffect {
    pub world: Mat4,
    pub fx: Resolved,
}

/// Zones de la carte qui jouent des effets (`<Carte>Areas.xml`).
pub fn areas(game: &GameData, defs: &FxDefs, zone: &str) -> (Vec<AreaEffect>, Vec<RandomArea>) {
    let (mut fixed, mut random) = (Vec::new(), Vec::new());
    let Ok(raw) = game.read(&format!("{zone}Areas.xml")) else { return (fixed, random) };
    // fichier sans racine : plusieurs `<AreaDefinition>` à la suite
    let text = format!("<Areas>{}</Areas>", String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}'));
    let Ok(doc) = roxmltree::Document::parse(&text) else { return (fixed, random) };
    for a in doc.root_element().children().filter(|n| n.has_tag_name("AreaDefinition")) {
        let p1 = Vec3::new(f(a, "x1"), f(a, "y1"), f(a, "z1"));
        let (center, radius) = if a.attribute("shape") == Some("box") {
            let p2 = Vec3::new(f(a, "x2"), f(a, "y2"), f(a, "z2"));
            ((p1 + p2) * 0.5, ((p2 - p1) * Vec3::new(1.0, 0.0, 1.0)).length() * 0.5)
        } else {
            (p1, f(a, "radius"))
        };
        for p in a.children().filter(|n| n.has_tag_name("Property")) {
            let cid = p.attribute("CompositeEffectDefId").and_then(|v| v.trim().parse().ok());
            match p.attribute("type") {
                Some("CompositeEffect") => {
                    let fx = defs.composite(cid, "");
                    if fx.particles.is_empty() && fx.lights.is_empty() && fx.fxd.is_empty() {
                        continue;
                    }
                    let s = p.attribute("effectScale").and_then(|v| v.parse::<f32>().ok()).filter(|s| *s > 0.0).unwrap_or(1.0);
                    let off = Vec3::new(f(p, "effectLocOffsetX"), f(p, "effectLocOffsetY"), f(p, "effectLocOffsetZ"));
                    let rot = hpr(f(p, "effectRotationH"), f(p, "effectRotationP"), f(p, "effectRotationR"));
                    fixed.push(AreaEffect { world: Mat4::from_scale_rotation_translation(Vec3::splat(s), rot, p1 + off), fx });
                }
                Some("RandomEffect") => {
                    let fx = defs.composite(cid, "");
                    if fx.particles.is_empty() {
                        continue;
                    }
                    random.push(RandomArea {
                        center,
                        radius,
                        min_dist: f(p, "MinDistance"),
                        max_dist: f(p, "MaxDistance").max(1.0),
                        freq: 2.0 / (f(p, "MinFrequency") + f(p, "MaxFrequency")).max(0.2),
                        at_center: p.attribute("AreaRelative") == Some("1"),
                        in_front: p.attribute("OnlyPlaceInFrontOfCamera") == Some("1"),
                        on_ground: p.attribute("PlaceOnGround") == Some("1"),
                        effects: fx.particles.iter().map(|d| (d.file.to_ascii_lowercase(), d.local)).collect(),
                    });
                }
                _ => {}
            }
        }
    }
    (fixed, random)
}

