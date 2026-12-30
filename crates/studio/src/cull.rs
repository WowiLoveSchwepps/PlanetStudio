//! Tri du décor : quelles instances une vue peut montrer.
//!
//! Une carte pose des dizaines de milliers d'objets tout autour de la caméra, et un export par
//! tuiles redessine la scène pour chacune d'elles : sans tri, la carte graphique transforme à chaque
//! fois les sommets de tout ce qui est hors cadre. Le tri ne retire que ce qui ne couvrirait aucun
//! pixel : chaque boîte est élargie de ce que le vertex shader ajoute au modèle (`vs_static`).

use forgelight::Vertex;
use glam::{Mat4, Vec3};

/// Marge des boîtes (m), très au-dessus des erreurs d'arrondi sur des cartes de quelques kilomètres.
const MARGIN: f32 = 0.05;
/// Distance à partir de laquelle une plante du sol n'est plus dessinée (`flora_distance` du shader
/// vaut 1), avec de quoi couvrir les arrondis.
const FLORA_END: f32 = 1.001;

/// Place que prend un modèle, mesurée sur ses sommets, avant sa matrice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    lo: Vec3,
    hi: Vec3,
    /// plus grand poids du vent (rouge des sommets)
    wind: f32,
    /// herbes : elles se balancent selon leur hauteur (poids négatif)
    grass: bool,
    /// hauteur ajoutée dans le monde (nappe de brouillard)
    lift: f32,
}

impl Default for Reach {
    fn default() -> Self {
        Self { lo: Vec3::splat(f32::MAX), hi: Vec3::splat(f32::MIN), wind: 0.0, grass: false, lift: 0.0 }
    }
}

impl Reach {
    /// Ajoute les sommets d'un maillage ; `lift` : hauteur que le shader lui ajoute.
    pub fn add(&mut self, vertices: &[Vertex], lift: f32) {
        for v in vertices {
            let p = Vec3::from(v.position);
            self.lo = self.lo.min(p);
            self.hi = self.hi.max(p);
            self.wind = self.wind.max(v.color[0]);
            self.grass |= v.color[0] < 0.0;
        }
        self.lift = self.lift.max(lift);
    }
}

/// Boîte orientée d'une instance, dans le repère de sa matrice chargée (avant relèvement du sol).
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    center: Vec3,
    half: [Vec3; 3],
    /// déplacement (m) par unité de force du vent
    wind: f32,
    /// marge fixe (m) ; infinie quand le modèle est inconnu : toujours dessiné
    pad: f32,
    /// pied d'une plante du sol, que la distance efface
    flora: Option<Vec3>,
}

impl Bounds {
    /// `flora` : plante du sol, qui rapetisse de moitié en s'éloignant.
    pub fn new(reach: Option<&Reach>, m: &Mat4, flora: bool) -> Self {
        let foot = m.w_axis.truncate();
        let Some(r) = reach.filter(|r| r.lo.x <= r.hi.x) else {
            return Self { center: foot, half: [Vec3::ZERO; 3], wind: 0.0, pad: f32::INFINITY, flora: None };
        };
        let (mut lo, mut hi) = (r.lo, r.hi);
        if flora {
            lo.y = lo.y.min(lo.y * 0.5);
            hi.y = hi.y.max(hi.y * 0.5);
        }
        let h = (hi - lo) * 0.5;
        let half = [m.x_axis.truncate() * h.x, m.y_axis.truncate() * h.y, m.z_axis.truncate() * h.z];
        let center = m.transform_point3((lo + hi) * 0.5);
        // (voir `sway_offset` : bruit replié entre 0 et 1, fois le poids à l'échelle de l'objet, ou
        // la demi-hauteur du sommet au-dessus du pied)
        let mut wind = r.wind.max(0.0) * m.x_axis.truncate().length();
        if r.grass {
            let tall = (center.y - foot.y).abs() + half.iter().map(|v| v.y.abs()).sum::<f32>();
            wind = wind.max(0.5 * tall);
        }
        Self { center, half, wind, pad: MARGIN + r.lift, flora: flora.then_some(foot) }
    }

    /// Cette instance, relevée de `lift`, peut-elle toucher un pixel de la vue ?
    fn seen(&self, view: &View) -> bool {
        if self.pad == f32::INFINITY {
            return true;
        }
        if self.flora.is_some_and(|p| ((p + view.lift - view.eye) * Vec3::new(1.0 / 60.0, 1.0 / 120.0, 1.0 / 60.0)).length() > FLORA_END) {
            return false;
        }
        let c = self.center + view.lift;
        let pad = self.pad + self.wind * view.wind;
        view.planes.iter().all(|&(n, d, len)| {
            let r = self.half.iter().map(|h| h.dot(n).abs()).sum::<f32>() + pad * len;
            // (écrit pour qu'une valeur indéfinie garde l'objet)
            !(n.dot(c) + d < -r)
        })
    }
}

/// Une vue : les six plans de son cadre, l'œil, la force du vent et le relèvement du décor.
pub struct View {
    /// normale, décalage, longueur de la normale ; positif du côté visible
    planes: [(Vec3, f32, f32); 6],
    eye: Vec3,
    wind: f32,
    lift: Vec3,
}

