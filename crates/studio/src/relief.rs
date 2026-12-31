//! Sol du décor, gardé en mémoire pour poser les personnages : terrain et objets où l'on peut se
//! tenir (bâtiments, escaliers, passerelles, rochers, caisses ; pas la végétation). Hauteur du sol
//! sous un point, pente, et rayon de la souris jusqu'au sol.
//!
//! Les hauteurs sont celles du jeu (altitude du monde) ; x et z sont ceux du studio. Le studio
//! met l'altitude `ground` du décor à y = 0 : y du studio = hauteur − `ground`. Ainsi le relief
//! reste juste quand on règle la hauteur du sol à la main après le chargement.
//!
//! Le relief sait aussi de quelle matière est faite chaque surface, comme le jeu : celle de l'objet
//! ([`Object`]), ou celle de la case d'un mètre du terrain ([`Soil`]). Elle décide de la marque et
//! du bruit d'une balle, et du bruit d'un pas ; [`crate::gunfire::table_material`] en tire le nom de
//! la table du jeu.
//!
//! Dans un bâtiment il y a plusieurs sols l'un au-dessus de l'autre (étages, marches) : le sol
//! d'un personnage est la surface la plus haute jusqu'à [`STEP_UP`] au-dessus de ses pieds.

use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Pente maximale par défaut où un personnage peut se tenir (degrés).
pub const DEFAULT_MAX_SLOPE: f32 = 35.0;

/// Marche la plus haute qu'un personnage franchit (m) : son sol est la surface la plus haute
/// jusqu'à cette hauteur au-dessus de ses pieds (la marche suivante, pas l'étage du dessus).
pub const STEP_UP: f32 = 0.5;

/// Surface d'un objet où poser le pied : normale à moins de 60° de la verticale (au-delà : un
/// mur, une contremarche).
const WALKABLE_COS: f32 = 0.5;

/// Rayon du corps (m) : distance gardée aux murs en marchant.
pub const BODY_RADIUS: f32 = 0.3;

/// Hauteurs au-dessus des pieds où un obstacle arrête la marche (m) : genoux, hanches, épaules.
/// Plus bas (une contremarche, un rebord) : on l'enjambe ou on monte dessus.
const BODY_HEIGHTS: [f32; 3] = [0.6, 1.1, 1.6];

/// Écart au mur où poser un personnage quand la souris vise un mur (m).
const WALL_GAP: f32 = 0.3;

/// Distance où chercher un appui plat quand le point visé est trop pentu (m) : le bord biseauté
/// ou la nervure d'une caisse ne doit pas empêcher de monter dessus.
const FOOTHOLD: f32 = 0.6;

/// Côté des cases de recherche des triangles (m).
const BUCKET: f32 = 8.0;

/// Triangles rangés par cases de [`BUCKET`] mètres (x, z) pour retrouver vite ceux qui sont
/// sous un point.
struct Grid {
    x0: f32,
    z0: f32,
    nx: usize,
    nz: usize,
    /// triangles de la case `c` : `ids[start[c]..start[c + 1]]`
    start: Vec<u32>,
    ids: Vec<u32>,
}

