//! Courbe de vitesse d'un mouvement de caméra : le temps en horizontal, la vitesse en vertical,
//! réglée point par point.
//!
//! Seule sa forme compte : la durée et le trajet du mouvement ne changent pas, la courbe dit
//! où la caméra va plus ou moins vite. L'avancement est l'aire sous la courbe, ramenée à 1.

use serde::{Deserialize, Serialize};

/// Écart minimal entre deux points, en fraction de la durée.
const GAP: f32 = 0.02;
const MAX_POINTS: usize = 24;

/// Points `[temps, vitesse]`, chacun de 0 à 1, dans l'ordre du temps. Le premier est toujours au
/// début (temps 0), le dernier à la fin (temps 1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<[f32; 2]>", into = "Vec<[f32; 2]>")]
pub struct SpeedCurve(Vec<[f32; 2]>);

impl From<Vec<[f32; 2]>> for SpeedCurve {
    /// Remet des points quelconques (fichier modifié à la main) dans les règles.
    fn from(mut pts: Vec<[f32; 2]>) -> Self {
        pts.retain(|p| p.iter().all(|x| x.is_finite()));
        pts.iter_mut().flatten().for_each(|x| *x = x.clamp(0.0, 1.0));
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let [first, inner @ .., last] = pts.as_slice() else {
            return Self::eased();
        };
        let mut kept = vec![[0.0, first[1]]];
        for p in inner {
            // demi-écart : un point posé juste à l'écart minimal ne se perd pas à l'arrondi
            let near = |t: f32| (p[0] - t).abs() < GAP * 0.5;
            if kept.len() < MAX_POINTS - 1 && !near(kept[kept.len() - 1][0]) && !near(1.0) {
                kept.push(*p);
            }
        }
        kept.push([1.0, last[1]]);
        Self(kept)
    }
}

impl From<SpeedCurve> for Vec<[f32; 2]> {
    fn from(c: SpeedCurve) -> Self {
        c.0
    }
}

impl SpeedCurve {
    /// Accélère sur le premier quart, vitesse constante, freine sur le dernier quart.
    pub fn eased() -> Self {
        Self(vec![[0.0, 0.0], [0.25, 1.0], [0.75, 1.0], [1.0, 0.0]])
    }

    pub fn constant() -> Self {
        Self(vec![[0.0, 1.0], [1.0, 1.0]])
    }

    /// Trois élans de plus en plus faibles, avec un ralenti entre chaque.
    pub fn bursts() -> Self {
        Self(vec![[0.0, 0.0], [0.23, 1.0], [0.375, 0.25], [0.55, 0.67], [0.725, 0.21], [0.825, 0.37], [1.0, 0.0]])
    }

    pub fn points(&self) -> &[[f32; 2]] {
        &self.0
    }

    /// Ajoute un point et donne sa place ; `None` s'il est trop près d'un autre, ou s'il y en a
    /// déjà beaucoup.
    pub fn insert(&mut self, t: f32, v: f32) -> Option<usize> {
        let i = self.0.partition_point(|p| p[0] <= t);
        let free = i > 0 && i < self.0.len() && t - self.0[i - 1][0] >= GAP && self.0[i][0] - t >= GAP;
        if !free || self.0.len() >= MAX_POINTS {
            return None;
        }
        self.0.insert(i, [t, v.clamp(0.0, 1.0)]);
        Some(i)
    }

    /// Déplace un point sans lui faire dépasser ses voisins ; les deux bouts gardent leur temps.
    pub fn set(&mut self, i: usize, t: f32, v: f32) {
        let t = if i == 0 {
            0.0
        } else if i + 1 == self.0.len() {
            1.0
        } else {
            let (lo, hi) = (self.0[i - 1][0] + GAP, self.0[i + 1][0] - GAP);
            // `max` puis `min` : des voisins très serrés ne font pas paniquer comme `clamp`
            t.max(lo).min(hi)
        };
        self.0[i] = [t, v.clamp(0.0, 1.0)];
    }

    /// Enlève un point, sauf les deux bouts.
    pub fn remove(&mut self, i: usize) -> bool {
        let inner = i > 0 && i + 1 < self.0.len();
        if inner {
            self.0.remove(i);
        }
        inner
    }

