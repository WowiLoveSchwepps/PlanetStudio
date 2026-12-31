//! Lancers de grenades : le geste du soldat, le vol en cloche, les rebonds et l'explosion.
//!
//! Un lancer est un tir comme les autres sur la piste de la timeline ([`Burst`], avec un [`Throw`]) :
//! une seule clé, et tout le reste en est déduit. Un rebond dépend du précédent : la trajectoire
//! entière est donc calculée d'un coup ([`fly`]), gardée tant que rien de ce qui la détermine ne
//! change ([`Flights`]), et chaque image y lit la place de la grenade. La vue, les photos et les
//! vidéos montrent ainsi la même chose, dans n'importe quel ordre.
//!
//! Ce qui vient du jeu : le geste (`Male_…_Grenade_Fire…` du réseau `ThirdPerson.mrn`, la main droite
//! lâche la grenade à [`RELEASE`]), les effets et les bruits, et par l'API publique du jeu la vitesse
//! ([`Kind::speed`]), le frottement de l'air ([`DRAG`]), la pesanteur et la mèche de chaque sorte, et
//! ce qui la fait partir. Le lien entre un modèle et son effet n'est dans aucune table lisible : il est
//! déduit de son nom ([`Kind::of`]). Les rebonds sont des valeurs de ce module.

use crate::clips::{BlendMode, BlendOptions, BodyPart, DecodedClip};
use crate::gunfire::{Burst, Place};
use crate::hits;
use crate::loadout::{self, Stance};
use crate::scene::{Actor, Scene};
use forgelight::{Skeleton, Transform};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// Instant (s) du geste où la main lâche la grenade.
pub const RELEASE: f32 = 0.5;
/// Instant (s) du geste où la main, derrière la hanche, a pris la grenade à la ceinture.
pub const GRAB: f32 = 0.2;
/// Fondus (s) du geste avec la pose du soldat, au début et à la fin.
const FADE: [f32; 2] = [0.1, 0.25];
/// Fondu (s) entre les deux animations du geste, qui ne se raccordent pas.
const JOIN: f32 = 0.12;
/// Main gauche à plus de cette distance (m) de l'arme : elle ne la tient pas.
const OFF_THE_GUN: f32 = 0.6;

/// Frottement de l'air : part de la vitesse perdue par seconde.
const DRAG: f32 = 0.1;
const GRAVITY: f32 = 9.81;

/// Pas (s) de la trajectoire.
const STEP: f32 = 1.0 / 60.0;
/// Vitesse (m/s) vers la surface sous laquelle un choc ne s'entend pas.
const QUIET: f32 = 0.4;
/// Vitesse (m/s) de rebond sous laquelle la grenade ne décolle plus : elle roule.
const ROLLS: f32 = 0.5;
/// Frottement d'un choc et du roulement, sur un sol dur.
const SCRAPE: f32 = 0.35;
const ROLLING: f32 = 0.4;
/// Hauteur (m) sous une grenade en l'air où l'explosion touche encore le sol.
const NEAR_GROUND: f32 = 1.5;
/// Attente (s) la plus longue du premier choc ou de l'arrêt au sol.
const WAIT: f32 = 30.0;
/// Profondeur (m) sous le terrain dont une grenade ressort. Plus bas, elle est dans une salle souterraine.
const SUNK: f32 = 0.15;
/// Plus petite avance (s) d'un pas arrêté par un choc : le temps passe toujours.
const LEAST: f32 = 0.05 * STEP;
/// Une grenade qui touche quelque chose sans avoir bougé de tant (m) en tant de temps (s) est coincée,
/// dans une fissure ou un creux par exemple.
const WEDGED: (f32, f32) = (0.01, 0.3);

/// Angle proposé au-dessus de la ligne de visée (degrés).
pub const LOFT: f32 = 30.0;
/// Rebond proposé : part de la vitesse rendue par un sol dur.
pub const BOUNCE: f32 = 0.35;

/// Ce qui fait partir une grenade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    /// le bout de la mèche
    Fuse,
    /// le premier choc
    Contact,
    /// l'arrêt au sol
    Rest,
}

/// Lancer d'une grenade, au lieu d'une rafale : `Burst::weapon` est le lanceur, `Burst::target` le
/// premier point de chute, `Burst::recoil` à 0 un départ sans geste.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Throw {
    /// modèle lancé si le soldat n'a pas déjà une grenade en main droite
    pub grenade: String,
    /// angle du départ au-dessus de la ligne de visée (degrés)
    pub loft: f32,
    /// part de la vitesse rendue par un sol dur
    pub bounce: f32,
    /// secondes après le lâcher (rien : la mèche du jeu), pour [`Trigger::Fuse`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuse: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Trigger>,
    /// durée (s) d'un nuage ou d'un champ
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stays: Option<f32>,
}

impl Throw {
    pub fn new(grenade: &str) -> Throw {
        Throw { grenade: grenade.into(), loft: LOFT, bounce: BOUNCE, fuse: None, trigger: None, stays: None }
    }
    /// Temps (s) après lequel elle part de toute façon.
    pub fn fuse(&self, k: &Kind) -> f32 {
        match self.trigger(k) {
            Trigger::Fuse => self.fuse.unwrap_or(k.fuse).max(0.0),
            Trigger::Contact | Trigger::Rest => WAIT,
        }
    }
    pub fn trigger(&self, k: &Kind) -> Trigger {
        self.trigger.unwrap_or(k.trigger)
    }
    /// Temps (s) que dure l'effet, la grenade encore là ; 0 : elle disparaît en explosant.
    pub fn stays(&self, k: &Kind) -> f32 {
        if k.stays > 0.0 { self.stays.unwrap_or(k.stays).max(0.1) } else { 0.0 }
    }
}

/// Effet d'une grenade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blast {
    /// arme de jet : elle reste où elle s'est plantée
    Nothing,
    /// éclats, selon la surface
    Frag,
    /// effet composite du jeu
    Named(&'static str),
    /// ligne de la table des impacts : projectile et matière
    Table(&'static str, &'static str),
}

/// Une sorte de grenade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// mèche (s), pour [`Trigger::Fuse`]
    pub fuse: f32,
    pub trigger: Trigger,
    /// durée (s) de l'effet d'un nuage ou d'un champ (0 : une explosion)
    pub stays: f32,
    /// se colle à ce qu'elle touche
    pub sticky: bool,
    /// pesanteur (m/s²)
    pub gravity: f32,
    /// vitesse (m/s) du jeu, qu'un soldat ne dépasse pas
    pub speed: f32,
    pub blast: Blast,
    /// laisse une brûlure au sol
    pub scorch: bool,
    /// bruits joués à la place de ceux de l'effet
    pub sounds: &'static [&'static str],
}

const FRAG: Kind = Kind {
    fuse: 4.0,
    trigger: Trigger::Fuse,
    stays: 0.0,
    sticky: false,
    gravity: GRAVITY,
    speed: 32.0,
    blast: Blast::Frag,
    scorch: true,
    sounds: &[],
};

impl Kind {
    /// D'après le nom du modèle (`Weapon_TR_HandGrenade001.adr`).
    pub fn of(asset: &str) -> Kind {
        let l = asset.to_ascii_lowercase();
        let has = |s: &str| l.contains(s);
        // (elles pèsent trois fois plus dans le jeu)
        const HEAVY: f32 = 3.0 * GRAVITY;
        // ce qui part au choc y a sa propre pesanteur
        const BALLISTIC: f32 = 11.0;
        let clean = Kind { scorch: false, ..FRAG };
        let field = |name, stays| Kind { trigger: Trigger::Rest, stays, gravity: HEAVY, blast: Blast::Named(name), ..clean };
        if has("throwing") {
            Kind { trigger: Trigger::Rest, sticky: true, speed: 40.0, blast: Blast::Nothing, ..clean }
        } else if has("waterballoon") {
            Kind {
                trigger: Trigger::Contact,
                fuse: 3.0,
                gravity: BALLISTIC,
                blast: Blast::Table("Explosion_1m", "WATER"),
                sounds: &["Explo_Grenade_Waterballoon"],
                ..clean
            }
        } else if has("healgrenade") {
            field("PFX_Heal_Grenade_Blast", 20.0)
        } else if has("repairing") {
            field("PFX_Repair_Grenade_Blast", 14.0)
        } else if has("resurrection") {
            Kind { fuse: 6.0, blast: Blast::Named("PFX_Revive_Grenade_Blast"), ..clean }
        } else if has("thick") {
            Kind { gravity: GRAVITY, ..field("PFX_Impact_SmokeGrenade", 12.0) }
        } else if has("_gas") {
            Kind { gravity: GRAVITY, ..field("PFX_Impact_SmokeGrenade_Short", 6.0) }
        } else if has("_thin") {
            Kind { gravity: GRAVITY, ..field("SFX_Decoy_Grenade_TR", 8.0) }
        } else if has("concussion") {
            Kind { fuse: 3.0, gravity: HEAVY, blast: Blast::Named("PFX_Impact_Explosion_Concussion_Grenade"), ..clean }
        } else if has("_emp") {
            Kind { trigger: Trigger::Contact, blast: Blast::Named("PFX_EMP_Grenade_Blast"), ..clean }
        } else if has("_flash") {
            Kind { fuse: 5.0, blast: Blast::Named("PFX_Explosion_Flash_Grenade"), ..clean }
        } else if has("molotov") {
            Kind { blast: Blast::Named("Explosion_Incendiary_2.5m"), ..FRAG }
        } else if has("impulse") {
            Kind {
                trigger: Trigger::Contact,
                gravity: BALLISTIC,
                blast: Blast::Named("Explosion_Disruptor_2.5m"),
                sounds: &["Explo_Grenade_Impulse_Blast"],
                ..clean
            }
        } else if has("antivehicle") {
            // (cet effet-là n'a pas de bruit à lui)
            Kind { blast: Blast::Named("PFX_Impact_Explosion_AntiTank_Grenade_Rock"), sounds: &["Explo_Grenade_Blast_Concrete"], ..FRAG }
        } else if has("pumpkin") {
            Kind { blast: Blast::Named("PFX_Impact_ExplosionGround_PumpkinGrenade"), ..FRAG }
        } else if has("sticky") || has("halloween") {
            Kind { sticky: true, ..FRAG }
        } else if has("_vs_") {
            Kind { blast: Blast::Named("PFX_Explosion_PlasmaGrenade01"), ..FRAG }
        } else {
            FRAG
        }
    }

    /// Effets composites possibles, et celui d'une matière.
    pub fn composite(&self, material: &str) -> Option<&'static str> {
        match self.blast {
            Blast::Nothing | Blast::Table(..) => None,
            Blast::Named(n) => Some(n),
            Blast::Frag => Some(frag_on(material)),
        }
    }
}

/// Marque du jeu (table des impacts) que laisse une grenade sur une matière ; rien sur l'eau. Ses
/// effets ne la nomment pas : elle est choisie d'après son nom.
pub fn scorch_on(material: &str) -> Option<&'static str> {
    let m = material.to_ascii_uppercase();
    match m.as_str() {
        "FORCEFIELD" => None,
        _ if m.starts_with("WATER") => None,
        "SNOW" => Some("Explosion_Snow_sm"),
        _ => Some("Scorch_Explosion_Grenade"),
    }
}

/// Explosion à fragmentation sur une matière : le jeu en a cinq.
fn frag_on(material: &str) -> &'static str {
    let m = material.to_ascii_uppercase();
    match m.as_str() {
        "GRASS" => "PFX_Impact_Explosion_FragGrenade_Grass",
        _ if m.starts_with("DIRT") || m.starts_with("SAND") || m.starts_with("WATER") => "PFX_Impact_Explosion_FragGrenade_Dirt",
        "SNOW" | "FLESH" | "CACTUS" => "PFX_Impact_Explosion_FragGrenade_Dirt",
        "ICE" | "BARNACLESBROWN" => "PFX_Impact_Explosion_FragGrenade_Rock",
        _ if m.starts_with("ROCK") => "PFX_Impact_Explosion_FragGrenade_Rock",
        "WOOD" => "PFX_Impact_Explosion_FragGrenade_Concrete",
        _ => "PFX_Impact_Explosion_FragGrenade_Metal",
    }
}

/// Grenade à fragmentation d'une faction.
pub fn standard(faction: &str) -> String {
    match faction {
        "TR" | "NC" | "VS" => format!("Weapon_{faction}_HandGrenade001.adr"),
        _ => "Weapon_Common_Grenade_NSOfrag01.adr".into(),
    }
}

/// Ce que rend un sol à la grenade qui le frappe, par rapport à un sol dur.
fn firmness(material: &str) -> f32 {
    let m = material.to_ascii_uppercase();
    match m.as_str() {
        "SNOW" | "FLESH" => 0.35,
        "GRASS" | "CACTUS" => 0.65,
        _ if m.starts_with("SAND") => 0.45,
        _ if m.starts_with("DIRT") => 0.7,
        _ if m.starts_with("WATER") => 0.1,
        _ => 1.0,
    }
}

