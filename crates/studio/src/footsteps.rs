//! Bruits de pas : quand un pied touche le sol, le son que le jeu donne à l'allure et à la matière.
//!
//! Le jeu marque les pas dans certaines animations (`Footsteps`, `LeftFoot`), mais ces marques
//! changent d'une arme à l'autre pour un même mouvement, et une danse, un import Mixamo ou une pose
//! faite à la main n'en ont pas. Un pas est donc lu sur le mouvement : la cheville redescend à sa
//! hauteur de repos après s'être levée. Sur les cycles de marche et de course du jeu, on trouve
//! ainsi un pas par pied et par cycle, gauche et droit en alternance.
//!
//! Les pieds sont relevés à des instants fixes ([`TICKS`] par seconde) et un pas ne dépend que des
//! relevés autour de lui : la lecture, par tranches, et l'export, d'un bloc, trouvent les mêmes.

use crate::fx::{self, defs::FxDefs};
use crate::gunfire;
use crate::relief::Footing;
use crate::scene::{Actor, Attachment, Scene};
use crate::sound::{Clip, Clips, Ear, Voice};
use crate::wake::WaterPlane;
use forgelight::GameData;
use glam::Vec3;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Relevés de la position des pieds par seconde.
const TICKS: f64 = 60.0;
/// Hauteur de la cheville au-dessus de son repos (m) : le pied s'est levé, puis frôle le sol.
const LIFTED: f32 = 0.06;
const NEAR: f32 = 0.02;
/// Relevés laissés au pied qui frôle le sol pour s'y poser.
const SETTLE: i64 = 4;
/// Durée maximale (relevés) d'un pied presque posé : au-delà, on ne cherche plus s'il s'est levé.
const LOOK_BACK: i64 = 180;
/// Relevés après le contact où se mesure l'allure.
const LOOK_AHEAD: i64 = 18;
/// Vitesse (m/s) à partir de laquelle il court (le jeu marche à 2 m/s, recule en courant à 3).
const RUN: f32 = 2.5;
/// La même, mesurée au pied quand il court sur place.
const RUN_ON_SPOT: f32 = 2.2;
/// Deux pieds posés à moins de tant de relevés : la fin d'un saut.
const TOGETHER: i64 = 4;
/// Durée (s) au-delà de laquelle un bruit de pas est fini.
const RING: f32 = 2.5;

/// Volume des pas par défaut (1 : celui du jeu, où une marche s'entend à peine).
pub const VOLUME: f32 = 2.0;

/// Lignes de la table des matières du jeu (voir [`FxDefs::impact`]).
const WALK_ROW: &str = "SFX_Footsteps_Walk";
const RUN_ROW: &str = "SFX_Footsteps";
const LAND_ROW: &str = "SFX_Footsteps_Land";

/// Sols que l'on peut choisir : nom du jeu et libellés (un par bruit).
pub const GROUNDS: [(&str, &str, &str); 9] = [
    ("METAL", "Métal", "Metal"),
    ("METAL_GRATE", "Grille métallique", "Metal grate"),
    ("DIRTLIGHTBROWN", "Terre ou sable", "Dirt or sand"),
    ("GRASS", "Herbe", "Grass"),
    ("ROCKGREY", "Roche", "Rock"),
    ("SNOW", "Neige", "Snow"),
    ("ICE", "Glace", "Ice"),
    ("WOOD", "Bois", "Wood"),
    ("WATERSHALLOW", "Eau peu profonde", "Shallow water"),
];

/// Sons de pas du jeu.
pub struct Steps {
    defs: Arc<FxDefs>,
    clips: Clips,
}