impl Grid {
    fn new(tris: &[[Vec3; 3]]) -> Option<Self> {
        if tris.is_empty() {
            return None;
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in tris.iter().flatten() {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        let (x0, z0) = (lo.x, lo.z);
        let nx = ((hi.x - x0) / BUCKET).floor() as usize + 1;
        let nz = ((hi.z - z0) / BUCKET).floor() as usize + 1;
        let cells = |t: &[Vec3; 3]| {
            let (tlo, thi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let i0 = ((tlo.x - x0) / BUCKET) as usize;
            let i1 = (((thi.x - x0) / BUCKET) as usize).min(nx - 1);
            let j0 = ((tlo.z - z0) / BUCKET) as usize;
            let j1 = (((thi.z - z0) / BUCKET) as usize).min(nz - 1);
            (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| j * nx + i))
        };
        // rangement en deux passes : compte par case, puis remplissage
        let mut start = vec![0u32; nx * nz + 1];
        for t in tris {
            for c in cells(t) {
                start[c + 1] += 1;
            }
        }
        for c in 0..nx * nz {
            start[c + 1] += start[c];
        }
        let mut fill = start.clone();
        let mut ids = vec![0u32; start[nx * nz] as usize];
        for (k, t) in tris.iter().enumerate() {
            for c in cells(t) {
                ids[fill[c] as usize] = k as u32;
                fill[c] += 1;
            }
        }
        Some(Grid { x0, z0, nx, nz, start, ids })
    }

    /// Case du point, `None` hors de la grille.
    fn cell(&self, x: f32, z: f32) -> Option<usize> {
        let (u, v) = ((x - self.x0) / BUCKET, (z - self.z0) / BUCKET);
        if !(u >= 0.0 && v >= 0.0) || u as usize >= self.nx || v as usize >= self.nz {
            return None;
        }
        Some(v as usize * self.nx + u as usize)
    }

    fn ids(&self, c: usize) -> &[u32] {
        &self.ids[self.start[c] as usize..self.start[c + 1] as usize]
    }
}

/// Hauteur du triangle à la verticale du point, `None` s'il n'est pas dessous.
fn height_on([p0, p1, p2]: &[Vec3; 3], x: f32, z: f32) -> Option<f32> {
    let d = (p1.z - p2.z) * (p0.x - p2.x) + (p2.x - p1.x) * (p0.z - p2.z);
    if d.abs() < 1e-9 {
        return None;
    }
    let w0 = ((p1.z - p2.z) * (x - p2.x) + (p2.x - p1.x) * (z - p2.z)) / d;
    let w1 = ((p2.z - p0.z) * (x - p2.x) + (p0.x - p2.x) * (z - p2.z)) / d;
    let w2 = 1.0 - w0 - w1;
    (w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4).then_some(w0 * p0.y + w1 * p1.y + w2 * p2.y)
}

/// Distance le long du rayon (o, d) jusqu'au triangle (deux faces), `None` s'il le manque.
fn ray_triangle(o: Vec3, d: Vec3, [a, b, c]: &[Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (*b - *a, *c - *a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - *a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-4).then_some(t)
}

/// Un niveau du terrain. Le maillage du jeu est adaptatif (triangles de 2 à 8 m et plus sur le
/// terrain proche) : une grille de hauteurs interpolée s'en écarterait de plusieurs dizaines de
/// centimètres dans les pentes, les triangles eux-mêmes donnent la hauteur exacte.
struct Layer {
    /// pas du maillage (m) : écart des différences pour la pente
    step: f32,
    tris: Vec<[Vec3; 3]>,
    grid: Grid,
}

impl Layer {
    /// `meshes` : (sommets, indices) ; x, z du studio et hauteur du monde.
    fn new(step: f32, meshes: &[ReliefMesh]) -> Option<Self> {
        let tris: Vec<[Vec3; 3]> = meshes
            .iter()
            .flat_map(|(v, idx)| idx.chunks_exact(3).filter_map(|t| Some([*v.get(t[0] as usize)?, *v.get(t[1] as usize)?, *v.get(t[2] as usize)?])))
            .collect();
        let grid = Grid::new(&tris)?;
        Some(Layer { step, tris, grid })
    }

    /// Hauteur sur le triangle qui contient le point, `None` hors du maillage.
    fn height(&self, x: f32, z: f32) -> Option<f32> {
        let c = self.grid.cell(x, z)?;
        self.grid.ids(c).iter().find_map(|&k| height_on(&self.tris[k as usize], x, z))
    }
}

/// Objets où l'on peut se tenir : leurs triangles (tous, murs compris, pour arrêter le rayon de
/// la souris et la marche). Leur normale est recalculée à la demande : une grande base en
/// compte plusieurs millions.
struct Solids {
    mesh: SolidMesh,
    grid: Grid,
}

/// Un objet du décor : son acteur, et sa matière (`METAL`, `ROCKGREY`…) si le jeu la dit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Object {
    pub asset: String,
    pub material: Option<String>,
}

/// Triangles des objets posés. Le jeu donne une seule matière par objet, il suffit donc de savoir
/// auquel appartient chaque triangle : `owner`, rang dans `objects`, un par triangle.
#[derive(Default)]
pub struct SolidMesh {
    pub tris: Vec<[Vec3; 3]>,
    pub owner: Vec<u16>,
    pub objects: Vec<Object>,
}

#[cfg(test)]
impl From<Vec<[Vec3; 3]>> for SolidMesh {
    fn from(tris: Vec<[Vec3; 3]>) -> Self {
        SolidMesh { owner: vec![0; tris.len()], tris, objects: vec![Object::default()] }
    }
}

/// Normale du triangle, tournée vers le haut.
fn up_normal(t: &[Vec3; 3]) -> Vec3 {
    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y);
    if n.y < 0.0 {
        -n
    } else {
        n
    }
}

impl Solids {
    fn new(mut mesh: SolidMesh) -> Option<Self> {
        // triangles dégénérés (moins d'un cm²) : ignorés, et leur objet avec eux
        let keep = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).length_squared() > 1e-8;
        let mut kept = mesh.tris.iter().map(keep);
        mesh.owner.retain(|_| kept.next().unwrap_or(false));
        mesh.tris.retain(keep);
        let grid = Grid::new(&mesh.tris)?;
        Some(Solids { mesh, grid })
    }

    /// Surface la plus haute à la verticale du point, sans dépasser `top` : hauteur, normale et rang
    /// du triangle.
    fn surface(&self, x: f32, z: f32, top: f32) -> Option<(f32, Vec3, u32)> {
        let c = self.grid.cell(x, z)?;
        let mut best: Option<(f32, Vec3, u32)> = None;
        for &k in self.grid.ids(c) {
            let t = &self.mesh.tris[k as usize];
            let Some(h) = height_on(t, x, z).filter(|h| *h <= top && best.is_none_or(|(b, ..)| *h > b)) else { continue };
            let n = up_normal(t);
            if n.y >= WALKABLE_COS {
                best = Some((h, n, k));
            }
        }
        best
    }

    /// Premier triangle touché par le rayon (o, d), jusqu'à `max_t` : distance, normale et rang.
    fn ray(&self, o: Vec3, d: Vec3, max_t: f32) -> Option<(f32, Vec3, u32)> {
        // on suit les cases traversées, dans l'ordre, par pas d'un quart de case
        let horiz = Vec2::new(d.x, d.z).length();
        let dt = if horiz > 1e-4 { BUCKET * 0.25 / horiz } else { max_t.max(1.0) };
        let mut seen = HashSet::new();
        let mut best: Option<(f32, Vec3, u32)> = None;
        let mut t = 0.0;
        while t <= max_t + dt && best.is_none_or(|(b, ..)| t <= b + dt) {
            let p = o + d * t;
            if let Some(c) = self.grid.cell(p.x, p.z).filter(|c| seen.insert(*c)) {
                for &k in self.grid.ids(c) {
                    let tri = &self.mesh.tris[k as usize];
                    if let Some(h) = ray_triangle(o, d, tri).filter(|h| *h <= max_t) {
                        if best.is_none_or(|(b, ..)| h < b) {
                            best = Some((h, up_normal(tri), k));
                        }
                    }
                }
            }
            t += dt;
        }
        best
    }