/// Encombrement d'un modèle de grenade, dans son repère.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub center: Vec3,
    pub half: Vec3,
}

impl Shape {
    pub fn of(lo: Vec3, hi: Vec3) -> Shape {
        let half = ((hi - lo) * 0.5).max(Vec3::splat(0.005));
        Shape { center: (lo + hi) * 0.5, half }
    }

    /// Axes du plus court au plus long.
    fn axes(&self) -> [(f32, Vec3); 3] {
        let mut a = [(self.half.x, Vec3::X), (self.half.y, Vec3::Y), (self.half.z, Vec3::Z)];
        a.sort_by(|a, b| a.0.total_cmp(&b.0));
        a
    }

    /// Rayon (m) de la boule qui la représente dans les chocs : son épaisseur, pas sa longueur.
    fn radius(&self) -> f32 {
        self.axes()[1].0.min(0.12)
    }

    /// Couchée sur une surface de normale `n`, en tournant le moins possible depuis `q` ; et la
    /// hauteur de son centre. Un disque se pose à plat, le reste sur son flanc.
    fn lying(&self, q: Quat, n: Vec3) -> (Quat, f32) {
        let [thin, middle, long] = self.axes();
        if thin.0 < 0.5 * middle.0 {
            let up = q * thin.1;
            let up = if up.dot(n) < 0.0 { -up } else { up };
            return ((Quat::from_rotation_arc(up, n) * q).normalize(), thin.0);
        }
        let axis = q * long.1;
        let flat = (axis - n * axis.dot(n)).normalize_or(n.any_orthonormal_vector());
        ((Quat::from_rotation_arc(axis.normalize(), flat) * q).normalize(), self.radius())
    }
}

/// Un bout de chemin : `step` depuis `o`, parcouru de l'instant `t` à `t + h`.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    pub t: f32,
    pub h: f32,
    pub o: Vec3,
    pub step: Vec3,
    /// distance (m) où chercher encore, au-delà
    pub more: f32,
}

impl Sweep {
    fn dir(&self) -> Vec3 {
        self.step.normalize_or(Vec3::NEG_Y)
    }
    fn reach(&self) -> f32 {
        self.step.length() + self.more
    }
    /// Ce chemin rencontre une surface immobile à `t` mètres.
    fn meets(&self, t: f32, normal: Vec3, material: &str) -> Contact {
        let (dir, len) = (self.dir(), self.step.length());
        Contact { t, dir, len, point: self.o + dir * t, normal, drift: Vec3::ZERO, material: material.into(), body: None }
    }
}

/// Une surface sur le chemin.
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    /// distance (m) du départ à la surface, direction et longueur du chemin, vues de la surface : elle
    /// peut bouger aussi
    pub t: f32,
    pub dir: Vec3,
    pub len: f32,
    /// point touché, où il est au début du chemin
    pub point: Vec3,
    /// vers celui qui la touche
    pub normal: Vec3,
    /// vitesse (m/s) de la surface
    pub drift: Vec3,
    pub material: String,
    /// acteur touché
    pub body: Option<u64>,
}

impl Contact {
    /// Part du chemin (0 à 1) faite quand une boule de rayon `r` la touche ; rien si elle n'y arrive
    /// pas.
    fn reached(&self, r: f32) -> Option<f32> {
        // (sur une surface rasante, sa peau touche bien avant son centre)
        let at = (self.t - r / self.dir.dot(-self.normal).max(0.2)).max(0.0);
        (at <= self.len).then(|| at / self.len.max(1e-6))
    }
}

/// Place et orientation (monde) du centre de la grenade, `t` secondes après le lâcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub t: f32,
    pub p: Vec3,
    pub q: Quat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bounce {
    pub t: f32,
    /// centre de la grenade au moment du choc
    pub p: Vec3,
    /// vitesse (m/s) vers la surface
    pub speed: f32,
}

/// La surface sous une explosion.
#[derive(Clone, Debug, PartialEq)]
pub struct Under {
    pub point: Vec3,
    pub normal: Vec3,
    pub material: String,
    pub body: Option<u64>,
}

/// Trajectoire entière.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub steps: Vec<Step>,
    pub bounces: Vec<Bounce>,
    /// instant (s) où elle part ; un nuage ou un champ dure ensuite, la grenade finissant sa course
    pub end: f32,
    /// sur quoi elle s'arrête (rien : en l'air)
    pub under: Option<Under>,
    /// collée à un acteur, ou arrêtée sur lui, depuis cet instant : il l'emmène
    pub stuck: Option<(f32, u64)>,
}

impl Flight {
    /// Place et orientation à l'instant `t` ; au-delà du dernier pas, elle ne bouge plus.
    pub fn at(&self, t: f32) -> (Vec3, Quat) {
        let i = self.steps.partition_point(|s| s.t <= t);
        let Some(a) = i.checked_sub(1).and_then(|i| self.steps.get(i)) else { return self.steps.first().map_or((Vec3::ZERO, Quat::IDENTITY), |s| (s.p, s.q)) };
        let Some(b) = self.steps.get(i) else { return (a.p, a.q) };
        let k = (t - a.t) / (b.t - a.t).max(1e-6);
        (a.p.lerp(b.p, k), a.q.slerp(b.q, k).normalize())
    }
}

/// Position et vitesse après `t` secondes de chute libre dans l'air.
fn fall(p: Vec3, v: Vec3, gravity: f32, t: f32) -> (Vec3, Vec3) {
    // vitesse limite, vers laquelle tend la chute
    let limit = Vec3::NEG_Y * (gravity / DRAG);
    let lost = -(-DRAG * t).exp_m1();
    (p + (v - limit) * (lost / DRAG) + limit * t, v + (limit - v) * lost)
}

/// Angle du départ (rad) : `loft` degrés au-dessus d'une ligne de visée d'élévation `sight` (rad),
/// sans jamais atteindre la verticale.
fn climb(sight: f32, loft: f32) -> f32 {
    let room = std::f32::consts::FRAC_PI_2 - sight;
    sight + loft.max(1.0).to_radians().min(0.9 * room)
}

/// Vitesse de départ pour que la grenade passe par `to` en partant `loft` degrés au-dessus de la
/// ligne droite, et le temps (s) qu'elle met.
pub fn launch(from: Vec3, to: Vec3, loft: f32, gravity: f32) -> (Vec3, f32) {
    let d = to - from;
    let flat = Vec3::new(d.x, 0.0, d.z);
    let far = flat.length().max(0.05);
    let angle = climb(d.y.atan2(far), loft);
    // après T secondes, E = (1 − e^−kT) / k : la distance est v·cos·E, la hauteur v·sin·E moins la
    // chute (g / k)·(T − E). La vitesse éliminée : T − E(T) = k·(distance·tan − hauteur) / g
    let k = DRAG as f64;
    let fallen = k * (far as f64 * (angle as f64).tan() - d.y as f64) / gravity as f64;
    let mut t = (2.0 * fallen.max(1e-9) / k).sqrt();
    let e = |t: f64| -(-k * t).exp_m1() / k;
    for _ in 0..20 {
        t -= (t - e(t) - fallen) / (k * e(t));
    }
    let speed = far / (angle.cos() * e(t) as f32);
    (heading(flat, angle) * speed, t as f32)
}

/// Direction à l'horizontale de `flat`, montant de `angle` (rad).
fn heading(flat: Vec3, angle: f32) -> Vec3 {
    flat.normalize_or(Vec3::Z) * angle.cos() + Vec3::Y * angle.sin()
}

/// De quoi calculer une trajectoire.
pub struct Toss {
    pub from: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    pub gravity: f32,
    pub shape: Shape,
    pub sticky: bool,
    pub bounce: f32,
    pub trigger: Trigger,
    pub fuse: f32,
    /// durée (s) de l'effet, la grenade encore là
    pub stays: f32,
    /// tours par seconde au départ
    pub spin: f32,
}

/// Rotation qui fait rouler vers `v` sur une surface de normale `n`.
fn tumble(v: Vec3, n: Vec3, turns: f32) -> Vec3 {
    n.cross(v).normalize_or(Vec3::X) * turns * std::f32::consts::TAU
}

fn turned(q: Quat, spin: Vec3, t: f32) -> Quat {
    (Quat::from_scaled_axis(spin * t) * q).normalize()
}

/// D'où une grenade n'a pas bougé, et depuis quand.
struct Anchor {
    t: f32,
    p: Vec3,
}

impl Anchor {
    /// La grenade est en `p`, et la surface qui la touche s'est déplacée de `drift` : est-elle coincée ?
    fn holds(&mut self, t: f32, p: Vec3, drift: Vec3) -> bool {
        self.p += drift;
        if p.distance(self.p) > WEDGED.0 {
            *self = Anchor { t, p };
        }
        t - self.t > WEDGED.1
    }
}

/// Calcule la trajectoire. `hit` : la première surface le long d'un chemin.
pub fn fly(s: &Toss, hit: impl Fn(&Sweep) -> Option<Contact>) -> Flight {
    let r = s.shape.radius();
    let (mut t, mut p, mut v, mut q) = (0.0f32, s.from, s.velocity, s.turn);
    let mut spin = tumble(v, Vec3::Y, s.spin);
    let mut steps = vec![Step { t, p, q }];
    let mut bounces: Vec<Bounce> = Vec::new();
    // surface sur laquelle elle roule, et la vitesse de celle-ci
    let mut on: Option<(Under, Vec3)> = None;
    // arrêtée, ou plantée là où elle a touché
    let (mut still, mut planted) = (false, false);
    // quand elle part, et jusqu'à quand la suivre
    let (mut end, mut gone) = (s.fuse, s.trigger == Trigger::Fuse);
    let mut until = end + s.stays;
    let mut anchor = Anchor { t, p };
    // `p`, venue de `before`, n'entre pas dans la surface touchée ; ni dans celle d'en face : entre deux
    // parois trop proches, elle n'avance plus
    let clear = |t: f32, h: f32, before: Vec3, p: Vec3, c: &Contact| {
        let push = (r - (p - c.point - c.drift * h).dot(c.normal)).max(0.0);
        let tight = push > 0.0 && hit(&Sweep { t, h: 0.0, o: before, step: c.normal * push, more: r }).is_some();
        if tight { before } else { p + c.normal * push }
    };
    let under = |p: Vec3, c: Contact| (Under { point: p - c.normal * r, normal: c.normal, material: c.material, body: c.body }, c.drift);
    while !still && t < until - 1e-5 {
        let mut h = STEP.min(until - t);
        // un choc raccourcit le pas
        let cut = |h: f32, part: f32| (h * part).max(LEAST).min(h);
        if let Some((ground, drift)) = on.take() {
            // --- elle roule : la pente l'entraîne, le frottement la retient, et un véhicule l'emmène
            let n = ground.normal;
            let pull = Vec3::NEG_Y * s.gravity;
            let grip = ROLLING / firmness(&ground.material).max(0.1) * s.gravity * n.y.max(0.0) * h;
            v += (pull - n * pull.dot(n)) * h;
            let speed = (v - drift).length();
            if speed <= grip {
                still = true;
                on = Some((ground, drift));
                break;
            }
            v = drift + (v - drift) * (1.0 - grip / speed);
            let ahead = hit(&Sweep { t, h, o: p, step: v * h, more: 5.0 * r });
            let (wall, slope) = match ahead {
                Some(c) if c.normal.dot(n) < 0.7 => (c.reached(r).map(|part| (part, c)), None),
                c => (None, c.filter(|c| c.t <= c.len + r)),
            };
            let mut next = p + v * h;
            if let Some((part, c)) = wall {
                h = cut(h, part);
                next = clear(t + h, h, p, p + v * h, &c);
                let into = (c.drift - v).dot(c.normal).max(0.0);
                if into > QUIET {
                    bounces.push(Bounce { t: t + h, p: next, speed: into });
                }
                v += c.normal * into * (1.0 + s.bounce);
                v -= n * (v - drift).dot(n);
            }
            t += h;
            spin = tumble(v - drift, n, ((v - drift).length() / r / std::f32::consts::TAU).min(3.0));
            // toujours au sol, ou passé le bord ? Devant une montée, le sol se cherche de plus haut : elle
            // est peut-être déjà dessous
            let lift = slope.map_or(0.0, |c| c.len);
            let down = Sweep { t, h: 0.0, o: next + n * lift, step: -n * (lift + r + 0.1), more: 0.0 };
            if let Some(c) = hit(&down).filter(|c| c.normal.y > 0.3 || c.t < lift + r) {
                next += n * (lift - c.t) + c.normal * r;
                v -= c.normal * (v - c.drift).dot(c.normal);
                on = (c.normal.y > 0.3).then(|| under(next, c));
            }
            p = next;
            q = turned(q, spin, h);
            steps.push(Step { t, p, q });
            // (dans un creux aux parois raides, la pente l'entraîne sans fin)
            still = anchor.holds(t, p, drift * h) && on.is_some();
            continue;
        }
        // --- elle vole
        let (next, _) = fall(p, v, s.gravity, h);
        let struck = hit(&Sweep { t, h, o: p, step: next - p, more: 5.0 * r }).and_then(|c| Some((c.reached(r)?, c)));
        if let Some((part, _)) = &struck {
            h = cut(h, *part);
        }
        let before = p;
        (p, v) = fall(p, v, s.gravity, h);
        t += h;
        q = turned(q, spin, h);
        let Some((_, c)) = struck else {
            steps.push(Step { t, p, q });
            anchor.holds(t, p, Vec3::ZERO);
            continue;
        };
        p = clear(t, h, before, p, &c);
        steps.push(Step { t, p, q });
        let into = (c.drift - v).dot(c.normal).max(0.0);
        if into > QUIET {
            bounces.push(Bounce { t, p, speed: into });
        }
        if !gone && s.trigger == Trigger::Contact {
            (end, gone, until) = (t, true, t + s.stays);
        }
        planted = s.sticky || t >= until;
        if anchor.holds(t, p, c.drift * h) || planted {
            on = Some(under(p, c));
            still = true;
            break;
        }
        let back = s.bounce * firmness(&c.material);
        let along = v - c.drift + c.normal * into;
        let scraped = (SCRAPE / firmness(&c.material).max(0.1) * (1.0 + back) * into / along.length().max(1e-3)).min(0.7);
        let along = along * (1.0 - scraped);
        spin = tumble(along, c.normal, (along.length() / 2.0).clamp(0.5, 3.0));
        // (une surface qu'elle quitte déjà ne la retient pas)
        let leaves = (v - c.drift).dot(c.normal) > ROLLS;
        if into * back < ROLLS && c.normal.y > 0.3 && !leaves {
            v = c.drift + along;
            on = Some(under(p, c));
        } else {
            v = c.drift + along + c.normal * into * back;
        }
    }
    let on = on.map(|(u, _)| u);
    // couchée au moment où elle s'arrête
    if still && !planted {
        if let Some(g) = &on {
            let (lying, height) = s.shape.lying(q, g.normal);
            let lie = lying * q.inverse();
            let from = bounces.last().map_or(0.0, |b| b.t).max(t - 0.35);
            for step in steps.iter_mut().filter(|s| s.t > from) {
                let k = (step.t - from) / (t - from).max(1e-6);
                let k = k * k * (3.0 - 2.0 * k);
                step.q = (Quat::IDENTITY.slerp(lie, k) * step.q).normalize();
                step.p += g.normal * (height - r) * k;
            }
            p += g.normal * (height - r);
        }
    }
    if still && !gone {
        end = t;
    }
    let stuck = on.as_ref().filter(|_| still).and_then(|u| Some((t, u.body?)));
    let on = on.or_else(|| {
        let c = hit(&Sweep { t, h: 0.0, o: p, step: Vec3::NEG_Y * NEAR_GROUND, more: 0.0 })?;
        Some(Under { point: c.point, normal: c.normal, material: c.material, body: c.body })
    });
    Flight { steps, bounces, end, under: on, stuck }
}