impl Steps {
    /// À lire hors du fil de l'interface.
    pub fn load(game: &GameData) -> Steps {
        let defs = fx::definitions(game);
        let table = &defs;
        let on = |row| table.impact_materials(row).flat_map(move |m| table.impact(row, m).sounds);
        let soldier = [WALK_ROW, RUN_ROW, LAND_ROW].into_iter().flat_map(on);
        let max = ["TR", "NC", "VS"].into_iter().flat_map(|f| [Gait::Walk, Gait::Run, Gait::Land].map(|g| max_event(&defs, f, g))).flatten();
        let ids: BTreeSet<u32> = soldier.chain(max).collect();
        let files: BTreeSet<&str> = ids.iter().flat_map(|i| defs.sounds.files(*i)).collect();
        let clips = files
            .into_iter()
            .filter_map(|f| match game.read(f).and_then(|d| forgelight::fsb::decode(&d)) {
                Ok(s) => Some((f.to_string(), Arc::new(Clip::from(s)))),
                Err(e) => {
                    eprintln!("pas : son {f} : {e:#}");
                    None
                }
            })
            .collect();
        Steps { defs, clips }
    }

    fn events(&self, who: &Walker, gait: Gait, ground: &str) -> Vec<u32> {
        if let Some(f) = who.max {
            return max_event(&self.defs, f, gait).into_iter().collect();
        }
        let row = match gait {
            Gait::Walk => WALK_ROW,
            Gait::Run => RUN_ROW,
            Gait::Land => LAND_ROW,
        };
        self.defs.impact(row, ground).sounds
    }
}

/// Bruit de pas d'un MAX : le sien, quel que soit le sol (le NC n'a que celui de la course).
fn max_event(defs: &FxDefs, faction: &str, gait: Gait) -> Option<u32> {
    let names = match gait {
        Gait::Walk => ["WALK", "RUN"],
        Gait::Run => ["RUN", "WALK"],
        Gait::Land => ["LAND", "RUN"],
    };
    names.iter().find_map(|n| defs.sounds.find(&format!("FS_{n}_MAX_{faction}")))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gait {
    Walk,
    Run,
    /// les deux pieds à la fois, après un saut
    Land,
}

/// Le sol sous les pieds.
pub struct Floor<'a> {
    /// décor affiché : son relief et sa carte ; sinon la grille, à y = 0
    pub decor: Option<(Footing, String)>,
    pub water: &'a [WaterPlane],
    /// matière imposée (nom du jeu) ; vide : selon le décor
    pub material: &'a str,
}

impl Floor<'_> {
    /// Hauteur du sol sous un point ; `feet` : hauteur des pieds du personnage.
    fn height(&self, p: Vec3, feet: f32) -> Option<f32> {
        match &self.decor {
            Some((f, _)) => f.ground_y(p.x, p.z, feet),
            None => Some(0.0),
        }
    }

    /// Matière sous un pied posé en `p` : celle de l'objet ou de la case du terrain qui le porte.
    fn material(&self, p: Vec3) -> String {
        if !self.material.is_empty() {
            return self.material.into();
        }
        let Some((f, zone)) = &self.decor else { return GROUNDS[0].0.into() };
        if crate::wake::water_level(self.water, glam::Vec2::new(p.x, p.z), p.y).is_some_and(|y| y > p.y + 0.01) {
            return "WATERSHALLOW".into();
        }
        f.underfoot(p).map_or(gunfire::ground_material(zone).into(), |hit| gunfire::table_material(&hit, zone))
    }
}

/// Un personnage qui peut marcher.
struct Walker {
    id: u64,
    ankles: [usize; 2],
    /// empire d'un MAX
    max: Option<&'static str>,
}

impl Walker {
    fn of(scene: &Scene, a: &Actor) -> Option<Walker> {
        if matches!(a.attachment, Some(Attachment::BoneMerge { .. })) || !a.is_soldier() {
            return None;
        }
        let ankles = [a.bone_index("L_ANKLE")?, a.bone_index("R_ANKLE")?];
        let parts: Vec<&Actor> = std::iter::once(a).chain(scene.descendants(a.id).into_iter().filter_map(|d| scene.actor(d))).collect();
        if !parts.iter().any(|p| p.visible) {
            return None;
        }
        let max = parts.iter().map(|p| p.asset.to_ascii_uppercase()).filter(|n| n.starts_with("ARMOR") && n.contains("_MAX"));
        // le modèle commun aux trois empires ne dit pas lequel : TR à défaut d'une pièce qui le dise
        let max = max.map(|n| ["NC", "VS", "TR"].into_iter().find(|f| n.contains(&format!("_{f}_")))).reduce(|a, b| a.or(b));
        Some(Walker { id: a.id, ankles, max: max.map(|f| f.unwrap_or("TR")) })
    }
}