    /// Objet auquel appartient le triangle `k`.
    fn object(&self, k: u32) -> Option<&Object> {
        self.mesh.objects.get(*self.mesh.owner.get(k as usize)? as usize)
    }
}

/// Matières du sol autour du lieu, par cases d'un mètre : celles de la grille de collision du jeu
/// (voir [`forgelight::flora`]). Rien au-delà du terrain proche.
#[derive(Default)]
pub struct Soil {
    /// noms du jeu (`dirtlightbrown`, `grass`…)
    pub names: Vec<String>,
    /// tuiles de 64 m par leur rang (x, z) sur la carte : rang dans `names` de chacune de leurs
    /// cases (rangées de x, z le long de chacune), [`Soil::NONE`] si elle n'en a pas
    pub tiles: HashMap<(i32, i32), Vec<u8>>,
    /// place sur la carte de l'origine du studio (x, z)
    pub origin: Vec2,
}

impl Soil {
    pub const NONE: u8 = u8::MAX;
    /// Cases d'un mètre par côté de tuile.
    pub const SIDE: usize = 64;

    /// Matière au point (x, z du studio).
    fn at(&self, x: f32, z: f32) -> Option<&str> {
        let side = Self::SIDE as i32;
        let (i, j) = ((x + self.origin.x).floor() as i32, (z + self.origin.y).floor() as i32);
        let tile = self.tiles.get(&(i.div_euclid(side), j.div_euclid(side)))?;
        let k = tile.get((i.rem_euclid(side) * side + j.rem_euclid(side)) as usize)?;
        self.names.get(*k as usize).map(String::as_str)
    }
}

/// Surface du décor touchée par un rayon, ou par un pied.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// point touché (y du studio)
    pub point: Vec3,
    /// normale, tournée vers l'origine du rayon (vers le haut sous un pied)
    pub normal: Vec3,
    /// acteur touché, `None` pour le terrain
    pub object: Option<String>,
    /// matière telle que la nomment les fichiers du jeu, `None` s'ils ne la disent pas
    pub material: Option<String>,
}

/// Sol à la verticale d'un point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// hauteur (altitude du jeu dans [`Relief`], y du studio dans [`Footing`])
    pub height: f32,
    /// normale, vers le haut
    pub normal: Vec3,
    /// pente (degrés)
    pub slope: f32,
}

impl Surface {
    fn new(height: f32, normal: Vec3) -> Self {
        Surface { height, normal, slope: normal.y.clamp(-1.0, 1.0).acos().to_degrees() }
    }
}

/// Sol du décor : terrain proche (un sommet tous les 2 m au plus fin), puis lointain là où il
/// n'y a que lui, et objets.
pub struct Relief {
    layers: Vec<Layer>,
    solids: Option<Solids>,
    soil: Soil,
}

/// Maillage d'un niveau du terrain : (sommets, indices des triangles).
pub type ReliefMesh = (Vec<Vec3>, Vec<u32>);

impl Relief {
    /// `layers` : (pas du maillage, maillages en x, z du studio et hauteur du monde), du plus
    /// précis au plus grossier. `solids` : triangles des objets, dans le même repère.
    pub fn new(layers: Vec<(f32, Vec<ReliefMesh>)>, solids: impl Into<SolidMesh>) -> Option<Self> {
        let layers: Vec<Layer> = layers.iter().filter_map(|(step, meshes)| Layer::new(*step, meshes)).collect();
        let solids = Solids::new(solids.into());
        (!layers.is_empty() || solids.is_some()).then_some(Relief { layers, solids, soil: Soil::default() })
    }

    /// Avec les matières du sol.
    pub fn with_soil(self, soil: Soil) -> Self {
        Relief { soil, ..self }
    }

    #[cfg(test)]
    /// Nombre de triangles des objets.
    pub fn solid_triangles(&self) -> usize {
        self.solids.as_ref().map_or(0, |s| s.mesh.tris.len())
    }

