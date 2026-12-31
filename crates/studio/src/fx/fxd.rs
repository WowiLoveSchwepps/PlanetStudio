//! Effets au format `.fxd` (format binaire récent du jeu, sans documentation publique), décodés
//! ici entièrement (759 fichiers : toutes les pièces sont dessinées, voir `tests::all_files`).
//!
//! Fichier : 8 octets d'identifiant, `FXD `, version (1.2.2), taille décompressée, taille du
//! flux, `RSRC`, 0, puis un flux zlib. Dedans, une image mémoire : en-tête (boîte englobante à
//! 0x30, nombre de blocs à 0x10, pointeurs des blocs à 0x60, 16 octets par bloc), puis les blocs,
//! chacun précédé du u64 `0x60` et de son étiquette :
//! - `NUTD` nœud, `METD` maillage, `LITD` lumière, `PATD` émetteur de particules, `BRTD` déclencheur ;
//! - en-tête du bloc (depuis l'étiquette) : version (+4), portée d'affichage (+12), nombre de
//!   groupes de paramètres (+16), bloc parent (+24, −1 pour aucun), nombre d'emplacements (+28),
//!   puis pointeurs relatifs au début du bloc (le u64 `0x60`) : valeurs (+32), groupes (+40) ;
//! - groupes : (nombre de flottants, premier emplacement), 16 octets chacun ;
//! - valeurs : (décalage, valeur f32), 16 octets par emplacement, puis une courbe par
//!   emplacement (0x10 : valeur constante ; sinon, animation, ignorée ici).
//!
//! Sens des groupes, déduit des valeurs (aucun `.fxd` n'a d'équivalent `.xml` qui permette de
//! comparer) :
//! - nœud et maillage : position, rotation (cap, tangage, roulis en radians), échelle ; le
//!   maillage cite son `.dme` (pointeur relatif à son emplacement, en +0x60 du bloc) ;
//! - lumière : position, rotation, couleur (sRGB 0..1), intensité, portée, ?, angles intérieur
//!   et extérieur des projecteurs (rad), puis trois groupes inconnus ; projecteur si le u32 en
//!   +0x70 du bloc vaut 1 (il a alors une texture de gel, `white_square.dds`) ; la direction est
//!   +Z tourné, comme pour les lumières des définitions ;
//! - émetteur de particules : position, rotation, échelle, teinte (RVB) ; il cite son système de
//!   particules par l'identifiant (u64, +0x60 du bloc) d'une ressource de la table du fichier
//!   (pointeur 0x50, nombre 0x58 ; (identifiant, adresse) sur 16 octets).
//!
//! Système de particules (adresse R ; pointeurs relatifs à R) : générateurs (+0x00), modules
//! (+0x08 jusqu'à +0x18 : (pointeur, type, ?) sur 16 octets ; 200 et plus : mise à jour, 100 à
//! 105 : rendu), courbes du débit (/s, +0x20), de la vie (+0x40) et de sa part au hasard (+0x50),
//! nombre maximal de particules (u32, +0x80). Une courbe : (pointeur relatif à elle-même, nombre
//! d'échantillons n, pas 1/(n−1)) ; pas 0xffffffff : couleurs 0xAARRGGBB.
//!
//! Générateur (1,2), le plus courant (adresse X, relative au tableau des générateurs) : courbes
//! de X−0xe0 à X−0x10 (rayon, ?, échelle xyz — y nul : disque —, ?, rotation (cap, tangage,
//! roulis), position), puis à X+0x10+48g, X+0x20+48g les paires (base, part au hasard) du cône
//! de lancement autour de +Y, de la taille (rayon) et de la vitesse ; couleurs min, max
//! (RVBA) en X+0xd0, X+0xe0. Modules lus : 206 accélération (x, y, z), 200 (première courbe :
//! traînée, supposée), 201 rotation (angle min, max, vitesse min, max en +0x48, +0x58, +0x68,
//! +0x78), 104 sprite (courbe de couleur, d'échelle de taille (+0x10), gain (+0x20, soit
//! `Brightness` 8 + log2), image sur la vie (+0x70), textures (+0x90, +0xa0, pointeurs relatifs
//! au module), orientation (+0xb8 : 5 traînée, 3 tournée selon le générateur, 1 à plat, 4 tournée
//! autour de l'axe de lancement et étirée le long de lui (× +0x30 ; flammes latérales des
//! canons, colonnes du panache du Hardline), sinon face caméra), grille d'images (+0xc0 : nombre, colonnes, lignes), opacité (+0x110)).
//! Les sens ont été déduits des valeurs (aucun `.xml` jumeau pour comparer) : approximations.
//! Module 101 faisceau (ruban le long du chemin de la particule) : couleur RVBA et opacité sur la
//! vie (tables de n entrées, pointeurs +0x00, +0x08, n en +0x10), segments (+0x18), largeur
//! (courbe +0x40, × la taille du générateur), gain (+0x50), texture (+0x70), masque (+0x90),
//! répétition de la texture (+0xb8), durée de la traîne (+0xbc, s ; 0 : depuis la naissance).
//! Dessiné par le shader `TrailParticleEmitter` du jeu (décompilé), dont il porte les réglages :
//! variante (u32 +0xa4 : bit 0 fondu contre le décor, 1 fondu près de la caméra, 2 fondu entre
//! deux images, 3 éclairé par le soleil et le ciel avec la carte de normales +0x80), puis les
//! quatre réels de `g_options` (+0xa8 effacement vu dans l'axe, +0xac fondu contre le décor en
//! demi-largeurs, +0xb0, +0xb4 fondu près de la caméra : opaque, transparent, m) ; `Scattering`
//! (+0xa0, 0,8 à 1, éclairé) ; grille d'images (+0xc0 nombre, +0xc4 colonnes, +0xcc images/s).
//! Bloc `BRTD` : pas un ruban mais un déclencheur, sans repère utile ni texture : il relance
//! des blocs (indices, u32, pointeur relatif +0x60, nombre +0x68) par salves, à intervalle tiré
//! entre +0x80 et +0x84 s (étincelles : 15 à 60 s) ; la salve dure le champ +0x30 du système
//! (supposé). Intervalle nul : effet ponctuel (explosions), joué en continu ici.
//! En-tête du système : +0x30 durée d'une salve, +0x84 salve unique (débit nul ; < 1 : émission à
//! la distance parcourue, rien pour un effet immobile).
//! Générateurs : (0,1) ellipsoïde, (2,1) boîte (`volume`) ; (1,1) point, comme (1,2) avec une
//! courbe de moins en tête ; (3,1) surface du maillage porteur et (4,0) squelette porteur
//! (remplacés par une coquille de 1,5 m, l'objet n'étant pas connu ici).
//! Forces (`force`), calculées d'un bloc depuis la naissance dans le shader : 205 accélération
//! + hasard, 206 accélération (mode : bit 0 repère du monde, bit 1 courbes sur la vie), 207
//! vitesse plafonnée, 202 attracteur, 203 tourbillon, 209 rotation autour d'un point, 211
//! turbulence (sinusoïdale ; multiplicateur d'amplitude, part épargnée le long de l'axe), 204
//! agitation par axe (amplitude, hasard, fréquence, hasard ; xyz), 208 plan / sphère de
//! collision, 210 couplage au vent des particules du ciel, 200 traînées linéaire et quadratique,
//! 201 rotation (quatre courbes de vecteurs xyz : les maillages tournent sur les trois axes).
//! Sprite 104, champs lus en plus : rapport largeur / hauteur (+0x30, toutes orientations),
//! avancée vers la caméra (+0x40) et décalage dans le plan (+0x50, +0x60), drapeaux (+0xbc :
//! bit 1 images animées, bit 4 éclairé), cadence (+0xcc, images/s), fondu contre le décor
//! (+0xd8, m). Restent sans sens établi : les autres bits de +0xbc et +0xdc, les réels de
//! +0xf0 à +0x108 du sprite, +0x20 à +0x30 et +0xd0 du faisceau.
//! Rendus : 100 ruban à couleurs compactées (dessiné comme les faisceaux), 102 particules-
//! maillages, 103 lumières des particules (fixes, au plus 8 particules additionnées),
//! 105 sous-émetteurs (joués depuis l'émetteur parent) ; carte de normales seule : couche de
//! distorsion (décale l'image opaque derrière, éclairage direct seul).

use super::xml::{Emitter, EmitterU};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use std::io::Read;

/// Lumière d'un `.fxd`, dans le repère de l'effet.
#[derive(Clone, Debug)]
pub struct FxdLight {
    pub local: Mat4,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    /// projecteur : angles entiers intérieur et extérieur (rad)
    pub spot: Option<(f32, f32)>,
}

/// Ce qu'un `.fxd` permet de dessiner.
#[derive(Clone, Debug, Default)]
pub struct Fxd {
    pub lights: Vec<FxdLight>,
    /// maillages : `.dme` et repère dans l'effet
    pub meshes: Vec<(String, Mat4)>,
    /// émetteurs de particules décodés (repère de l'effet)
    pub particles: Vec<Emitter>,
    /// émetteurs, rubans et générateurs non dessinés
    pub emitters: usize,
    /// émetteurs dont le système n'est pas dans le fichier (rien à dessiner)
    pub absent: usize,
}

fn u32a(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}
fn u64a(d: &[u8], o: usize) -> u64 {
    d.get(o..o + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
}
fn f32a(d: &[u8], o: usize) -> f32 {
    f32::from_bits(u32a(d, o))
}
fn cstr(d: &[u8], o: usize) -> Option<String> {
    let s = d.get(o..)?;
    let end = s.iter().position(|&c| c == 0)?;
    std::str::from_utf8(&s[..end]).ok().filter(|t| !t.is_empty()).map(String::from)
}

/// Contenu décompressé d'un fichier `.fxd`.
pub fn payload(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 32 || &d[8..12] != b"FXD " || &d[24..28] != b"RSRC" {
        return None;
    }
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&d[32..]).read_to_end(&mut out).ok()?;
    Some(out)
}

