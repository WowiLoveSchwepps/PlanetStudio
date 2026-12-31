//! Tracé des déplacements : la ligne au sol que suit un personnage d'une clé de position à
//! l'autre (point A, point B…), montrée dans la vue de travail. Calculé comme l'affichage du
//! personnage (même courbe entre les clés, mêmes marches d'escalier) : il passe exactement
//! dessus. Jamais dans la prise, les photos ni les vidéos.

use crate::anim::{Interp, Track};
use crate::relief::Footing;
use crate::render::Lines;
use crate::scene::Scene;
use glam::Vec3;
use std::sync::Arc;

/// Longueur minimale (m, à l'horizontale) d'un trajet montré : en dessous, il piétine.
const MIN_TRAVEL: f32 = 0.3;
/// Distance (m) sous laquelle deux clés voisines sont au même endroit : il attend.
const STILL: f32 = 0.001;
/// Écart minimal (m) entre deux points gardés du tracé.
const SPACING: f32 = 0.05;
/// Hauteur (m) du tracé au-dessus du sol, pour ne pas s'y enfoncer.
const LIFT: f32 = 0.03;
/// Distance (m) entre deux chevrons, et leur taille.
const CHEVRON_EVERY: f32 = 1.0;
const CHEVRON: f32 = 0.14;

/// Vitesse (m/s) des cycles de sprint du jeu : au-delà, un soldat va trop vite.
pub const SPRINT: f32 = 6.5;
/// Allures d'un soldat : vitesse (m/s) des cycles du jeu, libellés.
pub const PACES: [(f32, &str, &str); 3] = [(2.0, "Marche", "Walk"), (4.0, "Course", "Run"), (SPRINT, "Sprint", "Sprint")];
/// Dépassement toléré : les clés tombent sur des images entières.
const TOLERANCE: f32 = 1.02;

/// Le chemin d'une clé à la suivante.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub from: i32,
    pub to: i32,
    /// distance parcourue à l'horizontale, virages compris (m)
    pub length: f32,
    /// arrivée (pieds)
    pub end: Vec3,
}

impl Step {
    pub fn seconds(&self, fps: f32) -> f32 {
        (self.to - self.from) as f32 / fps.max(0.1)
    }

    /// Vitesse moyenne (m/s).
    pub fn speed(&self, fps: f32) -> f32 {
        self.length / self.seconds(fps).max(1e-4)
    }

    /// Assez long pour compter (une animation enregistrée image par image n'a que des petits pas).
    pub fn is_travel(&self) -> bool {
        self.length >= MIN_TRAVEL
    }

    pub fn too_fast(&self, fps: f32) -> bool {
        self.is_travel() && self.speed(fps) > SPRINT * TOLERANCE
    }
}

/// Un trajet d'une traite, d'un arrêt au suivant.
#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    /// (image, position des pieds), dans l'ordre
    pub points: Vec<(f32, Vec3)>,
    /// clés traversées sans s'arrêter, entre deux trajets d'au moins [`MIN_TRAVEL`]
    pub via: Vec<Vec3>,
    /// de clé en clé
    pub steps: Vec<Step>,
}

fn horizontal(v: Vec3) -> f32 {
    Vec3::new(v.x, 0.0, v.z).length()
}