impl View {
    /// `wind` : force du vent du shader (`Globals::sway.w`) ; `lift` : relèvement du décor.
    pub fn new(view_proj: &Mat4, eye: Vec3, wind: f32, lift: f32) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view_proj.row(i));
        // profondeur entre 0 et w, comme le découpage de la carte graphique
        let planes = [w + x, w - x, w + y, w - y, z, w - z].map(|p| {
            let n = p.truncate();
            (n, p.w, n.length())
        });
        Self { planes, eye, wind: wind.max(0.0), lift: Vec3::Y * lift }
    }

    /// Lesquelles de ces instances la vue peut montrer.
    pub fn select(&self, bounds: &[Bounds]) -> Vec<bool> {
        use rayon::prelude::*;
        bounds.par_iter().with_min_len(2048).map(|b| b.seen(self)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(wind: f32) -> Reach {
        let mut r = Reach::default();
        let v = |s: f32| Vertex { position: [s; 3], color: [wind; 4], ..Default::default() };
        r.add(&[v(-0.5), v(0.5)], 0.0);
        r
    }

    fn view(wind: f32) -> View {
        // caméra à l'origine, vers −z, cadre de 90° de côté ; profondeur inversée du studio
        let vp = Mat4::perspective_infinite_reverse_rh(90f32.to_radians(), 1.0, 0.1);
        View::new(&vp, Vec3::ZERO, wind, 0.0)
    }

    fn at(x: f32, y: f32, z: f32) -> Mat4 {
        Mat4::from_translation(Vec3::new(x, y, z))
    }

    #[test]
    fn keeps_what_the_view_can_show() {
        let (v, r) = (view(0.0), cube(0.0));
        let seen = |m: Mat4| v.select(&[Bounds::new(Some(&r), &m, false)])[0];
        assert!(seen(at(0.0, 0.0, -10.0)));
        assert!(seen(at(0.0, 0.0, -5000.0)));
        // à cheval sur le bord du cadre (x = 10 à 10 m), puis dehors
        assert!(seen(at(10.4, 0.0, -10.0)));
        assert!(!seen(at(12.0, 0.0, -10.0)));
        assert!(!seen(at(0.0, 0.0, 10.0)));
        // la caméra est dans la boîte
        assert!(seen(at(0.0, 0.0, 0.2)));
        // un grand objet dont aucun coin n'est dans le cadre
        assert!(seen(at(0.0, 0.0, -10.0) * Mat4::from_scale(Vec3::splat(500.0))));
    }

    #[test]
    fn wind_and_unknown_models_widen_the_boxes() {
        let m = at(12.0, 0.0, -10.0);
        let seen = |v: View, r: Option<&Reach>| v.select(&[Bounds::new(r, &m, false)])[0];
        assert!(!seen(view(0.0), Some(&cube(1.0))));
        assert!(seen(view(3.0), Some(&cube(1.0))));
        assert!(!seen(view(3.0), Some(&cube(0.0))));
        // modèle pas encore chargé : jamais retiré
        assert!(seen(view(0.0), None));
        assert!(seen(view(0.0), Some(&Reach::default())));
    }

    #[test]
    fn ground_plants_end_where_the_shader_stops() {
        let (v, r) = (view(0.0), cube(0.0));
        let seen = |z: f32, flora| v.select(&[Bounds::new(Some(&r), &at(0.0, 0.0, z), flora)])[0];
        assert!(seen(-59.9, true));
        assert!(!seen(-60.2, true));
        assert!(seen(-60.2, false));
    }

    /// Des boîtes au hasard : un point du modèle qui tombe dans le cadre garde toujours l'instance.
    #[test]
    fn never_drops_a_visible_point() {
        let mut s = 7u32;
        let mut rnd = || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let vp = Mat4::perspective_infinite_reverse_rh(0.6, 1.7, 0.05) * Mat4::look_at_rh(Vec3::new(3.0, 2.0, 5.0), Vec3::new(-20.0, 1.0, -9.0), Vec3::Y);
        let v = View::new(&vp, Vec3::new(3.0, 2.0, 5.0), 0.0, 1.25);
        let r = cube(0.0);
        let mut visible = 0;
        for _ in 0..20_000 {
            let m = Mat4::from_translation(Vec3::new(rnd(), rnd(), rnd()) * 60.0)
                * Mat4::from_euler(glam::EulerRot::XYZ, rnd() * 3.0, rnd() * 3.0, rnd() * 3.0)
                * Mat4::from_scale(Vec3::new(rnd(), rnd(), rnd()) * 9.0);
            let p = m.transform_point3(Vec3::new(rnd(), rnd(), rnd()) * 0.5) + Vec3::Y * 1.25;
            let c = vp * p.extend(1.0);
            if c.x.abs() <= c.w && c.y.abs() <= c.w && c.z >= 0.0 && c.z <= c.w {
                visible += 1;
                assert!(v.select(&[Bounds::new(Some(&r), &m, false)])[0], "{m} {p}");
            }
        }
        assert!(visible > 500, "{visible}");
    }
}