/// Un autre acteur, sur le chemin d'une grenade : sa forme à l'image de la première chute, qui va
/// ensuite d'un bloc où il va.
struct Body {
    id: u64,
    soldier: bool,
    lo: Vec3,
    hi: Vec3,
    triangles: Vec<[Vec3; 3]>,
    /// quand il a un trajet, ou ce qui le porte : l'acteur tout en haut, et la plus grande distance (m)
    /// de l'origine de celui-ci à cette forme (infinie s'ils bougent l'un par rapport à l'autre)
    moves: Option<(u64, f32)>,
}

/// Les autres acteurs pendant le vol.
struct Crowd<'a> {
    bodies: Vec<Body>,
    scene: std::cell::RefCell<&'a mut Scene>,
    /// images du départ et de la première chute
    leave: f32,
    arrives: f32,
    fps: f32,
    /// places déjà lues, aux images entières
    places: std::cell::RefCell<HashMap<(u64, i32), Transform>>,
}

impl Crowd<'_> {
    fn place(&self, id: u64, frame: f32) -> Transform {
        let at = |frame: i32| {
            *self.places.borrow_mut().entry((id, frame)).or_insert_with(|| {
                let m = self.scene.borrow_mut().world_at(id, frame as f32).unwrap_or_default();
                Transform::from_mat4(m)
            })
        };
        let (i, k) = (frame.floor(), frame.fract());
        if k > 0.0 { at(i as i32).lerp(&at(i as i32 + 1), k) } else { at(i as i32) }
    }

    /// Déplacement de l'acteur, de l'image où sa forme a été prise à l'instant `t` du vol.
    fn moved(&self, b: &Body, t: f32) -> Mat4 {
        if b.moves.is_none() {
            return Mat4::IDENTITY;
        }
        self.place(b.id, self.leave + t * self.fps).to_mat4() * self.place(b.id, self.arrives).to_mat4().inverse()
    }

    /// Cet acteur est trop loin du chemin, d'après son seul trajet : sa vraie place coûte une pose entière
    /// (sol à chercher, marche automatique).
    fn away(&self, b: &Body, s: &Sweep, step: f32) -> bool {
        let Some((top, wide)) = b.moves else { return false };
        let scene = self.scene.borrow();
        let Some(a) = scene.actor(top) else { return false };
        let at = |t: f32| {
            let p = a.anim.root.sample(self.leave + t * self.fps).unwrap_or(a.anim.root_static).translation;
            Vec3::new(p.x, 0.0, p.z)
        };
        let (p, q) = (at(s.t), at(s.t + step));
        // (une marge : la place est lue aux images entières, et la marche balance le corps)
        let near = wide + s.reach() + p.distance(q) * 5.0 + 1.0;
        p.distance_squared(s.o.with_y(0.0)) > near * near
    }

    /// Le plus proche des acteurs sur ce chemin, avant `limit` (part du chemin).
    fn first(&self, s: &Sweep, limit: f32) -> Option<Contact> {
        let mut best = None;
        let mut limit = limit;
        for b in &self.bodies {
            // (son déplacement pendant un pas, même pour un chemin instantané : il faut sa vitesse)
            let step = if s.h > 0.0 { s.h } else { STEP };
            if self.away(b, s, step) {
                continue;
            }
            let (m0, m1) = (self.moved(b, s.t), self.moved(b, s.t + step));
            let back = m0.inverse();
            // le chemin vu de l'acteur
            let o = back.transform_point3(s.o);
            let to = if s.h > 0.0 { m1.inverse() } else { back }.transform_point3(s.o + s.step);
            let len = o.distance(to);
            let d = (to - o).normalize_or(back.transform_vector3(s.dir()).normalize_or(Vec3::NEG_Y));
            let reach = len + s.more;
            let reach = if len > 1e-6 { reach.min(limit * len) } else { reach };
            if !crosses(o, d, reach, b.lo, b.hi) {
                continue;
            }
            let Some((t, n)) = hits::first_hit(&b.triangles, o, d).filter(|h| h.0 < reach) else { continue };
            let n = n.normalize_or(-d);
            let n = if n.dot(d) > 0.0 { -n } else { n };
            let point = o + d * t;
            let now = m0.transform_point3(point);
            best = Some(Contact {
                t,
                dir: m0.transform_vector3(d).normalize_or(d),
                len,
                point: now,
                normal: m0.transform_vector3(n).normalize_or(n),
                drift: (m1.transform_point3(point) - now) / step,
                material: if b.soldier { "FLESH" } else { "METAL" }.into(),
                body: Some(b.id),
            });
            limit = if len > 1e-6 { t / len } else { limit };
        }
        best
    }
}

/// Le segment (o, d, portée) passe-t-il par cette boîte ?
fn crosses(o: Vec3, d: Vec3, reach: f32, lo: Vec3, hi: Vec3) -> bool {
    let (mut near, mut far) = (0.0f32, reach);
    for k in 0..3 {
        if d[k].abs() < 1e-9 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near <= far
}

/// Première surface que rencontre une grenade : le décor, le sol du studio s'il n'y en a pas, ou un
/// autre acteur.
fn surface(place: Option<&Place>, crowd: Option<&Crowd>, s: &Sweep) -> Option<Contact> {
    let (d, reach) = (s.dir(), s.reach());
    let still = match place {
        Some(p) => p.floor().and_then(|f| {
            // passée de peu sous un terrain accidenté : elle en ressort
            let sunk = f.terrain_y(s.o.x, s.o.z).filter(|y| (0.0..SUNK).contains(&(y - s.o.y)));
            if let Some(y) = sunk {
                let up = Vec3::Y * (y - s.o.y + 1e-3);
                let h = f.ray_surface(s.o + up, Vec3::NEG_Y, 0.1)?;
                let normal = if h.normal.y < 0.0 { -h.normal } else { h.normal };
                return Some(Contact { point: h.point, ..s.meets(0.0, normal, &crate::gunfire::surface_material(&h, &p.zone)) });
            }
            let h = f.ray_surface(s.o, d, reach)?;
            // la normale du terrain est adoucie d'un triangle à l'autre : elle peut fuir le rayon, mais le
            // terrain n'a pas de dessous
            let normal = if h.object.is_none() && h.normal.y < 0.0 { -h.normal } else { h.normal };
            Some(s.meets(h.point.distance(s.o), normal, &crate::gunfire::surface_material(&h, &p.zone)))
        }),
        None if d.y < -1e-6 && s.o.y >= 0.0 => Some(s.meets(-s.o.y / d.y, Vec3::Y, "METAL")),
        None => None,
    }
    // (le terrain se cherche par pas : il peut répondre au-delà)
    .filter(|c| c.t <= reach);
    let limit = still.as_ref().map_or(f32::INFINITY, |c| c.t / c.len.max(1e-6));
    crowd.and_then(|c| c.first(s, limit)).or(still)
}

/// Tout ce dont dépend une trajectoire, hors les autres acteurs.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    leave: f32,
    gesture: bool,
    target: Vec3,
    normal: Option<Vec3>,
    throw: Throw,
    asset: String,
    seed: u32,
    fps: f32,
    /// empreinte du lanceur et de ce qui le porte (voir [`print_of`])
    own: u64,
    /// relief et place du studio (l'adresse suffit : un relief ne change jamais sur place)
    relief: usize,
    origin: Option<Vec3>,
}

struct Entry {
    key: Key,
    /// image où la forme des autres acteurs a été prise, le couloir où ils comptent, et leur empreinte
    arrives: f32,
    lane: Lane,
    others: u64,
    thrown: Arc<Thrown>,
}

/// Trajectoires calculées des lancers de la scène.
///
/// Savoir si l'une d'elles vaut encore ne demande aucune pose : une seule coûte cher dans un décor
/// chargé (sol à chercher, marche automatique), et la question se pose à chaque image.
#[derive(Default)]
pub struct Flights {
    known: HashMap<u64, Entry>,
    /// celles vérifiées depuis le dernier [`Self::recheck`]
    checked: Vec<u64>,
}

impl Flights {
    /// La dernière trajectoire connue d'un lancer.
    pub fn get(&self, burst: u64) -> Option<&Arc<Thrown>> {
        self.known.get(&burst).map(|e| &e.thrown)
    }

    /// La scène a pu changer : tout est à vérifier.
    pub fn recheck(&mut self) {
        self.checked.clear();
    }
}

/// Un lancer, de la main au bout de sa course.
#[derive(Debug)]
pub struct Thrown {
    /// image où la main la lâche
    pub leave: f32,
    /// vitesse (m/s) au départ
    pub speed: f32,
    pub kind: Kind,
    pub stays: f32,
    pub flight: Flight,
    shape: Shape,
    scale: Vec3,
    /// place de la grenade par rapport à l'acteur où elle est collée ou posée
    hold: Option<Hold>,
}

/// Point d'un acteur : le plus proche os d'un soldat, ou l'acteur entier.
#[derive(Debug)]
struct Hold {
    body: u64,
    bone: Option<usize>,
    /// du repère de l'os à celui du monde quand elle s'y est collée
    inverse: Mat4,
}

impl Thrown {
    /// Image où elle part.
    pub fn end_frame(&self, fps: f32) -> f32 {
        self.leave + self.flight.end * fps
    }

    /// Dernière image où quelque chose s'en voit encore, hors fumées qui se dissipent.
    pub fn last_frame(&self, fps: f32) -> f32 {
        self.end_frame(fps) + self.stays * fps
    }

    /// Déplacement, depuis qu'elle s'y est collée, de l'acteur qui la porte.
    fn carried(&self, scene: &mut Scene, t: f32, fps: f32) -> Mat4 {
        let Some(h) = self.hold.as_ref().filter(|_| self.flight.stuck.is_some_and(|s| t >= s.0)) else { return Mat4::IDENTITY };
        let now = scene.shown_at(h.body, self.leave + t * fps, |a| h.bone.and_then(|b| a.world.get(b)).copied().unwrap_or(a.root_world));
        now.map_or(Mat4::IDENTITY, |m| m * h.inverse)
    }