/// Les trajets d'une piste de la racine. Une attente les sépare ; un palier (il saute d'un
/// endroit à l'autre sans parcourir le chemin) aussi.
pub fn legs(track: &Track, ground: Option<&Footing>) -> Vec<Leg> {
    let mut out = Vec::new();
    let empty = || Leg { points: Vec::new(), via: Vec::new(), steps: Vec::new() };
    let mut cur = empty();
    let mut finish = |leg: &mut Leg| {
        let leg = std::mem::replace(leg, empty());
        let len: f32 = leg.steps.iter().map(|s| s.length).sum();
        if len >= MIN_TRAVEL {
            out.push(leg);
        }
    };
    let mut prev_len = 0.0;
    for i in 1..track.keys.len() {
        let (a, b) = (&track.keys[i - 1], &track.keys[i]);
        let (pa, pb) = (Vec3::from(a.t), Vec3::from(b.t));
        if a.interp == Interp::Step || pa.distance(pb) < STILL {
            finish(&mut cur);
            continue;
        }
        let len = horizontal(pb - pa);
        if !cur.points.is_empty() && prev_len >= MIN_TRAVEL && len >= MIN_TRAVEL {
            cur.via.push(cur.points[cur.points.len() - 1].1);
        }
        prev_len = len;
        let end = b.frame as f32;
        let points = &mut cur.points;
        let (mut length, mut last) = (0.0, None::<Vec3>);
        let mut push = |f: f32, p: Vec3| {
            length += last.map_or(0.0, |q| horizontal(p - q));
            last = Some(p);
            if f >= end || points.last().is_none_or(|(_, q)| q.distance(p) >= SPACING) {
                points.push((f, p));
            }
        };
        let grounded = ground.is_some_and(|g| crate::scene::ground_along(track, g, i, end, &mut push).is_some());
        if !grounded {
            // en l'air (un saut) ou sans décor : la courbe des clés
            for f in a.frame..=b.frame {
                if let Some(t) = track.sample(f as f32) {
                    push(f as f32, t.translation);
                }
            }
        }
        cur.steps.push(Step { from: a.frame, to: b.frame, length, end: last.unwrap_or(pb) });
    }
    finish(&mut cur);
    out
}

/// Changement de durée d'un trajet : l'arrivée passe de l'image `old` à l'image `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retime {
    pub from: i32,
    pub old: i32,
    pub to: i32,
}

impl Retime {
    /// Nouvelle place d'une image : la même jusqu'au départ, à la même part du trajet pendant,
    /// décalée d'autant après l'arrivée.
    pub fn map(&self, f: i32) -> i32 {
        if f <= self.from {
            f
        } else if f >= self.old {
            f + self.to - self.old
        } else {
            let part = (f - self.from) as f32 / (self.old - self.from) as f32;
            self.from + (part * (self.to - self.from) as f32).round() as i32
        }
    }

    fn apply(&self, track: &mut Track) {
        for k in &mut track.keys {
            let during = k.frame > self.from && k.frame < self.old;
            k.frame = self.map(k.frame);
            if during {
                k.frame = k.frame.clamp(self.from, self.to - 1);
            }
        }
        // trajet raccourci : deux clés peuvent tomber sur la même image, la première reste
        track.keys.dedup_by_key(|k| k.frame);
    }
}

/// Donne au personnage `id` la vitesse moyenne `speed` (m/s) sur le trajet qui arrive à l'image
/// `to` : l'arrivée change d'image, et ses clés suivantes (racine, os, pièces et armes attachées)
/// se décalent d'autant, comme les tirs de ses armes. `None` si aucun trajet n'arrive à cette image.
pub fn set_pace(scene: &mut Scene, id: u64, to: i32, speed: f32, fps: f32) -> Option<Retime> {
    // lui et tout ce qu'il porte
    let mut ids = vec![id];
    let mut i = 0;
    while i < ids.len() {
        let more: Vec<u64> = scene.actors.iter().filter(|a| a.attachment.as_ref().is_some_and(|t| t.parent() == ids[i])).map(|a| a.id).collect();
        ids.extend(more.into_iter().filter(|m| !ids.contains(m)).collect::<Vec<_>>());
        i += 1;
    }
    let mut done = None::<Retime>;
    // la courbe entre les clés dépend de leurs images : sa longueur change un peu avec la durée
    for _ in 0..4 {
        let old = done.map_or(to, |r| r.to);
        let legs = legs(&scene.actor(id)?.anim.root, scene.ground.as_ref());
        let Some(step) = legs.iter().flat_map(|l| &l.steps).find(|s| s.to == old) else { break };
        let frames = (step.length / speed * fps - 1e-3).ceil().max(1.0) as i32;
        let r = Retime { from: step.from, old, to: step.from + frames };
        done = Some(Retime { old: to, ..r });
        if r.to == old {
            break;
        }
        for a in scene.actors.iter_mut().filter(|a| ids.contains(&a.id)) {
            r.apply(&mut a.anim.root);
            a.anim.bones.iter_mut().for_each(|t| r.apply(t));
        }
        for b in scene.gunfire.iter_mut().filter(|b| ids.contains(&b.weapon)) {
            b.frame = r.map(b.frame);
        }
    }
    done
}