    /// Pente de la courbe au point `i` : nulle aux deux bouts, aux sommets et aux creux. Moyenne
    /// harmonique ailleurs (Fritsch-Carlson) : la courbe ne dépasse jamais ses points.
    fn slope(&self, i: usize) -> f32 {
        if i == 0 || i + 1 == self.0.len() {
            return 0.0;
        }
        let [a, b, c] = [self.0[i - 1], self.0[i], self.0[i + 1]];
        let (h0, h1) = (b[0] - a[0], c[0] - b[0]);
        let (d0, d1) = ((b[1] - a[1]) / h0, (c[1] - b[1]) / h1);
        if d0 * d1 <= 0.0 {
            return 0.0;
        }
        let (w0, w1) = (2.0 * h1 + h0, h1 + 2.0 * h0);
        (w0 + w1) / (w0 / d0 + w1 / d1)
    }

    /// Segment `i → i+1` : durée, vitesses et pentes (ramenées à la durée) à ses bouts.
    fn segment(&self, i: usize) -> (f32, [f32; 4]) {
        let h = self.0[i + 1][0] - self.0[i][0];
        (h, [self.0[i][1], self.0[i + 1][1], self.slope(i) * h, self.slope(i + 1) * h])
    }

    /// Segment qui contient `t`, et la fraction de ce segment.
    fn locate(&self, t: f32) -> (usize, f32) {
        let i = self.0.partition_point(|p| p[0] <= t).clamp(1, self.0.len() - 1) - 1;
        (i, ((t - self.0[i][0]) / (self.0[i + 1][0] - self.0[i][0])).clamp(0.0, 1.0))
    }

    /// Vitesse à l'instant `t` (0 → 1), en fraction du haut du graphique.
    pub fn at(&self, t: f32) -> f32 {
        let (i, x) = self.locate(t);
        let (_, [v0, v1, m0, m1]) = self.segment(i);
        let (x2, x3) = (x * x, x * x * x);
        v0 * (2.0 * x3 - 3.0 * x2 + 1.0) + m0 * (x3 - 2.0 * x2 + x) + v1 * (3.0 * x2 - 2.0 * x3) + m1 * (x3 - x2)
    }

    /// Aire sous la courbe de 0 à `t` (primitive exacte de `at`).
    fn area(&self, t: f32) -> f32 {
        let (last, x) = self.locate(t);
        let part = |i: usize, x: f32| {
            let (h, [v0, v1, m0, m1]) = self.segment(i);
            let (x2, x3, x4) = (x * x, x * x * x, x * x * x * x);
            h * (v0 * (x4 * 0.5 - x3 + x)
                + m0 * (x4 * 0.25 - x3 * (2.0 / 3.0) + x2 * 0.5)
                + v1 * (x3 - x4 * 0.5)
                + m1 * (x4 * 0.25 - x3 / 3.0))
        };
        (0..last).map(|i| part(i, 1.0)).sum::<f32>() + part(last, x)
    }

    /// Vitesse moyenne, en fraction du haut du graphique ; `None` si la courbe est à plat tout en
    /// bas : seule la forme compte, le mouvement va alors à vitesse constante.
    pub fn mean(&self) -> Option<f32> {
        Some(self.area(1.0)).filter(|a| *a > 1e-3)
    }

    /// Part du trajet faite à l'instant `t` (0 → 1).
    pub fn travel(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        self.mean().map_or(t, |total| (self.area(t) / total).clamp(0.0, 1.0))
    }

