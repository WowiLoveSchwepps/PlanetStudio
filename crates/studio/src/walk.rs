//! Marche automatique d'un point à un autre : entre deux clés de la racine éloignées, le
//! personnage regarde où il va et marche (ou court) avec un cycle du jeu, au rythme du chemin
//! parcouru (les pieds ne glissent pas). Calculé à l'affichage, sans écrire de clés : si l'on
//! déplace B, la marche suit.

use crate::anim::{Key, Track};
use crate::clips::DecodedClip;
use forgelight::morpheme::Network;
use forgelight::{Skeleton, Transform};
use glam::{Quat, Vec3};
use std::sync::Arc;

/// Réseau d'animation où sont les cycles de marche des soldats.
pub const NETWORK: &str = "ThirdPerson.mrn";

/// Distance minimale (m, à l'horizontale) entre deux clés pour qu'il marche de l'une à l'autre.
const MIN_TRAVEL: f32 = 0.3;

/// Deux clés assez éloignées pour marcher de l'une à l'autre.
pub fn is_travel(a: &Key, b: &Key) -> bool {
    horizontal(Vec3::from(b.t) - Vec3::from(a.t)).length() >= MIN_TRAVEL
}
/// Vitesse (m/s) où le cycle de marche est pleinement joué ; en dessous il se fond dans la pose.
const FULL_WALK: f32 = 0.5;
/// Vitesses (m/s) du passage de la marche à la course.
const RUN_FROM: f32 = 2.6;
const RUN_TO: f32 = 3.6;
/// À-coups au-delà desquels un cycle du jeu est écarté (voir [`jitter`]) : les cycles lisses
/// sont sous 0,01, ceux en dents de scie au-dessus de 0,04.
const MAX_JITTER: f32 = 0.02;
/// Sous-pas par image pour mesurer le chemin parcouru.
const SUBSTEPS: usize = 4;

/// Un cycle de marche ou de course du jeu, et ce qu'il fait parcourir.
pub struct Gait {
    pub clip: Arc<DecodedClip>,
    /// distance parcourue en un cycle (m)
    pub stride: f32,
}

impl Gait {
    fn new(clip: DecodedClip) -> Option<Self> {
        let (_, end) = *clip.trajectory.as_ref()?.last()?;
        let stride = Vec3::new(end.x, 0.0, end.z).length();
        (stride > 0.1 && clip.duration() > 0.05).then(|| Self { clip: Arc::new(clip), stride })
    }
}

/// À-coups d'un clip : écart moyen (radians) de chaque rotation d'os à la moyenne de ses deux
/// voisines. Certains cycles du jeu sont décodés en dents de scie (les pieds sautent d'une image
/// à l'autre) : on prend le plus lisse.
pub fn jitter(clip: &DecodedClip) -> f32 {
    let f = &clip.frames;
    let (mut sum, mut n) = (0.0f32, 0usize);
    for i in 1..f.len().saturating_sub(1) {
        for ((a, b), c) in f[i - 1].iter().zip(&f[i]).zip(&f[i + 1]) {
            let mid = a.0.slerp(c.0, 0.5);
            sum += mid.angle_between(b.0);
            n += 1;
        }
    }
    if n == 0 { 0.0 } else { sum / n as f32 }
}

/// Marche et course d'une même allure (fusil, pistolet...).
pub struct Gaits {
    pub walk: Gait,
    pub run: Option<Gait>,
}

/// Allures proposées : (nom dans les clips du jeu, libellé).
pub const STYLES: [(&str, &str, &str); 6] = [
    ("Rifle", "Fusil", "Rifle"),
    ("Pistol", "Pistolet", "Pistol"),
    ("Shoulder", "Lance-roquettes", "Rocket launcher"),
    ("GrenadeLauncher", "Lance-grenades", "Grenade launcher"),
    ("MedPack", "Trousse de soins", "Medical kit"),
    ("AceTool", "Outil de construction", "Construction tool"),
];