    /// Repère du modèle à l'image `frame`.
    pub fn matrix(&self, scene: &mut Scene, frame: f32, fps: f32) -> Mat4 {
        let t = (frame - self.leave) / fps;
        let (p, q) = self.flight.at(t);
        self.carried(scene, t, fps) * Mat4::from_scale_rotation_translation(self.scale, q, p) * Mat4::from_translation(-self.shape.center)
    }

    /// Où elle part : le point, la normale, et sur quoi elle s'arrête (rien : en l'air). Un nuage ou un
    /// champ suit ensuite la grenade, jusqu'à ce qui la porte : le voici à l'image `frame`.
    pub fn blast(&self, scene: &mut Scene, frame: f32, fps: f32) -> (Vec3, Vec3, Option<Under>) {
        let end = self.flight.end;
        let t = ((frame - self.leave) / fps).clamp(end, end + self.stays);
        let m = self.carried(scene, t, fps);
        let p = m.transform_point3(self.flight.at(t).0);
        let Some((u, last)) = self.flight.under.as_ref().zip(self.flight.steps.last()) else { return (p, Vec3::Y, None) };
        let down = m.transform_vector3(u.point - last.p);
        let u = Under { point: m.transform_point3(u.point), normal: m.transform_vector3(u.normal).normalize_or(Vec3::Y), ..u.clone() };
        // un peu au-dessus du sol : l'explosion reste où est la grenade
        let at = if down.length() < 0.4 { p + down } else { p };
        (at, u.normal, Some(u))
    }
}

fn put(h: &mut impl Hasher, values: impl IntoIterator<Item = f32>) {
    values.into_iter().for_each(|v| v.to_bits().hash(h));
}

fn put_transform(h: &mut impl Hasher, t: &Transform) {
    put(h, t.translation.to_array().into_iter().chain(t.rotation.to_array()).chain(t.scale.to_array()));
}

/// Ce qui fait la pose d'un acteur à l'image `frame` : tout son trajet (la marche automatique en
/// dépend), et ses os à cet instant.
fn put_actor(h: &mut impl Hasher, a: &Actor, frame: f32) {
    (a.id, a.visible, &a.asset, a.attachment.as_ref().map(|t| format!("{t:?}"))).hash(h);
    put_transform(h, &a.anim.root_static);
    for k in &a.anim.root.keys {
        (k.frame, std::mem::discriminant(&k.interp)).hash(h);
        put(h, k.t.into_iter().chain(k.r).chain(k.s));
    }
    for (i, t) in a.anim.bones.iter().enumerate() {
        if let Some(t) = t.sample(frame) {
            i.hash(h);
            put_transform(h, &t);
        }
    }
    for (i, t) in a.anim.stance.iter().enumerate().filter_map(|(i, t)| Some((i, t.as_ref()?))) {
        i.hash(h);
        put_transform(h, t);
    }
}

/// Empreinte des acteurs `ids` à l'image `frame`, avec le sol, la marche et les tirs qui les animent.
fn print_of(scene: &Scene, ids: &[u64], frame: f32) -> u64 {
    let mut h = DefaultHasher::new();
    scene.actors.iter().filter(|a| ids.contains(&a.id)).for_each(|a| put_actor(&mut h, a, frame));
    scene.ground.as_ref().map(|g| (Arc::as_ptr(&g.relief) as usize, g.ground.to_bits(), g.max_slope.to_bits())).hash(&mut h);
    scene.walking.as_ref().map(|w| Arc::as_ptr(&w.gaits) as usize).hash(&mut h);
    scene.kicks.is_some().hash(&mut h);
    for b in scene.gunfire.iter().filter(|b| ids.contains(&b.weapon)) {
        (b.weapon, b.frame, b.shots, b.throw.is_some()).hash(&mut h);
        put(&mut h, [b.rate, b.recoil]);
    }
    h.finish()
}

/// De quoi contenir (m) le plus grand véhicule autour de son origine.
const WIDE: f32 = 40.0;

/// Où et quand une grenade peut rencontrer les autres acteurs : un rectangle, à plat, et des images.
#[derive(Clone, Copy, Debug)]
struct Lane {
    lo: Vec3,
    hi: Vec3,
    from: f32,
    to: f32,
}

impl Lane {
    /// Distance (m), à plat, de ce couloir au trajet d'un acteur que rien ne porte (0 : il y passe).
    fn gap(&self, a: &Actor) -> f32 {
        let far = |p: Vec3| {
            let out = |k: usize| (self.lo[k] - p[k]).max(p[k] - self.hi[k]).max(0.0);
            out(0).hypot(out(2))
        };
        let at = |frame: f32| a.anim.root.sample(frame).unwrap_or(a.anim.root_static).translation;
        let mut last = at(self.from);
        let mut least = far(last);
        if a.anim.root.keys.len() > 1 {
            let n = ((self.to - self.from) / 5.0).ceil().max(1.0) as usize;
            for i in 1..=n {
                let p = at(self.from + (self.to - self.from) * i as f32 / n as f32);
                // (il a pu passer plus près entre les deux)
                least = least.min((far(p) - last.distance(p)).max(0.0));
                last = p;
            }
        }
        least
    }
}

/// L'acteur qui porte celui-ci, tout en haut ; lui-même si rien ne le porte.
fn top_of<'a>(scene: &'a Scene, a: &'a Actor) -> &'a Actor {
    let mut top = a;
    for _ in 0..scene.actors.len() {
        match top.attachment.as_ref().and_then(|t| scene.actor(t.parent())) {
            Some(p) => top = p,
            None => break,
        }
    }
    top
}

/// Empreinte des acteurs que peut rencontrer une grenade dans ce couloir, leur pose prise à l'image
/// `frame`. Ceux qui n'y passent pas ne comptent pas, où qu'ils soient.
fn others(scene: &Scene, own: &[u64], frame: f32, lane: &Lane) -> u64 {
    let near = |a: &&Actor| !own.contains(&a.id) && lane.gap(top_of(scene, a)) < WIDE;
    let ids: Vec<u64> = scene.actors.iter().filter(near).map(|a| a.id).collect();
    print_of(scene, &ids, frame)
}

/// Le lanceur, ce qu'il porte, et ce qui le porte : sa grenade ne les touche pas.
pub fn own(scene: &Scene, who: u64) -> Vec<u64> {
    let mut own: Vec<u64> = std::iter::once(who).chain(scene.descendants(who)).collect();
    let mut up = who;
    while let Some(p) = scene.actor(up).and_then(|a| a.attachment.as_ref()).map(|t| t.parent()).filter(|p| !own.contains(p)) {
        own.push(p);
        up = p;
    }
    own
}

/// Place d'une grenade dans la main droite de `who` à l'image `frame` : celle qu'il tient, ou celle
/// qu'il vient de prendre.
pub fn in_hand(scene: &mut Scene, who: u64, frame: f32) -> Option<Mat4> {
    if let Some(id) = scene.held_grenade(who) {
        return scene.world_at(id, frame);
    }
    let gestures = scene.kicks.as_ref().map(|k| k.throws.clone());
    scene.pose_at(who, frame, |a| {
        let sk = &a.model.skeleton;
        let palm = gestures.as_ref().and_then(|g| g.palm(sk)).map(|(wrist, palm)| a.world[wrist] * palm);
        palm.or_else(|| a.bone_index("R_WEAPON").map(|b| a.world[b])).unwrap_or(a.root_world)
    })
}

/// La trajectoire d'un lancer, calculée si elle ne l'est pas ou si quelque chose a changé. `shape` :
/// encombrement du modèle lancé, `asset`.
pub fn thrown(scene: &mut Scene, b: &Burst, asset: &str, shape: Shape, fps: f32, place: Option<&Place>) -> Option<Arc<Thrown>> {
    if scene.flights.checked.contains(&b.id) {
        return scene.flights.get(b.id).cloned();
    }
    let throw = b.throw.as_ref()?;
    let (who, leave, kind) = (b.weapon, b.leaves(fps), Kind::of(asset));
    let own = own(scene, who);
    let target = Vec3::from(b.target);
    let normal = b.normal.map(Vec3::from);
    let key = Key {
        leave,
        gesture: b.recoil > 0.0,
        target,
        normal,
        throw: throw.clone(),
        asset: asset.to_string(),
        seed: b.seed,
        fps,
        own: print_of(scene, &own, leave),
        relief: place.and_then(|p| p.relief.as_ref()).map_or(0, |r| Arc::as_ptr(r) as usize),
        origin: place.map(|p| p.origin),
    };
    if let Some(e) = scene.flights.known.get(&b.id).filter(|e| e.key == key) {
        if others(scene, &own, e.arrives, &e.lane) == e.others {
            let t = e.thrown.clone();
            scene.flights.checked.push(b.id);
            return Some(t);
        }
    }
    let start = in_hand(scene, who, leave)?;
    let (scale, turn, _) = start.to_scale_rotation_translation();
    let from = start.transform_point3(shape.center);
    let (velocity, time) = match normal {
        // son centre s'arrête à un rayon de la surface
        Some(n) => launch(from, target + n * shape.radius(), throw.loft, kind.gravity),
        None => {
            let d = target - from;
            let flat = Vec3::new(d.x, 0.0, d.z);
            (heading(flat, climb(d.y.atan2(flat.length()), throw.loft)) * kind.speed, 1.0)
        }
    };
    // les autres sont là où ils seront quand elle arrivera
    let arrives = leave + time.min(throw.fuse(&kind)) * fps;
    // couloir du lancer, élargi de ce qu'elle peut parcourir après la première chute
    let to = if normal.is_some() { target } else { from + velocity * time };
    const ASIDE: Vec3 = Vec3::splat(15.0);
    let mut lane = Lane { lo: from.min(to) - ASIDE, hi: from.max(to) + ASIDE, from: leave, to: arrives + 3.0 * fps };
    let stays = throw.stays(&kind);
    let toss = Toss {
        from,
        turn,
        velocity,
        gravity: kind.gravity,
        shape,
        sticky: kind.sticky,
        bounce: throw.bounce.clamp(0.0, 0.95),
        trigger: throw.trigger(&kind),
        fuse: throw.fuse(&kind),
        stays,
        spin: 1.2 + 0.8 * crate::gunfire::hash([b.seed, 0, 0, 7]),
    };
    let mut met: Option<(Vec<u64>, Flight)> = None;
    for _ in 0..3 {
        let bodies = bodies(scene, &own, arrives, &lane);
        let ids: Vec<u64> = bodies.iter().map(|b| b.id).collect();
        // (le couloir s'est élargi, mais personne d'autre n'y passe)
        let flight = match met.take().filter(|m| m.0 == ids) {
            Some(m) => m.1,
            None => {
                let crowd = Crowd { bodies, scene: (&mut *scene).into(), leave, arrives, fps, places: Default::default() };
                fly(&toss, |s| surface(place, Some(&crowd), s))
            }
        };
        // elle est allée plus loin, ou plus longtemps, que là où l'on a cherché les autres
        let ends = flight.steps.iter().fold((from, from), |(lo, hi), s| (lo.min(s.p), hi.max(s.p)));
        let last = leave + flight.steps.last().map_or(0.0, |s| s.t) * fps;
        let inside = [0, 2].iter().all(|&k| ends.0[k] > lane.lo[k] && ends.1[k] < lane.hi[k]) && last <= lane.to;
        met = Some((ids, flight));
        if inside {
            break;
        }
        lane = Lane { lo: lane.lo.min(ends.0 - ASIDE), hi: lane.hi.max(ends.1 + ASIDE), to: lane.to.max(last), ..lane };
    }
    let flight = met?.1;
    let hold = flight.stuck.and_then(|(t, body)| {
        let p = flight.at(t).0;
        let soldier = scene.holder(body).is_some();
        let (bone, m) = scene.pose_at(body, leave + t * fps, |a| {
            let far = |m: &Mat4| m.w_axis.truncate().distance_squared(p);
            match a.world.iter().enumerate().min_by(|x, y| far(x.1).total_cmp(&far(y.1))).filter(|_| soldier) {
                Some((i, m)) => (Some(i), *m),
                None => (None, a.root_world),
            }
        })?;
        Some(Hold { body, bone, inverse: m.inverse() })
    });
    let t = Arc::new(Thrown { leave, speed: velocity.length(), kind, stays, flight, shape, scale, hold });
    let live: Vec<u64> = scene.gunfire.iter().map(|b| b.id).collect();
    let entry = Entry { key, arrives, lane, others: others(scene, &own, arrives, &lane), thrown: t.clone() };
    scene.flights.known.retain(|id, _| live.contains(id));
    scene.flights.known.insert(b.id, entry);
    scene.flights.checked.push(b.id);
    Some(t)
}