    /// Le mouvement est-il déjà lancé à la première image, encore lancé à la dernière ?
    pub fn moving_at_ends(&self) -> (bool, bool) {
        let flat = self.mean().is_none();
        (flat || self.at(0.0) > 0.0, flat || self.at(1.0) > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> [SpeedCurve; 4] {
        // la dernière : montée par paliers, départ et arrivée déjà lancés, pics serrés
        let rough = vec![[0.0, 0.3], [0.1, 0.35], [0.12, 1.0], [0.14, 0.0], [0.6, 0.0], [0.8, 0.9], [1.0, 0.5]];
        [SpeedCurve::eased(), SpeedCurve::constant(), SpeedCurve::bursts(), rough.into()]
    }

    /// L'avancement va de 0 à 1 sans reculer, et sa pente est bien la vitesse dessinée.
    #[test]
    fn travel_is_the_area_under_the_curve() {
        for c in all() {
            assert_eq!((c.travel(0.0), c.travel(1.0)), (0.0, 1.0));
            let mean = c.mean().unwrap();
            let mut sum = 0.0;
            const N: usize = 4000;
            for k in 0..N {
                let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
                sum += c.at((a + b) * 0.5) / N as f32;
                assert!(c.travel(b) >= c.travel(a) - 1e-6);
                assert!((c.travel(b) - sum / mean).abs() < 1e-3, "{c:?} à {b}");
            }
        }
    }

    /// La courbe passe par ses points et ne les dépasse jamais.
    #[test]
    fn curve_stays_between_its_points() {
        for c in all() {
            for w in c.points().windows(2) {
                assert!((c.at(w[0][0]) - w[0][1]).abs() < 1e-4);
                let (lo, hi) = (w[0][1].min(w[1][1]), w[0][1].max(w[1][1]));
                for k in 0..=50 {
                    let v = c.at(w[0][0] + (w[1][0] - w[0][0]) * k as f32 / 50.0);
                    assert!(v >= lo - 1e-4 && v <= hi + 1e-4, "{c:?} : {v} hors de {lo}..{hi}");
                }
            }
        }
    }

    /// « Douce » garde le mouvement qu'elle donnait avant d'être une courbe.
    #[test]
    fn eased_keeps_its_motion() {
        let c = SpeedCurve::eased();
        let old = |t: f32| {
            let (a, x) = (0.25, t.min(1.0 - t) / 0.25);
            let ramp = if x < 1.0 { a * (x.powi(3) - x.powi(4) * 0.5) } else { a * (0.5 + x - 1.0) } / (1.0 - a);
            if t <= 0.5 { ramp } else { 1.0 - ramp }
        };
        for k in 0..=100 {
            let t = k as f32 / 100.0;
            assert!((c.travel(t) - old(t)).abs() < 1e-5, "{t} : {} au lieu de {}", c.travel(t), old(t));
        }
    }

    #[test]
    fn a_flat_curve_is_constant_speed_whatever_its_height() {
        for v in [0.0, 0.2, 1.0] {
            let c = SpeedCurve::from(vec![[0.0, v], [0.4, v], [1.0, v]]);
            assert!((c.travel(0.3) - 0.3).abs() < 1e-5);
            assert_eq!(c.moving_at_ends(), (true, true));
        }
        assert_eq!(SpeedCurve::bursts().moving_at_ends(), (false, false));
    }

    #[test]
    fn editing_points() {
        let mut c = SpeedCurve::constant();
        let i = c.insert(0.5, 2.0).unwrap();
        assert_eq!(c.points(), [[0.0, 1.0], [0.5, 1.0], [1.0, 1.0]]);
        // trop près d'un autre point, ou hors du graphique
        assert_eq!([c.insert(0.51, 0.5), c.insert(0.0, 0.5), c.insert(1.0, 0.5), c.insert(1.4, 0.5)], [None; 4]);
        // un point ne dépasse pas ses voisins, les bouts ne bougent qu'en hauteur
        c.set(i, 7.0, -3.0);
        c.set(0, 0.3, 0.2);
        c.set(2, 0.3, 0.4);
        assert_eq!(c.points(), [[0.0, 0.2], [1.0 - GAP, 0.0], [1.0, 0.4]]);
        assert!(!c.remove(0) && !c.remove(2) && c.remove(1));
        assert_eq!(c.points().len(), 2);
        // pas de points à l'infini
        for k in 0..200 {
            c.insert(k as f32 / 200.0, 0.5);
        }
        assert_eq!(c.points().len(), MAX_POINTS);
    }

    /// Enregistrée puis relue, une courbe ne change pas ; des points faux sont remis en ordre
    /// plutôt que de faire perdre toute la configuration.
    #[test]
    fn stored_curves() {
        let mut tight = SpeedCurve::constant();
        let i = tight.insert(0.5, 0.1).unwrap();
        tight.insert(0.6, 0.9);
        tight.set(i, 0.9, 0.1);
        for c in all().into_iter().chain([tight]) {
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<SpeedCurve>(&json).unwrap(), c, "{json}");
        }
        let read = |s: &str| serde_json::from_str::<SpeedCurve>(s).unwrap();
        assert_eq!(read("[]"), SpeedCurve::eased());
        assert_eq!(read("[[0.9, 5], [0.5, 0.5], [0.5, 0.6], [0.2, -1]]").points(), [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
    }
}