impl Gaits {
    /// Cycles « marche vers l'avant » et « course vers l'avant » d'une allure : les plus lisses
    /// de cette allure (arme prête d'abord), sinon ceux d'une autre allure.
    pub fn load(net: &Network, style: &str) -> Option<Self> {
        let clips = net.main_clips();
        let find = |what: &str| {
            let mut c: Vec<(bool, bool, &forgelight::morpheme::ClipInfo)> = clips
                .iter()
                .filter_map(|c| {
                    let l = c.name.to_ascii_lowercase();
                    let rest = l.strip_prefix("male_")?;
                    let (s, rest) = rest.split_once('_')?;
                    // droit devant : « WalkNorthActive_Full », pas « WalkNorthWest... » ni « ..._TurnLeft90 »
                    let tail = rest.strip_prefix(&format!("{}north", what.to_ascii_lowercase()))?;
                    matches!(tail, "active_full" | "passive_full" | "_full")
                        .then(|| (!s.eq_ignore_ascii_case(style), !c.name.contains("Active"), *c))
                })
                .collect();
            c.sort_by(|a, b| (a.0, a.1, &a.2.name).cmp(&(b.0, b.1, &b.2.name)));
            c.into_iter().find_map(|(.., c)| {
                let clip = DecodedClip::decode(net, c).ok().filter(|d| jitter(d) < MAX_JITTER)?;
                Gait::new(clip)
            })
        };
        Some(Self { walk: find("Walk")?, run: find("Run") })
    }
}

/// Marche automatique, telle que la scène la joue.
#[derive(Clone)]
pub struct Walking {
    pub gaits: Arc<Gaits>,
    pub fps: f32,
}

