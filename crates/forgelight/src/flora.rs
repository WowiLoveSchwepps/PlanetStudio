//! Flore du sol (herbes, fougères, quenouilles, nénuphars…) : instances déjà placées par le jeu,
//! rangées dans les chunks `<carte>_<a>_<b>.cnk0` (même enveloppe que les autres niveaux : en-tête
//! `CNK0`, puis LZHAM alpha dans une enveloppe zlib).
//!
//! Contenu décompressé : un nombre de tuiles de 64 m (u32, 16 : 4 × 4), puis pour chacune :
//! - x, y (i32 : rang de la tuile dans le chunk) et deux u32 inconnus ;
//! - ses écosystèmes (u32), chacun : numéro (u32, celui de [`crate::zone::Eco::index`]), puis
//!   une liste par couche de flore de l'écosystème (u32 + instances de 8 octets) ;
//! - un index (u32), une image (u32 ≠ 0 : taille u32 + DDS, la carte de mélange des
//!   écosystèmes de la tuile), puis une palette (taille u32 + un octet par matière PhysX de la
//!   tuile) : le numéro de l'écosystème de chaque matière.
//!
//! Vient ensuite le maillage fin du terrain (un lot de triangles par tuile, voir
//! [`parse_decompressed`]), sur lequel les plantes sont posées. Le reste n'est pas lu.
//!
//! Ce maillage est le seul percé : là où une base s'enfonce sous terre (entrées, puits), ses
//! triangles manquent. La grille de hauteurs qui le précède est celle de PhysX (`i16` hauteur,
//! puis la matière des deux triangles de la case) : la matière 127 y marque les mêmes cases
//! ([`HOLE`]). Le `.cnk1`, que le jeu ne montre que de loin, est fermé partout.
//!
//! Les autres matières passent par la palette de la tuile, puis par la matière de l'écosystème
//! ([`crate::zone::Eco::physics`]) : c'est ainsi que le jeu sait qu'une balle touche de l'herbe ou
//! de la roche ([`FloraTile::eco_of`]). Vérifié sur Indar, Amerish, Esamir et Hossin (2019 et jeu
//! actuel) et Oshur : là où un écosystème domine nettement la carte de mélange, c'est bien le sien
//! dans au moins 98,9 % des cases.
//!
//! Une instance : position compactée (u32 : triangle et coordonnées barycentriques) et teinte
//! (octets B, V, R, A, comme une couleur Direct3D). Voir [`FloraInstance`] et
//! [`FloraTile::place`]. Repère vérifié par `flcli flore` contre le terrain du `.cnk1`.

use anyhow::{ensure, Result};

/// Une plante posée par le jeu.
#[derive(Clone, Copy, Debug)]
pub struct FloraInstance {
    /// bits 0 à 13 : hauteur (1/32 m) ; bits 14 à 22 et 23 à 31 : position dans la tuile
    /// (pas de 64/512 m)
    pub packed: u32,
    /// teinte (octets B, V, R, A)
    pub tint: [u8; 4],
}

impl FloraInstance {
    /// Triangle du maillage fin de la tuile (bits 0 à 13).
    pub fn triangle(&self) -> usize {
        (self.packed & 0x3fff) as usize
    }
    /// Coordonnées barycentriques dans ce triangle (bits 14 à 22 et 23 à 31, sur 512 ; leur
    /// somme ne dépasse pas 1 : leurs histogrammes décroissent en ligne droite, corrélation −0,5).
    pub fn barycentric(&self) -> (f32, f32) {
        (((self.packed >> 14) & 0x1ff) as f32 / 512.0, (self.packed >> 23) as f32 / 512.0)
    }
}

/// Plantes d'un écosystème sur une tuile : une liste par couche de flore de l'écosystème
/// (dans l'ordre de ses couches, voir [`crate::zone::FloraLayer`]).
#[derive(Clone, Debug)]
pub struct TileEco {
    pub eco: u32,
    pub layers: Vec<Vec<FloraInstance>>,
}