/// Les acteurs que peut rencontrer une grenade dans ce couloir, posés à l'image `frame`.
fn bodies(scene: &mut Scene, own: &[u64], frame: f32, lane: &Lane) -> Vec<Body> {
    let near = |a: &Actor| {
        let top = top_of(scene, a);
        Some((a.id, top.id, lane.gap(top))).filter(|x| x.2 < WIDE)
    };
    let near: Vec<(u64, u64, f32)> = scene.drawn_actors().filter(|a| !own.contains(&a.id)).filter_map(near).collect();
    near.into_iter()
        .filter_map(|(id, top, gap)| {
            let from = scene.pose_at(top, frame, |a| a.root_world.w_axis.truncate())?;
            // de l'origine de celui qui le porte à sa forme
            let wide = |(lo, hi): (Vec3, Vec3)| (lo - from).abs().max((hi - from).abs()).length();
            let triangles = scene.pose_at(id, frame, |a| (wide(a.bounds_world()) >= gap).then(|| hits::posed_triangles(a)))??;
            let (lo, hi) = hits::bounds(&triangles);
            let mut up = scene.actor(id);
            let carriers = std::iter::from_fn(|| {
                let a = up?;
                up = a.attachment.as_ref().and_then(|t| scene.actor(t.parent()));
                Some((a.id, a.anim.root.keys.len() > 1))
            });
            let paths: Vec<u64> = carriers.take(scene.actors.len()).filter(|c| c.1).map(|c| c.0).collect();
            let slides = paths.iter().any(|&p| p != top);
            let moves = (!paths.is_empty()).then(|| (top, if slides { f32::INFINITY } else { wide((lo, hi)) }));
            Some(Body { id, soldier: scene.holder(id).is_some(), lo, hi, triangles, moves })
        })
        .collect()
}

// ---------------------------------------------------------------- le geste

/// Famille de gestes, selon ce que tient le soldat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Rifle,
    Pistol,
    Shoulder,
}

impl Family {
    /// `held` : modèle en main droite.
    pub fn of(held: Option<&str>) -> Family {
        match held.and_then(loadout::stance_of) {
            Some(Stance::Rifle) => Family::Rifle,
            Some(Stance::Shoulder) => Family::Shoulder,
            _ => Family::Pistol,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Family::Rifle => "Rifle",
            Family::Pistol => "Pistol",
            Family::Shoulder => "Shoulder",
        }
    }
}

/// Un lancer en cours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gesture {
    pub family: Family,
    /// secondes depuis le début du geste
    pub since: f32,
    /// ce qu'il a en main droite n'est pas la grenade : sa main gauche le tient pendant le lancer
    pub passes: bool,
}

/// Animations de lancer du jeu : l'élan jusqu'au lâcher, puis le retour à l'arme.
#[derive(Default)]
pub struct Gestures {
    clips: HashMap<Family, [DecodedClip; 2]>,
    /// main qui tient un petit objet
    palm: Option<DecodedClip>,
}

impl Gestures {
    pub fn load(net: &forgelight::morpheme::Network) -> Gestures {
        let all = net.main_clips();
        let decode = |name: &str| DecodedClip::decode(net, all.iter().find(|c| c.name.eq_ignore_ascii_case(name))?).ok();
        let clips = [Family::Rifle, Family::Pistol, Family::Shoulder]
            .into_iter()
            .filter_map(|f| {
                let part = |p: &str| decode(&format!("Male_{}_Grenade_Fire{p}Active_PartialUpper", f.name()));
                Some((f, [part("Start")?, part("End")?]))
            })
            .collect();
        Gestures { clips, palm: decode("Male_MedPack_IdleActive_PartialUpper") }
    }

    /// Durée (s) du geste entier.
    pub fn duration(&self, f: Family) -> f32 {
        self.clips.get(&f).map_or(0.0, |c| c[0].duration() + c[1].duration())
    }

    /// Poignet droit, et place par rapport à lui d'un objet tenu dans la main.
    fn palm(&self, sk: &Skeleton) -> Option<(usize, Mat4)> {
        let find = |n: &str| sk.bones.iter().position(|b| b.name.eq_ignore_ascii_case(n));
        let (wrist, held) = (find("R_WRIST")?, find("R_WEAPON")?);
        let mut pose = sk.rest_pose();
        self.palm.as_ref()?.add_pose(sk, 0.0, &mut pose);
        let world = sk.world_matrices(&pose, Mat4::IDENTITY);
        Some((wrist, world[wrist].inverse() * world[held]))
    }

    /// Joue le geste sur le haut du corps, par-dessus la pose du soldat.
    ///
    /// Les os des armes ne prennent pas leur mouvement au clip, où ils s'écartent de plus d'un mètre
    /// des mains. Ils restent fixes par rapport à la main qui tient l'objet : la droite pour la
    /// grenade, la gauche pour un fusil, à la prise qu'elle avait. Un objet qu'elle ne tenait pas
    /// (outil, pistolet à une main) passe de la droite à la gauche.
    pub fn apply(&self, g: &Gesture, sk: &Skeleton, pose: &mut [Transform]) {
        let Some([throw, back]) = self.clips.get(&g.family) else { return };
        let total = throw.duration() + back.duration();
        if !(0.0..total).contains(&g.since) {
            return;
        }
        let w = (g.since / FADE[0]).min((total - g.since) / FADE[1]).clamp(0.0, 1.0);
        let w = w * w * (3.0 - 2.0 * w);
        let find = |n: &str| sk.bones.iter().position(|b| b.name.eq_ignore_ascii_case(n));
        let (held, off_hand) = (find("R_WEAPON"), find("L_WEAPON"));
        let before = sk.world_matrices(pose, Mat4::IDENTITY);
        let opts = BlendOptions { mode: BlendMode::Replace, weight: 1.0, mask: BodyPart::Upper.mask(sk) };
        let play = |clip: &DecodedClip, t: f32, pose: &[Transform]| clip.blend_onto(sk, &clip.bone_mapping(sk), t, pose, &opts, w);
        let t = g.since - throw.duration();
        let new = if t < 0.0 {
            play(throw, g.since, pose)
        } else {
            let (last, next) = (play(throw, throw.duration(), pose), play(back, t, pose));
            let k = (t / JOIN).min(1.0);
            let k = k * k * (3.0 - 2.0 * k);
            last.into_iter().zip(next).map(|(a, b)| Some(a?.lerp(&b?, k))).collect()
        };
        for (b, (p, n)) in pose.iter_mut().zip(new).enumerate() {
            if Some(b) != held && Some(b) != off_hand {
                *p = n.unwrap_or(*p);
            }
        }
        let (Some(held), Some(left)) = (held.filter(|_| g.passes), find("L_WRIST")) else { return };
        let Some(parent) = sk.bones[held].parent else { return };
        let world = sk.world_matrices(pose, Mat4::IDENTITY);
        let grip = before[left].inverse() * before[held];
        let at = if grip.w_axis.truncate().length() < OFF_THE_GUN {
            world[left] * grip
        } else {
            let (a, b) = (Transform::from_mat4(world[held]), Transform::from_mat4(off_hand.map_or(world[left], |b| world[b])));
            Transform { scale: a.scale, ..a.lerp(&b, w) }.to_mat4()
        };
        pose[held] = Transform { scale: pose[held].scale, ..Transform::from_mat4(world[parent].inverse() * at) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EGG: Shape = Shape { center: Vec3::ZERO, half: Vec3::new(0.03, 0.06, 0.03) };

    fn flat(s: &Sweep) -> Option<Contact> {
        surface(None, None, s)
    }

    /// Plans (point, normale) vus de leur côté : le premier que touche le chemin.
    fn planes(all: &[(Vec3, Vec3)]) -> impl Fn(&Sweep) -> Option<Contact> + '_ {
        |s| {
            let hits = all.iter().filter_map(|(p, n)| {
                let d = s.dir();
                let t = (*p - s.o).dot(*n) / d.dot(*n);
                (d.dot(*n) < -1e-6 && t >= 0.0 && t <= s.reach()).then(|| s.meets(t, *n, "METAL"))
            });
            hits.min_by(|a, b| a.t.total_cmp(&b.t))
        }
    }

    fn toss(from: Vec3, to: Vec3, loft: f32) -> Toss {
        Toss {
            from,
            turn: Quat::from_rotation_x(0.7),
            velocity: launch(from, to + Vec3::Y * EGG.radius(), loft, GRAVITY).0,
            gravity: GRAVITY,
            shape: EGG,
            sticky: false,
            bounce: BOUNCE,
            trigger: Trigger::Fuse,
            fuse: 30.0,
            stays: 0.0,
            spin: 1.5,
        }
    }

    /// La grenade tombe d'abord où l'on a cliqué, de près, de loin, en montant ou en descendant.
    #[test]
    fn it_first_lands_where_aimed() {
        for from in [Vec3::new(1.0, 1.7, -2.0), Vec3::new(0.0, 20.0, 0.0)] {
            for (x, z) in [(0.0, 2.0), (12.0, 5.0), (-40.0, 30.0), (0.0, 0.0)] {
                for loft in [5.0, 30.0, 60.0, 85.0] {
                    let to = Vec3::new(x, 0.0, z);
                    let s = toss(from, to, loft);
                    let f = fly(&s, flat);
                    let first = &f.bounces[0];
                    let off = (first.p - Vec3::Y * EGG.radius()).distance(to);
                    assert!(off < 0.1, "{from} vers {to}, {loft}° : à {off} m ({:.1} m/s)", s.velocity.length());
                    let (_, time) = launch(from, to + Vec3::Y * EGG.radius(), loft, GRAVITY);
                    assert!((time - first.t).abs() < 0.02, "{time} s au lieu de {}", first.t);
                }
            }
        }
        // vers le haut aussi : la vitesse trouvée passe bien par le point
        let (from, to) = (Vec3::new(0.0, 1.5, 0.0), Vec3::new(6.0, 9.0, 0.0));
        for g in [GRAVITY, 3.0 * GRAVITY] {
            let (v, t) = launch(from, to, 30.0, g);
            assert!(fall(from, v, g, t).0.distance(to) < 1e-3);
        }
    }

    /// Un angle plus grand donne un vol plus haut et plus long, sans atteindre la verticale.
    #[test]
    fn loft_makes_the_flight_higher() {
        let (from, to) = (Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 0.0, 20.0));
        let top = |loft| fly(&toss(from, to, loft), flat).steps.iter().map(|s| s.p.y).fold(0.0, f32::max);
        assert!(top(15.0) < top(30.0) && top(30.0) < top(60.0));
        assert!(climb(1.2, 90.0) < std::f32::consts::FRAC_PI_2);
    }