fn hpr(r: [f32; 3]) -> Quat {
    Quat::from_rotation_y(r[0]) * Quat::from_rotation_x(r[1]) * Quat::from_rotation_z(r[2])
}

struct Block {
    tag: [u8; 4],
    /// début du bloc (u64 `0x60`)
    at: usize,
    parent: i32,
    /// portée d'affichage (m)
    range: f32,
    /// valeur de chaque emplacement
    values: Vec<f32>,
    /// groupes : (nombre, premier emplacement)
    groups: Vec<(usize, usize)>,
}

impl Block {
    fn group(&self, g: usize) -> Vec<f32> {
        self.groups.get(g).map_or(Vec::new(), |&(n, s)| (s..s + n).map(|k| self.values.get(k).copied().unwrap_or(0.0)).collect())
    }
    fn v3(&self, g: usize) -> [f32; 3] {
        match self.group(g)[..] {
            [x, y, z, ..] => [x, y, z],
            _ => [0.0; 3],
        }
    }
    fn f(&self, g: usize) -> f32 {
        self.group(g).first().copied().unwrap_or(0.0)
    }
    /// repère local : position, rotation, échelle (nœud, maillage)
    fn local(&self, scaled: bool) -> Mat4 {
        let s = if scaled { self.f(2).abs().max(1e-4) } else { 1.0 };
        Mat4::from_scale_rotation_translation(Vec3::splat(s), hpr(self.v3(1)), Vec3::from(self.v3(0)))
    }
}

fn blocks(d: &[u8]) -> Vec<Block> {
    let n = (u32a(d, 0x10) as usize).min(256);
    let mut out = Vec::new();
    for i in 0..n {
        let at = u64a(d, 0x60 + 16 * i) as usize;
        if at + 0x40 > d.len() || u64a(d, at) != 0x60 {
            break;
        }
        let h = at + 8;
        let mut tag = [0u8; 4];
        tag.copy_from_slice(&d[h..h + 4]);
        let range = f32a(d, h + 12);
        let ng = (u32a(d, h + 16) as usize).min(64);
        let parent = u32a(d, h + 24) as i32;
        let ns = (u32a(d, h + 28) as usize).min(256);
        let (vals, lay) = (at + u64a(d, h + 32) as usize, at + u64a(d, h + 40) as usize);
        let values = (0..ns).map(|k| f32a(d, vals + 16 * k + 8)).collect();
        let groups = (0..ng).map(|k| (u32a(d, lay + 16 * k) as usize, u32a(d, lay + 16 * k + 4) as usize)).collect();
        out.push(Block { tag, at, parent, range, values, groups });
    }
    out
}

/// La table du fichier cite cet identifiant (même sans adresse).
fn listed(d: &[u8], id: u64) -> bool {
    let t = u64a(d, 0x50) as usize;
    let n = (u32a(d, 0x58) as usize).min(256);
    (0..n).any(|i| u64a(d, t + 16 * i) == id)
}

/// Adresse d'une ressource de la table du fichier.
fn resource(d: &[u8], id: u64) -> Option<usize> {
    let t = u64a(d, 0x50) as usize;
    let n = (u32a(d, 0x58) as usize).min(256);
    (0..n).find(|&i| u64a(d, t + 16 * i) == id).map(|i| u64a(d, t + 16 * i + 8) as usize).filter(|&r| r > 0 && r < d.len())
}

/// Courbe en `o` : (début des échantillons, nombre, couleurs u32).
fn curve(d: &[u8], o: usize) -> Option<(usize, usize, bool)> {
    let v = u64a(d, o) as usize;
    let n = u32a(d, o + 8) as usize;
    if v == 0 || v >= 0x100000 || n == 0 || n > 1024 {
        return None;
    }
    let t = o + v;
    if t + 4 * n > d.len() {
        return None;
    }
    let packed = u32a(d, o + 12) == 0xffff_ffff;
    if !packed {
        let s = f32a(d, o + 12);
        let want = if n == 1 { 1.0 } else { 1.0 / (n - 1) as f32 };
        if (s - want).abs() > 1e-4 {
            return None;
        }
    }
    Some((t, n, packed))
}

/// Valeur d'une courbe en `x` (0..1) ; couleurs : RVBA 0..1.
fn sample4(d: &[u8], o: usize, x: f32) -> Option<[f32; 4]> {
    let (t, n, packed) = curve(d, o)?;
    let p = x.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (p.floor() as usize).min(n - 1);
    let j = (i + 1).min(n - 1);
    let f = p - i as f32;
    let at = |k: usize| -> [f32; 4] {
        if packed {
            let c = u32a(d, t + 4 * k);
            [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, (c >> 24) as f32 / 255.0]
        } else {
            [f32a(d, t + 4 * k); 4]
        }
    };
    let (a, b) = (at(i), at(j));
    Some(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * f))
}
fn sample(d: &[u8], o: usize, x: f32) -> Option<f32> {
    sample4(d, o, x).map(|v| v[0])
}
fn start(d: &[u8], o: usize, def: f32) -> f32 {
    sample(d, o, 0.0).filter(|v| v.is_finite()).unwrap_or(def)
}

fn tex_name(d: &[u8], module: usize, field: usize) -> Option<String> {
    let rel = u64a(d, module + field) as usize;
    if rel == 0 || rel > 0x10000 {
        return None;
    }
    cstr(d, module + rel).filter(|n| n.to_ascii_lowercase().ends_with(".dds"))
}

fn is_normal_map(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    let stem = l.trim_end_matches(".dds");
    stem.ends_with("_n") || l.contains("normalmap") || l.contains("_n_") || stem == "normal"
}

/// Générateur (1,2) : forme, repère et paires (base, part au hasard).
struct Spawner {
    /// forme du shader (type, rayon, rayon intérieur, 0) ; boîte : `smin`, `smax` ; ellipsoïde :
    /// échelle par axe dans `smax` (repère de l'émetteur)
    shape: [f32; 4],
    smin: [f32; 3],
    smax: [f32; 3],
    /// repère du générateur dans le système (rotation puis position)
    local: Mat4,
    cone: (f32, f32),
    size: (f32, f32),
    speed: (f32, f32),
    col: ([f32; 4], [f32; 4]),
}

/// Premier échantillon d'une courbe de vecteurs (échantillons de 16 octets).
fn vec3_curve(d: &[u8], o: usize) -> Vec3 {
    curve(d, o).map_or(Vec3::ZERO, |(t, _, _)| {
        let v = Vec3::new(f32a(d, t), f32a(d, t + 4), f32a(d, t + 8));
        if v.is_finite() { v.clamp(Vec3::ZERO, Vec3::splat(1000.0)) } else { Vec3::ZERO }
    })
}

/// Générateur (0,1) ellipsoïde ou (2,1) boîte (adresse X) : courbes de X−0xe0 à X : taille L,
/// deux échelles par axe (vecteurs), quatre inconnues, paire (base, hasard) de la taille
/// (X−0x70), de la vitesse (X−0x40) ; couleurs min, max en X+0x20, X+0x30. Boîte : L × la
/// plus grande échelle (taille entière) ; ellipsoïde : rayon L, entre la petite et la grande
/// échelle (coquille des spores de cristal d'Esamir : 25 à 75 % du rayon, aplatie en hauteur).
fn volume(d: &[u8], x: usize, boxed: bool) -> Spawner {
    let c = |o: usize| start(d, x - o, 0.0);
    let l = c(0xe0).max(0.0);
    let (a, b) = (vec3_curve(d, x - 0xd0), vec3_curve(d, x - 0xc0));
    let (lo, hi) = (a.min(b), a.max(b));
    // repère du jeu (Y en haut) → repère de l'émetteur (Z = +Y du jeu, Y = −Z du jeu)
    let e = |v: Vec3| [v.x, v.z, v.y];
    let v4 = |o: usize| -> [f32; 4] { std::array::from_fn(|k| f32a(d, x + o + 4 * k)).map(|v: f32| if v.is_finite() { v.clamp(0.0, 64.0) } else { 1.0 }) };
    let (shape, smin, smax) = if boxed {
        let h = e(hi * l * 0.5);
        ([0.0; 4], h.map(|v| -v), h)
    } else {
        let inner = if hi.x > 1e-6 { l * lo.x / hi.x } else { 0.0 };
        ([1.0, l, inner, 0.0], [0.0; 3], e(hi))
    };
    Spawner {
        shape,
        smin,
        smax,
        local: Mat4::IDENTITY,
        cone: (0.0, 0.0),
        size: (c(0x70), c(0x60)),
        speed: (c(0x40), c(0x30)),
        col: (v4(0x20), v4(0x30)),
    }
}