/// Une tuile de 64 m du chunk.
#[derive(Clone, Debug)]
pub struct FloraTile {
    /// rang absolu de la tuile (en tuiles de 64 m) : `x` suit le z du monde, `y` le x
    pub x: i32,
    pub y: i32,
    pub ecos: Vec<TileEco>,
    /// maillage fin du terrain de la tuile (un sommet par mètre au plus près) : sommets (x, z
    /// dans la tuile de 0 à 64 m, hauteur de près en m) et triangles, que les plantes désignent
    pub vertices: Vec<[f32; 3]>,
    /// hauteur de loin de chaque sommet (m) : le relief lissé du `.cnk1`, vers lequel le jeu fond
    /// le sommet avec la distance (voir [`FloraTile::blend_heights`])
    pub far_heights: Vec<f32>,
    /// cases de 1 m sans sol (x, z du coin minimal dans la tuile) : entrées et puits des bases
    pub holes: Vec<[u8; 2]>,
    /// matière PhysX de chaque case de 1 m (64 × 64, rangées de x, z le long de chacune), voir
    /// [`FloraTile::eco_of`]
    pub cells: Vec<u8>,
    /// couleur de chaque sommet (octets B, V, R, A, octets 12 à 15 du sommet) : la couleur
    /// d'ensemble du terrain fin, que le shader de terrain du jeu incruste du détail
    pub colors: Vec<[u8; 4]>,
    pub triangles: Vec<[u32; 3]>,
    /// carte de mélange des écosystèmes de la tuile (DDS), vide si absente
    pub blend_dds: Vec<u8>,
    /// numéro de l'écosystème de chaque matière PhysX de la tuile
    pub palette: Vec<u8>,
}

/// Matière (PhysX) des cases sans sol dans la grille de hauteurs.
pub const HOLE: u8 = 127;

impl FloraTile {
    /// Écosystème (numéro du `.zone`) d'une matière de [`FloraTile::cells`] ; `None` pour un trou.
    pub fn eco_of(&self, cell: u8) -> Option<u32> {
        if cell == HOLE {
            return None;
        }
        self.palette.get(cell as usize).map(|&e| e as u32)
    }

    /// Fond la hauteur des sommets entre celle de loin (0) et celle de près (1), comme le jeu avec
    /// la distance : `near` donne cette part au point (x, z) du monde. À appeler une seule fois,
    /// les hauteurs de près étant remplacées.
    pub fn blend_heights(&mut self, near: impl Fn(f32, f32) -> f32) {
        let (x0, z0) = (self.y as f32 * 64.0, self.x as f32 * 64.0);
        for (v, far) in self.vertices.iter_mut().zip(&self.far_heights) {
            v[2] = far + (v[2] - far) * near(x0 + v[0], z0 + v[1]);
        }
    }

    /// Position monde (x, hauteur, z, en m du jeu) d'une plante de cette tuile, sur son
    /// triangle ; `None` si le triangle n'existe pas.
    pub fn place(&self, p: &FloraInstance) -> Option<[f32; 3]> {
        let t = self.triangles.get(p.triangle())?;
        let [a, b, c] = t.map(|i| self.vertices.get(i as usize).copied());
        let (a, b, c) = (a?, b?, c?);
        let (u, v) = p.barycentric();
        let w = 1.0 - u - v;
        let local = [0, 1, 2].map(|k| a[k] * w + b[k] * u + c[k] * v);
        Some([self.y as f32 * 64.0 + local[0], local[2], self.x as f32 * 64.0 + local[1]])
    }
}

impl FloraTile {
    /// Normale du sol (unitaire, vers le haut, axes du monde) du triangle qui porte une plante.
    pub fn ground_normal(&self, p: &FloraInstance) -> [f32; 3] {
        let up = glam::Vec3::Y;
        let Some(t) = self.triangles.get(p.triangle()) else { return up.into() };
        // (sommets : x, z, hauteur)
        let [a, b, c] = t.map(|i| self.vertices.get(i as usize).map(|v| glam::Vec3::new(v[0], v[2], v[1])));
        let (Some(a), Some(b), Some(c)) = (a, b, c) else { return up.into() };
        let n = (b - a).cross(c - a).normalize_or(up);
        (if n.y < 0.0 { -n } else { n }).into()
    }
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn u32(&mut self) -> Result<u32> {
        ensure!(self.p + 4 <= self.d.len(), "cnk0 tronqué à {:#x}", self.p);
        let v = u32::from_le_bytes(self.d[self.p..self.p + 4].try_into().unwrap());
        self.p += 4;
        Ok(v)
    }
    fn skip(&mut self, n: usize) -> Result<()> {
        ensure!(self.p + n <= self.d.len(), "cnk0 tronqué à {:#x}", self.p);
        self.p += n;
        Ok(())
    }
}