/// Où en est le personnage sur son trajet à une image.
#[derive(Debug, Clone, Copy)]
pub struct Stride {
    /// vitesse à l'horizontale (m/s)
    pub speed: f32,
    /// direction de la marche (lacet, radians, 0 = +z)
    pub heading: f32,
    /// avancement dans le cycle (0..1)
    pub phase: f32,
    /// part de la course dans le mélange marche / course (0..1)
    pub run: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn horizontal(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

/// Le trajet de la racine à l'image `frame`, s'il marche : entre deux clés éloignées d'au moins
/// 30 cm, toutes deux au sol (`on_ground`), sans animation des os entre elles (une animation
/// déjà posée garde la main). `seen` : les cycles déjà comptés depuis la clé de départ, complétés
/// au passage (voir [`crate::trail`]).
pub fn stride(root: &Track, bones: &[Track], frame: f32, fps: f32, gaits: &Gaits, on_ground: impl Fn(&Key) -> bool, seen: &mut crate::trail::Steps) -> Option<Stride> {
    let keys = &root.keys;
    let i = keys.partition_point(|k| (k.frame as f32) <= frame);
    if i == 0 || i >= keys.len() {
        return None;
    }
    let (a, b) = (&keys[i - 1], &keys[i]);
    let (pa, pb) = (Vec3::from(a.t), Vec3::from(b.t));
    if !is_travel(a, b) || !(on_ground(a) && on_ground(b)) {
        return None;
    }
    let posed = |t: &Track| t.keys.get(t.keys.partition_point(|k| k.frame < a.frame)).is_some_and(|k| k.frame <= b.frame);
    if bones.iter().any(posed) {
        return None;
    }
    let at = |f: f32| root.sample(f).map(|t| t.translation);
    let dt = 1.0 / SUBSTEPS as f32;
    // vitesse (m/s) et part de la course entre deux sous-pas
    let pace = |p: Vec3, q: Vec3| {
        let v = horizontal(q - p).length() * fps / dt;
        let run = if gaits.run.is_some() { smooth(RUN_FROM, RUN_TO, v) } else { 0.0 };
        (v, run)
    };
    let stride_len = |run: f32| match &gaits.run {
        Some(r) => gaits.walk.stride + (r.stride - gaits.walk.stride) * run,
        None => gaits.walk.stride,
    };
    // cycles parcourus depuis la clé de départ, en reprenant à la dernière image entière connue
    if seen.is_empty() {
        seen.push((pa, 0.0));
    }
    let known = ((frame - a.frame as f32) as usize).min(seen.len() - 1);
    let (mut p, mut phase) = seen[known];
    let mut f = (a.frame + known as i32) as f32;
    while f < frame {
        let next = (f + dt).min(frame);
        let q = at(next)?;
        let (_, run) = pace(p, q);
        phase += horizontal(q - p).length() / stride_len(run);
        (f, p) = (next, q);
        if f == (a.frame + seen.len() as i32) as f32 {
            seen.push((p, phase));
        }
    }
    // vitesse et direction à cette image
    let (p0, p1) = (at((frame - dt * 0.5).max(a.frame as f32))?, at((frame + dt * 0.5).min(b.frame as f32))?);
    let span = ((frame + dt * 0.5).min(b.frame as f32) - (frame - dt * 0.5).max(a.frame as f32)).max(1e-4);
    let d = horizontal(p1 - p0);
    let (speed, run) = pace(p0, p0 + d * (dt / span));
    let dir = if d.length() > 1e-5 { d } else { horizontal(pb - pa) };
    Some(Stride { speed, heading: dir.x.atan2(dir.z), phase: phase.fract(), run })
}

/// Pose de marche : la pose `pose` (transformations locales) mêlée au cycle, et la racine
/// tournée vers où il va. Rien à faire à l'arrêt.
pub fn apply(gaits: &Gaits, s: &Stride, sk: &Skeleton, pose: &mut [Transform], root: &mut Transform) {
    let w = smooth(0.0, FULL_WALK, s.speed);
    if w <= 0.0 {
        return;
    }
    // il regarde où il va (lacet seulement)
    let q = root.rotation;
    let fwd = q * Vec3::Z;
    let mut delta = s.heading - fwd.x.atan2(fwd.z);
    delta = (delta + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    root.rotation = (Quat::from_rotation_y(delta * w) * q).normalize();

    let sample = |g: &Gait| {
        let opts = crate::clips::BlendOptions { mode: crate::clips::BlendMode::Replace, weight: 1.0, mask: None };
        let mapping = g.clip.bone_mapping(sk);
        g.clip.blend_onto(sk, &mapping, s.phase * g.clip.duration(), pose, &opts, 1.0)
    };
    let walk = sample(&gaits.walk);
    let run = gaits.run.as_ref().filter(|_| s.run > 0.0).map(sample);
    for (b, base) in pose.iter_mut().enumerate() {
        let mut target = match walk[b] {
            Some(t) => t,
            None => continue,
        };
        if let Some(Some(r)) = run.as_ref().map(|r| r[b]) {
            target = lerp(&target, &r, s.run);
        }
        *base = lerp(base, &target, w);
    }
}

/// Mélange de deux transformations (rotation par le plus court chemin).
fn lerp(a: &Transform, b: &Transform, t: f32) -> Transform {
    let mut a = *a;
    if a.rotation.dot(b.rotation) < 0.0 {
        a.rotation = -a.rotation;
    }
    a.lerp(b, t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Interp;

    fn gaits() -> Gaits {
        // cycle factice : 1 s, 2 m ; la course : 0,5 s, 2 m
        let clip = |secs: f32, dist: f32| {
            let n = (secs * 30.0) as usize + 1;
            DecodedClip {
                name: "test".into(),
                sample_rate: 30.0,
                bone_hashes: Vec::new(),
                bind: Vec::new(),
                frames: vec![Vec::new(); n],
                trajectory: Some((0..n).map(|i| (Quat::IDENTITY, Vec3::Z * dist * i as f32 / (n - 1) as f32)).collect()),
            }
        };
        Gaits { walk: Gait::new(clip(1.0, 2.0)).unwrap(), run: Gait::new(clip(0.5, 2.0)) }
    }

    fn key(frame: i32, t: [f32; 3]) -> Key {
        let tr = Transform { translation: Vec3::from(t), rotation: Quat::IDENTITY, scale: Vec3::ONE };
        Key::new(frame, &tr, Interp::Linear)
    }

    #[test]
    fn phase_follows_distance() {
        let g = gaits();
        // 3 m vers +x en 90 images à 30 i/s : 1 m/s, en marche
        let root = Track { keys: vec![key(0, [0.0, 0.0, 0.0]), key(90, [3.0, 0.0, 0.0])] };
        let s = stride(&root, &[], 45.0, 30.0, &g, |_| true, &mut Vec::new()).unwrap();
        assert!((s.speed - 1.0).abs() < 1e-3, "{s:?}");
        assert!((s.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        // 1,5 m parcourus = 0,75 cycle de 2 m
        assert!((s.phase - 0.75).abs() < 1e-3, "{s:?}");
        assert_eq!(s.run, 0.0);
        // à 6 m/s, il court
        let fast = Track { keys: vec![key(0, [0.0, 0.0, 0.0]), key(30, [0.0, 0.0, 6.0])] };
        let s = stride(&fast, &[], 10.0, 30.0, &g, |_| true, &mut Vec::new()).unwrap();
        assert!((s.run - 1.0).abs() < 1e-6 && s.heading.abs() < 1e-3, "{s:?}");
    }

    #[test]
    fn no_walk_when_close_or_animated() {
        let g = gaits();
        let near = Track { keys: vec![key(0, [0.0, 0.0, 0.0]), key(90, [0.2, 0.0, 0.0])] };
        assert!(stride(&near, &[], 45.0, 30.0, &g, |_| true, &mut Vec::new()).is_none());
        let root = Track { keys: vec![key(0, [0.0, 0.0, 0.0]), key(90, [3.0, 0.0, 0.0])] };
        let bones = [Track { keys: vec![key(40, [0.0; 3])] }];
        assert!(stride(&root, &bones, 45.0, 30.0, &g, |_| true, &mut Vec::new()).is_none());
        // une clé en l'air : pas de marche
        assert!(stride(&root, &[], 45.0, 30.0, &g, |k| k.frame != 90, &mut Vec::new()).is_none());
        // avant la première clé, après la dernière : immobile
        assert!(stride(&root, &[], 95.0, 30.0, &g, |_| true, &mut Vec::new()).is_none());
    }

    #[test]
    fn turns_toward_travel() {
        let g = gaits();
        let sk = Skeleton { bones: Vec::new() };
        let s = Stride { speed: 1.0, heading: std::f32::consts::FRAC_PI_2, phase: 0.0, run: 0.0 };
        let mut root = Transform { translation: Vec3::ZERO, rotation: Quat::from_rotation_y(-2.5), scale: Vec3::ONE };
        apply(&g, &s, &sk, &mut [], &mut root);
        let f = root.rotation * Vec3::Z;
        assert!((f - Vec3::X).length() < 1e-4, "{f}");
        // à l'arrêt : rien ne change
        let mut still = Transform { translation: Vec3::ZERO, rotation: Quat::from_rotation_y(-2.5), scale: Vec3::ONE };
        apply(&g, &Stride { speed: 0.0, ..s }, &sk, &mut [], &mut still);
        assert!(still.rotation.abs_diff_eq(Quat::from_rotation_y(-2.5), 1e-6));
    }
}

#[cfg(test)]
mod real {
    use super::*;

    /// Cycles retenus pour chaque allure. `cargo test --release -- --ignored gait_choice --nocapture`
    #[test]
    #[ignore]
    fn gait_choice() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = forgelight::GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let net = game.load_network(NETWORK).unwrap();
        for (style, ..) in STYLES {
            let g = Gaits::load(&net, style).unwrap();
            assert!(jitter(&g.walk.clip) < MAX_JITTER);
            println!("{style:<16} marche {:<40} course {:?}", g.walk.clip.name, g.run.as_ref().map(|r| &r.clip.name));
        }
    }

    /// À-coups et écart des pieds de chaque cycle de marche / course du jeu, joué à sa propre vitesse
    /// sur un vrai squelette. `cargo test --release -- --ignored gait_slide --nocapture`
    #[test]
    #[ignore]
    fn gait_slide() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = forgelight::GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let net = game.load_network(NETWORK).unwrap();
        let sk = game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap().skeleton;
        let rig = crate::dance::Rig::find(&sk).unwrap();
        for c in net.main_clips() {
            let l = c.name.to_ascii_lowercase();
            if !(l.contains("north") && l.ends_with("_full")) || l.contains("turn") || l.contains("crouch") || l.contains("east") || l.contains("west") {
                continue;
            }
            let Some(g) = DecodedClip::decode(&net, c).ok().and_then(Gait::new) else { continue };
            let mapping = g.clip.bone_mapping(&sk);
            let opts = crate::clips::BlendOptions { mode: crate::clips::BlendMode::Replace, weight: 1.0, mask: None };
            let rest: Vec<Transform> = sk.bones.iter().map(|b| b.rest_local).collect();
            let n = 120;
            let dur = g.clip.duration();
            let speed = g.stride / dur;
            let (mut lowest, mut slide) = (f32::MAX, 0.0f32);
            let mut feet_at = Vec::new();
            for i in 0..=n {
                let t = dur * i as f32 / n as f32;
                let pose: Vec<Transform> = g.clip.blend_onto(&sk, &mapping, t, &rest, &opts, 1.0).iter().zip(&rest).map(|(p, r)| p.unwrap_or(*r)).collect();
                let w = sk.world_matrices(&pose, glam::Mat4::IDENTITY);
                let root = g.clip.root_delta_at(t).translation;
                let feet = [w[rig.ankle[0]].w_axis.truncate() + root, w[rig.ankle[1]].w_axis.truncate() + root];
                lowest = lowest.min(feet[0].y).min(feet[1].y);
                feet_at.push(feet);
                if let Some(p) = feet_at.len().checked_sub(2).map(|i| feet_at[i]) {
                    let mv = |s: usize| Vec3::new(feet[s].x - p[s].x, 0.0, feet[s].z - p[s].z).length();
                    slide += mv(0).min(mv(1));
                }
            }
            let swing: f32 = feet_at.iter().map(|f| (f[0].z - f[1].z).abs()).fold(0.0, f32::max);
            let _ = lowest;
            println!("{:<48} {:>5.2} m/s  cycle {:.2} s  à-coups {:.4}  pied posé glisse {:>4.0} %  écart max des pieds {:.2} m", c.name, speed, dur, jitter(&g.clip), 100.0 * slide / g.stride, swing);
        }
    }
}