    /// Elle rebondit de moins en moins, s'arrête couchée sur le sol sans jamais passer dessous, et
    /// part au bout de sa mèche.
    #[test]
    fn it_bounces_then_lies_down() {
        let s = toss(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 0.0, 15.0), 35.0);
        let f = fly(&s, flat);
        assert!(f.bounces.len() >= 3, "{:?}", f.bounces);
        assert!(f.bounces.windows(2).all(|b| b[1].speed < b[0].speed));
        assert!(f.steps.iter().all(|s| s.p.y > EGG.radius() - 1e-3));
        assert!(f.steps.windows(2).all(|s| s[1].t > s[0].t && s[1].p.distance(s[0].p) < 40.0 * (s[1].t - s[0].t) + 1e-3));
        let last = f.steps.last().unwrap();
        assert!(last.t < 8.0 && last.p.z > 15.0 && last.p.z < 25.0, "{last:?}");
        assert!((last.p.y - 0.03).abs() < 1e-3);
        assert!((last.q * Vec3::Y).y.abs() < 1e-3, "debout : {}", last.q * Vec3::Y);
        assert_eq!((f.end, f.under.as_ref().unwrap().material.as_str()), (30.0, "METAL"));
        assert_eq!(f.at(29.0).0, last.p);
        // un pas de plus ou de moins : la même place
        assert!(f.at(last.t).0.distance(f.at(last.t - 1e-3).0) < 1e-2);
        // rien d'aléatoire
        assert_eq!(f, fly(&s, flat));
    }

    /// Une mèche courte la fait partir en l'air, au contact elle part au premier choc, et une
    /// grenade collante y reste.
    #[test]
    fn triggers() {
        let s = toss(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 0.0, 20.0), 45.0);
        let f = fly(&Toss { fuse: 0.8, ..s }, flat);
        assert!(f.end == 0.8 && f.under.is_none() && f.bounces.is_empty() && (f.steps.last().unwrap().t - 0.8).abs() < 1e-4);
        let s = toss(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 0.0, 20.0), 45.0);
        let f = fly(&Toss { trigger: Trigger::Contact, ..s }, flat);
        assert!(f.bounces.len() == 1 && f.end == f.bounces[0].t);
        assert!(f.under.unwrap().point.distance(Vec3::Z * 20.0) < 0.05);
        let s = toss(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 0.0, 20.0), 45.0);
        let f = fly(&Toss { sticky: true, fuse: 4.0, ..s }, flat);
        assert!(f.end == 4.0 && f.at(4.0).0.distance(Vec3::new(0.0, 0.03, 20.0)) < 0.05);
        let s = toss(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 0.0, 20.0), 45.0);
        let f = fly(&Toss { trigger: Trigger::Rest, ..s }, flat);
        assert!(f.end == f.steps.last().unwrap().t && f.end < 10.0);
    }

    /// Un mur la renvoie, un sol mou l'arrête plus vite, et elle tombe du bord d'une plateforme.
    #[test]
    fn walls_edges_and_soft_ground() {
        let wall = |s: &Sweep| {
            let (o, d) = (s.o, s.dir());
            let w = (d.z > 1e-6 && o.z < 10.0).then(|| (10.0 - o.z) / d.z).filter(|t| *t <= s.reach() && (o + d * *t).y < 5.0);
            let w = w.map(|t| s.meets(t, Vec3::NEG_Z, "METAL"));
            [w, flat(s)].into_iter().flatten().min_by(|a, b| a.t.total_cmp(&b.t))
        };
        let from = Vec3::new(0.0, 1.7, 0.0);
        let f = fly(&toss(from, Vec3::new(0.0, 0.0, 18.0), 20.0), wall);
        assert!(f.steps.iter().all(|s| s.p.z <= 10.0 - EGG.radius() + 1e-3));
        assert!(f.steps.last().unwrap().p.z < 9.9);

        let stop = |material: &'static str| {
            let f = fly(&toss(from, Vec3::new(0.0, 0.0, 15.0), 30.0), move |s| flat(s).map(|c| Contact { material: material.into(), ..c }));
            f.steps.last().unwrap().p.z
        };
        assert!(stop("SNOW") < stop("GRASS") && stop("GRASS") < stop("METAL"), "{} {} {}", stop("SNOW"), stop("GRASS"), stop("METAL"));

        // plateforme à 3 m de haut, qui s'arrête à z = 6
        let ledge = |s: &Sweep| {
            let (o, d) = (s.o, s.dir());
            let top = (d.y < -1e-6 && o.y >= 3.0).then(|| (3.0 - o.y) / d.y).filter(|t| *t <= s.reach() && (o + d * *t).z < 6.0);
            top.map(|t| s.meets(t, Vec3::Y, "METAL")).or_else(|| flat(s))
        };
        let f = fly(&toss(Vec3::new(0.0, 4.7, 0.0), Vec3::new(0.0, 3.0, 5.0), 10.0), ledge);
        assert!((f.steps.last().unwrap().p.y - 0.03).abs() < 1e-2, "{:?}", f.steps.last());
    }

    /// Dans une fissure ou contre une paroi presque verticale, le temps passe toujours : le calcul
    /// finit, vite, et la grenade reste entre les parois.
    #[test]
    fn a_wedged_grenade_stops() {
        let side = |y: f32, x: f32| Vec3::new(x * (1.0 - y * y).sqrt(), y, 0.0);
        for (a, b) in [(0.1, 0.28), (0.02, 0.28), (0.0, 0.29), (0.25, 0.25), (0.2, 0.22), (0.28, 0.28)] {
            for bounce in [0.0, 0.35, 0.9] {
                for from in [Vec3::new(-0.3, 4.0, 0.0), Vec3::new(0.0, 4.0, -3.0), Vec3::new(0.2, 4.0, 0.5)] {
                    let crack = [(Vec3::ZERO, side(a, 1.0)), (Vec3::ZERO, side(b, -1.0))];
                    // (lancée d'entre les parois)
                    if crack.iter().any(|(_, n)| from.dot(*n) < 0.1) {
                        continue;
                    }
                    let f = fly(&Toss { bounce, fuse: 4.0, ..toss(from, Vec3::Y * 0.5, 20.0) }, planes(&crack));
                    assert!(f.steps.len() < 3000 && f.steps.windows(2).all(|s| s[1].t > s[0].t), "{a} {b} {bounce} : {} pas", f.steps.len());
                    assert!(f.steps.iter().all(|s| crack.iter().all(|(_, n)| s.p.dot(*n) > -0.02)), "{a} {b} {bounce}");
                    let f = fly(&Toss { bounce, trigger: Trigger::Rest, ..toss(from, Vec3::Y * 0.5, 20.0) }, planes(&crack));
                    assert!(f.steps.len() < 20_000);
                }
                // une seule paroi, de face
                let wall = [(Vec3::ZERO, side(b, -1.0))];
                let f = fly(&Toss { bounce, fuse: 4.0, ..toss(Vec3::new(-6.0, 1.5, 0.0), Vec3::ZERO, 10.0) }, planes(&wall));
                assert!(f.steps.len() < 3000 && f.end == 4.0);
            }
        }
    }

    /// Elle ne traverse pas un mur vers lequel le sol penche, et s'arrête dans un creux, même raide.
    #[test]
    fn it_rolls_against_walls_and_into_hollows() {
        let slope = |deg: f32, x: f32| Vec3::new(x * deg.to_radians().sin(), deg.to_radians().cos(), 0.0);
        for deg in [5.0, 10.0, 15.0, 20.0, 30.0, 35.0, 45.0] {
            for k in 0..60 {
                let at = |i: u32| crate::gunfire::hash([k, i, 0, 2]);
                // (le mur est en x = 0, et le sol descend vers lui)
                let ground = [(Vec3::ZERO, slope(deg, -1.0)), (Vec3::ZERO, Vec3::X)];
                let floor = |x: f32| x * deg.to_radians().tan();
                let (x, z) = (0.5 + 6.0 * at(0), 4.0 + 10.0 * at(1));
                let from = Vec3::new(2.0 + 4.0 * at(2), floor(6.0) + 1.7, 0.0);
                let to = Vec3::new(x, floor(x), z);
                for trigger in [Trigger::Fuse, Trigger::Rest] {
                    let f = fly(&Toss { fuse: if trigger == Trigger::Fuse { 4.0 } else { WAIT }, trigger, ..toss(from, to, 10.0 + 40.0 * at(3)) }, planes(&ground));
                    let low = f.steps.iter().map(|s| s.p.x).fold(f32::MAX, f32::min);
                    assert!(low > 0.0, "sol à {deg}°, lancer {k} : {low} derrière le mur");
                    assert!(f.steps.len() < 4000, "sol à {deg}°, lancer {k} : {} pas", f.steps.len());
                }
            }
        }
        // dans l'angle de deux murs, même aigu
        for angle in [15.0f32, 40.0, 90.0] {
            let (sin, cos) = angle.to_radians().sin_cos();
            for deg in [0.0, 15.0, 25.0, 35.0] {
                let corner = [(Vec3::ZERO, slope(deg, -1.0)), (Vec3::ZERO, Vec3::X), (Vec3::Z * 14.0, Vec3::new(-cos, 0.0, -sin))];
                for k in 0..60 {
                    let at = |i: u32| crate::gunfire::hash([k, i, 1, 2]);
                    let spot = |x: f32, z: f32, up: f32| Vec3::new(x, x * deg.to_radians().tan() + up, z);
                    let (from, to) = (spot(0.3 + 2.5 * at(0), 0.0, 1.7), spot(0.2 + at(1), 5.0 + 5.0 * at(2), 0.0));
                    let inside = |p: Vec3| corner[1..].iter().map(|(o, n)| (p - *o).dot(*n)).fold(f32::MAX, f32::min);
                    if inside(from) < 0.1 || inside(to) < 0.1 {
                        continue;
                    }
                    let f = fly(&Toss { fuse: 4.0, ..toss(from, to, 10.0 + 40.0 * at(3)) }, planes(&corner));
                    let low = f.steps.iter().map(|s| inside(s.p)).fold(f32::MAX, f32::min);
                    assert!(low > 0.0 && f.steps.len() < 4000, "angle de {angle}°, sol à {deg}°, lancer {k} : {low}, {} pas", f.steps.len());
                }
            }
        }
        for (a, b) in [(24.0, 28.0), (26.0, 34.0), (28.0, 28.0), (30.0, 40.0), (25.0, 25.0), (45.0, 60.0)] {
            for k in 0..20 {
                let hollow = [(Vec3::ZERO, slope(a, 1.0)), (Vec3::ZERO, slope(b, -1.0))];
                let from = Vec3::new(crate::gunfire::hash([k, 0, 0, 3]) - 0.5, 3.0, 0.0);
                let f = fly(&Toss { trigger: Trigger::Rest, fuse: WAIT, ..toss(from, Vec3::new(0.0, 0.0, 4.0 + k as f32 * 0.2), 25.0) }, planes(&hollow));
                assert!(f.end < 12.0 && f.steps.len() < 4000, "creux de {a}° et {b}° : {} s, {} pas", f.end, f.steps.len());
            }
        }
    }

    /// Très rebondissante, elle finit ses rebonds, même presque sur place, avant de s'arrêter.
    #[test]
    fn high_bounces_die_out() {
        for loft in [15.0, 30.0, 60.0, 80.0] {
            for bounce in [0.5, 0.7, 0.8, 0.9] {
                for gravity in [GRAVITY, 3.0 * GRAVITY] {
                    let (velocity, _) = launch(Vec3::Y * 1.7, Vec3::Z * 12.0, loft, gravity);
                    let f = fly(&Toss { velocity, gravity, bounce, trigger: Trigger::Rest, ..toss(Vec3::Y * 1.7, Vec3::Z * 12.0, loft) }, flat);
                    let last = f.bounces.last().unwrap();
                    assert!(last.speed < 1.0, "cloche {loft}°, rebond {bounce} : arrêtée net à {} m/s", last.speed);
                }
            }
        }
    }

    /// Elle monte sur une pente au lieu de passer dessous, quel qu'en soit l'angle.
    #[test]
    fn it_rolls_up_slopes() {
        for angle in [5.0f32, 10.0, 20.0, 30.0, 40.0, 44.0, 60.0] {
            let n = Vec3::new(0.0, angle.to_radians().cos(), -angle.to_radians().sin());
            for loft in [3.0, 15.0, 30.0] {
                for k in 0..40 {
                    let foot = Vec3::Z * (20.3 + 0.3 * k as f32);
                    let ground = [(Vec3::ZERO, Vec3::Y), (foot, n)];
                    // (la plus haute des deux surfaces)
                    let f = fly(&toss(Vec3::Y * 1.7, Vec3::Z * 20.0, loft), planes(&ground));
                    let low = f.steps.iter().map(|s| s.p.y.min((s.p - foot).dot(n))).fold(f32::MAX, f32::min);
                    assert!(low > 0.0, "pente de {angle}° à {foot}, cloche {loft}° : {low}");
                }
            }
        }
    }

    /// Sur un relief accidenté, elle ne passe pas sous le terrain : au pire, sur des bosses de 0,8 m tous
    /// les 2 m, elle s'y enfonce d'une partie de son rayon, puis en ressort.
    #[test]
    fn it_stays_above_rough_ground() {
        for rough in [0.15, 0.4, 0.8] {
            let height = |i: i32, j: i32| rough * 2.0 * (crate::gunfire::hash([i as u32, j as u32, 3, 5]) - 0.5);
            let (mut v, mut tris) = (Vec::new(), Vec::new());
            let n = 41;
            for j in 0..n {
                for i in 0..n {
                    v.push(Vec3::new(i as f32 * 2.0 - 40.0, height(i, j), j as f32 * 2.0 - 40.0));
                }
            }
            for j in 0..n as u32 - 1 {
                for i in 0..n as u32 - 1 {
                    let k = j * n as u32 + i;
                    tris.extend([k, k + n as u32, k + 1, k + 1, k + n as u32, k + n as u32 + 1]);
                }
            }
            let relief = Arc::new(crate::relief::Relief::new(vec![(2.0, vec![(v, tris)])], crate::relief::SolidMesh::default()).unwrap());
            let place = Place { zone: "Indar".into(), origin: Vec3::ZERO, relief: Some(relief.clone()) };
            for k in 0..150 {
                let at = |i: u32| 2.0 * crate::gunfire::hash([k, i, 0, 1]) - 1.0;
                let from = Vec3::new(10.0 * at(0), 2.5, 10.0 * at(1));
                let (x, z) = (from.x + 16.0 * at(2), from.z + 16.0 * at(3));
                let to = Vec3::new(x, relief.height(x, z).unwrap(), z);
                let f = fly(&Toss { fuse: 6.0, ..toss(from, to, 10.0 + 25.0 * (at(4) + 1.0)) }, |s| surface(Some(&place), None, s));
                for s in &f.steps {
                    if let Some(y) = relief.height(s.p.x, s.p.z) {
                        assert!(s.p.y > y - EGG.radius(), "bosses de {rough} m, lancer {k} : {} m sous le terrain à {} s", y - s.p.y, s.t);
                    }
                }
                // (où elle finit, elle se voit)
                let last = f.steps.last().unwrap();
                assert!(relief.height(last.p.x, last.p.z).is_none_or(|y| last.p.y > y), "bosses de {rough} m, lancer {k} : {last:?}");
            }
        }
    }

    /// Le premier choc et l'arrêt attendent aussi longtemps qu'il faut, même après une mèche réglée à la
    /// main ; et une grenade dont l'effet dure finit sa course.
    #[test]
    fn waiting_and_lasting() {
        let emp = Kind::of("Weapon_Common_Grenade_Emp.adr");
        let own = Throw { fuse: Some(1.0), ..Throw::new("x") };
        assert_eq!((own.fuse(&FRAG), own.fuse(&emp)), (1.0, WAIT));
        assert_eq!(Throw { trigger: Some(Trigger::Rest), ..own }.fuse(&FRAG), WAIT);
        let high = || toss(Vec3::Y * 1.7, Vec3::Z * 25.0, 80.0);
        let f = fly(&Toss { trigger: Trigger::Contact, ..high() }, flat);
        assert!(f.end > 4.0 && f.end == f.bounces[0].t);
        // un fumigène parti en l'air retombe, puis s'arrête ; au contact, il rebondit encore
        for (trigger, fuse) in [(Trigger::Fuse, 2.0), (Trigger::Contact, WAIT)] {
            let f = fly(&Toss { trigger, fuse, stays: 12.0, ..high() }, flat);
            let last = f.steps.last().unwrap();
            assert!(f.end < last.t && last.p.y < 0.05 && f.bounces.len() > 2, "{trigger:?} : {} {last:?}", f.end);
            assert_eq!(f.under.unwrap().material, "METAL");
        }
        let f = fly(&Toss { trigger: Trigger::Rest, stays: 12.0, ..high() }, flat);
        assert_eq!(f.end, f.steps.last().unwrap().t);
    }

    /// Un disque se pose à plat, une grenade allongée sur le flanc.
    #[test]
    fn shapes_lie_on_their_side() {
        let disc = Shape { center: Vec3::ZERO, half: Vec3::new(0.05, 0.004, 0.05) };
        for q in [Quat::IDENTITY, Quat::from_euler(glam::EulerRot::XYZ, 1.0, 2.0, 3.0)] {
            for n in [Vec3::Y, Vec3::new(0.3, 0.9, -0.1).normalize()] {
                let (l, h) = disc.lying(q, n);
                assert!((l * Vec3::Y).dot(n).abs() > 0.999 && h < 0.01);
                let (l, h) = EGG.lying(q, n);
                assert!((l * Vec3::Y).dot(n).abs() < 1e-3 && h == 0.03);
            }
        }
    }

    #[test]
    fn kinds_from_names() {
        let k = |n: &str| Kind::of(&format!("Weapon_{n}.adr"));
        assert_eq!(k("TR_HandGrenade001").composite("GRASS"), Some("PFX_Impact_Explosion_FragGrenade_Grass"));
        assert_eq!(k("NC_HandGrenade001").composite("SANDRED"), Some("PFX_Impact_Explosion_FragGrenade_Dirt"));
        assert_eq!(k("VS_HandGrenade001").composite("GRASS"), Some("PFX_Explosion_PlasmaGrenade01"));
        assert!(k("VS_StickyGrenade001").sticky && k("VS_StickyGrenade001").blast == Blast::Frag);
        assert_eq!(k("Common_Grenade_Emp").trigger, Trigger::Contact);
        assert_eq!(k("VS_WaterBalloon").trigger, Trigger::Contact);
        assert!(k("Common_Grenade_Thick").stays > 5.0 && !k("Common_Grenade_Thick").scorch);
        assert_eq!(k("Common_ThrowingStars01").blast, Blast::Nothing);
        assert_eq!((scorch_on("Snow"), scorch_on("WATERSHALLOW")), (Some("Explosion_Snow_sm"), None));
        assert_eq!(k("Common_Grenade_NSOfrag01"), FRAG);
        let own = Throw { stays: Some(3.0), fuse: Some(1.0), ..Throw::new("x") };
        assert_eq!((own.stays(&k("Common_Grenade_Thick")), own.stays(&FRAG), own.fuse(&FRAG)), (3.0, 0.0, 1.0));
    }

    /// Un lancer sans réglage particulier ne note que l'essentiel.
    #[test]
    fn saved_throws_are_short() {
        let t = Throw::new("Weapon_TR_HandGrenade001.adr");
        let json = serde_json::to_string(&t).unwrap();
        assert!(!json.contains("fuse") && !json.contains("trigger") && !json.contains("stays"));
        assert_eq!(serde_json::from_str::<Throw>(&json).unwrap(), t);
    }

    fn game() -> forgelight::GameData {
        let mut game = forgelight::GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        game.load_namelist(&forgelight::default_namelist_path(), &Default::default()).unwrap();
        game
    }

    /// Pendant le geste, l'arme reste dans la main gauche, la droite passe derrière la hanche puis lâche
    /// devant et en hauteur, et rien ne saute d'une image à l'autre (jeu installé).
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn the_gun_stays_in_the_left_hand() {
        let game = game();
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let m = game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap();
        let sk = &m.skeleton;
        let g = Gestures::load(&net);
        assert!(g.clips.len() == 3 && g.palm(sk).is_some());
        let bone = |n: &str| sk.bones.iter().position(|b| b.name == n).unwrap();
        let (gun, left, right) = (bone("R_WEAPON"), bone("L_WRIST"), bone("R_WRIST"));
        for (family, held) in [
            (Family::Rifle, Some("Weapon_TR_AssaultRifle001.adr")),
            (Family::Shoulder, Some("Weapon_TR_RocketLauncher001.adr")),
            (Family::Pistol, Some("Weapon_TR_Pistol001.adr")),
            (Family::Pistol, Some("Weapon_Common_HealTool.adr")),
            (Family::Pistol, Some("Weapon_TR_Knife001.adr")),
            (Family::Pistol, Some("Weapon_TR_HandGrenade001.adr")),
        ] {
            assert_eq!(Family::of(held), family, "{held:?}");
            let base = match held.and_then(loadout::stance_of).and_then(|s| s.pose(&net, sk, true)) {
                Some(p) => sk.rest_pose().iter().zip(p).map(|(r, p)| p.unwrap_or(*r)).collect(),
                None => sk.rest_pose(),
            };
            let passes = !held.is_some_and(loadout::is_grenade);
            let at = |t: f32| {
                let mut p = base.clone();
                g.apply(&Gesture { family, since: t, passes }, sk, &mut p);
                sk.world_matrices(&p, Mat4::IDENTITY)
            };
            let spot = |w: &[Mat4], b: usize| w[b].w_axis.truncate();
            let total = g.duration(family);
            let (mut jump, mut far) = (0.0f32, 0.0f32);
            let mut last = at(0.0);
            for k in 1..=(total * 120.0) as usize {
                let now = at(k as f32 / 120.0);
                jump = [gun, left, right].iter().map(|&b| spot(&now, b).distance(spot(&last, b))).fold(jump, f32::max);
                if passes {
                    let hand = spot(&now, gun).distance(spot(&now, left)).min(spot(&now, gun).distance(spot(&now, right)));
                    far = far.max(hand);
                }
                last = now;
            }
            let (grab, release) = (spot(&at(GRAB), right), spot(&at(RELEASE), right));
            println!("{held:?} : saut {:.0} m/s, arme à {far:.2} m au plus d'une main, prise {grab:.2}, lâcher {release:.2}", jump * 120.0);
            assert!(jump * 120.0 < 20.0, "{held:?} : {} m/s", jump * 120.0);
            assert!(far < 0.6, "{held:?} : arme à {far} m des mains");
            assert!(release.z > grab.z + 0.3 && release.y > grab.y + 0.2, "{held:?} : {grab} puis {release}");
            assert!(at(total).iter().zip(sk.world_matrices(&base, Mat4::IDENTITY)).all(|(a, b)| a.abs_diff_eq(b, 1e-3)));
        }
    }

    /// Un soldat réduit à ses os utiles, au point `at`.
    fn soldier(scene: &mut Scene, at: Vec3) -> u64 {
        let bone = |name: &str, parent: Option<usize>, p: Vec3, up: Vec3| forgelight::skeleton::Bone {
            name: name.into(),
            hash: forgelight::hash::jenkins_upper(name),
            parent,
            inverse_bind: Mat4::from_translation(p).inverse(),
            bind_world: Mat4::from_translation(p),
            rest_local: Transform { translation: p - up, ..Transform::IDENTITY },
        };
        let (hip, hand) = (Vec3::Y, Vec3::new(0.0, 1.6, 0.4));
        let bones = vec![bone("SPINELOWER", None, hip, Vec3::ZERO), bone("R_WEAPON", Some(0), hand, hip)];
        let v = |x: f32, y: f32| forgelight::Vertex { position: [x, y, 0.0], joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        let mesh = forgelight::Mesh { vertices: vec![v(-1.0, 0.0), v(1.0, 0.0), v(0.0, 2.0)], indices: vec![0, 1, 2], ..Default::default() };
        let model = forgelight::Model {
            skeleton: Skeleton { bones },
            meshes: vec![mesh],
            bounds_min: Vec3::new(-1.0, 0.0, 0.0),
            bounds_max: Vec3::new(1.0, 2.0, 0.0),
            ..Default::default()
        };
        let id = scene.add("corps.adr", Arc::new(model));
        scene.actor_mut(id).unwrap().anim.root_static.translation = at;
        id
    }

    fn thrown_by(who: u64, to: Vec3, normal: Vec3, grenade: &str) -> Burst {
        Burst {
            id: 9,
            weapon: who,
            frame: 10,
            shots: 1,
            rate: 60.0,
            target: to.to_array(),
            normal: Some(normal.to_array()),
            material: "METAL".into(),
            spread: 0.0,
            speed: 0.0,
            tracer: false,
            recoil: 1.0,
            seed: 3,
            throw: Some(Throw::new(grenade)),
        }
    }

    const FRAG_TR: &str = "Weapon_TR_HandGrenade001.adr";

    /// La trajectoire n'est refaite que si le lanceur ou ce qu'elle peut toucher a bougé.
    #[test]
    fn a_flight_is_kept_until_something_moves() {
        let mut scene = Scene::default();
        let who = soldier(&mut scene, Vec3::ZERO);
        let near = soldier(&mut scene, Vec3::new(4.0, 0.0, 10.0));
        let far = soldier(&mut scene, Vec3::new(500.0, 0.0, 0.0));
        let b = thrown_by(who, Vec3::Z * 12.0, Vec3::Y, FRAG_TR);
        scene.gunfire = vec![b.clone()];
        let fly = |scene: &mut Scene, b: &Burst| {
            scene.flights.recheck();
            thrown(scene, b, FRAG_TR, EGG, 30.0, None).unwrap()
        };
        let first = fly(&mut scene, &b);
        // (0,5 s de geste à 30 images/s)
        assert_eq!(first.leave, 25.0);
        assert!((first.flight.bounces[0].p - Vec3::new(0.0, 0.03, 12.0)).length() < 0.1, "{:?}", first.flight.bounces[0]);
        scene.actor_mut(far).unwrap().anim.root_static.translation.x = 400.0;
        assert!(Arc::ptr_eq(&first, &fly(&mut scene, &b)));
        scene.actor_mut(near).unwrap().anim.root_static.translation.x = 3.0;
        let second = fly(&mut scene, &b);
        assert!(!Arc::ptr_eq(&first, &second) && first.flight == second.flight);
        scene.actor_mut(who).unwrap().anim.root_static.translation.x = 1.0;
        let third = fly(&mut scene, &b);
        assert!(third.flight.steps[0].p.x > 0.9);
        let low = Burst { throw: Some(Throw { loft: 5.0, ..Throw::new(FRAG_TR) }), ..b };
        assert!(fly(&mut scene, &low).speed > third.speed);
    }

    /// Un soldat sur le chemin arrête la grenade, sauf celui qui la lance ; collante, elle le suit.
    #[test]
    fn a_sticky_grenade_follows_whom_it_hits() {
        const STICKY: &str = "Weapon_TR_StickyGrenade001.adr";
        let mut scene = Scene::default();
        let who = soldier(&mut scene, Vec3::ZERO);
        let hit = soldier(&mut scene, Vec3::Z * 8.0);
        let b = thrown_by(who, Vec3::new(0.0, 1.0, 8.0), Vec3::NEG_Z, STICKY);
        scene.gunfire = vec![b.clone()];
        let t = thrown(&mut scene, &b, STICKY, EGG, 30.0, None).unwrap();
        assert_eq!(t.flight.stuck.map(|s| s.1), Some(hit));
        assert_eq!(t.flight.under.as_ref().unwrap().material, "FLESH");
        let stuck = t.matrix(&mut scene, t.end_frame(30.0), 30.0).w_axis.truncate();
        assert!(stuck.distance(Vec3::new(0.0, 1.0, 7.97)) < 0.1, "{stuck}");
        // il part après coup : elle part avec lui
        let a = scene.actor_mut(hit).unwrap();
        a.key_root(60, Transform { translation: Vec3::Z * 8.0, ..Transform::IDENTITY }, Default::default(), true);
        a.key_root(100, Transform { translation: Vec3::new(5.0, 0.0, 8.0), ..Transform::IDENTITY }, Default::default(), true);
        scene.flights.recheck();
        let t = thrown(&mut scene, &b, STICKY, EGG, 30.0, None).unwrap();
        let moved = t.matrix(&mut scene, 100.0, 30.0).w_axis.truncate();
        assert!(moved.distance(stuck + Vec3::X * 5.0) < 0.05, "{moved}");
        // une grenade ordinaire rebondit sur lui et reste devant
        let f = thrown_by(who, Vec3::new(0.0, 1.0, 8.0), Vec3::NEG_Z, FRAG_TR);
        scene.flights.recheck();
        let t = thrown(&mut scene, &f, FRAG_TR, EGG, 30.0, None).unwrap();
        assert!(t.flight.steps.iter().all(|s| s.p.z < 8.0) && t.flight.bounces.len() > 1);
    }

    /// Un char loin derrière la cible arrête la grenade qui va jusque-là, qu'il y soit déjà ou qu'il y
    /// arrive pendant qu'elle roule ; et sa trajectoire se refait quand il bouge.
    #[test]
    fn it_meets_those_far_behind_the_target() {
        let v = |x: f32, y: f32| forgelight::Vertex { position: [x, y, 0.0], joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        let mesh = forgelight::Mesh { vertices: vec![v(-4.0, 0.0), v(4.0, 0.0), v(4.0, 3.0), v(-4.0, 3.0)], indices: vec![0, 1, 2, 0, 2, 3], ..Default::default() };
        let wall = Arc::new(forgelight::Model { meshes: vec![mesh], bounds_min: Vec3::new(-4.0, 0.0, 0.0), bounds_max: Vec3::new(4.0, 3.0, 0.0), ..Default::default() });
        // (sur un sol dur, à plat, elle file à 40 m derrière sa cible)
        let mut scene = Scene::default();
        let who = soldier(&mut scene, Vec3::ZERO);
        let mut b = thrown_by(who, Vec3::Z * 20.0, Vec3::Y, FRAG_TR);
        b.throw.as_mut().unwrap().loft = 10.0;
        scene.gunfire = vec![b.clone()];
        let reach = |scene: &mut Scene| {
            scene.flights.recheck();
            let t = thrown(scene, &b, FRAG_TR, EGG, 30.0, None).unwrap();
            t.flight.steps.iter().map(|s| s.p.z).fold(0.0, f32::max)
        };
        let free = reach(&mut scene);
        assert!(free > 45.0, "{free}");
        let tank = scene.add("char.adr", wall);
        scene.actor_mut(tank).unwrap().anim.root_static.translation = Vec3::Z * 41.0;
        assert!((40.0..41.0).contains(&reach(&mut scene)));
        // il arrive de loin, de côté, une seconde après la première chute
        for (frame, x) in [(0, 100.0), (55, 100.0), (75, 0.0)] {
            let at = Transform { translation: Vec3::new(x, 0.0, 43.0), ..Transform::IDENTITY };
            scene.actor_mut(tank).unwrap().key_root(frame, at, crate::anim::Interp::Linear, true);
        }
        let stopped = reach(&mut scene);
        assert!((42.0..43.0).contains(&stopped), "{stopped}");
        scene.remove(tank);
        assert_eq!(reach(&mut scene), free);
    }

    /// Un véhicule qui passe emporte la grenade tombée sur son toit, et la renvoie si elle le heurte de
    /// face.
    #[test]
    fn a_moving_vehicle_takes_it_along() {
        let mut scene = Scene::default();
        let who = soldier(&mut scene, Vec3::ZERO);
        // un toit de 3 m sur 5, à 2 m de haut, et un avant
        let v = |x: f32, y: f32, z: f32| forgelight::Vertex { position: [x, y, z], joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        let mesh = forgelight::Mesh {
            vertices: vec![v(-2.5, 2.0, -1.5), v(2.5, 2.0, -1.5), v(2.5, 2.0, 1.5), v(-2.5, 2.0, 1.5), v(2.5, 0.0, -1.5), v(2.5, 0.0, 1.5)],
            indices: vec![0, 1, 2, 0, 2, 3, 1, 2, 5, 1, 5, 4],
            ..Default::default()
        };
        let model = forgelight::Model { meshes: vec![mesh], bounds_min: Vec3::new(-2.5, 0.0, -1.5), bounds_max: Vec3::new(2.5, 2.0, 1.5), ..Default::default() };
        let tank = scene.add("char.adr", Arc::new(model));
        // 3 m/s vers +x
        for (frame, x) in [(0, -1.67 * 3.0), (300, 25.0)] {
            let at = Transform { translation: Vec3::new(x, 0.0, 12.0), ..Transform::IDENTITY };
            scene.actor_mut(tank).unwrap().key_root(frame, at, crate::anim::Interp::Linear, true);
        }
        let x_at = |frame: f32| -5.01 + frame * 30.01 / 300.0;
        let throw = |scene: &mut Scene, to: Vec3, normal: Vec3, loft: f32| {
            let mut b = thrown_by(who, to, normal, FRAG_TR);
            b.throw.as_mut().unwrap().loft = loft;
            let (_, time) = launch(Vec3::new(0.0, 1.6, 0.4), to + normal * EGG.radius(), loft, GRAVITY);
            // sur la partie du véhicule qui sera là
            let on = Vec3::X * x_at(25.0 + time * 30.0);
            b.target = (to + on).to_array();
            scene.gunfire = vec![b.clone()];
            scene.flights = Default::default();
            thrown(scene, &b, FRAG_TR, EGG, 30.0, None).unwrap()
        };
        let t = throw(&mut scene, Vec3::new(-1.0, 2.0, 12.0), Vec3::Y, 60.0);
        let (_, body) = t.flight.stuck.expect("elle s'arrête sur le toit");
        assert_eq!((body, t.flight.end), (tank, 4.0));
        // jusqu'au bout, elle est sur le toit, là où il est
        for f in [90.0, 110.0, 130.0, t.end_frame(30.0)] {
            let p = t.matrix(&mut scene, f, 30.0).w_axis.truncate();
            let off = p - Vec3::new(x_at(f), 2.0, 12.0);
            assert!(off.x.abs() < 2.5 && off.z.abs() < 1.5 && (0.0..0.8).contains(&off.y), "image {f} : {off}");
        }
        let (at, _, under) = t.blast(&mut scene, t.end_frame(30.0), 30.0);
        assert!((at.x - x_at(t.end_frame(30.0))).abs() < 2.5 && under.unwrap().body == Some(tank));
        // un objet posé sur le char et qui y glisse : le trajet du char ne dit pas où il est
        let crate_on = scene.add("char.adr", scene.actor(tank).unwrap().model.clone());
        let r = scene.actor_mut(crate_on).unwrap();
        r.attachment = Some(crate::scene::Attachment::Bone { parent: tank, bone: "?".into() });
        for (frame, x) in [(0, 60.0), (300, -60.0)] {
            let at = Transform { translation: Vec3::X * x, ..Transform::IDENTITY };
            r.key_root(frame, at, crate::anim::Interp::Linear, true);
        }
        let top = bodies(&mut scene, &[who], 60.0, &Lane { lo: Vec3::splat(-500.0), hi: Vec3::splat(500.0), from: 0.0, to: 300.0 });
        let of = |id: u64| top.iter().find(|b| b.id == id).and_then(|b| b.moves).unwrap();
        assert!(of(tank).0 == tank && of(tank).1 < 5.0 && of(crate_on) == (tank, f32::INFINITY));
        scene.remove(crate_on);
        // un nuage parti au premier choc suit la grenade, puis le char
        let mut smoke = thrown_by(who, Vec3::new(x_at(70.0) - 1.0, 2.0, 12.0), Vec3::Y, "Weapon_Common_Grenade_Thick.adr");
        smoke.throw.as_mut().unwrap().trigger = Some(Trigger::Contact);
        smoke.throw.as_mut().unwrap().loft = 60.0;
        scene.gunfire = vec![smoke.clone()];
        scene.flights = Default::default();
        let t = thrown(&mut scene, &smoke, "Weapon_Common_Grenade_Thick.adr", EGG, 30.0, None).unwrap();
        assert!(t.flight.end == t.flight.bounces[0].t && t.flight.steps.last().unwrap().t > t.flight.end);
        for f in [t.end_frame(30.0), t.end_frame(30.0) + 10.0, t.end_frame(30.0) + 200.0] {
            let (cloud, p) = (t.blast(&mut scene, f, 30.0).0, t.matrix(&mut scene, f, 30.0).w_axis.truncate());
            assert!(cloud.distance(p) < 0.15, "image {f} : {cloud} loin de {p}");
        }
        // contre l'avant : renvoyée plus vite que le char, elle ne le traverse jamais
        let t = throw(&mut scene, Vec3::new(2.5, 1.0, 12.0), Vec3::X, 15.0);
        for s in &t.flight.steps {
            let x = s.p.x - x_at(25.0 + s.t * 30.0);
            assert!(x > 2.4 || s.p.y > 2.0 || s.p.z < 10.6 || s.p.z > 13.4 || x < -2.5, "{s:?} : {x}");
        }
    }

    /// Dans un vrai projet, une trajectoire se recalcule à chaque image d'un réglage que l'on glisse : elle
    /// doit rester rapide, même au milieu de huit marcheurs. `PS2_DIR` : le jeu ; `PROJET` : un .psproj avec
    /// un décor, dont le premier acteur est un soldat. `cargo test --release -- --ignored flights_in_a_crowd
    /// --nocapture`
    #[test]
    #[ignore]
    fn flights_in_a_crowd() {
        use std::sync::atomic::AtomicUsize;
        let game = forgelight::GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let file: crate::scene::ProjectFile = serde_json::from_str(&std::fs::read_to_string(std::env::var("PROJET").unwrap()).unwrap()).unwrap();
        let s = crate::decor::DecorSettings { flora: false, ..file.decor.clone().unwrap() };
        let (p, t) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let d = crate::decor::load(&game, &s, &Default::default(), &p, &t).unwrap();
        let (relief, ground) = (d.relief.clone().unwrap(), s.ground.unwrap());
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let gaits = Arc::new(crate::walk::Gaits::load(&net, "Rifle").unwrap());
        let mut scene = Scene::default();
        let model = Arc::new(game.load_model(&file.actors[0].asset).unwrap());
        let floor = crate::relief::Footing { relief: relief.clone(), ground, max_slope: 35.0 };
        let start = file.actors[0].root.keys.first().map_or(Vec3::ZERO, |k| Vec3::from(k.t));
        let walker = |scene: &mut Scene, from: Vec3, to: Vec3| {
            let id = scene.add("soldat", model.clone());
            for (frame, at) in [(0, from), (300, to)] {
                scene.actor_mut(id).unwrap().key_root(frame, Transform { translation: at, ..Transform::IDENTITY }, crate::anim::Interp::Linear, true);
            }
            id
        };
        let who = walker(&mut scene, start, start);
        for k in 0..8 {
            let from = start + Vec3::new(k as f32 - 4.0, 0.0, 8.0 + k as f32);
            walker(&mut scene, from, from + Vec3::new(3.0, 0.0, 6.0));
        }
        let place = Place { zone: "Indar".into(), origin: Vec3::Y * ground, relief: Some(relief) };
        let y = floor.terrain_y(start.x, start.z + 12.0).unwrap();
        (scene.ground, scene.walking) = (Some(floor), Some(crate::walk::Walking { gaits, fps: 30.0 }));
        for asset in [FRAG_TR, "Weapon_Common_Grenade_Emp.adr"] {
            let b = thrown_by(who, Vec3::new(start.x, y, start.z + 12.0), Vec3::Y, asset);
            scene.gunfire = vec![b.clone()];
            let mut cost = std::time::Duration::ZERO;
            for _ in 0..10 {
                scene.flights = Default::default();
                let t0 = std::time::Instant::now();
                let t = thrown(&mut scene, &b, asset, EGG, 30.0, Some(&place)).unwrap();
                cost += t0.elapsed();
                assert!(!t.flight.bounces.is_empty());
            }
            println!("{asset} : {:?} par trajectoire", cost / 10);
            assert!(cost / 10 < std::time::Duration::from_millis(25), "{asset} : {:?}", cost / 10);
        }
    }

    /// La grenade tenue quitte la main au lâcher, et une autre y revient pour le lancer suivant.
    #[test]
    fn the_held_grenade_leaves_the_hand() {
        let mut scene = Scene::default();
        let who = soldier(&mut scene, Vec3::ZERO);
        let grenade = scene.add(FRAG_TR, Arc::new(forgelight::Model::default()));
        scene.put_in_hand(grenade, who, "R_WEAPON");
        assert_eq!(scene.held_grenade(who), Some(grenade));
        let b = thrown_by(who, Vec3::Z * 12.0, Vec3::Y, "Weapon_NC_HandGrenade001.adr");
        assert_eq!(scene.grenade_thrown(&b).as_deref(), Some(FRAG_TR));
        scene.gunfire = vec![b.clone(), Burst { id: 10, frame: 60, ..b.clone() }];
        let seen: Vec<bool> = [0.0, 10.0, 24.9, 25.0, 59.0, 61.0, 67.0, 76.0]
            .map(|f| {
                scene.evaluate(f);
                scene.drawn_actors().any(|a| a.id == grenade)
            })
            .into();
        assert_eq!(seen, [true, true, true, false, false, false, true, false]);
        // sans geste, elle part tout de suite
        scene.gunfire = vec![Burst { recoil: 0.0, ..b }];
        scene.evaluate(10.0);
        assert!(scene.drawn_actors().all(|a| a.id != grenade));
    }
}