/// Lit un `.cnk0` complet (avec son en-tête).
pub fn parse_cnk0(file: &[u8]) -> Result<Vec<FloraTile>> {
    ensure!(file.len() >= 16 && &file[..4] == b"CNK0", "signature CNK0 absente");
    let out_len = u32::from_le_bytes(file[8..12].try_into().unwrap()) as usize;
    let comp_len = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    ensure!(16 + comp_len <= file.len(), "cnk0 tronqué");
    let data = crate::lzham::decompress_zlib(&file[16..16 + comp_len], out_len)?;
    parse_decompressed(&data)
}

pub fn parse_decompressed(d: &[u8]) -> Result<Vec<FloraTile>> {
    let mut r = Reader { d, p: 0 };
    let n = r.u32()? as usize;
    ensure!(n <= 1024, "{n} tuiles");
    let mut tiles = Vec::with_capacity(n);
    for _ in 0..n {
        let x = r.u32()? as i32;
        let y = r.u32()? as i32;
        r.skip(8)?;
        let ne = r.u32()? as usize;
        ensure!(ne <= 256, "{ne} écosystèmes");
        let mut ecos = Vec::with_capacity(ne);
        for _ in 0..ne {
            let eco = r.u32()?;
            let nl = r.u32()? as usize;
            ensure!(nl <= 256, "{nl} couches de flore");
            let mut layers = Vec::with_capacity(nl);
            for _ in 0..nl {
                let k = r.u32()? as usize;
                ensure!(r.p + k * 8 <= d.len(), "{k} plantes : cnk0 tronqué");
                let inst = (0..k)
                    .map(|i| {
                        let o = r.p + i * 8;
                        FloraInstance {
                            packed: u32::from_le_bytes(d[o..o + 4].try_into().unwrap()),
                            tint: d[o + 4..o + 8].try_into().unwrap(),
                        }
                    })
                    .collect();
                r.p += k * 8;
                layers.push(inst);
            }
            ecos.push(TileEco { eco, layers });
        }
        let _index = r.u32()?;
        let mut blend_dds = Vec::new();
        if r.u32()? != 0 {
            let len = r.u32()? as usize;
            let o = r.p;
            r.skip(len)?;
            blend_dds = d[o..o + len].to_vec();
        }
        let len = r.u32()? as usize;
        let o = r.p;
        r.skip(len)?;
        let palette = d[o..o + len].to_vec();
        tiles.push(FloraTile { x, y, ecos, vertices: Vec::new(), far_heights: Vec::new(), holes: Vec::new(), cells: Vec::new(), colors: Vec::new(), triangles: Vec::new(), blend_dds, palette });
    }
    // maillage fin : sommets par côté (u32, 65), grille de hauteurs (u32 + 4 octets par point, une
    // tuile après l'autre, x puis z), indices (u32 + u16), sommets (u32 + 16 octets : x, z de 0 à
    // 64, hauteur de près et de loin en 1/32 m, puis 8 octets), lots (u32 + 16 octets : premier
    // indice, nombre, premier sommet, nombre), un par tuile dans l'ordre des tuiles. La première
    // hauteur est celle de près : elle égale partout la grille, qui porte les personnages
    let side = r.u32()? as usize;
    let nh = r.u32()? as usize;
    let grid = r.p;
    r.skip(nh * 4)?;
    if side > 1 && side <= 256 && nh == side * side * n {
        for (k, t) in tiles.iter_mut().enumerate() {
            let material = |i: usize, j: usize| d[grid + (k * side * side + i * side + j) * 4 + 2];
            // (le dernier point de chaque côté répète la première case de la tuile voisine ; le bit
            // de poids fort, jamais posé, donne le sens de la diagonale dans PhysX)
            let cells = || (0..side - 1).flat_map(|i| (0..side - 1).map(move |j| (i, j)));
            t.cells = cells().map(|(i, j)| material(i, j) & 0x7f).collect();
            t.holes = cells().zip(&t.cells).filter(|(_, m)| **m == HOLE).map(|((i, j), _)| [i as u8, j as u8]).collect();
        }
    }
    let ni = r.u32()? as usize;
    ensure!(r.p + ni * 2 <= d.len(), "cnk0 : indices tronqués");
    let indices: Vec<u16> = d[r.p..r.p + ni * 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    r.p += ni * 2;
    let nv = r.u32()? as usize;
    ensure!(r.p + nv * 16 <= d.len(), "cnk0 : sommets tronqués");
    let verts: Vec<[f32; 3]> = d[r.p..r.p + nv * 16]
        .chunks_exact(16)
        .map(|c| {
            let s = |o: usize| i16::from_le_bytes([c[o], c[o + 1]]) as f32;
            [s(0), s(2), s(4) * crate::terrain::HEIGHT_SCALE]
        })
        .collect();
    let far: Vec<f32> = d[r.p..r.p + nv * 16]
        .chunks_exact(16)
        .map(|c| i16::from_le_bytes([c[6], c[7]]) as f32 * crate::terrain::HEIGHT_SCALE)
        .collect();
    let cols: Vec<[u8; 4]> = d[r.p..r.p + nv * 16].chunks_exact(16).map(|c| [c[12], c[13], c[14], c[15]]).collect();
    r.p += nv * 16;
    let nb = r.u32()? as usize;
    for k in 0..nb.min(tiles.len()) {
        ensure!(r.p + 16 <= d.len(), "cnk0 : lots tronqués");
        let f = |o: usize| u32::from_le_bytes(d[r.p + o..r.p + o + 4].try_into().unwrap()) as usize;
        let (io, ic, vo, vc) = (f(0), f(4), f(8), f(12));
        r.p += 16;
        if io + ic > indices.len() || vo + vc > verts.len() {
            continue;
        }
        tiles[k].vertices = verts[vo..vo + vc].to_vec();
        tiles[k].far_heights = far[vo..vo + vc].to_vec();
        tiles[k].colors = cols[vo..vo + vc].to_vec();
        tiles[k].triangles = indices[io..io + ic].chunks_exact(3).map(|t| [t[0] as u32, t[1] as u32, t[2] as u32]).collect();
    }
    Ok(tiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une tuile de 2 × 2 cases dont une sans sol : elle est lue dans la grille, comme l'écosystème
    /// des autres, et la hauteur de près (celle de la grille) ne se confond pas avec celle de loin.
    #[test]
    fn holes_heights_and_soil() {
        let mut d: Vec<u8> = Vec::new();
        let u32s = |d: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|x| d.extend(x.to_le_bytes()));
        // une tuile (3, -2), sans plantes ni image, palette : matière 0 → écosystème 9, 1 → 4
        u32s(&mut d, &[1, 3, -2i32 as u32, 0, 0, 0, 0, 0, 2]);
        d.extend([9, 4]);
        // grille de 3 × 3 points : hauteur 10 m ; pas de sol dans la case x = 1, z = 0 (le dernier
        // point du côté x = 2, qui appartient à la tuile voisine, ne compte pas)
        u32s(&mut d, &[3, 9]);
        for i in 0..9u8 {
            d.extend(320i16.to_le_bytes());
            d.extend(match i {
                3 | 6 => [HOLE, HOLE],
                1 => [0, 0],
                _ => [1, 1],
            });
        }
        u32s(&mut d, &[3]);
        [0u16, 1, 2].iter().for_each(|i| d.extend(i.to_le_bytes()));
        u32s(&mut d, &[3]);
        for (x, z) in [(0i16, 0i16), (64, 0), (0, 64)] {
            [x, z, 320, 192].iter().for_each(|v| d.extend(v.to_le_bytes()));
            d.extend([0u8; 8]);
        }
        u32s(&mut d, &[1, 0, 3, 0, 3]);
        let mut t = parse_decompressed(&d).unwrap().remove(0);
        assert_eq!(t.holes, [[1, 0]]);
        // cases (0, 0), (0, 1), (1, 0), (1, 1)
        assert_eq!(t.cells.iter().map(|&c| t.eco_of(c)).collect::<Vec<_>>(), [Some(4), Some(9), None, Some(4)]);
        assert_eq!(t.vertices, [[0.0, 0.0, 10.0], [64.0, 0.0, 10.0], [0.0, 64.0, 10.0]]);
        assert_eq!(t.far_heights, [6.0; 3]);
        // x de la tuile suit le z du monde, y le x : seul le sommet x = -64 reste de près
        t.blend_heights(|x, z| if x == -64.0 && z == 192.0 { 1.0 } else { 0.0 });
        assert_eq!(t.vertices.iter().map(|v| v[2]).collect::<Vec<_>>(), [6.0, 10.0, 6.0]);
    }
}
