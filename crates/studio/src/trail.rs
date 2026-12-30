//! Trajets déjà rejoués. La hauteur du sol sous un personnage et l'avancement de son cycle de
//! marche dépendent de tout le chemin fait depuis la clé de départ (un escalier se monte marche à
//! marche, les jambes suivent la distance parcourue). Le personnage retient donc où il en était à
//! chaque image entière : une pose ne rejoue que la dernière image, pas tout le trajet. Mêmes
//! calculs, donc même résultat ; une clé, un sol ou une allure qui change fait tout reprendre.

use crate::anim::{Key, Track};
use crate::relief::{Footing, Relief};
use crate::walk::{Gaits, Walking};
use glam::Vec3;
use std::sync::{Arc, Weak};

/// Trajets gardés par personnage. Une image en lit plusieurs : la caméra embarquée regarde des deux
/// côtés d'une clé, et chaque rafale déjà tirée relit la pose du tireur au moment du tir.
const KEPT: usize = 32;

/// Où en est un trajet à chaque image entière depuis sa clé de départ : position de la racine, et
/// ce qui s'accumule en chemin (hauteur du sol, ou cycles de marche).
pub type Steps = Vec<(Vec3, f32)>;

/// Derniers trajets rejoués d'un personnage, le plus récent d'abord.
#[derive(Default)]
pub struct Trails(Vec<Trail>);

impl Clone for Trails {
    /// La copie d'un personnage (chaque étape d'annulation en garde une) repart sans trajet.
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// Le trajet d'une clé de la racine à la suivante.
pub struct Trail {
    /// clés dont dépend la courbe : celle d'avant, le départ, l'arrivée, celle d'après
    keys: [Option<Key>; 4],
    ground: Option<(Weak<Relief>, f32)>,
    /// les deux clés sont posées au sol (toujours vrai sans décor)
    pub grounded: bool,
    pub heights: Steps,
    /// allure et images par seconde des cycles comptés dans `phases`
    pace: Option<(Weak<Gaits>, f32)>,
    phases: Steps,
}

/// La référence gardée est encore celle-là.
fn is_same<T>(kept: &Weak<T>, now: &Arc<T>) -> bool {
    std::ptr::eq(kept.as_ptr(), Arc::as_ptr(now))
}

impl Trails {
    /// Le trajet de la clé `i - 1` à la clé `i` ; `on_ground` dit si une clé est posée au sol.
    pub fn at(&mut self, track: &Track, i: usize, ground: Option<&Footing>, on_ground: impl Fn(&Key) -> bool) -> &mut Trail {
        let key = |k: Option<usize>| k.and_then(|k| track.keys.get(k)).copied();
        let keys = [key(i.checked_sub(2)), key(i.checked_sub(1)), key(Some(i)), key(Some(i + 1))];
        let same_ground = |t: &Trail| match (&t.ground, ground) {
            (Some((relief, y)), Some(g)) => is_same(relief, &g.relief) && *y == g.ground,
            (None, None) => true,
            _ => false,
        };
        let found = self.0.iter().position(|t| t.keys == keys && same_ground(t));
        let trail = match found {
            Some(at) => self.0.remove(at),
            None => Trail {
                keys,
                ground: ground.map(|g| (Arc::downgrade(&g.relief), g.ground)),
                grounded: keys[1].iter().chain(&keys[2]).all(on_ground),
                heights: Vec::new(),
                pace: None,
                phases: Vec::new(),
            },
        };
        self.0.truncate(KEPT - 1);
        self.0.insert(0, trail);
        &mut self.0[0]
    }
}

impl Trail {
    /// Cycles de marche déjà comptés à cette allure.
    pub fn phases(&mut self, w: &Walking) -> &mut Steps {
        if !self.pace.as_ref().is_some_and(|(gaits, fps)| is_same(gaits, &w.gaits) && *fps == w.fps) {
            self.pace = Some((Arc::downgrade(&w.gaits), w.fps));
            self.phases.clear();
        }
        &mut self.phases
    }
}