fn spawners(d: &[u8], r: usize) -> (Vec<Spawner>, usize) {
    let a = r + u64a(d, r) as usize;
    let b = r + u64a(d, r + 8) as usize;
    let mut out = Vec::new();
    let mut skipped = 0;
    if b <= a || b - a > 16 * 64 {
        return (out, 0);
    }
    for e in (a..b).step_by(16) {
        let ty = (u32a(d, e + 8), u32a(d, e + 12));
        let x = a + u64a(d, e) as usize;
        if (ty == (0, 1) || ty == (2, 1)) && x >= 0xe0 && x + 0x70 <= d.len() {
            out.push(volume(d, x, ty.0 == 2));
            continue;
        }
        // (3,1) : surface du maillage de l'objet porteur (sommets NaN dans le fichier, remplis par
        // le jeu : pointeur et taille en X−0xe0, triangles en X−0xd0), taille (X−0xc0, X−0xb0) ;
        // (4,0) : os du squelette de l'objet porteur, taille (X−0x80, X−0x70). L'objet n'étant
        // pas connu ici : coquille d'une sphère de 1,5 m.
        if (ty == (3, 1) || ty == (4, 0)) && x >= 0xe0 && x + 0x20 <= d.len() {
            let c = |o: usize| fin(start(d, x - o, 0.0), 0.0, 100.0);
            let size = if ty == (3, 1) { (c(0xc0), c(0xb0)) } else { (c(0x80), c(0x70)) };
            out.push(Spawner {
                shape: [1.0, 1.5, 1.5, 0.0],
                smin: [0.0; 3],
                smax: [0.0; 3],
                local: Mat4::IDENTITY,
                cone: (0.0, std::f32::consts::PI),
                size,
                speed: (0.0, 0.0),
                col: ([1.0; 4], [1.0; 4]),
            });
            continue;
        }
        // (1,1) : point (ou petit volume) : comme (1,2), une courbe de moins en tête (rayon en
        // X−0xd0), sans couleurs
        let point = ty == (1, 1);
        if ty != (1, 2) && !point {
            skipped += 1;
            continue;
        }
        if x < 0xe0 || x + 0xf0 > d.len() {
            skipped += 1;
            continue;
        }
        let s = |k: usize| start(d, x - 0xe0 + 16 * k, 0.0);
        let pair = |g: usize| (start(d, x + 0x10 + 48 * g, 0.0), start(d, x + 0x20 + 48 * g, 0.0));
        let v4 = |o: usize| -> [f32; 4] { std::array::from_fn(|k| f32a(d, x + o + 4 * k)).map(|v: f32| if v.is_finite() { v.clamp(0.0, 64.0) } else { 1.0 }) };
        if point {
            let r = start(d, x - 0xd0, 0.0).max(0.0).min(100.0);
            out.push(Spawner {
                shape: [1.0, r, 0.0, 0.0],
                smin: [0.0; 3],
                smax: [0.0; 3],
                local: Mat4::IDENTITY,
                cone: pair(0),
                size: pair(1),
                speed: pair(2),
                col: ([1.0; 4], [1.0; 4]),
            });
            continue;
        }
        let local = Mat4::from_rotation_translation(hpr([s(8), s(9), s(10)]), Vec3::new(s(11), s(12), s(13)));
        let (radius, flat) = (s(0).max(0.0), s(3).abs() < 1e-6 && (s(2) > 0.0 || s(4) > 0.0));
        out.push(Spawner {
            shape: if flat { [2.0, radius, 0.0, 0.0] } else { [1.0, radius, 0.0, 0.0] },
            smin: [0.0; 3],
            smax: [0.0; 3],
            local,
            cone: pair(0),
            size: pair(1),
            speed: pair(2),
            col: (v4(0xd0), v4(0xe0)),
        });
    }
    (out, skipped)
}

/// Forces d'un système (modules de mise à jour), dans son repère (celui de l'émetteur `PATD`,
/// Y en haut).
#[derive(Default, Clone, Copy, Debug)]
struct Forces {
    /// accélération constante (206, et moyenne de 205)
    acc: Vec3,
    /// part au hasard de l'accélération (205, ± par axe)
    acc_r: Vec3,
    /// vitesse maximale (207, m/s ; 0 : aucune)
    cap: f32,
    /// attracteur (202) : centre, rayon, force (m/s², négative : répulsion), atténuation au
    /// centre et au bord
    attr: Option<(Vec3, f32, f32, f32, f32)>,
    /// tourbillon (203) : centre, axe, rayon, vitesse tangentielle, aspiration vers l'axe (m/s),
    /// atténuation au centre et au bord
    vort: Option<(Vec3, Vec3, f32, f32, f32, f32, f32)>,
    /// rotation autour de l'origine du système (209, rad/s) : base, part au hasard par axe
    ang: Vec3,
    ang_r: Vec3,
    /// turbulence (211) : axe épargné (nul : aucun), amplitude (base, hasard, m/s), fréquence
    /// (base, hasard, Hz), part épargnée le long de l'axe (0 à 1)
    turb: Option<(Vec3, f32, f32, f32, f32, f32)>,
    /// collision : plan (normale, décalage, rebond) — quadrilatères de 208 — ou sphère (centre,
    /// rayon, rebond)
    plane: Option<(Vec3, f32, f32)>,
    sphere: Option<(Vec3, f32, f32)>,
    /// accélération dans le repère du monde (205, 206 en mode monde : gravité…)
    wacc: Vec3,
    /// couplage au vent des particules de la carte (210, /s)
    wind: f32,
    /// agitation par axe (204) : amplitude, sa part au hasard, fréquence, sa part au hasard
    wob: Option<[Vec3; 4]>,
}

fn fin(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { 0.0 }
}

/// Premier échantillon d'une courbe de vecteurs (16 octets par échantillon), signé.
fn vec3_at(d: &[u8], o: usize) -> Vec3 {
    curve(d, o).map_or(Vec3::ZERO, |(t, _, _)| {
        let v = Vec3::new(f32a(d, t), f32a(d, t + 4), f32a(d, t + 8));
        if v.is_finite() { v.clamp(Vec3::splat(-1e4), Vec3::splat(1e4)) } else { Vec3::ZERO }
    })
}

/// Courbe d'atténuation sur la distance (0 : centre, 1 : bord) : ses deux bouts ; une courbe
/// hors de [0, 1] n'en est pas une (1 partout).
fn falloff(d: &[u8], o: usize) -> (f32, f32) {
    match (sample(d, o, 0.0), sample(d, o, 1.0)) {
        (Some(a), Some(b)) if (-0.01..=1.01).contains(&a) && (-0.01..=1.01).contains(&b) => (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0)),
        _ => (1.0, 1.0),
    }
}

/// Lit un module de mise à jour (type `ty`, adresse `at`).
fn force(d: &[u8], ty: u32, at: usize, f: &mut Forces) {
    let s = |o: usize| fin(start(d, at + o, 0.0), -1e4, 1e4);
    let v = |o: usize| fin(f32a(d, at + o), -1e4, 1e4);
    // courbe sur la vie de la particule (mode bit 1) : sa moyenne ; sinon sa première valeur
    let mean = |o: usize| -> f32 {
        let v = [0.0, 0.25, 0.5, 0.75, 1.0].map(|x| sample(d, at + o, x).unwrap_or(0.0));
        fin(v.iter().sum::<f32>() / 5.0, -1e4, 1e4)
    };
    match ty {
        // accélération (x, y, z), mode (u32 +0x60 ; 205 : +0xc0) : bit 0 repère du monde
        // (gravité (0, −9,8, 0), toujours en mode 1), sinon celui du système ; bit 1 courbes sur
        // la vie de la particule (les seules animées)
        206 | 205 => {
            let mode = u32a(d, at + if ty == 206 { 0x60 } else { 0xc0 });
            let c = |o: usize| if mode & 2 != 0 { mean(o) } else { s(o) };
            let a = Vec3::new(c(0), c(0x20), c(0x40));
            if mode & 1 != 0 {
                f.wacc += a;
            } else {
                f.acc += a;
            }
            if ty == 205 {
                f.acc_r += Vec3::new(c(0x60), c(0x80), c(0xa0)).abs();
            }
        }
        // vitesse maximale (courbe sur la vie : premier échantillon)
        207 => {
            let c = s(0);
            if c > 0.0 {
                f.cap = if f.cap > 0.0 { f.cap.min(c) } else { c };
            }
        }
        // vitesse de rotation autour de l'origine (x, y, z, rad/s) et sa part au hasard
        209 => {
            f.ang += Vec3::new(s(0), s(0x20), s(0x40));
            f.ang_r += Vec3::new(s(0x60), s(0x80), s(0xa0)).abs();
        }
        // attracteur : centre (vecteur), rayon, force, atténuation sur la distance (+0x40)
        202 if f.attr.is_none() => {
            let (f0, f1) = falloff(d, at + 0x40);
            let r = s(0x10).max(0.0);
            if r > 0.0 {
                f.attr = Some((vec3_at(d, at), r, s(0x20), f0, f1));
            }
        }
        // tourbillon : centre (vecteur), cap et élévation de l'axe (π/2 : vertical), rayon,
        // vitesse tangentielle, aspiration, atténuation sur la distance à l'axe (+0x80)
        203 if f.vort.is_none() => {
            let (yaw, el) = (s(0x10), s(0x20));
            let axis = Vec3::new(el.cos() * yaw.sin(), el.sin(), el.cos() * yaw.cos()).normalize_or(Vec3::Y);
            let (f0, f1) = falloff(d, at + 0x80);
            let r = s(0x30).max(0.0);
            if r > 0.0 {
                f.vort = Some((vec3_at(d, at), axis, r, s(0x40), s(0x60), f0, f1));
            }
        }
        // turbulence : axe épargné, (amplitude, hasard), (fréquence, hasard), (multiplicateur
        // d'amplitude, hasard : 1 ou 0,75 + 0,25), part épargnée le long de l'axe (0, 0,5, 1 ;
        // non nulle seulement avec un axe)
        211 if f.turb.is_none() => {
            let axis = Vec3::new(v(0), v(4), v(8));
            let axis = if axis.length() > 1e-3 { axis.normalize() } else { Vec3::ZERO };
            let (k, kr) = (v(0x30).max(0.0), v(0x34).max(0.0));
            let (a, ar, fr, frr) = (v(0x10).abs(), v(0x14).abs(), v(0x20).abs(), v(0x24).abs());
            let (a, ar) = (a * k, ar * k + a * kr);
            if a + ar > 0.0 {
                f.turb = Some((axis, a.min(100.0), ar.min(100.0), fr.min(20.0), frr.min(20.0), v(0x40).clamp(0.0, 1.0)));
            }
        }
        // agitation par axe (comme 211, mais par axe) : 12 courbes, amplitude xyz (m/s), sa part
        // au hasard, fréquence xyz (Hz), sa part au hasard (murs de feu : 3 m/s en y à 5 ± 1,5 Hz)
        204 if f.wob.is_none() => {
            let g = |k: usize| Vec3::new(s(0x60 * k), s(0x60 * k + 0x20), s(0x60 * k + 0x40)).abs();
            let w = [g(0).min(Vec3::splat(200.0)), g(1).min(Vec3::splat(200.0)), g(2).min(Vec3::splat(30.0)), g(3).min(Vec3::splat(30.0))];
            if w[0].length() + w[1].length() > 0.0 {
                f.wob = Some(w);
            }
        }
        // collision avec des primitives : rebond (+0), puis quadrilatères (4 sommets w = 1, normale
        // w = 0) ou une sphère (centre, rayon) en +0x20 ; seul le premier compte ici
        208 if f.plane.is_none() && f.sphere.is_none() => {
            let bounce = v(0).clamp(0.0, 1.0);
            let p = |o: usize| Vec4::new(v(o), v(o + 4), v(o + 8), v(o + 12));
            let (a, b) = (p(0x20), p(0x30));
            if a.w == 1.0 && b.w == 1.0 {
                let n = p(0x60).truncate().normalize_or(Vec3::Y);
                f.plane = Some((n, n.dot(a.truncate()), bounce));
            } else if a.w > 0.0 && a.w < 1000.0 {
                f.sphere = Some((a.truncate(), a.w, bounce));
            }
        }
        // couplage au vent des particules du ciel (`<Wind X Y Z Scale>`, « Particle Wind ») : un
        // réel (0,03 à 0,2 /s), dans les fumées, braises et débris d'explosions
        210 => f.wind = v(0).clamp(0.0, 10.0),
        // 200 : traînées (lues à part) ; 201 : rotation (lue à part)
        _ => {}
    }
}

