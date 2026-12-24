//! Tracé des déplacements : la ligne au sol que suit un personnage d'une clé de position à
//! l'autre (point A, point B…), montrée dans la vue de travail. Calculé comme l'affichage du
//! personnage (même courbe entre les clés, mêmes marches d'escalier) : il passe exactement
//! dessus. Jamais dans la prise, les photos ni les vidéos.

use crate::anim::{Interp, Track};
use crate::relief::Footing;
use crate::render::Lines;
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

/// Un trajet d'une traite, d'un arrêt au suivant.
#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    /// (image, position des pieds), dans l'ordre
    pub points: Vec<(f32, Vec3)>,
    /// clés traversées sans s'arrêter, entre deux trajets d'au moins [`MIN_TRAVEL`]
    pub via: Vec<Vec3>,
}

fn horizontal(v: Vec3) -> f32 {
    Vec3::new(v.x, 0.0, v.z).length()
}

/// Les trajets d'une piste de la racine. Une attente les sépare ; un palier (il saute d'un
/// endroit à l'autre sans parcourir le chemin) aussi.
pub fn legs(track: &Track, ground: Option<&Footing>) -> Vec<Leg> {
    let mut out = Vec::new();
    let mut cur = Leg { points: Vec::new(), via: Vec::new() };
    let mut finish = |leg: &mut Leg| {
        let leg = std::mem::replace(leg, Leg { points: Vec::new(), via: Vec::new() });
        let len: f32 = leg.points.windows(2).map(|w| horizontal(w[1].1 - w[0].1)).sum();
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
        let mut push = |f: f32, p: Vec3| {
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
    }
    finish(&mut cur);
    out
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
/// à l'arrivée. Derrière le décor, il se devine encore.
pub fn draw(l: &mut Lines, leg: &Leg, frame: f32, eye: Vec3, selected: bool) {
    let alpha = if selected { 1.0 } else { 0.5 };
    let color = |a: f32| [1.0, 0.6, 0.15, a * alpha];
    let up = Vec3::Y * LIFT;
    let mut stroke = |a: Vec3, b: Vec3, k: f32| {
        l.line(a, b, color(k), false);
        l.line(a, b, color(k * 0.3), true);
    };
    let mut next = CHEVRON_EVERY * 0.5;
    let mut done = 0.0;
    for w in leg.points.windows(2) {
        let ((_, a), (f, b)) = (w[0], w[1]);
        let k = if f <= frame { 0.4 } else { 1.0 };
        let (a, b) = (a + up, b + up);
        let d = b - a;
        let flat = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
        let side = Vec3::new(-flat.z, 0.0, flat.x);
        // trois lignes côte à côte : un trait plus épais, d'à peu près la même largeur à l'écran
        let px = eye.distance(a) * 0.0012;
        for s in [-px, 0.0, px] {
            stroke(a + side * s, b + side * s, k);
        }
        let len = d.length();
        while next <= done + len {
            let tip = a + d * ((next - done) / len);
            for s in [side, -side] {
                stroke(tip, tip - flat * CHEVRON + s * CHEVRON * 0.7, k);
            }
            next += CHEVRON_EVERY;
        }
        done += len;
    }
    let (Some((_, start)), Some((_, end))) = (leg.points.first(), leg.points.last()) else { return };
    for p in leg.via.iter().chain([start]) {
        l.circle(*p + up, Vec3::Y, 0.12, color(0.9));
    }
    for r in [0.12, 0.25] {
        l.circle(*end + up, Vec3::Y, r, color(1.0));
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