/// Y a-t-il quelqu'un dont entendre les pas ?
pub fn anyone(scene: &Scene) -> bool {
    scene.actors.iter().any(|a| Walker::of(scene, a).is_some())
}

/// Un pied à un instant.
#[derive(Clone, Copy, Debug)]
struct Foot {
    pos: Vec3,
    /// hauteur au-dessus du repos (m) ; infinie hors du sol connu
    height: f32,
}

/// Les deux pieds et la racine d'un personnage à un instant.
#[derive(Clone, Copy, Debug)]
struct Stance {
    feet: [Foot; 2],
    root: Vec3,
}

/// Instant où se pose un pied qui frôle le sol pour la première fois au relevé `k`, s'il s'était
/// levé avant ; `h` : hauteur du pied à un relevé.
fn touch(k: i64, h: &mut impl FnMut(i64) -> f32) -> Option<i64> {
    if h(k) >= NEAR || h(k - 1) < NEAR {
        return None;
    }
    let lifted = (1..LOOK_BACK).map(|i| h(k - i)).take_while(|v| *v >= NEAR).any(|v| v > LIFTED && v.is_finite());
    lifted.then(|| (k..k + SETTLE).find(|&j| h(j) <= 0.0).unwrap_or(k + SETTLE))
}

/// Un pas : relevé, pied, allure.
type Step = (i64, usize, Gait);

/// Pas posés du relevé `from` au relevé `to` (exclu).
fn steps(from: i64, to: i64, at: &mut impl FnMut(i64) -> Stance) -> Vec<Step> {
    // un peu plus large, pour reconnaître les pieds posés ensemble
    let mut feet: [Vec<i64>; 2] = Default::default();
    for (s, out) in feet.iter_mut().enumerate() {
        let mut h = |k: i64| at(k).feet[s].height;
        out.extend((from - TOGETHER - SETTLE..to + TOGETHER).filter_map(|k| touch(k, &mut h)));
    }
    let mut out = Vec::new();
    for s in 0..2 {
        for &k in &feet[s] {
            let other = feet[1 - s].iter().find(|&&o| (o - k).abs() <= TOGETHER);
            if k < from || k >= to || other.is_some_and(|&o| (o, 1 - s) < (k, s)) {
                continue;
            }
            out.push((k, s, if other.is_some() { Gait::Land } else { gait(k, s, at) }));
        }
    }
    out.sort_by_key(|s| (s.0, s.1));
    out
}

/// Marche ou course, au pas posé au relevé `k`. S'il se déplace, sa vitesse le dit ; sur place, celle
/// de ses pieds, qui glissent sous lui.
fn gait(k: i64, foot: usize, at: &mut impl FnMut(i64) -> Stance) -> Gait {
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let speed = |v: Vec3, ticks: i64| flat(v).length() * TICKS as f32 / ticks as f32;
    let travel = speed(at(k + 8).root - at(k - 8).root, 16);
    let run = if travel >= 0.5 {
        travel >= RUN
    } else {
        let mut rel = |k: i64| at(k).feet[foot].pos - at(k).root;
        (0..LOOK_AHEAD - 5).any(|i| speed(rel(k + i + 6) - rel(k + i), 6) >= RUN_ON_SPOT)
    };
    if run { Gait::Run } else { Gait::Walk }
}

/// Relevés déjà faits, par personnage.
#[derive(Default)]
pub struct Trace(HashMap<(u64, i64), Stance>);