/// Couleur linéaire → sRGB (0..1).
fn to_srgb(l: f32) -> f32 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
}

/// Échantillon d'une courbe de vecteurs (16 octets par échantillon) en `x` (0..1).
fn sample_vec4(d: &[u8], o: usize, x: f32) -> Option<Vec4> {
    let (t, n, packed) = curve(d, o)?;
    if packed || t + 16 * n > d.len() {
        return None;
    }
    let p = x.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (p.floor() as usize).min(n - 1);
    let j = (i + 1).min(n - 1);
    let at = |k: usize| Vec4::new(f32a(d, t + 16 * k), f32a(d, t + 16 * k + 4), f32a(d, t + 16 * k + 8), f32a(d, t + 16 * k + 12));
    let v = at(i).lerp(at(j), p - i as f32);
    v.is_finite().then_some(v)
}

/// Système de particules en `r`, joué par un émetteur de repère `m` (dans l'effet) : ajoute un
/// émetteur par générateur et par module de rendu, et les lumières des particules ; rend le
/// nombre de pièces non dessinées. `depth` : profondeur des sous-émetteurs (105).
#[allow(clippy::too_many_arguments)]
fn system(d: &[u8], r: usize, m: Mat4, tint: [f32; 3], range: f32, burst: Option<(f32, f32)>, depth: u32, out: &mut Fxd) -> usize {
    let life = start(d, r + 0x40, 1.0).max(0.01);
    // débit (/s) ; nul : une salve de n particules à la naissance (réel en +0x84), rejouée ici
    // en continu
    let mut rate = start(d, r + 0x20, 0.0).max(0.0);
    let once = fin(f32a(d, r + 0x84), 0.0, 4000.0);
    // (vrai débit : l'émetteur ne s'arrête pas de lui-même)
    let steady = rate > 0.0 && burst.is_none();
    if rate <= 0.0 && once >= 1.0 {
        rate = once / life;
    }
    let life_r = start(d, r + 0x50, 0.0).max(0.0);
    let maxp = u32a(d, r + 0x80).clamp(1, 4000) as f32;
    // durée d'émission (s) : celle d'une salve quand un déclencheur relance le système
    let fx3 = burst.map_or([0.0; 4], |(a, b)| [a, b, start(d, r + 0x30, 1.0).clamp(0.05, 10.0), 1.0]);
    let (mut sp, mut skipped) = spawners(d, r);
    // système sans générateur (sous-émetteurs, effets portés) : point à l'origine de l'émetteur,
    // taille 1 (× les courbes du rendu)
    if sp.is_empty() && skipped == 0 {
        sp.push(Spawner {
            shape: [1.0, 0.0, 0.0, 0.0],
            smin: [0.0; 3],
            smax: [0.0; 3],
            local: Mat4::IDENTITY,
            cone: (0.0, 0.0),
            size: (1.0, 0.0),
            speed: (0.0, 0.0),
            col: ([1.0; 4], [1.0; 4]),
        });
    }
    // modules
    let t0 = r + u64a(d, r + 8) as usize;
    let t1 = r + u64a(d, r + 0x18) as usize;
    let mut forces = Forces::default();
    let mut drag = 0.0;
    let mut drag2 = 0.0;
    let mut spin = [0.0f32; 4];
    let mut rot = [[0.0f32; 3]; 4];
    let (mut sprites, mut beams, mut ribbons, mut meshes, mut lights, mut children) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    if t1 > t0 && t1 - t0 <= 16 * 64 {
        for e in (t0..t1).step_by(16) {
            let at = r + u64a(d, e) as usize;
            if at >= d.len() {
                continue;
            }
            match u32a(d, e + 8) {
                // traînée linéaire (/s) et quadratique (/m : 0,02 pour les traînées de véhicules)
                200 => {
                    drag = start(d, at, 0.0).clamp(0.0, 10.0);
                    drag2 = start(d, at + 0x20, 0.0).clamp(0.0, 100.0);
                }
                // rotation : quatre courbes de vecteurs (angle min, max, vitesse min, max ; xyz) ;
                // les sprites tournent autour de z, les maillages des trois axes
                201 => {
                    let c = |o: usize| vec3_at(d, at + o).to_array().map(|v| if v.is_finite() { v.clamp(-50.0, 50.0) } else { 0.0 });
                    rot = [c(0), c(0x10), c(0x20), c(0x30)];
                    spin = [rot[0][2], rot[1][2], rot[2][2], rot[3][2]];
                }
                104 => sprites.push(at),
                101 => beams.push(at),
                100 => ribbons.push(at),
                102 => meshes.push(at),
                103 => lights.push(at),
                105 => children.push((u64a(d, at + 0x18), fin(start(d, at, 1.0), 0.01, 100.0))),
                ty @ 202..=211 => force(d, ty, at, &mut forces),
                _ => {}
            }
        }
    }
    // sous-émetteurs : chaque particule porte un autre système du fichier ; joué ici depuis le
    // même émetteur (ses particules ne partent pas du chemin de leur parente)
    // (courbe +0 : échelle du système porté, 1 ou 1,15)
    for (id, k) in children {
        match resource(d, id).filter(|&c| c != r && depth < 2) {
            Some(c) => skipped += system(d, c, m * Mat4::from_scale(Vec3::splat(k)), tint, range, burst, depth + 1, out),
            None => skipped += 1,
        }
    }
    // débit nul et moins d'une particule en +0x84 (traînées de véhicules : 0,5) : émission à la
    // distance parcourue ; l'émetteur, immobile ici, n'émet rien
    if rate <= 0.0 && once > 0.0 && once < 1.0 {
        return skipped;
    }
    if sp.is_empty() || rate <= 0.0 {
        return skipped + (sprites.len() + beams.len() + ribbons.len() + meshes.len() + lights.len()).min(1);
    }
    let alive = (rate * (life + life_r * 0.5)).round().clamp(1.0, maxp);
    let per = (alive / sp.len() as f32).ceil().max(1.0);
    // repère du générateur : Z (axe de lancement du shader) → +Y du jeu
    let q = Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let t = Vec4::new(tint[0], tint[1], tint[2], 1.0);
    let f = forces;
    // ce qui ne dépend que du générateur : repère, forme, vitesse, forces, rotation, couleur
    let base = |s: &Spawner| -> EmitterU {
        let mut u = EmitterU::default();
        let e = m * s.local * q;
        let m3 = Mat3::from_mat4(e);
        let sc = Vec3::new(m3.row(0).length(), m3.row(1).length(), m3.row(2).length());
        u.rot0 = [m3.x_axis.x, m3.y_axis.x, m3.z_axis.x, sc.x];
        u.rot1 = [m3.x_axis.y, m3.y_axis.y, m3.z_axis.y, sc.y];
        u.rot2 = [m3.x_axis.z, m3.y_axis.z, m3.z_axis.z, sc.z];
        let p = e.w_axis.truncate();
        u.pos = [p.x, p.y, p.z, Mat3::from_mat4(m).row(0).length().max(1e-4)];
        u.life = [life, life + life_r, 1.0, per];
        u.shape = s.shape;
        u.smin = [s.smin[0], s.smin[1], s.smin[2], 0.0];
        u.smax = [s.smax[0], s.smax[1], s.smax[2], 0.0];
        u.vel = [0.0, 0.0, 0.0, s.speed.0.max(0.0)];
        u.vel2 = [(s.speed.0 + s.speed.1).max(0.0), 0.0, drag, 1.0];
        u.fx2 = [s.cone.0, s.cone.1, 0.0, 1.0];
        u.fx3 = fx3;
        u.once[1] = if steady { 2.0 } else { 0.0 };
        // accélération dans le repère de l'effet, ramenée dans celui du générateur
        let inv3 = m3.inverse();
        let a = inv3 * f.acc;
        u.acc = [a.x, a.y, a.z, 0.0];
        let ar = (inv3 * f.acc_r).abs();
        u.f_acc_r = [ar.x, ar.y, ar.z, f.cap];
        // positions et directions du repère du système → repère du générateur
        let g = (s.local * q).inverse();
        if let Some((c, rad, k, f0, f1)) = f.attr {
            let c = g.transform_point3(c);
            u.f_attr = [c.x, c.y, c.z, k];
            u.f_attr2 = [rad, f0, f1, 1.0];
        }
        if let Some((c, ax, rad, sw, pull, f0, f1)) = f.vort {
            let (c, ax) = (g.transform_point3(c), g.transform_vector3(ax).normalize_or(Vec3::Z));
            u.f_vort = [c.x, c.y, c.z, rad];
            u.f_vort2 = [ax.x, ax.y, ax.z, 1.0];
            u.f_vort3 = [sw, pull, f0, f1];
        }
        if f.ang.length() + f.ang_r.length() > 1e-5 {
            let (w, wr, c) = (g.transform_vector3(f.ang), g.transform_vector3(f.ang_r).abs(), g.transform_point3(Vec3::ZERO));
            u.f_ang = [w.x, w.y, w.z, 1.0];
            u.f_ang_r = [wr.x, wr.y, wr.z, 0.0];
            u.f_ang_c = [c.x, c.y, c.z, 0.0];
        }
        if let Some((ax, a, ar, fr, frr, keep)) = f.turb {
            let ax = g.transform_vector3(ax).normalize_or_zero();
            u.f_turb = [ax.x, ax.y, ax.z, 1.0];
            u.f_turb2 = [a, ar, fr, frr];
            u.f_misc[3] = keep;
        }
        // agitation par axe : axes du système ramenés à ceux du générateur (amplitudes en
        // valeur absolue)
        if let Some([a, ar, fr, frr]) = f.wob {
            let v = |x: Vec3| g.transform_vector3(x).abs().to_array();
            let (a, ar, fr, frr) = (v(a), v(ar), v(fr), v(frr));
            u.f_wob = [a[0], a[1], a[2], 1.0];
            u.f_wob2 = [ar[0], ar[1], ar[2], 0.0];
            u.f_wob3 = [fr[0], fr[1], fr[2], 0.0];
            u.f_wob4 = [frr[0], frr[1], frr[2], 0.0];
        }
        // repère du monde : accélération et vent (le vent de la carte est mis par le chargeur)
        u.f_wacc = [f.wacc.x, f.wacc.y, f.wacc.z, 0.0];
        u.f_wind = [0.0, 0.0, 0.0, f.wind];
        u.f_misc[2] = drag2;
        if let Some((n, off, b)) = f.plane {
            let (n2, p0) = (g.transform_vector3(n).normalize_or(Vec3::Z), g.transform_point3(n * off));
            u.f_col = [n2.x, n2.y, n2.z, n2.dot(p0)];
            u.f_col2 = [1.0, b, 0.0, 0.0];
        } else if let Some((c, rad, b)) = f.sphere {
            let c = g.transform_point3(c);
            u.f_col = [c.x, c.y, c.z, rad];
            u.f_col2 = [2.0, b, 0.0, 0.0];
        }
        u.spin = spin;
        u.col_min = (Vec4::from(s.col.0) * t).to_array();
        u.col_max = (Vec4::from(s.col.1) * t).to_array();
        u.size = [2.0 * s.size.0.max(0.0), 2.0 * (s.size.0 + s.size.1).max(0.0), 1.0, 1.0];
        u.size2 = [1.0, 0.0, 1.0, 1.0];
        u.grow = [1.0, 0.0, 1.0, range];
        u.beam = [0.0, 1.0, 0.0, 0.0];
        u.facing = [0.0, 0.0, 1.0, 1.0];
        u
    };
    let emitter = |color_tex: String, bump_tex: Option<String>, mask_tex: Option<String>, verts: u32, u: EmitterU| Emitter {
        color_tex,
        bump_tex,
        mask_tex,
        verts,
        count: per as u32,
        visible: range,
        mesh: None,
        mesh_verts: Vec::new(),
        u,
    };
    for at in sprites {
        // nom de texture vide (éclair de bouche de 0,05 s) : quad blanc, teinté par les courbes
        let empty = matches!(u64a(d, at + 0x90) as usize, rel if rel > 0 && rel < 0x10000 && d.get(at + rel) == Some(&0));
        let Some(color_tex) = tex_name(d, at, 0x90).or_else(|| empty.then(|| "white.dds".to_string())) else {
            skipped += 1;
            continue;
        };
        // couche de distorsion de chaleur : carte de normales seule, qui décale l'image derrière
        let distort = is_normal_map(&color_tex);
        let bump_tex = tex_name(d, at, 0xa0).filter(|_| !distort);
        let lit = bump_tex.as_deref().is_some_and(is_normal_map);
        let cbt = bump_tex.is_some() && !lit;
        let gain = start(d, at + 0x20, 1.0);
        let bright = if gain > 1e-6 { 8.0 + gain.log2() } else { 8.0 };
        let face = u32a(d, at + 0xb8);
        let streak = face == 5;
        let (nf, cols) = (u32a(d, at + 0xc0), u32a(d, at + 0xc4));
        let (nf, cols) = if (1..=1024).contains(&nf) && (1..=64).contains(&cols) { (nf as f32, cols as f32) } else { (1.0, 1.0) };
        let f0 = sample(d, at + 0x70, 0.0).unwrap_or(0.0);
        let f1 = sample(d, at + 0x70, 1.0).unwrap_or(f0);
        // drapeaux (u32 +0xbc) : bit 1 images animées (sans courbe d'image : à la cadence
        // +0xcc, images/s ; sans le bit : une image au hasard par particule), bit 4 éclairé
        // (carte de normales ; aussi bit 6 de +0xdc)
        let flags = u32a(d, at + 0xbc);
        let fps = fin(f32a(d, at + 0xcc), 0.0, 240.0);
        // fondu contre le décor (m) : 1 pour les fumées, 0,001 pour les écrans et LED posés sur
        // les murs (le `Softness` des particules .xml)
        let soft = fin(f32a(d, at + 0xd8), 0.0, 100.0);
        // courbes : rapport largeur / hauteur (+0x30 ; écrans 1,5 à 2,1), avancée vers la
        // caméra (+0x40), décalage dans le plan du sprite (+0x50 x, +0x60 y), en demi-tailles
        let s3 = |o: usize, def: f32| [0.0, 0.5, 1.0].map(|x| fin(sample(d, at + o, x).unwrap_or(def), -1000.0, 1000.0));
        let (asp, push, ox, oy) = (s3(0x30, 1.0), s3(0x40, 0.0)[0], s3(0x50, 0.0), s3(0x60, 0.0));
        let offs = ox.iter().chain(oy.iter()).any(|v| v.abs() > 1e-4) || push.abs() > 1e-4;
        let fade = |x: f32| -> [f32; 4] {
            let mut c = sample4(d, at, x).unwrap_or([1.0; 4]);
            if let Some(a) = sample(d, at + 0x110, x) {
                c[3] *= a;
            }
            c
        };
        let sz = |x: f32| sample(d, at + 0x10, x).unwrap_or(1.0).max(0.0);
        for s in &sp {
            let mut u = base(s);
            u.life[2] = nf;
            u.fx2[2] = if cols > 1.0 { cols } else { 0.0 };
            (u.size[2], u.size[3], u.size2[0]) = (sz(0.0), sz(0.5), sz(1.0));
            (u.c0s, u.c0m, u.c0e, u.c0d) = (fade(0.0), fade(0.25), fade(0.5), [0.0, 0.5, 1.0, 0.0]);
            (u.c1s, u.c1m, u.c1e, u.c1d) = (fade(0.5), fade(0.75), fade(1.0), [0.5, 1.0, 1.0, 0.0]);
            u.frame = if (f1 - f0).abs() > 0.5 {
                [2.0, 0.0, f0, f1]
            } else if nf > 1.0 && flags & 2 != 0 && fps > 0.0 {
                [3.0, f0.max(0.0), 0.0, 0.0]
            } else if nf > 1.0 && flags & 2 == 0 && f0 < 0.5 {
                [1.0, 0.0, 0.0, 0.0]
            } else {
                [0.0, f0.max(0.0), 0.0, 0.0]
            };
            u.f_misc[0] = if soft > 0.002 { soft } else { 0.0 };
            u.f_misc[1] = fps;
            // l'orientation 4 étire déjà le sprite le long de l'axe (`kind.y`)
            u.sp_asp = if face == 4 { [1.0, 1.0, 1.0, 0.0] } else { [asp[0].max(0.01), asp[1].max(0.01), asp[2].max(0.01), 1.0] };
            if offs {
                u.sp_ox = [ox[0], ox[1], ox[2], 1.0];
                u.sp_oy = [oy[0], oy[1], oy[2], push];
            }
            u.light = [bright, if lit { 1.0 } else { 0.0 }, 1.0, if cbt { 1.0 } else { 0.0 }];
            u.kind = [if streak { 1.0 } else { 0.0 }, start(d, at + 0x30, 1.0).clamp(0.0, 100.0), 8.0, 1.0];
            if distort {
                // décalage de l'image (fraction de l'écran à pleine opacité)
                u.fx4[0] = 0.02 * gain.clamp(0.1, 4.0);
                u.kind[0] = 0.0;
            }
            // orientation : tournée selon le générateur (normale +Z du jeu), à plat, ou face caméra
            u.facing = match face {
                3 => [0.0, -1.0, 0.0, 0.0],
                1 => [0.0, 0.0, 1.0, 0.0],
                // axe de lancement (Z de l'émetteur), étirement en `kind.y`
                4 => [0.0, 0.0, 1.0, 2.0],
                _ => [0.0, 0.0, 1.0, 1.0],
            };
            out.particles.push(emitter(color_tex.clone(), bump_tex.clone(), None, 6, u));
        }
    }
    for at in beams {
        let Some(color_tex) = tex_name(d, at, 0x70) else {
            skipped += 1;
            continue;
        };
        let mask_tex = tex_name(d, at, 0x90);
        // variante du shader `TrailParticleEmitter` ; éclairé : carte de normales
        let variant = u32a(d, at + 0xa4) & 15;
        let normal_tex = tex_name(d, at, 0x80).filter(|_| variant & 8 != 0);
        // couleur (RVBA) et opacité sur la vie : tables de n entrées
        let n = u32a(d, at + 0x10) as usize;
        let (tc, ta) = (at + u64a(d, at) as usize, at + u64a(d, at + 8) as usize);
        let table = (1..=1024).contains(&n) && tc + 16 * n <= d.len() && ta + 4 * n <= d.len();
        let col = |x: f32| -> [f32; 4] {
            if !table {
                return [1.0; 4];
            }
            let p = x.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (p.floor() as usize).min(n - 1);
            let j = (i + 1).min(n - 1);
            let f = p - i as f32;
            let at = |k: usize| -> [f32; 4] {
                let o = f32a(d, ta + 4 * k);
                let o = if o.is_finite() { o.clamp(0.0, 1.0) } else { 1.0 };
                std::array::from_fn(|c| {
                    let v = f32a(d, tc + 16 * k + 4 * c);
                    if v.is_finite() { v.clamp(0.0, 64.0) * o } else { 0.0 }
                })
            };
            let (a, b) = (at(i), at(j));
            std::array::from_fn(|c| a[c] + (b[c] - a[c]) * f)
        };
        let segs = u32a(d, at + 0x18).clamp(1, 64) as f32;
        let gain = start(d, at + 0x50, 1.0);
        let bright = if gain > 1e-6 { 8.0 + gain.log2() } else { 8.0 };
        let wd = |x: f32| sample(d, at + 0x40, x).unwrap_or(1.0).max(0.0);
        let tiling = f32a(d, at + 0xb8);
        let tiling = if tiling.is_finite() && tiling > 0.0 { tiling.min(64.0) } else { 1.0 };
        // durée de la traîne (s) ; 0 : tout le chemin depuis la naissance
        let trail = f32a(d, at + 0xbc);
        let length = if trail.is_finite() && trail > 0.0 { (trail / (life + life_r * 0.5)).min(1.0) } else { 1.0 };
        // `g_options` : effacement vu dans l'axe (1 ou 0), fondu contre le décor (demi-largeurs ;
        // 1, ou 0,001 sans le bit 0), fondu près de la caméra (opaque à +0xb0, transparent à +0xb4)
        let flat = fin(f32a(d, at + 0xa8), 0.0, 1.0);
        let soft = if variant & 1 != 0 { fin(f32a(d, at + 0xac), 0.0, 100.0) } else { 0.0 };
        let (near1, near0) = (fin(f32a(d, at + 0xb0), 0.0, 1e4), fin(f32a(d, at + 0xb4), 0.0, 1e4));
        let near = variant & 2 != 0 && near1 > near0;
        let scattering = fin(f32a(d, at + 0xa0), 0.0, 4.0);
        // grille d'images, jouées à la cadence +0xcc depuis la naissance (sans cadence : une
        // image au hasard par particule, comme les sprites)
        let (nf, cols) = (u32a(d, at + 0xc0), u32a(d, at + 0xc4));
        let (nf, cols) = if (1..=1024).contains(&nf) && (1..=64).contains(&cols) { (nf as f32, cols as f32) } else { (1.0, 1.0) };
        let fps = fin(f32a(d, at + 0xcc), 0.0, 240.0);
        for s in &sp {
            let mut u = base(s);
            (u.size[2], u.size[3], u.size2[0]) = (wd(0.0), wd(0.5), wd(1.0));
            (u.c0s, u.c0m, u.c0e, u.c0d) = (col(0.0), col(0.25), col(0.5), [0.0, 0.5, 1.0, 0.0]);
            (u.c1s, u.c1m, u.c1e, u.c1d) = (col(0.5), col(0.75), col(1.0), [0.5, 1.0, 1.0, 0.0]);
            u.light = [bright, if normal_tex.is_some() { 1.0 } else { 0.0 }, scattering, 0.0];
            u.kind = [2.0, 0.0, segs, length];
            u.beam = [0.0, tiling, flat, 0.0];
            u.f_misc[0] = soft;
            u.trail = [variant as f32, if near { near0 } else { 0.0 }, if near { near1 } else { 0.0 }, scattering];
            u.life[2] = nf;
            u.fx2[2] = if cols > 1.0 { cols } else { 0.0 };
            if nf > 1.0 {
                u.frame = if fps > 0.0 { [3.0, 0.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0, 0.0] };
                u.f_misc[1] = fps;
            }
            out.particles.push(emitter(color_tex.clone(), normal_tex.clone(), mask_tex.clone(), 6 * segs as u32, u));
        }
    }
    // module 100 : ruban à table de couleurs compactée (u32 0xAARRGGBB, pointeur +0, nombre +8)
    // et d'opacité (octets, pointeur relatif au module en +0x50), largeur (+0x10), texture
    // (+0x30), 1 en +0x40 pour un ruban de distorsion (carte de normales), mode (+0x44 : 2 ou 3),
    // gain (+0x48). Dessiné comme les faisceaux, le long du chemin de chaque particule.
    for at in ribbons {
        let Some(color_tex) = tex_name(d, at, 0x30) else {
            skipped += 1;
            continue;
        };
        let distort = u32a(d, at + 0x40) == 1 || is_normal_map(&color_tex);
        let n = u32a(d, at + 8) as usize;
        let (tc, ta) = (at + u64a(d, at) as usize, at + u64a(d, at + 0x50) as usize);
        let table = (1..=1024).contains(&n) && tc + 4 * n <= d.len();
        let ops = (1..=1024).contains(&n) && u64a(d, at + 0x50) > 0 && ta + n <= d.len();
        let col = |x: f32| -> [f32; 4] {
            if !table {
                return [1.0, 1.0, 1.0, 0.0];
            }
            let p = x.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (p.floor() as usize).min(n - 1);
            let j = (i + 1).min(n - 1);
            let f = p - i as f32;
            let at = |k: usize| -> [f32; 4] {
                let c = u32a(d, tc + 4 * k);
                let o = if ops { d[ta + k] as f32 / 255.0 } else { 1.0 };
                [((c >> 16) & 255) as f32 / 255.0 * o, ((c >> 8) & 255) as f32 / 255.0 * o, (c & 255) as f32 / 255.0 * o, (c >> 24) as f32 / 255.0 * o]
            };
            let (a, b) = (at(i), at(j));
            std::array::from_fn(|c| a[c] + (b[c] - a[c]) * f)
        };
        let gain = fin(f32a(d, at + 0x48), 0.0, 16.0);
        let bright = if gain > 1e-6 { 8.0 + gain.log2() } else { 8.0 };
        let wd = |x: f32| sample(d, at + 0x10, x).unwrap_or(1.0).max(0.0);
        // mode (+0x44) 2 : texture étirée sur le ruban (+0x20 vaut 1) ; 3 : répétée tous les
        // +0x20 m (2 000 m pour les lance-grenades : à peine une fois)
        let rep_len = fin(start(d, at + 0x20, 1.0), 0.0, 1e5);
        for s in &sp {
            let mut u = base(s);
            (u.size[2], u.size[3], u.size2[0]) = (wd(0.0), wd(0.5), wd(1.0));
            (u.c0s, u.c0m, u.c0e, u.c0d) = (col(0.0), col(0.25), col(0.5), [0.0, 0.5, 1.0, 0.0]);
            (u.c1s, u.c1m, u.c1e, u.c1d) = (col(0.5), col(0.75), col(1.0), [0.5, 1.0, 1.0, 0.0]);
            u.light = [bright, 0.0, 1.0, 0.0];
            u.kind = [2.0, 0.0, 16.0, 1.0];
            // réglages du shader `TrailParticleEmitter` non lus : `Scattering` 1 (couleur telle quelle)
            u.trail = [0.0, 0.0, 0.0, 1.0];
            let path = (s.speed.0 + 0.5 * s.speed.1).max(0.0) * (life + 0.5 * life_r);
            let tiling = if u32a(d, at + 0x44) == 3 && rep_len > 1e-3 && path > 0.0 { (path / rep_len).clamp(0.05, 64.0) } else { 1.0 };
            u.beam = [0.0, tiling, 0.0, 0.0];
            if distort {
                u.fx4[0] = 0.02;
            }
            out.particles.push(emitter(color_tex.clone(), None, None, 6 * 16, u));
        }
    }
    // module 102 : particules-maillages : échelle sur la vie (+0), `.dme` (+0x10, relatif au
    // module) ; sommets et texture lus par le chargeur
    for at in meshes {
        let rel = u64a(d, at + 0x10) as usize;
        let Some(name) = (rel > 0 && rel < 0x10000).then(|| cstr(d, at + rel)).flatten().filter(|n| n.to_ascii_lowercase().ends_with(".dme")) else {
            skipped += 1;
            continue;
        };
        let sz = |x: f32| sample(d, at, x).unwrap_or(1.0).max(0.0);
        for s in &sp {
            let mut u = base(s);
            (u.size[2], u.size[3], u.size2[0]) = (sz(0.0), sz(0.5), sz(1.0));
            u.kind = [3.0, 0.0, 1.0, 1.0];
            u.fx4[1] = 1.0;
            // rotation (201) sur les trois axes : angle de départ entre min et max, vitesse
            // entre min et max ; sans module 201, axe au hasard (le shader)
            if rot.iter().flatten().any(|v| v.abs() > 1e-5) {
                u.f_rot = [rot[0][0], rot[0][1], rot[0][2], 1.0];
                u.f_rot2 = [rot[1][0], rot[1][1], rot[1][2], 0.0];
                u.f_rot3 = [rot[2][0], rot[2][1], rot[2][2], 0.0];
                u.f_rot4 = [rot[3][0], rot[3][1], rot[3][2], 0.0];
            }
            let mut e = emitter(String::new(), None, None, 0, u);
            e.mesh = Some(name.clone());
            out.particles.push(e);
        }
    }
    // module 103 : lumière portée par chaque particule : couleur RVB linéaire (vecteurs, sur la
    // vie, +0), portée (+0x10, sur la vie), intensité (+0x20), angles intérieur, extérieur (+0x30,
    // +0x40 : π/4, π/3 partout, sans effet : lumières ponctuelles). Une lampe par générateur, au
    // centre de son volume, qui somme les particules en vie (au plus 8).
    for at in lights {
        let mean = |o: usize| -> Option<Vec4> {
            let v = [0.0, 0.25, 0.5, 0.75, 1.0].map(|x| sample_vec4(d, o, x));
            v.iter().all(|x| x.is_some()).then(|| v.iter().map(|x| x.unwrap()).sum::<Vec4>() / 5.0)
        };
        let Some(c) = mean(at) else {
            skipped += 1;
            continue;
        };
        let range = [0.0, 0.5, 1.0].map(|x| sample(d, at + 0x10, x).unwrap_or(0.0)).iter().sum::<f32>() / 3.0;
        let k = fin(start(d, at + 0x20, 1.0), 0.0, 100.0);
        let rgb = c.truncate().max(Vec3::ZERO) * Vec3::from(tint) * k * alive.min(8.0);
        let peak = rgb.max_element();
        if peak <= 1e-4 || range <= 0.0 {
            continue;
        }
        let rgb = rgb / peak;
        for s in &sp {
            out.lights.push(FxdLight {
                local: m * s.local,
                color: [to_srgb(rgb.x), to_srgb(rgb.y), to_srgb(rgb.z)],
                intensity: peak,
                range: range.min(200.0),
                spot: None,
            });
        }
    }
    skipped
}