    /// Hauteur du terrain (altitude du jeu) et pas du maillage qui la donne.
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        self.layers.iter().find_map(|l| l.height(x, z).map(|h| (h, l.step)))
    }

    /// Hauteur du terrain au point (altitude du jeu), `None` hors du terrain chargé.
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        self.sample(x, z).map(|s| s.0)
    }
    /// Pente du terrain (dh/dx, dh/dz) : différences centrées à un pas du maillage de part et
    /// d'autre (le relief sous les pieds, pas le grain d'un seul triangle).
    fn gradient(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let (h, cell) = self.sample(x, z)?;
        let side = |dx: f32, dz: f32| self.height(x + dx, z + dz);
        // d'un côté seulement au bord du terrain
        let diff = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (Some(a), Some(b)) => (a - b) / (2.0 * cell),
            (Some(a), None) => (a - h) / cell,
            (None, Some(b)) => (h - b) / cell,
            (None, None) => 0.0,
        };
        Some((diff(side(cell, 0.0), side(-cell, 0.0)), diff(side(0.0, cell), side(0.0, -cell))))
    }

    #[cfg(test)]
    /// Pente du terrain au point, en degrés.
    pub fn slope_deg(&self, x: f32, z: f32) -> Option<f32> {
        let (gx, gz) = self.gradient(x, z)?;
        Some((gx * gx + gz * gz).sqrt().atan().to_degrees())
    }

    /// Normale du terrain au point (vers le haut).
    pub fn normal(&self, x: f32, z: f32) -> Option<Vec3> {
        let (gx, gz) = self.gradient(x, z)?;
        Some(Vec3::new(-gx, 1.0, -gz).normalize())
    }

    /// Sol à la verticale du point, sans dépasser l'altitude `top` : l'objet ou le terrain le plus
    /// haut. Le terrain compte aussi au-dessus de `top` quand aucun objet n'est dessous (un
    /// personnage sous la terre remonte dessus) ; un objet dessous l'emporte alors (une salle
    /// enterrée).
    pub fn surface(&self, x: f32, z: f32, top: f32) -> Option<Surface> {
        self.surface_of(x, z, top).map(|s| s.0)
    }

    /// Voir [`Self::surface`] ; avec le triangle qui la porte, `None` pour le terrain.
    fn surface_of(&self, x: f32, z: f32, top: f32) -> Option<(Surface, Option<u32>)> {
        let terrain = self.height(x, z);
        let solid = self.solids.as_ref().and_then(|s| s.surface(x, z, top));
        let on_solid = match (terrain, solid) {
            (Some(t), Some((h, ..))) => h >= t || t > top,
            (None, Some(_)) => true,
            _ => false,
        };
        if on_solid {
            let (h, n, k) = solid?;
            return Some((Surface::new(h, n), Some(k)));
        }
        Some((Surface::new(terrain?, self.normal(x, z).unwrap_or(Vec3::Y)), None))
    }

    /// De quoi est faite la surface au point (x, z) : l'acteur du triangle `solid` et sa matière, ou
    /// `None` et celle du terrain.
    fn made_of(&self, x: f32, z: f32, solid: Option<u32>) -> (Option<String>, Option<String>) {
        let Some(k) = solid else { return (None, self.soil.at(x, z).map(String::from)) };
        let on = self.solids.as_ref().and_then(|s| s.object(k));
        (Some(on.map_or(String::new(), |o| o.asset.clone())), on.and_then(|o| o.material.clone()))
    }
}

/// Ce qu'il faut pour poser un personnage sur le sol du décor.
#[derive(Clone)]
pub struct Footing {
    pub relief: Arc<Relief>,
    /// altitude du jeu placée à y = 0 dans le studio
    pub ground: f32,
    /// pente maximale où se tenir (degrés)
    pub max_slope: f32,
}

impl std::fmt::Debug for Footing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Footing").field("ground", &self.ground).field("max_slope", &self.max_slope).finish_non_exhaustive()
    }
}

/// Pourquoi un point est refusé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooSteep(pub f32);

/// Ce qui arrête un personnage qui marche.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    /// pente trop forte (degrés)
    Steep(f32),
    /// mur, rambarde, meuble : un objet à hauteur du corps
    Wall,
}

impl Footing {
    /// Sol (y du studio) sous un personnage dont les pieds sont à la hauteur `feet` : la surface
    /// la plus haute jusqu'à une marche au-dessus, `None` hors du décor chargé.
    pub fn surface(&self, x: f32, z: f32, feet: f32) -> Option<Surface> {
        let mut s = self.relief.surface(x, z, feet + self.ground + STEP_UP)?;
        s.height -= self.ground;
        Some(s)
    }

    /// Hauteur du sol (y du studio), voir [`Self::surface`].
    pub fn ground_y(&self, x: f32, z: f32, feet: f32) -> Option<f32> {
        self.surface(x, z, feet).map(|s| s.height)
    }

    /// Ce que touche un pied posé en `p`, sur le sol que donne [`Self::ground_y`].
    pub fn underfoot(&self, p: Vec3) -> Option<Hit> {
        // (un millimètre de mieux : l'arrondi des altitudes)
        let (s, solid) = self.relief.surface_of(p.x, p.z, p.y + self.ground + 1e-3)?;
        let (object, material) = self.relief.made_of(p.x, p.z, solid);
        Some(Hit { point: Vec3::new(p.x, s.height - self.ground, p.z), normal: s.normal, object, material })
    }

    /// Le point posé au sol (`p.y` : hauteur actuelle des pieds) ; inchangé hors du décor chargé ;
    /// refusé si la pente y est trop forte.
    pub fn place(&self, p: Vec3) -> Result<Vec3, TooSteep> {
        let Some(s) = self.surface(p.x, p.z, p.y) else { return Ok(p) };
        if s.slope > self.max_slope {
            return Err(TooSteep(s.slope));
        }
        Ok(Vec3::new(p.x, s.height, p.z))
    }