impl Trace {
    fn stance(&mut self, scene: &mut Scene, who: &Walker, floor: &Floor, k: i64, fps: f32) -> Stance {
        *self.0.entry((who.id, k)).or_insert_with(|| {
            let frame = (k as f64 / TICKS) as f32 * fps;
            let ankles = who.ankles;
            let read = scene.pose_at(who.id, frame, |a| {
                let rest = |b: usize| a.model.skeleton.bones[b].bind_world.w_axis.y * a.root_world.y_axis.length();
                (a.root_world.w_axis.truncate(), ankles.map(|b| (a.world[b].w_axis.truncate(), rest(b))))
            });
            let Some((root, feet)) = read else {
                return Stance { feet: [Foot { pos: Vec3::ZERO, height: f32::INFINITY }; 2], root: Vec3::ZERO };
            };
            let feet = feet.map(|(p, rest)| match floor.height(p, root.y) {
                Some(y) => Foot { pos: Vec3::new(p.x, y, p.z), height: p.y - y - rest },
                None => Foot { pos: p, height: f32::INFINITY },
            });
            Stance { feet, root }
        })
    }

    /// Tout relire (la scène ou le moment de la lecture a changé).
    pub fn clear(&mut self) {
        self.0.clear();
    }

    fn keep(&mut self, ticks: std::ops::RangeInclusive<i64>) {
        self.0.retain(|(_, k), _| ticks.contains(k));
    }
}

/// Bruits des pas posés de l'image `from` à l'image `to` (exclue), comme
/// [`crate::gunfire::sounds_between`]. `trace` garde les relevés d'une tranche à la suivante.
#[allow(clippy::too_many_arguments)]
pub fn sounds_between(scene: &mut Scene, lib: &Steps, floor: &Floor, trace: &mut Trace, from: f32, to: f32, fps: f32, ear: impl Fn(&Scene, f32) -> Ear) -> Vec<Voice> {
    let fps = fps.max(1.0);
    let tick = |frame: f32| (frame as f64 / fps as f64 * TICKS).ceil() as i64;
    let (from, to) = (tick(from), tick(to));
    let walkers: Vec<Walker> = scene.actors.iter().filter_map(|a| Walker::of(scene, a)).collect();
    let mut out = Vec::new();
    for w in &walkers {
        for (k, foot, gait) in steps(from, to, &mut |k| trace.stance(scene, w, floor, k, fps)) {
            let pos = trace.stance(scene, w, floor, k, fps).feet[foot].pos;
            let secs = k as f64 / TICKS;
            let ear = ear(scene, secs as f32 * fps);
            for (i, id) in lib.events(w, gait, &floor.material(pos)).into_iter().enumerate() {
                let seed = w.id << 40 ^ (k as u64) << 4 ^ (foot as u64) << 3 ^ i as u64;
                lib.defs.sounds.play(&lib.clips, id, secs, pos, &ear, seed, &mut out);
            }
        }
    }
    // les relevés plus loin datent d'avant un retour en arrière : la scène a pu changer depuis
    trace.keep(from - LOOK_BACK - LOOK_AHEAD..=to + LOOK_AHEAD + TOGETHER + SETTLE);
    out
}