/// Décode un `.fxd` (contenu décompressé).
pub fn parse(d: &[u8]) -> Fxd {
    let bl = blocks(d);
    // déclencheurs `BRTD` : liste des blocs relancés (u32, pointeur relatif +0x60, nombre +0x68),
    // intervalle min, max entre deux salves (+0x80, +0x84 ; 0 : effet ponctuel, joué en continu)
    let mut bursts = std::collections::HashMap::new();
    for b in bl.iter().filter(|b| &b.tag == b"BRTD") {
        let (lo, hi) = (f32a(d, b.at + 0x80), f32a(d, b.at + 0x84));
        if !(hi.is_finite() && lo.is_finite() && hi > 0.0) {
            continue;
        }
        let list = b.at + 0x60 + u64a(d, b.at + 0x60) as usize;
        for k in 0..(u32a(d, b.at + 0x68) as usize).min(64) {
            bursts.insert(u32a(d, list + 4 * k) as usize, (lo.max(0.0), hi.max(lo)));
        }
    }
    // repère de chaque bloc dans l'effet (parents d'abord : ils précèdent leurs enfants)
    let mut world = vec![Mat4::IDENTITY; bl.len()];
    let mut out = Fxd::default();
    for (i, b) in bl.iter().enumerate() {
        let parent = usize::try_from(b.parent).ok().filter(|&p| p < i).map_or(Mat4::IDENTITY, |p| world[p]);
        match &b.tag {
            b"NUTD" | b"METD" => world[i] = parent * b.local(true),
            b"PATD" => world[i] = parent * Mat4::from_scale_rotation_translation(Vec3::splat(b.f(2).abs().max(1e-4)), hpr(b.v3(1)), Vec3::from(b.v3(0))),
            _ => world[i] = parent * b.local(false),
        }
        match &b.tag {
            b"METD" => {
                let rel = u64a(d, b.at + 0x60) as usize;
                if let Some(name) = cstr(d, b.at + 0x60 + rel).filter(|n| n.to_ascii_lowercase().ends_with(".dme")) {
                    out.meshes.push((name, world[i]));
                }
            }
            b"LITD" => {
                let spot = u32a(d, b.at + 0x70) == 1;
                out.lights.push(FxdLight {
                    local: world[i],
                    color: b.v3(2),
                    intensity: b.f(3),
                    range: b.f(4),
                    spot: spot.then(|| (b.f(6), b.f(7))),
                });
            }
            b"PATD" => {
                let tint = match b.group(3)[..] {
                    [r, g, bb, ..] => [r, g, bb],
                    _ => [1.0; 3],
                };
                let range = if b.range > 1.0 { b.range } else { 90.0 };
                let id = u64a(d, b.at + 0x60);
                match resource(d, id) {
                    // émetteur vide (identifiant nul, ou système à l'adresse 0) : rien à dessiner
                    None if id == 0 || listed(d, id) => {}
                    Some(r) => {
                        let skipped = system(d, r, world[i], tint, range, bursts.get(&i).copied(), 0, &mut out);
                        out.emitters += skipped;
                    }
                    // système absent du fichier (les 4 Mzl_GrenadeLauncher : la lueur de bouche,
                    // définie dans un autre fichier) : compté à part
                    None => out.absent += 1,
                }
            }
            // déclencheur : lu plus haut, rien à dessiner
            b"BRTD" => {}
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dossier d'effets `.fxd` décompressés (`PS2_FXD`) ; sans lui, ces essais ne vérifient rien.
    fn dossier() -> std::path::PathBuf {
        std::env::var_os("PS2_FXD").unwrap_or_default().into()
    }

    fn extrait(name: &str) -> std::io::Result<Vec<u8>> {
        std::fs::read(dossier().join(name))
    }

    #[test]
    fn warning_lights() {
        let Ok(d) = extrait("Efx_WarningLights_01.fxd.bin") else { return };
        let f = parse(&d);
        assert_eq!(f.lights.len(), 2);
        let l = &f.lights[0];
        assert_eq!(l.color, [0.75, 0.0, 0.0]);
        assert!((l.range - 30.0).abs() < 1e-4 && l.spot.is_some());
        // second projecteur tourné d'un demi-tour : éclaire vers −Z
        let dir = f.lights[1].local.transform_vector3(Vec3::Z);
        assert!(dir.z < -0.99, "{dir}");
    }

    #[test]
    fn biolab_mesh() {
        let Ok(d) = extrait("Efx_Biolab_AgriculturalChemicals_Liquid.fxd.bin") else { return };
        let f = parse(&d);
        assert_eq!(f.meshes.len(), 1);
        assert_eq!(f.meshes[0].0, "FX_MeshEffects_Biolab_AgriculturalChemicals_Liquid_LOD0.dme");
        assert!((f.meshes[0].1.w_axis.y - 1.722).abs() < 1e-3);
    }

    #[test]
    fn esamir_fog_particles() {
        let Ok(d) = extrait("Efx_Esamir_Ambience_Fog_10m_Teal.fxd.bin") else { return };
        let f = parse(&d);
        assert_eq!(f.particles.len(), 1);
        let e = &f.particles[0];
        // vie 6 s (+3), 2 /s → 15 particules ; disque de 5 m ; teinte « Teal » (0, 0,7, 0,7)
        assert_eq!((e.u.life[0], e.u.life[1], e.count), (6.0, 9.0, 15));
        assert_eq!((e.u.shape[0], e.u.shape[1]), (2.0, 5.0));
        assert!((e.u.col_min[1] - 0.7).abs() < 1e-3 && e.u.col_min[0] == 0.0);
        assert_eq!(e.u.fx2[2], 8.0);
        assert_eq!(e.u.fx3[3], 0.0);
        // disque horizontal : Z de l'émetteur (axe de lancement) → +Y de l'effet
        assert!((e.u.rot1[2] - 2.0).abs() < 1e-3, "{:?}", e.u.rot1);
    }

    #[test]
    fn geyser_beam() {
        let Ok(d) = extrait("Efx_Esamir_EnergyGeyser_Large01.fxd.bin") else { return };
        let f = parse(&d);
        let b: Vec<_> = f.particles.iter().filter(|e| e.u.kind[0] == 2.0).collect();
        assert_eq!(b.len(), 1);
        let b = b[0];
        assert_eq!(b.color_tex, "Tile_Plasma_02.dds");
        assert_eq!(b.mask_tex.as_deref(), Some("beam_mask_smooth.dds"));
        // 30 segments, tout le chemin, texture répétée 3 fois, gain 60, couleur turquoise au départ
        assert_eq!((b.u.kind[2], b.u.kind[3], b.u.beam[1], b.verts), (30.0, 1.0, 3.0, 180));
        assert!((b.u.light[0] - (8.0 + 60f32.log2())).abs() < 1e-3);
        assert!((b.u.c0s[1] - 1.0).abs() < 1e-2 && b.u.c0s[3] == 0.0);
        // largeur 2 × 25 × (0,1 → 0,5)
        assert_eq!((b.u.size[0], b.u.size[2], b.u.size2[0]), (50.0, 0.1, 0.5));
    }

    #[test]
    fn crystal_spores() {
        let Ok(d) = extrait("Efx_Esamir_CrystalSpores_05m_loop.fxd.bin") else { return };
        let f = parse(&d);
        assert_eq!(f.particles.len(), 1);
        let e = &f.particles[0].u;
        // ellipsoïde de rayon 4 m : coquille de 25 à 75 %, moitié moins haute (Z de l'émetteur)
        assert_eq!(e.shape[0], 1.0);
        assert!((e.shape[1] - 4.0).abs() < 1e-4 && (e.shape[2] - 4.0 / 3.0).abs() < 1e-4);
        assert_eq!(&e.smax[..3], &[0.75, 0.75, 0.5]);
        let Ok(d) = extrait("Efx_Esamir_CrystalSpores_25m_loop.fxd.bin") else { return };
        let f = parse(&d);
        // boîte de 50 × 16 × 50 m
        let b = f.particles.iter().find(|p| p.u.shape[0] == 0.0).expect("boîte");
        assert_eq!(&b.u.smax[..3], &[25.0, 25.0, 8.0]);
        assert_eq!(&b.u.smin[..3], &[-25.0, -25.0, -8.0]);
    }

    #[test]
    fn sparks_streaks() {
        let Ok(d) = extrait("Efx_Sparks_01.fxd.bin") else { return };
        let f = parse(&d);
        assert_eq!(f.particles.len(), 2);
        let s = &f.particles[1];
        assert_eq!(s.u.kind[0], 1.0);
        assert!((s.u.light[0] - (8.0 + 100f32.log2())).abs() < 1e-3);
        assert!((s.u.fx2[1] - 0.349).abs() < 1e-3);
        // relancées par le déclencheur toutes les 15 à 60 s, salves de 1,75 s
        assert_eq!(s.u.fx3, [15.0, 60.0, 1.75, 1.0]);
        // lumière de particule (module 103) du troisième émetteur : orange, portée 2 à 10 m
        assert_eq!(f.emitters, 0);
        let l = f.lights.last().expect("lumière de particule");
        assert!(l.color[0] > l.color[1] && l.color[1] > l.color[2]);
        assert!((l.range - 6.0).abs() < 1.0, "{}", l.range);
    }

    #[test]
    fn geyser_vortex() {
        let Ok(d) = extrait("Efx_Esamir_EnergyGeyser_Large01.fxd.bin") else { return };
        let f = parse(&d);
        assert_eq!(f.emitters, 0);
        // jets de plasma : tourbillon d'axe vertical à 70 m, rayon 100, 30 m/s, aspiration 10 m/s ;
        // poussée de 20 m/s² vers le haut (± 10 par axe)
        let b = f.particles.iter().find(|p| p.u.kind[0] == 2.0).expect("faisceau");
        assert_eq!(b.u.f_vort2[3], 1.0);
        assert_eq!(b.u.f_vort[3], 100.0);
        assert_eq!(&b.u.f_vort3[..2], &[30.0, 10.0]);
        // ± 10 par axe, ramené dans le repère (tourné) du générateur
        assert!((Vec3::from_slice(&b.u.f_acc_r[..3]).length() - 300f32.sqrt()).abs() < 0.1);
    }

    #[test]
    fn forces_and_renderers() {
        let read = |n: &str| extrait(&format!("{n}.fxd.bin")).ok().map(|d| parse(&d));
        // rotation autour de Z du système (π rad/s), escaliers de la Sanctuary
        if let Some(f) = read("Efx_Sanctuary_Stairs_Room01") {
            assert_eq!(f.emitters, 0);
            assert!(f.particles.iter().all(|p| p.u.f_ang[3] == 1.0));
        }
        // anneau de la DCA : ruban (module 100), table compactée
        if let Some(f) = read("Explosion_Flak_Small") {
            let r = f.particles.iter().find(|p| p.u.kind[0] == 2.0 && p.color_tex == "ring_sides.dds").expect("ruban");
            assert!(r.u.c0s[0] > 0.99 && r.u.c1e[0] < 0.01);
        }
        // plans de collision (quadrilatère à 4,5 m, normale vers le bas)
        if let Some(f) = read("Colossus_ShieldEmitter_NC") {
            assert!(f.particles.iter().any(|p| p.u.f_col2[0] == 1.0));
        }
        // particules-maillages : `.dme` cité
        if let Some(f) = read("PFX_ToxicGas_8m") {
            assert!(f.particles.iter().all(|p| p.u.kind[0] == 2.0 || p.mesh.is_some() || p.u.kind[0] < 2.0));
        }
        // sous-émetteur (105) et générateurs de l'objet porteur (3,1)
        if let Some(f) = read("Crystal_T233_Energy_Large") {
            assert_eq!(f.emitters, 0);
        }
        if let Some(f) = read("Vehicle_Vanguard_Shield") {
            assert_eq!(f.emitters, 0);
        }
    }

    /// Champs décodés en dernier : agitation 204, vent 210, traînée quadratique, repère monde,
    /// cadence d'images, rapport des sprites, fondu contre le décor.
    #[test]
    fn module_fields() {
        let read = |n: &str| extrait(&format!("{n}.fxd.bin")).ok().map(|d| parse(&d));
        // mur de feu : agitation de 3 m/s en y à 5 ± 1,5 Hz
        if let Some(f) = read("PFX_Firewall_Loop") {
            assert!(f.particles.iter().any(|p| p.u.f_wob[3] == 1.0 && (p.u.f_wob[0] + p.u.f_wob[1] + p.u.f_wob[2] - 3.0).abs() < 1e-3));
        }
        // fumées de la frappe orbitale : couplage au vent ; braises : gravité dans le monde
        if let Some(f) = read("Impact_OrbitalStrike") {
            assert!(f.particles.iter().any(|p| (p.u.f_wind[3] - 0.1).abs() < 1e-4));
            assert!(f.particles.iter().any(|p| (p.u.f_wacc[1] + 15.0).abs() < 1e-3));
        }
        // rubans (`TrailParticleEmitter`) : vrilles de la réparation lourde : fondu contre le décor
        // et près de la caméra (de 0,1 à 2 m) ; fumée de la grenade : éclairée, carte de normales ;
        // vrilles vertes : effacement vu dans l'axe, `Scattering` 0,8
        if let Some(f) = read("P2P_HeavyRepair01") {
            assert!(f.particles.iter().filter(|p| p.u.kind[0] == 2.0).all(|p| p.u.trail == [3.0, 0.1, 2.0, 1.0] && p.u.f_misc[0] == 1.0));
        }
        if let Some(f) = read("Grenade_Frag_Projectile_Trail") {
            assert!(f.particles.iter().any(|p| p.u.trail[0] == 9.0 && p.u.light[1] == 1.0 && p.bump_tex.is_some()));
        }
        if let Some(f) = read("Character_Jetpack_StarsAndStripes_Land_NC") {
            assert!(f.particles.iter().filter(|p| p.u.kind[0] == 2.0).all(|p| p.u.beam[2] == 1.0 && (p.u.trail[3] - 0.8).abs() < 1e-6 && p.bump_tex.is_none()));
        }
        // traînées Northwind : traînée quadratique 0,02
        if let Some(f) = read("Veh_Quad_Trails_Northwind") {
            assert!(f.particles.iter().any(|p| (p.u.f_misc[2] - 0.02).abs() < 1e-5));
        }
        // écrans de la Sanctuary : 8 images à 16 images/s, rapport 1,5, pas de fondu (0,001)
        if let Some(f) = read("Efx_Sanctuary_Monitor_01") {
            assert!(f.particles.iter().any(|p| p.u.frame[0] == 3.0 && p.u.f_misc[1] == 16.0));
            assert!(f.particles.iter().any(|p| p.u.frame[0] == 3.0 && p.u.f_misc[1] == 8.0));
            assert!(f.particles.iter().any(|p| (p.u.sp_asp[0] - 1.5).abs() < 1e-4));
            assert!(f.particles.iter().all(|p| p.u.f_misc[0] == 0.0));
        }
        // brouillard d'Esamir : fondu sur 1 m
        if let Some(f) = read("Efx_Esamir_Ambience_Fog_10m_Teal") {
            assert!(f.particles.iter().all(|p| p.u.f_misc[0] == 1.0));
        }
    }

    /// Tous les `.fxd` extraits : pièces non dessinées restantes (affichées avec `--nocapture`).
    #[test]
    fn all_files() {
        let Ok(dir) = std::fs::read_dir(dossier()) else { return };
        let (mut files, mut left, mut parts, mut absent) = (0, 0, 0, 0);
        for e in dir.flatten() {
            let p = e.path();
            if !p.to_string_lossy().ends_with(".fxd.bin") {
                continue;
            }
            let f = parse(&std::fs::read(&p).unwrap());
            files += 1;
            parts += f.particles.len() + f.lights.len();
            absent += f.absent;
            if f.emitters > 0 {
                left += f.emitters;
                println!("{} : {}", p.file_name().unwrap().to_string_lossy(), f.emitters);
            }
        }
        println!("{files} fichiers, {parts} pièces, {left} non dessinées, {absent} systèmes absents");
        assert_eq!(left, 0);
    }
}