    /// Comme [`Self::place`], pour un point visé à la souris : si la pente y est trop forte, l'appui
    /// le plus proche à moins de [`FOOTHOLD`] mètres et d'une marche de haut. Un vrai versant,
    /// pentu tout autour, reste refusé.
    pub fn place_near(&self, p: Vec3) -> Result<Vec3, TooSteep> {
        let steep = match self.place(p) {
            Ok(q) => return Ok(q),
            Err(e) => e,
        };
        for ring in 1..=12 {
            let r = FOOTHOLD * ring as f32 / 12.0;
            let best = (0..16)
                .filter_map(|k| {
                    let (sin, cos) = (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                    let (x, z) = (p.x + r * cos, p.z + r * sin);
                    let s = self.surface(x, z, p.y)?;
                    (s.slope <= self.max_slope && (s.height - p.y).abs() <= STEP_UP).then_some(Vec3::new(x, s.height, z))
                })
                .min_by(|a, b| (a.y - p.y).abs().total_cmp(&(b.y - p.y).abs()));
            if let Some(q) = best {
                return Ok(q);
            }
        }
        Err(steep)
    }

    /// Un pas de marche de `from` (pieds) vers `to` (x, z ; la hauteur suit le sol) : refusé
    /// par une pente trop forte, ou par un objet à hauteur du corps dans le sens de la marche
    /// (à moins de [`BODY_RADIUS`] au bout du pas).
    pub fn walk(&self, from: Vec3, to: Vec3) -> Result<Vec3, Stop> {
        let step = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
        let len = step.length();
        if let Some(solids) = self.relief.solids.as_ref().filter(|_| len > 1e-5) {
            let (d, lift) = (step / len, Vec3::new(0.0, self.ground, 0.0));
            if BODY_HEIGHTS.iter().any(|h| solids.ray(from + lift + Vec3::Y * *h, d, len + BODY_RADIUS).is_some()) {
                return Err(Stop::Wall);
            }
        }
        self.place(Vec3::new(to.x, from.y, to.z)).map_err(|TooSteep(s)| Stop::Steep(s))
    }

    /// Hauteur du terrain seul (y du studio).
    pub fn terrain_y(&self, x: f32, z: f32) -> Option<f32> {
        self.relief.height(x, z).map(|h| h - self.ground)
    }

    /// Distance le long du rayon (o, d) jusqu'au terrain.
    fn ray_terrain(&self, o: Vec3, d: Vec3, max_t: f32) -> Option<f32> {
        let above = |t: f32| {
            let p = o + d * t;
            self.terrain_y(p.x, p.z).map(|y| p.y - y)
        };
        let (mut t, mut prev) = (0.0f32, above(0.0));
        while t < max_t {
            // pas fin près de la caméra, plus long au loin (le relief y couvre moins de pixels)
            let step = (t * 0.01).max(0.25);
            let next_t = t + step;
            let cur = above(next_t);
            if let (Some(a), Some(b)) = (prev, cur) {
                if a >= 0.0 && b < 0.0 {
                    // franchi entre t et next_t : dichotomie
                    let (mut lo, mut hi) = (t, next_t);
                    for _ in 0..20 {
                        let mid = 0.5 * (lo + hi);
                        match above(mid) {
                            Some(m) if m >= 0.0 => lo = mid,
                            _ => hi = mid,
                        }
                    }
                    return Some(hi);
                }
            }
            t = next_t;
            prev = cur;
        }
        None
    }

    /// Première surface que touche le rayon (o, d) jusqu'à `max_t` (terrain, sols, murs ; pas la
    /// végétation), et de quoi elle est faite.
    pub fn ray_surface(&self, o: Vec3, d: Vec3, max_t: f32) -> Option<Hit> {
        let terrain = self.ray_terrain(o, d, max_t);
        let lift = Vec3::new(0.0, self.ground, 0.0);
        let solid = self.relief.solids.as_ref().and_then(|s| s.ray(o + lift, d, terrain.unwrap_or(max_t)));
        let (t, n, solid) = match (solid, terrain) {
            (Some((t, n, k)), _) => (t, n, Some(k)),
            (None, Some(t)) => {
                let p = o + d * t;
                (t, self.relief.normal(p.x, p.z).unwrap_or(Vec3::Y), None)
            }
            (None, None) => return None,
        };
        let point = o + d * t;
        let (object, material) = self.relief.made_of(point.x, point.z, solid);
        Some(Hit { point, normal: if n.dot(d) > 0.0 { -n } else { n }, object, material })
    }

    /// Pieds posés là où le rayon de la souris (o, d) touche le sol, jusqu'à `max_t` ; `None`
    /// s'il ne touche rien. Sur un mur ou une contremarche : au sol devant (du côté de la
    /// caméra), au pied du mur ou sur la marche d'en dessous.
    pub fn ray_feet(&self, o: Vec3, d: Vec3, max_t: f32) -> Option<Vec3> {
        let terrain = self.ray_terrain(o, d, max_t);
        let lift = Vec3::new(0.0, self.ground, 0.0);
        let solid = self.relief.solids.as_ref().and_then(|s| s.ray(o + lift, d, terrain.unwrap_or(max_t)));
        match (solid, terrain) {
            (Some((t, n, _)), _) => {
                let p = o + d * t;
                if n.y >= WALKABLE_COS {
                    return Some(Vec3::new(p.x, self.ground_y(p.x, p.z, p.y + 0.01 - STEP_UP)?, p.z));
                }
                // un peu en deçà de la face touchée : le sol devant elle, plus bas que le point touché
                let q = p - Vec3::new(d.x, 0.0, d.z).normalize_or_zero() * WALL_GAP;
                Some(Vec3::new(q.x, self.ground_y(q.x, q.z, p.y - STEP_UP)?, q.z))
            }
            (None, Some(t)) => {
                let p = o + d * t;
                Some(Vec3::new(p.x, self.terrain_y(p.x, p.z)?, p.z))
            }
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan y = a·x + b, en triangles de 2 m sur [-20, 20]².
    fn plane(a: f32, b: f32) -> Relief {
        let mut tris = Vec::new();
        let f = |x: f32, z: f32| Vec3::new(x, a * x + b, z);
        for i in -10..10 {
            for j in -10..10 {
                let (x, z) = (i as f32 * 2.0, j as f32 * 2.0);
                tris.push([f(x, z), f(x + 2.0, z), f(x, z + 2.0)]);
                tris.push([f(x + 2.0, z), f(x + 2.0, z + 2.0), f(x, z + 2.0)]);
            }
        }
        relief(tris)
    }

    fn relief(tris: Vec<[Vec3; 3]>) -> Relief {
        let n = tris.len() as u32 * 3;
        Relief::new(vec![(2.0, vec![(tris.into_iter().flatten().collect(), (0..n).collect())])], Vec::new()).unwrap()
    }

    #[test]
    fn height_and_slope() {
        let r = plane(0.5, 100.0);
        assert!((r.height(3.3, -1.7).unwrap() - 101.65).abs() < 1e-3);
        assert!((r.slope_deg(0.0, 0.0).unwrap() - 0.5f32.atan().to_degrees()).abs() < 0.1);
        // au bord : différence d'un seul côté
        assert!((r.slope_deg(19.5, 0.0).unwrap() - 0.5f32.atan().to_degrees()).abs() < 0.1);
        assert_eq!(r.height(25.0, 0.0), None);
        // y = 0,5 x : la normale penche vers -x
        let n = r.normal(0.0, 0.0).unwrap();
        assert!(n.distance(Vec3::new(-0.5, 1.0, 0.0).normalize()) < 1e-3, "{n}");
    }

    /// Sur un relief tordu, la hauteur suit les triangles du maillage, pas une surface lissée.
    #[test]
    fn follows_mesh_diagonal() {
        let f = |x: f32, z: f32| Vec3::new(x, x * z, z);
        // case [0, 2]² coupée par chaque diagonale
        for flip in [false, true] {
            let tris = if flip {
                vec![[f(0.0, 0.0), f(2.0, 0.0), f(0.0, 2.0)], [f(2.0, 0.0), f(2.0, 2.0), f(0.0, 2.0)]]
            } else {
                vec![[f(0.0, 0.0), f(2.0, 0.0), f(2.0, 2.0)], [f(0.0, 0.0), f(2.0, 2.0), f(0.0, 2.0)]]
            };
            let r = relief(tris);
            // hauteurs aux coins : 0, 0, 0, 4 ; au point (1,5 ; 0,5)
            let want = if flip { 0.0 } else { 1.0 };
            assert!((r.height(1.5, 0.5).unwrap() - want).abs() < 1e-4, "{flip} {:?}", r.height(1.5, 0.5));
        }
    }

    #[test]
    fn place_refuses_steep() {
        let gentle = Footing { relief: Arc::new(plane(0.2, 100.0)), ground: 100.0, max_slope: 35.0 };
        let p = gentle.place(Vec3::new(5.0, 7.0, 1.0)).unwrap();
        assert!((p.y - 1.0).abs() < 1e-3, "{p}");
        // hors du terrain : inchangé
        assert_eq!(gentle.place(Vec3::new(50.0, 7.0, 0.0)), Ok(Vec3::new(50.0, 7.0, 0.0)));
        let steep = Footing { relief: Arc::new(plane(1.0, 0.0)), ground: 0.0, max_slope: 35.0 };
        assert!(matches!(steep.place(Vec3::ZERO), Err(TooSteep(s)) if (s - 45.0).abs() < 0.5));
    }

    /// Caisse au dessus plat et aux bords biseautés : viser le biseau pose sur le dessus ; un
    /// versant pentu partout reste refusé.
    #[test]
    fn bevels_do_not_block_props() {
        let mut solids = slab(0.2, 2.0, -1.0, 1.0, 1.2).to_vec();
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        solids.push([p(0.0, 0.9, -1.0), p(0.2, 1.2, -1.0), p(0.0, 0.9, 1.0)]);
        solids.push([p(0.2, 1.2, -1.0), p(0.2, 1.2, 1.0), p(0.0, 0.9, 1.0)]);
        let f = Footing { relief: Arc::new(Relief::new(Vec::new(), solids).unwrap()), ground: 0.0, max_slope: 35.0 };
        let aimed = p(0.1, 1.05, 0.0);
        assert!(f.place(aimed).is_err());
        let q = f.place_near(aimed).unwrap();
        assert!((q.y - 1.2).abs() < 1e-4 && q.x >= 0.2 && q.distance(aimed) < 0.5, "{q}");
        let steep = Footing { relief: Arc::new(plane(1.0, 0.0)), ground: 0.0, max_slope: 35.0 };
        assert!(steep.place_near(Vec3::ZERO).is_err());
    }

    #[test]
    fn ray_on_terrain() {
        let f = Footing { relief: Arc::new(plane(0.25, 10.0)), ground: 10.0, max_slope: 35.0 };
        let o = Vec3::new(-15.0, 12.0, 0.0);
        let d = Vec3::new(1.0, -0.6, 0.2).normalize();
        let feet = f.ray_feet(o, d, 200.0).unwrap();
        assert!((feet.y - 0.25 * feet.x).abs() < 1e-3);
        // le point touché est sur le rayon
        let t = (feet - o).dot(d);
        assert!((o + d * t).distance(feet) < 1e-2);
    }

    /// Rectangle horizontal [x0, x1] × [z0, z1] à la hauteur y.
    fn slab(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [[Vec3; 3]; 2] {
        let p = |x: f32, z: f32| Vec3::new(x, y, z);
        [[p(x0, z0), p(x1, z0), p(x0, z1)], [p(x1, z0), p(x1, z1), p(x0, z1)]]
    }

    /// Rectangle vertical à x constant, [y0, y1] × [z0, z1].
    fn wall(x: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> [[Vec3; 3]; 2] {
        let p = |y: f32, z: f32| Vec3::new(x, y, z);
        [[p(y0, z0), p(y1, z0), p(y0, z1)], [p(y1, z0), p(y1, z1), p(y0, z1)]]
    }

    /// Terrain plat à y = 0, escalier de 5 marches (25 cm de haut, 40 cm de profondeur) qui monte
    /// vers +x depuis x = 0, dalle d'étage à 3 m, mur en x = 8.
    fn building() -> Footing {
        let mut solids = Vec::new();
        for k in 0..5 {
            let (x0, y) = (k as f32 * 0.4, (k + 1) as f32 * 0.25);
            solids.extend(slab(x0, x0 + 0.4, -1.0, 1.0, y));
            solids.extend(wall(x0, y - 0.25, y, -1.0, 1.0));
        }
        solids.extend(slab(-5.0, 5.0, 3.0, 6.0, 3.0));
        solids.extend(wall(8.0, 0.0, 3.0, -1.0, 1.0));
        let mut terrain = Vec::new();
        for i in -10..10 {
            for j in -10..10 {
                terrain.extend(slab(i as f32 * 2.0, i as f32 * 2.0 + 2.0, j as f32 * 2.0, j as f32 * 2.0 + 2.0, 0.0));
            }
        }
        let count = terrain.len() as u32 * 3;
        let relief = Relief::new(vec![(2.0, vec![(terrain.into_iter().flatten().collect(), (0..count).collect())])], solids).unwrap();
        Footing { relief: Arc::new(relief), ground: 0.0, max_slope: 35.0 }
    }

    /// En marchant vers l'escalier, le personnage monte les marches une à une : elles sont
    /// plates, l'escalier n'est pas une pente trop forte.
    #[test]
    fn climbs_stairs() {
        let f = building();
        let mut p = Vec3::new(-1.0, 0.0, 0.0);
        while p.x < 1.9 {
            p = f.place(Vec3::new(p.x + 0.05, p.y, p.z)).unwrap();
        }
        assert!((p.y - 1.25).abs() < 1e-4, "{p}");
        // et redescend
        while p.x > -1.0 {
            p = f.place(Vec3::new(p.x - 0.05, p.y, p.z)).unwrap();
        }
        assert!(p.y.abs() < 1e-4, "{p}");
    }

    /// Le mur arrête la marche à un rayon de corps ; les contremarches de l'escalier non.
    #[test]
    fn walls_stop_walking() {
        let f = building();
        // vers le mur (x = 8) : arrêté à BODY_RADIUS
        let mut p = Vec3::new(5.0, 0.0, 0.0);
        let stop = loop {
            match f.walk(p, p + Vec3::X * 0.05) {
                Ok(q) => p = q,
                Err(e) => break e,
            }
        };
        assert_eq!(stop, Stop::Wall);
        assert!((8.0 - p.x - BODY_RADIUS) < 0.06 && p.x < 8.0 - BODY_RADIUS, "{p}");
        // le long du mur, il passe
        assert!(f.walk(p, p + Vec3::Z * 0.05).is_ok());
        // l'escalier se monte en marchant
        let mut p = Vec3::new(-1.0, 0.0, 0.0);
        while p.x < 1.9 {
            p = f.walk(p, p + Vec3::X * 0.05).unwrap();
        }
        assert!((p.y - 1.25).abs() < 1e-4, "{p}");
    }

    /// Sous une dalle d'étage : le sol est celui du dessous ; dessus : la dalle.
    #[test]
    fn floor_above_is_not_ground() {
        let f = building();
        assert_eq!(f.ground_y(0.0, 4.0, 0.0), Some(0.0));
        assert_eq!(f.ground_y(0.0, 4.0, 2.9), Some(3.0));
        assert_eq!(f.surface(0.0, 4.0, 2.9).unwrap().slope, 0.0);
    }

    /// Le rayon de la souris : sur une marche, ou au pied d'un mur (pas derrière).
    #[test]
    fn ray_stops_at_objects() {
        let f = building();
        // vers le haut de l'escalier, vu d'en face
        let o = Vec3::new(-4.0, 3.0, 0.0);
        let feet = f.ray_feet(o, (Vec3::new(1.0, 0.75, 0.0) - o).normalize(), 100.0).unwrap();
        assert!((feet.y - 0.75).abs() < 1e-4 && (feet.x - 1.0).abs() < 1e-3, "{feet}");
        // visé un peu au-dessus de cette marche : le rayon touche la contremarche suivante, le
        // personnage va sur la marche devant elle
        let feet = f.ray_feet(o, (Vec3::new(1.0, 1.0, 0.0) - o).normalize(), 100.0).unwrap();
        assert!((feet.y - 0.75).abs() < 1e-4 && (0.8..1.2).contains(&feet.x), "{feet}");
        // vers le mur, à hauteur d'homme : à son pied, devant
        let feet = f.ray_feet(Vec3::new(5.0, 1.0, 0.0), Vec3::X, 100.0).unwrap();
        assert!((feet.x - (8.0 - WALL_GAP)).abs() < 0.01 && feet.y.abs() < 1e-4, "{feet}");
    }

    /// Le rayon des impacts s'arrête sur le mur lui-même, normale tournée vers le tireur ; sur le
    /// terrain, normale du terrain.
    #[test]
    fn ray_surface_hits_walls() {
        let f = building();
        let at = |f: &Footing, o: Vec3, d: Vec3| f.ray_surface(o, d, 100.0).map(|h| (h.point, h.normal)).unwrap();
        let (p, n) = at(&f, Vec3::new(5.0, 1.0, 0.0), Vec3::X);
        assert!(p.distance(Vec3::new(8.0, 1.0, 0.0)) < 1e-3 && n.distance(-Vec3::X) < 1e-3, "{p} {n}");
        // le même mur vu de l'autre côté
        let (_, n) = at(&f, Vec3::new(12.0, 1.0, 0.0), -Vec3::X);
        assert!(n.distance(Vec3::X) < 1e-3, "{n}");
        let slope = Footing { relief: Arc::new(plane(0.25, 10.0)), ground: 10.0, max_slope: 35.0 };
        let (p, n) = at(&slope, Vec3::new(0.0, 5.0, 0.0), -Vec3::Y);
        assert!(p.y.abs() < 1e-3 && n.distance(Vec3::new(-0.25, 1.0, 0.0).normalize()) < 1e-3, "{p} {n}");
    }

    /// Chaque surface dit de quoi elle est faite : l'objet touché (même quand des triangles
    /// dégénérés ont été écartés avant lui), ou la case d'un mètre du terrain, à cheval sur deux
    /// tuiles et loin de l'origine de la carte.
    #[test]
    fn surfaces_know_their_material() {
        let object = |asset: &str, material: Option<&str>| Object { asset: asset.into(), material: material.map(String::from) };
        let mut mesh = SolidMesh { objects: vec![object("Rock.adr", Some("ROCKGREY")), object("Wall.adr", None)], ..Default::default() };
        let mut add = |tris: &[[Vec3; 3]], k: u16| {
            mesh.tris.extend(tris);
            mesh.owner.extend(tris.iter().map(|_| k));
        };
        add(&[[Vec3::ZERO; 3]; 3], 1);
        add(&wall(8.0, 0.0, 3.0, -1.0, 1.0), 0);
        add(&[[Vec3::ONE; 3]], 0);
        add(&wall(-8.0, 0.0, 3.0, -1.0, 1.0), 1);
        // origine du studio au coin de quatre tuiles : (-65 ; 128) est dans la tuile (-2, 2)
        let mut tiles = HashMap::from([((-1, 2), vec![0; 4096]), ((-2, 2), vec![Soil::NONE; 4096])]);
        tiles.get_mut(&(-2, 2)).unwrap()[63 * 64 + 5] = 1;
        let soil = Soil { names: vec!["snow".into(), "ice".into()], tiles, origin: Vec2::new(-64.0, 128.0) };
        let floor: Vec<Vec3> = slab(-9.0, 9.0, -9.0, 9.0, 0.0).into_iter().flatten().collect();
        let relief = Relief::new(vec![(2.0, vec![(floor, (0..6).collect())])], mesh).unwrap().with_soil(soil);
        let f = Footing { relief: Arc::new(relief), ground: 0.0, max_slope: 35.0 };
        let on = |o: Vec3, d: Vec3| f.ray_surface(o, d, 100.0).map(|h| (h.object, h.material)).unwrap();
        let (some, chest) = (|s: &str| Some(s.to_string()), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(on(chest, Vec3::X), (some("Rock.adr"), some("ROCKGREY")));
        assert_eq!(on(chest, -Vec3::X), (some("Wall.adr"), None));
        let down = |x: f32, z: f32| on(Vec3::new(x, 1.0, z), -Vec3::Y);
        assert_eq!(down(0.5, 5.5), (None, some("snow")));
        assert_eq!(down(-0.5, 5.5), (None, some("ice")));
        assert_eq!(down(-0.5, 6.5), (None, None));
        assert_eq!(down(0.5, -5.5), (None, None));
    }

    /// Sous un pied : l'objet sur lequel il est posé, pas celui d'en dessous ni celui du dessus.
    #[test]
    fn a_foot_knows_what_it_stands_on() {
        let object = |asset: &str| Object { asset: asset.into(), material: Some(asset.to_uppercase()) };
        let mut mesh = SolidMesh { objects: vec![object("rug"), object("crate"), object("roof")], ..Default::default() };
        // un tapis à 5 cm du terrain, une caisse posée dessus d'un côté, un toit
        for (k, (x0, y)) in [(-4.0, 0.05), (0.0, 1.0), (-4.0, 3.0)].into_iter().enumerate() {
            let tris = slab(x0, 4.0, -4.0, 4.0, y);
            mesh.owner.extend(tris.iter().map(|_| k as u16));
            mesh.tris.extend(tris);
        }
        let floor: Vec<Vec3> = slab(-9.0, 9.0, -9.0, 9.0, 0.0).into_iter().flatten().collect();
        let relief = Relief::new(vec![(2.0, vec![(floor, (0..6).collect())])], mesh).unwrap();
        let f = Footing { relief: Arc::new(relief), ground: 0.0, max_slope: 35.0 };
        let on = |x: f32, feet: f32| {
            let hit = f.underfoot(Vec3::new(x, f.ground_y(x, 1.0, feet).unwrap(), 1.0)).unwrap();
            (hit.object.unwrap_or_default(), hit.point.y)
        };
        assert_eq!(on(-2.0, 0.0), ("rug".into(), 0.05));
        assert_eq!(on(2.0, 1.0), ("crate".into(), 1.0));
        assert_eq!(on(2.0, 0.0), ("rug".into(), 0.05));
        assert_eq!(on(-2.0, 3.0), ("roof".into(), 3.0));
        assert_eq!(on(7.0, 0.0), (String::new(), 0.0));
        assert_eq!(f.underfoot(Vec3::X * 50.0), None);
    }
}