/// Image d'où prendre les bruits de pas qui résonnent encore à l'image `frame`.
pub fn ringing(frame: f32, fps: f32) -> f32 {
    frame - RING * fps.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relief::{Object, Relief, Soil, SolidMesh};

    /// Marche régulière : chaque pied levé la moitié du temps, l'autre décalé d'un demi-cycle.
    fn walker(period: f32, speed: f32, moving: bool, together: bool) -> impl FnMut(i64) -> Stance {
        move |k| {
            let t = k as f32 / TICKS as f32 / period;
            let root = Vec3::Z * if moving { t * period * speed } else { 0.0 };
            let foot = |shift: f32| {
                let p = (t + shift).rem_euclid(1.0);
                // levé de 0 à 0,5 en passant devant, posé ensuite en reculant sous le corps
                let along = if p < 0.5 { p * 4.0 - 1.0 } else { 3.0 - p * 4.0 };
                let lift = if p < 0.5 { (p * std::f32::consts::TAU).sin() * 0.12 } else { -0.005 };
                Foot { pos: root + Vec3::Z * along * speed * period / 4.0, height: lift }
            };
            Stance { feet: [foot(0.0), foot(if together { 0.0 } else { 0.5 })], root }
        }
    }

    #[test]
    fn one_step_per_foot_and_cycle() {
        let found = steps(0, 240, &mut walker(1.0, 2.0, true, false));
        let feet: Vec<usize> = found.iter().map(|s| s.1).collect();
        assert_eq!(feet, [1, 0, 1, 0, 1, 0, 1, 0]);
        assert!(found.iter().all(|s| s.2 == Gait::Walk));
        // posé à la moitié du cycle, à 2 relevés près
        assert!((found[1].0 - 30).abs() <= 2, "{found:?}");
    }

    #[test]
    fn runs_are_told_from_walks_even_on_the_spot() {
        for moving in [true, false] {
            let gait = |period, speed| steps(60, 180, &mut walker(period, speed, moving, false)).iter().map(|s| s.2).collect::<Vec<_>>();
            assert!(gait(1.0, 2.0).iter().all(|g| *g == Gait::Walk), "{moving}");
            let run = gait(0.66, 4.0);
            assert!(run.len() >= 5 && run.iter().all(|g| *g == Gait::Run), "{moving} {run:?}");
        }
    }

    #[test]
    fn both_feet_at_once_are_one_landing() {
        let found = steps(0, 120, &mut walker(1.0, 0.0, false, true));
        assert_eq!(found.iter().map(|s| (s.1, s.2)).collect::<Vec<_>>(), [(0, Gait::Land); 2]);
    }

    #[test]
    fn standing_and_shuffling_are_silent() {
        let mut still = |k: i64| {
            let sway = (k as f32 * 0.1).sin() * 0.04;
            Stance { feet: [Foot { pos: Vec3::ZERO, height: sway }; 2], root: Vec3::ZERO }
        };
        assert!(steps(0, 600, &mut still).is_empty());
    }

    /// Toutes les marches et courses du jeu : gauche et droit en alternance, à la bonne allure, et
    /// chaque sol a un bruit.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn game_cycles_are_heard() {
        use crate::clips::DecodedClip;
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let t0 = std::time::Instant::now();
        let lib = Steps::load(&game);
        println!("{} sons lus en {:?}", lib.clips.len(), t0.elapsed());
        let soldier = |max| Walker { id: 0, ankles: [0; 2], max };
        for g in [Gait::Walk, Gait::Run, Gait::Land] {
            for (m, ..) in GROUNDS {
                let n: Vec<_> = lib.events(&soldier(None), g, m).iter().map(|&i| lib.defs.sounds.name(i).unwrap_or("?").to_string()).collect();
                println!("{g:?} {m} : {n:?}");
                assert!(!n.is_empty());
            }
            // toute matière du décor s'entend, avec l'un des bruits que propose le menu
            let offered = GROUNDS.map(|m| lib.events(&soldier(None), g, m.0));
            for m in gunfire::MATERIALS.iter().map(|m| m.0).chain(["DEFAULT"]) {
                let sound = lib.events(&soldier(None), g, m);
                assert!(offered.contains(&sound), "{g:?} {m}");
                assert!(sound.iter().all(|&i| lib.defs.sounds.files(i).iter().any(|f| lib.clips.contains_key(*f))), "{g:?} {m}");
            }
            for f in ["TR", "NC", "VS"] {
                assert_eq!(lib.events(&soldier(Some(f)), g, "METAL").len(), 1, "MAX {f} {g:?}");
            }
        }
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let m = game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap();
        let sk = &m.skeleton;
        let ankles = ["L_ANKLE", "R_ANKLE"].map(|n| sk.bones.iter().position(|b| b.name == n).unwrap());
        let (mut clips, mut odd, mut wrong, mut all) = (0, Vec::new(), [0; 2], [0; 2]);
        for c in net.main_clips() {
            let kind = c.name.split('_').nth(2).unwrap_or("").to_string();
            let run = kind.starts_with("Run") || kind.starts_with("Sprint");
            if !c.name.ends_with("_Full") || !(run || kind.starts_with("Walk") || kind.starts_with("CrouchWalk")) || c.duration < 0.4 {
                continue;
            }
            let Ok(d) = DecodedClip::decode(&net, c) else { continue };
            let end = d.root_delta_at(d.duration()).translation;
            if crate::walk::jitter(&d) > 0.02 || end.length() < 0.5 {
                continue;
            }
            clips += 1;
            // sur place, puis avec son déplacement
            for (i, travel) in [0.0, 1.0].into_iter().enumerate() {
                let mut seen: HashMap<i64, Stance> = HashMap::new();
                let mut at = |k: i64| {
                    *seen.entry(k).or_insert_with(|| {
                        let t = k as f32 / TICKS as f32;
                        let (cycle, t) = (t.div_euclid(d.duration()), t.rem_euclid(d.duration()));
                        let mut pose = sk.rest_pose();
                        d.add_pose(sk, t, &mut pose);
                        let root = glam::Mat4::from_translation((d.root_delta_at(t).translation + end * cycle) * travel);
                        let w = sk.world_matrices(&pose, root);
                        let feet = ankles.map(|b| {
                            let p = w[b].w_axis.truncate();
                            Foot { pos: p, height: p.y - sk.bones[b].bind_world.w_axis.y }
                        });
                        Stance { feet, root: root.w_axis.truncate() }
                    })
                };
                let found = steps(0, 600, &mut at);
                if found.len() < 10 || found.windows(2).any(|w| w[0].1 == w[1].1) {
                    odd.push((c.name.clone(), travel, found.iter().map(|s| ["G", "D"][s.1]).collect::<String>()));
                }
                all[i] += found.len();
                wrong[i] += found.iter().filter(|s| s.2 != if run { Gait::Run } else { Gait::Walk }).count();
            }
        }
        println!("{clips} cycles, sans alternance : {odd:?}\nallure fausse, sur place {} / {}, en se déplaçant {} / {}", wrong[0], all[0], wrong[1], all[1]);
        assert!(clips > 100 && odd.is_empty());
        assert_eq!(wrong[1], 0);
        assert!(wrong[0] * 10 < all[0]);
    }

    /// Terrain à y = 0 (de la glace pour z < 0, rien de précisé ailleurs), dalle d'un bâtiment 1 m
    /// plus haut pour x > 0, en bois, puis sans matière précise pour x > 5.
    #[test]
    fn material_under_the_feet() {
        let square = |x0: f32, x1: f32, y: f32| [Vec3::new(x0, y, -9.0), Vec3::new(x1, y, -9.0), Vec3::new(x1, y, 9.0), Vec3::new(x0, y, 9.0)];
        let mut solids = SolidMesh::default();
        for (k, (x0, x1, material)) in [(0.0, 5.0, "WOOD"), (5.0, 9.0, "DEFAULT")].into_iter().enumerate() {
            let s = square(x0, x1, 101.0);
            solids.tris.extend([[s[0], s[2], s[1]], [s[0], s[3], s[2]]]);
            solids.owner.extend([k as u16; 2]);
            solids.objects.push(Object { asset: format!("{k}.adr"), material: Some(material.into()) });
        }
        let soil = Soil { names: vec!["ice".into()], tiles: HashMap::from([((-1, -1), vec![0; 4096])]), ..Default::default() };
        let terrain = (square(-9.0, 9.0, 100.0).to_vec(), vec![0, 1, 2, 0, 2, 3]);
        let relief = Arc::new(Relief::new(vec![(18.0, vec![terrain])], solids).unwrap().with_soil(soil));
        let decor = || Some((Footing { relief: relief.clone(), ground: 100.0, max_slope: 90.0 }, "Esamir".to_string()));
        let mut floor = Floor { decor: decor(), water: &[], material: "" };
        let (soil, slab) = (Vec3::new(-3.0, 0.0, 1.0), Vec3::new(3.0, 1.0, 1.0));
        assert!(floor.height(soil, 0.0).unwrap().abs() < 1e-3 && (floor.height(slab, 1.0).unwrap() - 1.0).abs() < 1e-3);
        // la glace que dit le jeu, la neige habituelle de la carte où il ne dit rien
        assert_eq!((floor.material(Vec3::new(-3.0, 0.0, -1.0)), floor.material(soil)), ("ICE".into(), "SNOW".into()));
        // sur la dalle : l'objet ; dessous : toujours le terrain
        assert_eq!((floor.material(slab), floor.material(slab - Vec3::Y)), ("WOOD".into(), "SNOW".into()));
        assert_eq!(floor.material(Vec3::new(7.0, 1.0, 1.0)), "DEFAULT");
        // hors du décor chargé : pas de sol, pas de pas
        assert_eq!(floor.height(Vec3::X * 50.0, 0.0), None);
        floor.material = "GRASS";
        assert_eq!(floor.material(soil), "GRASS");
        let studio = Floor { decor: None, water: &[], material: "" };
        assert_eq!((studio.height(soil, 0.0), studio.material(soil)), (Some(0.0), "METAL".into()));
    }

    /// Sur de vrais décors, partout où l'on peut poser le pied : la matière est celle que voit un
    /// rayon tiré d'en haut (celle des impacts), et la table des pas la connaît.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn real_places_have_their_materials() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let defs = fx::definitions(&game);
        let known: BTreeSet<&str> = defs.impact_materials(RUN_ROW).collect();
        for (zone, x, z) in [("Indar", -336.0, -866.0), ("Amerish", 128.0, 128.0), ("Esamir", 82.0, -2490.0), ("Hossin", 487.0, 2782.0)] {
            let settings = crate::decor::DecorSettings { zone: zone.into(), center: [x, z], radius: 150.0, ..Default::default() };
            let (a, b) = Default::default();
            let data = crate::decor::load(&game, &settings, &Default::default(), &a, &b).unwrap();
            let f = Footing { relief: data.relief.unwrap(), ground: data.settings.ground.unwrap(), max_slope: 90.0 };
            let floor = Floor { decor: Some((f.clone(), zone.into())), water: &[], material: "" };
            let (mut found, mut objects, mut apart, mut n) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new(), 0, 0);
            for (i, j, feet) in (-60..60).flat_map(|i| (-60..60).flat_map(move |j| [0.0, 4.0, 12.0].map(|y| (i, j, y)))) {
                let (x, z) = (i as f32 * 2.0 + 0.3, j as f32 * 2.0 + 0.7);
                let Some(y) = floor.height(Vec3::new(x, 0.0, z), feet) else { continue };
                let p = Vec3::new(x, y, z);
                let hit = f.underfoot(p).unwrap();
                assert!((hit.point.y - y).abs() < 2e-3, "{zone} {p} {hit:?}");
                let seen = f.ray_surface(p + Vec3::Y * 0.05, -Vec3::Y, 1.0);
                n += 1;
                if seen.is_none_or(|s| (s.object, s.material) != (hit.object.clone(), hit.material.clone())) {
                    apart += 1;
                }
                let m = floor.material(p);
                if let Some(o) = hit.object {
                    *objects.entry(format!("{m} {o}")).or_insert(0) += 1;
                }
                *found.entry(m).or_insert(0) += 1;
            }
            let strange: Vec<_> = found.keys().filter(|m| !known.contains(m.as_str())).collect();
            let mut objects: Vec<_> = objects.into_iter().map(|(o, n)| (n, o)).collect();
            objects.sort_by(|a, b| b.cmp(a));
            objects.truncate(12);
            println!("{zone} : {n} points, {apart} vus autrement, {found:?}, hors de la table {strange:?}\n  {objects:?}");
            assert!(n > 10_000 && found.len() >= 3 && apart * 100 < n);
        }
    }

    /// Un soldat qui marche tout seul d'une clé à l'autre, à plat puis sur des pentes : la lecture et
    /// l'export entendent les mêmes pas, et la pente n'en fait pas manquer.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn walks_across_a_scene() {
        use crate::anim::Interp;
        use forgelight::Transform;
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let lib = Steps::load(&game);
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let gaits = Arc::new(crate::walk::Gaits::load(&net, "Rifle").unwrap());
        let ear = Ear::of(&crate::camera::ViewParams { eye: Vec3::new(3.0, 1.0, 0.0), target: Vec3::Y, fov_deg: 50.0 });
        let model = Arc::new(game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap());
        for (speed, name) in [(1.6, "fs_walk"), (4.0, "fs_run")] {
            let mut counts = Vec::new();
            for tilt in [None, Some(0.0), Some(0.2), Some(-0.35)] {
                let mut scene = Scene::default();
                let id = scene.add("Armor_TR_Male_HeavyAssault_Base.adr", model.clone());
                for (f, z) in [(0, -2.5 * speed), (150, 2.5 * speed)] {
                    let t = Transform { translation: Vec3::new(0.0, tilt.unwrap_or(0.0) * z, z), ..Transform::IDENTITY };
                    scene.actor_mut(id).unwrap().anim.root.set_key(crate::anim::Key::new(f, &t, Interp::Linear));
                }
                scene.walking = Some(crate::walk::Walking { gaits: gaits.clone(), fps: 30.0 });
                let decor = tilt.map(|a| {
                    let p = |x: f32, z: f32| Vec3::new(x, a * z + 100.0, z);
                    let corners = vec![p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0)];
                    let relief = crate::relief::Relief::new(vec![(40.0, vec![(corners, vec![0, 1, 2, 0, 2, 3])])], Vec::new()).unwrap();
                    (Footing { relief: Arc::new(relief), ground: 100.0, max_slope: 35.0 }, "Amerish".to_string())
                });
                scene.ground = decor.as_ref().map(|d| d.0.clone());
                let floor = Floor { decor, water: &[], material: "" };
                let heard = |scene: &mut Scene, trace: &mut Trace, from: f32, to: f32| {
                    let v = sounds_between(scene, &lib, &floor, trace, from, to, 30.0, |_, _| ear);
                    v.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>()
                };
                let mut whole = heard(&mut scene, &mut Trace::default(), 0.0, 180.0);
                let mut trace = Trace::default();
                heard(&mut scene, &mut trace, ringing(0.0, 30.0), 0.0);
                let t0 = std::time::Instant::now();
                let mut slices: Vec<String> = (0..360).flat_map(|i| heard(&mut scene, &mut trace, i as f32 * 0.5, (i + 1) as f32 * 0.5)).collect();
                let cost = t0.elapsed() / 360;
                whole.sort();
                slices.sort();
                assert_eq!(whole, slices);
                let mut at = |k| {
                    let w = Walker::of(&scene, scene.actor(id).unwrap()).unwrap();
                    trace.stance(&mut scene, &w, &floor, k, 30.0)
                };
                let found = steps(0, 360, &mut at);
                println!("{speed} m/s, pente {tilt:?} : {} voix, {cost:?} par image, pas {found:?}", whole.len());
                assert!(found.windows(2).all(|w| w[0].1 != w[1].1), "{name} {tilt:?}");
                // le pied qui se pose à l'arrêt (relevé 300) ne court plus
                assert!(found.iter().filter(|s| s.0 < 300).all(|s| (s.2 == Gait::Run) == (name == "fs_run")));
                counts.push(found.len());
            }
            assert!(counts.iter().all(|c| c.abs_diff(counts[0]) <= 1 && *c >= 7), "{counts:?}");
        }
    }

    #[test]
    fn slices_find_the_same_steps() {
        let whole = steps(0, 300, &mut walker(0.7, 3.0, true, false));
        let slices: Vec<Step> = (0..100).flat_map(|i| steps(i * 3, i * 3 + 3, &mut walker(0.7, 3.0, true, false))).collect();
        assert!(whole.len() > 10);
        assert_eq!(whole, slices);
    }
}