/// Trajets d'un acteur, recalculés seulement quand ses clés ou le sol changent.
pub struct Cached {
    track: Track,
    ground: Option<Footing>,
    pub legs: Vec<Leg>,
}

impl Cached {
    pub fn new(track: &Track, ground: Option<&Footing>) -> Self {
        Self { track: track.clone(), ground: ground.cloned(), legs: legs(track, ground) }
    }

    pub fn is_current(&self, track: &Track, ground: Option<&Footing>) -> bool {
        let same_ground = match (&self.ground, ground) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.relief, &b.relief) && a.ground == b.ground,
            (None, None) => true,
            _ => false,
        };
        same_ground && self.track == *track
    }
}

/// Dessine un trajet : la ligne (estompée là où il est déjà passé à l'image `frame`), des
/// chevrons dans le sens de la marche, un petit cercle au départ et aux étapes, un double cercle
/// à l'arrivée. Derrière le décor, il se devine encore. En rouge là où un soldat irait plus vite
/// qu'un sprint (`soldier_fps` : images par seconde, `None` pour un véhicule).
pub fn draw(l: &mut Lines, leg: &Leg, frame: f32, eye: Vec3, selected: bool, soldier_fps: Option<f32>) {
    let alpha = if selected { 1.0 } else { 0.5 };
    let too_fast = |s: Option<&Step>| soldier_fps.zip(s).is_some_and(|(fps, s)| s.too_fast(fps));
    let color = |a: f32, fast: bool| if fast { [1.0, 0.2, 0.15, a * alpha] } else { [1.0, 0.6, 0.15, a * alpha] };
    let up = Vec3::Y * LIFT;
    let mut stroke = |a: Vec3, b: Vec3, k: f32, fast: bool| {
        l.line(a, b, color(k, fast), false);
        l.line(a, b, color(k * 0.3, fast), true);
    };
    let mut steps = leg.steps.iter().peekable();
    let mut next = CHEVRON_EVERY * 0.5;
    let mut done = 0.0;
    for w in leg.points.windows(2) {
        let ((_, a), (f, b)) = (w[0], w[1]);
        let k = if f <= frame { 0.4 } else { 1.0 };
        while steps.next_if(|s| (s.to as f32) < f).is_some() {}
        let fast = too_fast(steps.peek().copied());
        let (a, b) = (a + up, b + up);
        let d = b - a;
        let flat = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
        let side = Vec3::new(-flat.z, 0.0, flat.x);
        // trois lignes côte à côte : un trait plus épais, d'à peu près la même largeur à l'écran
        let px = eye.distance(a) * 0.0012;
        for s in [-px, 0.0, px] {
            stroke(a + side * s, b + side * s, k, fast);
        }
        let len = d.length();
        while next <= done + len {
            let tip = a + d * ((next - done) / len);
            for s in [side, -side] {
                stroke(tip, tip - flat * CHEVRON + s * CHEVRON * 0.7, k, fast);
            }
            next += CHEVRON_EVERY;
        }
        done += len;
    }
    let (Some((_, start)), Some((_, end))) = (leg.points.first(), leg.points.last()) else { return };
    for p in leg.via.iter().chain([start]) {
        l.circle(*p + up, Vec3::Y, 0.12, color(0.9, false));
    }
    for r in [0.12, 0.25] {
        l.circle(*end + up, Vec3::Y, r, color(1.0, too_fast(leg.steps.last())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Key;
    use crate::relief::Relief;
    use forgelight::Transform;

    fn key(frame: i32, t: [f32; 3], interp: Interp) -> Key {
        Key::new(frame, &Transform { translation: Vec3::from(t), ..Transform::IDENTITY }, interp)
    }

    fn track(keys: &[(i32, [f32; 3])]) -> Track {
        Track { keys: keys.iter().map(|&(f, t)| key(f, t, Interp::Smooth)).collect() }
    }

    /// Le tracé va de A à B et passe là où est le personnage à chaque image.
    #[test]
    fn follows_the_character_from_a_to_b() {
        let t = track(&[(0, [0.0; 3]), (60, [4.0, 0.0, 1.0]), (120, [5.0, 0.0, 6.0])]);
        let l = legs(&t, None);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].points[0], (0.0, Vec3::ZERO));
        assert_eq!(l[0].points.last(), Some(&(120.0, Vec3::new(5.0, 0.0, 6.0))));
        assert_eq!(l[0].via, [Vec3::new(4.0, 0.0, 1.0)]);
        for (f, p) in &l[0].points {
            assert!(t.sample(*f).unwrap().translation.distance(*p) < 1e-4, "image {f}");
        }
    }

    /// Une attente sépare deux trajets ; ni piétinement, ni téléportation, ni clé seule.
    #[test]
    fn only_real_travel() {
        let b = [3.0, 0.0, 0.0];
        assert_eq!(legs(&track(&[(0, [0.0; 3]), (30, b), (60, b), (90, [3.0, 0.0, 3.0])]), None).len(), 2);
        assert!(legs(&track(&[(0, [0.0; 3]), (30, [0.2, 0.0, 0.0])]), None).is_empty());
        assert!(legs(&track(&[(0, b)]), None).is_empty());
        assert!(legs(&Track { keys: vec![key(0, [0.0; 3], Interp::Step), key(30, b, Interp::Step)] }, None).is_empty());
    }

    /// Déplacement enregistré image par image (animation avec déplacement) : un seul trajet,
    /// sans étape à chaque clé.
    #[test]
    fn baked_motion_is_one_leg() {
        let keys: Vec<_> = (0..=60).map(|f| (f, [f as f32 * 0.05, 0.0, 0.0])).collect();
        let l = legs(&track(&keys), None);
        assert_eq!(l.len(), 1);
        assert!(l[0].via.is_empty());
    }

    fn model() -> Arc<forgelight::Model> {
        Arc::new(forgelight::Model {
            name: String::new(),
            meshes: Vec::new(),
            skeleton: Default::default(),
            bounds_min: Vec3::ZERO,
            bounds_max: Vec3::ONE,
            warnings: Vec::new(),
            equip_slot: None,
            covered_slots: Vec::new(),
            effects: Vec::new(),
            material: None,
        })
    }

    fn walker(keys: &[(i32, [f32; 3])]) -> (Scene, u64) {
        let mut scene = Scene::default();
        let id = scene.add("soldat.adr", model());
        scene.actor_mut(id).unwrap().anim.root = track(keys);
        (scene, id)
    }

    fn frames(t: &Track) -> Vec<i32> {
        t.keys.iter().map(|k| k.frame).collect()
    }

    /// 30 m en 2 s : trop rapide ; ramené au sprint, il arrive en 4,6 s et la suite se décale
    /// d'autant, pas ce qui précède ni les autres personnages.
    #[test]
    fn slows_down_to_a_sprint() {
        let b = [30.0, 0.0, 0.0];
        let (mut scene, id) = walker(&[(0, [0.0; 3]), (30, [0.0; 3]), (90, b), (120, b)]);
        let other = scene.add("autre.adr", model());
        scene.actor_mut(other).unwrap().anim.root = track(&[(0, [0.0; 3]), (100, b)]);
        // l'arme qu'il porte suit
        let weapon = scene.add("arme.adr", model());
        let w = scene.actor_mut(weapon).unwrap();
        w.attachment = Some(crate::scene::Attachment::BoneMerge { parent: id });
        w.anim.root = track(&[(90, [0.0; 3])]);
        // un os : une clé à mi-chemin, une après l'arrivée
        scene.actor_mut(id).unwrap().anim.bones = vec![track(&[(10, [0.0; 3]), (60, [0.0; 3]), (110, [0.0; 3])])];
        // tirs : avant de partir, à mi-chemin, après l'arrivée, et un de l'autre personnage
        let burst = |weapon: u64, frame: i32| crate::gunfire::Burst {
            id: frame as u64,
            weapon,
            frame,
            shots: 3,
            rate: 600.0,
            target: [0.0; 3],
            normal: None,
            material: String::new(),
            spread: 0.0,
            speed: 500.0,
            tracer: false,
            recoil: 1.0,
            seed: 0,
            throw: None,
        };
        scene.gunfire = vec![burst(weapon, 20), burst(weapon, 60), burst(weapon, 100), burst(other, 100)];
        let step = legs(&scene.actor(id).unwrap().anim.root, None)[0].steps[0];
        assert!((step.length - 30.0).abs() < 1e-2 && (step.speed(30.0) - 15.0).abs() < 0.01 && step.too_fast(30.0));
        let r = set_pace(&mut scene, id, 90, SPRINT, 30.0).unwrap();
        let frames_needed = (30.0f32 / 6.5 * 30.0).ceil() as i32;
        assert_eq!(r, Retime { from: 30, old: 90, to: 30 + frames_needed });
        let a = scene.actor(id).unwrap();
        assert_eq!(frames(&a.anim.root), [0, 30, r.to, r.to + 30]);
        assert_eq!(frames(&a.anim.bones[0]), [10, r.map(60), r.to + 20]);
        assert_eq!(r.map(60), 30 + (frames_needed as f32 / 2.0).round() as i32);
        assert_eq!(frames(&scene.actor(weapon).unwrap().anim.root), [r.to]);
        assert_eq!(frames(&scene.actor(other).unwrap().anim.root), [0, 100]);
        assert_eq!(scene.gunfire.iter().map(|b| b.frame).collect::<Vec<_>>(), [20, r.map(60), r.to + 10, 100]);
        assert!(!legs(&a.anim.root, None)[0].steps[0].too_fast(30.0));
        // rien n'arrive à cette image
        assert!(set_pace(&mut scene, id, 7, SPRINT, 30.0).is_none());
    }

    /// Trajet courbe par trois points : chaque tronçon finit sous le sprint malgré la courbe qui
    /// change avec les images ; raccourcir garde les clés dans l'ordre.
    #[test]
    fn curved_path_ends_under_the_limit() {
        let (mut scene, id) = walker(&[(0, [0.0; 3]), (20, [12.0, 0.0, 9.0]), (40, [20.0, 0.0, -9.0])]);
        let r = set_pace(&mut scene, id, 20, SPRINT, 30.0).unwrap();
        set_pace(&mut scene, id, 20 + r.to, SPRINT, 30.0).unwrap();
        let steps = |s: &Scene| legs(&s.actor(id).unwrap().anim.root, None)[0].steps.clone();
        assert!(steps(&scene).iter().all(|s| s.speed(30.0) < SPRINT * 1.1), "{:?}", steps(&scene));
        let mut t = track(&[(0, [0.0; 3]), (1, [0.0; 3]), (2, [0.0; 3]), (9, [0.0; 3]), (10, [0.0; 3]), (15, [0.0; 3])]);
        Retime { from: 0, old: 10, to: 2 }.apply(&mut t);
        assert_eq!(frames(&t), [0, 1, 2, 7]);
    }

    /// Sur une marche de 25 cm : le tracé suit le sol, comme les pieds, pas la ligne droite.
    #[test]
    fn climbs_the_step() {
        let slab = |x0: f32, x1: f32, y: f32| {
            let p = |x: f32, z: f32| Vec3::new(x, y, z);
            [[p(x0, -2.0), p(x1, -2.0), p(x0, 2.0)], [p(x1, -2.0), p(x1, 2.0), p(x0, 2.0)]]
        };
        let mut solids: Vec<[Vec3; 3]> = slab(-5.0, 0.0, 0.0).to_vec();
        solids.extend(slab(0.0, 5.0, 0.25));
        let g = Footing { relief: Arc::new(Relief::new(Vec::new(), solids).unwrap()), ground: 0.0, max_slope: 35.0 };
        let t = track(&[(0, [-3.0, 0.0, 0.0]), (60, [3.0, 0.25, 0.0])]);
        let l = legs(&t, Some(&g));
        assert_eq!(l.len(), 1);
        for (f, p) in &l[0].points {
            assert!((p.y - if p.x < 0.0 { 0.0 } else { 0.25 }).abs() < 1e-4, "image {f} : {p}");
        }
        // le cache voit le sol et les clés changer
        let c = Cached::new(&t, Some(&g));
        assert!(c.is_current(&t, Some(&g)));
        assert!(!c.is_current(&t, None));
        assert!(!c.is_current(&track(&[(0, [0.0; 3])]), Some(&g)));
    }
}
