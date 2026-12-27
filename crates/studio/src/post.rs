//! Post-traitement : occlusion ambiante (SSAO), profondeur de champ, bloom, étalonnage, FXAA
//! et netteté.
//!
//! La scène est dessinée dans une image HDR (`Rgba16Float`) : les zones lumineuses peuvent
//! dépasser 1, ce que le bloom exploite. Ensuite :
//! 0. reflets d'écran (`SslrCast` du jeu), ajoutés à la scène avant tout le reste ;
//! 1. occlusion ambiante, à demi-résolution, à partir de la seule profondeur : chaque point
//!    regarde 12 points de son hémisphère ; ceux qui sont cachés par la géométrie l'assombrissent ;
//! 2. profondeur de champ (au choix) : flou selon la distance au plan de mise au point ;
//!    flou de mouvement (au choix), d'après le shader `motionBlur` du jeu ;
//! 3. bloom : extraction de ce qui dépasse un seuil, réductions successives (13 lectures, à la
//!    Call of Duty), puis remontée en mélangeant les niveaux (cœur serré, traîne faible) ;
//! 4. assemblage : couleur × occlusion (adoucie) + bloom, puis étalonnage (exposition, balance
//!    des blancs, rendu des tons, contraste, saturation, vignettage, grain), vers l'image sRGB ;
//! 5. FXAA puis netteté (CAS), au choix, sur l'image finale.
//!
//! Avec le MSAA, les échantillons sont d'abord résolus par une moyenne pondérée par l'inverse
//! de leur luminosité : une moyenne simple en HDR, écrêtée ensuite à 1, laisse un bord brillant
//! (ciel, émissif, reflet du soleil) aussi crénelé que sans anticrénelage.
//!
//! Une photo très grande est rendue par tuiles (voir `Renderer::render_image`) : le vignettage et
//! le grain se calculent alors sur l'image entière (`PostSettings::frame`).

use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Normales du décor, ramenées de [−1, 1] à [0, 1].
/// (alpha : dose de reflet de la surface, trop fine pour les 2 bits d'un `Rgb10a2`)
pub const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Lumière cachée autour de chaque point (demi-résolution), codée comme [`AO_CODE`].
const AO_HALF_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Occlusion prête à lire (pleine résolution).
const AO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Taille de l'occlusion ambiante par défaut et au plus : `a_fAOSize` du jeu (part de la hauteur de
/// l'image), que son shader borne aussi à 1/8.
pub const AO_SIZE_MAX: f32 = 0.125;
/// au plus 6 niveaux de bloom (de 1/2 à 1/64)
const BLOOM_LEVELS: usize = 6;
/// Diffusion du bloom : à la remontée, chaque niveau devient mix(lui-même, plus petit, 0,6).
/// Le halo final est une moyenne des niveaux aux poids décroissants (0,4 ; 0,24 ; 0,14…) :
/// un cœur serré autour de la lumière et une traîne large mais faible, au lieu d'un disque
/// laiteux quand tous les niveaux pesaient autant. De la force 1 à 3, elle monte jusqu'à
/// `BLOOM_SCATTER_MAX` : le halo s'élargit.
const BLOOM_SCATTER: f32 = 0.6;
const BLOOM_SCATTER_MAX: f32 = 0.85;
/// Renfort du halo par unité de force au-delà de 1 (à 1, une grande zone claire ne s'éclaircit
/// pas ; à 3, elle prend une fois et demie son excès)
const BLOOM_EXTRA: f32 = 0.75;

/// Force du halo (au-delà de 1 : renforcé) et diffusion, pour une force de bloom réglée.
fn bloom_shape(strength: f32) -> (f32, f32) {
    let s = strength.max(0.0);
    let over = (s - 1.0).clamp(0.0, 2.0);
    (s.min(1.0) + over * BLOOM_EXTRA, BLOOM_SCATTER + (BLOOM_SCATTER_MAX - BLOOM_SCATTER) * over / 2.0)
}
/// Halo du jeu : nombre de réductions, chacune de moitié, qui pèsent autant (`g_BloomBlurStages`), et
/// hauteur de l'image où elles se font. Calés ensemble sur une capture d'Esamir (lueur d'une lampe
/// de plafond, de 1 à 8 pixels de son bord), et rapportés ici à la hauteur du rendu : la lueur garde
/// la même taille à l'écran, quelle que soit la définition.
const GAME_BLOOM_LEVELS: f32 = 4.0;
const GAME_BLOOM_HEIGHT: f32 = 6220.0;

/// Poids du halo du jeu dans une image haute de `height` pixels : (part des réductions plus fines
/// qu'un pixel, soit l'image nette ; part de chacun des niveaux). Leur somme vaut 1.
fn game_bloom_weights(height: f32, levels: usize) -> (f32, Vec<f32>) {
    let end = GAME_BLOOM_LEVELS + (height.max(1.0) / GAME_BLOOM_HEIGHT).log2();
    let start = end - GAME_BLOOM_LEVELS;
    let over = |a: f32, b: f32| (b.min(end) - a.max(start)).max(0.0) / GAME_BLOOM_LEVELS;
    let mut w: Vec<f32> = (0..levels).map(|i| over(i as f32, i as f32 + 1.0)).collect();
    if let Some(last) = w.last_mut() {
        // image très haute : le plus petit niveau tient lieu des suivants
        *last += over(levels as f32, f32::INFINITY);
    }
    (over(f32::NEG_INFINITY, 0.0), w)
}

/// part du halo proche qui éclaire la saleté de l'objectif (× 0,25 dans le shader)
const DIRT_BLOOM: f32 = 2.0;

/// Grossissement des reflets du soleil par défaut (`g_flareZoom` : le jeu ne le donne pas).
pub const FLARE_ZOOM: f32 = 1.0;
/// Éclat des reflets du soleil à pleine force : × la lumière du soleil (`g_flareColor`).
const FLARE_GAIN: f32 = 4.0;
/// Niveau de bloom qui éclaire la saleté de l'objectif : le 1/16 (ou le plus petit), qui contient
/// aussi les niveaux plus petits après la remontée. Un halo large : une lumière forte fait
/// apparaître les cercles sur une bonne part de l'image, pas seulement autour d'elle.
fn dirt_level(levels: usize) -> usize {
    levels.saturating_sub(1).min(3)
}
/// échantillons de la profondeur de champ par pixel
const DOF_SAMPLES: f32 = 48.0;
/// Flou de mouvement (shader `motionBlur` du jeu) : longueur au plus, et longueur à partir de
/// laquelle il remplace entièrement l'image (mélange saturate(longueur / 12)²), en pixels d'une
/// image de `MOTION_REF_HEIGHT` lignes. Le jeu borne à 48 / max(48 × durée d'une image, 2)
/// pixels : 24 à 24 images/s et plus.
const MOTION_MAX_PX: f32 = 24.0;
const MOTION_FULL_PX: f32 = 12.0;
const MOTION_REF_HEIGHT: f32 = 1080.0;
/// lectures du flou de mouvement par pixel, au plus
const MOTION_TAPS: f32 = 64.0;
/// Durée de pose du flou de mouvement à la force 1 (s) : une image du jeu à 60 images/s, d'où il
/// tire ses vitesses (image précédente → image courante)
pub const MOTION_SHUTTER: f32 = 1.0 / 60.0;
/// Format des vitesses des acteurs (uv pendant la pose ; alpha : part du pixel couverte)
pub const VELOCITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// taille d'une table d'étalonnage du jeu : 16 tranches de 16 × 16 côte à côte
const LUT_W: u32 = 256;
const LUT_H: u32 = 16;
/// point blanc du jeu en plein jour (Indar à 13 h), sans ciel de carte
pub const DEFAULT_WHITE_POINT: f32 = 11.3;

/// Table d'étalonnage neutre (même disposition que les `colorkey` du jeu).
pub fn identity_lut() -> Vec<u8> {
    let mut out = Vec::with_capacity((LUT_W * LUT_H * 4) as usize);
    let v = |i: u32| (i * 255 / 15) as u8;
    for g in 0..LUT_H {
        for x in 0..LUT_W {
            out.extend_from_slice(&[v(x % 16), v(g), v(x / 16), 255]);
        }
    }
    out
}

const FULLSCREEN: &str = r#"
@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const POST_UNIFORM: &str = r#"
struct PostU {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    // x force de l'occlusion, y rayon (m), z force du bloom, w seuil du bloom
    params: vec4<f32>,
    // x, y : taille pleine résolution ; z, w : taille de l'occlusion
    size: vec4<f32>,
    // image entière : origine de cette cible (pixels de rendu), taille de l'image entière
    frame: vec4<f32>,
    // x exposition (facteur), y contraste, z saturation, w rendu des tons (0 écrêtage, 1 ACES, 2 AgX)
    grade: vec4<f32>,
    // rgb balance des blancs, w vignettage
    grade2: vec4<f32>,
    // x grain, y taille d'un grain (pixels de rendu), z graine aléatoire, w netteté (CAS)
    grade3: vec4<f32>,
    // x profondeur de champ active, y distance de mise au point (m), z flou de l'arrière-plan
    // lointain (pixels), w nombre d'échantillons
    dof: vec4<f32>,
    // image entière réduite (photo par tuiles) : sa projection et son inverse ; guide : x active,
    // y, z sa taille. L'occlusion y cherche les points qui tombent hors de la tuile.
    full_vp: mat4x4<f32>,
    full_inv: mat4x4<f32>,
    guide: vec4<f32>,
    // étalonnage du jeu : x actif, y part de la seconde table, z facteur qui ramène la lumière
    // aux unités du jeu et la divise par son point blanc, w tables présentes
    game: vec4<f32>,
    // saleté de l'objectif : x force, y normalisation du bloom (somme des niveaux ramenée à 1),
    // z celle du niveau large qui l'éclaire, w bombé de la visière
    lens: vec4<f32>,
    // reflets du soleil : x actifs, y grossissement (`g_flareZoom` du jeu), z, w taille du masque
    flare: vec4<f32>,
    // couleur des reflets (`g_flareColor` du jeu : lumière du soleil × force), w force du halo
    // du jeu (0 : halo du studio)
    flare_color: vec4<f32>,
    // direction du soleil (monde, vers lui), w : 1 = halo du jeu, même coupé
    sun: vec4<f32>,
    // lumière du ciel aux coins de l'image entière (haut gauche, haut droite, bas gauche, bas
    // droite), pour la saleté de l'objectif
    dirt_sky: array<vec4<f32>, 4>,
    // flou de mouvement : projection au début de la pose (vitesse du décor par sa profondeur)
    prev_vp: mat4x4<f32>,
    // x : 1 si la source n'a pas encore son occlusion, y : pixels de rendu par pixel du jeu (image
    // de 1080 lignes), z : longueur au plus (pixels du jeu), w : nombre de lectures au plus
    motion: vec4<f32>,
    // reflets d'écran : x force
    ssr: vec4<f32>,
};
@group(0) @binding(0) var<uniform> pu: PostU;
"#;

/// Lecture de la profondeur, commune à l'occlusion et aux reflets d'écran ; `DEPTH_TYPE` est
/// remplacé selon l'anticrénelage.
const DEPTH_READ: &str = r#"
@group(0) @binding(1) var t_depth: DEPTH_TYPE;
// profondeur de l'image entière réduite (photo par tuiles), sinon la même que `t_depth`
@group(0) @binding(2) var t_guide: DEPTH_TYPE;

fn world_at(pix: vec2<i32>) -> vec4<f32> {
    let p = clamp(pix, vec2<i32>(0), vec2<i32>(pu.size.xy) - 1);
    let d = textureLoad(t_depth, p, 0);
    let uv = (vec2<f32>(p) + 0.5) / pu.size.xy;
    let w = pu.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return vec4<f32>(w.xyz / w.w, d);
}

// point de l'image entière réduite, `uv` dans le cadre entier
fn guide_at(uv: vec2<f32>) -> vec4<f32> {
    let size = pu.guide.yz;
    let p = clamp(vec2<i32>(uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
    let d = textureLoad(t_guide, p, 0);
    let c = (vec2<f32>(p) + 0.5) / size;
    let w = pu.full_inv * vec4<f32>(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, d, 1.0);
    return vec4<f32>(w.xyz / w.w, d);
}

// point vu à un pixel (pleine résolution) de cette cible, ou de l'image entière réduite s'il tombe
// hors de la tuile (sans elle, le bord d'une tuile perdrait les occulteurs de sa voisine) ;
// w = 0 : rien de dessiné, ou hors de l'image
fn scene_at(pix: vec2<f32>) -> vec4<f32> {
    if (any(pix < vec2<f32>(0.0)) || any(pix >= pu.size.xy)) {
        if (pu.guide.x < 0.5) { return vec4<f32>(0.0); }
        let fuv = (pix + pu.frame.xy) / pu.frame.zw;
        if (any(fuv < vec2<f32>(0.0)) || any(fuv >= vec2<f32>(1.0))) { return vec4<f32>(0.0); }
        return guide_at(fuv);
    }
    return world_at(vec2<i32>(pix));
}

fn unproject(ndc: vec2<f32>) -> vec3<f32> {
    let w = pu.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    return w.xyz / w.w;
}

// normale de la surface `c` vue au pixel `pix`, tournée vers la caméra : tirée des voisins, du côté
// le plus proche en profondeur (évite les silhouettes)
fn normal_at(pix: vec2<i32>, c: vec4<f32>) -> vec3<f32> {
    let step = max(i32(pu.size.x / pu.size.z), 1);
    let r = world_at(pix + vec2<i32>(step, 0));
    let l = world_at(pix - vec2<i32>(step, 0));
    let d = world_at(pix + vec2<i32>(0, step));
    let u = world_at(pix - vec2<i32>(0, step));
    var dx = r.xyz - c.xyz;
    if (abs(l.w - c.w) < abs(r.w - c.w)) { dx = c.xyz - l.xyz; }
    var dy = d.xyz - c.xyz;
    if (abs(u.w - c.w) < abs(d.w - c.w)) { dy = c.xyz - u.xyz; }
    let n = normalize(cross(dy, dx));
    return select(n, -n, dot(n, pu.eye.xyz - c.xyz) < 0.0);
}
"#;

/// Codage de la lumière cachée : direction dans RVB, part dans A, de −1 à 1, 0 sur un niveau exact.
/// Et normale enregistrée par la scène, ramenée à [−1, 1] (nulle là où aucun modèle n'est dessiné).
const AO_CODE: &str = r#"
fn ao_encode(v: vec4<f32>) -> vec4<f32> { return (v * 127.0 + 128.0) / 255.0; }
fn ao_decode(v: vec4<f32>) -> vec4<f32> { return (v * 255.0 - 128.0) / 127.0; }

fn scene_normal(pix: vec2<i32>) -> vec3<f32> {
    let n = textureLoad(t_normal, clamp(pix, vec2<i32>(0), vec2<i32>(pu.size.xy) - 1), 0).rgb * 2.0 - 1.0;
    let l2 = dot(n, n);
    if (l2 < 0.01) { return vec3<f32>(0.0); }
    return n * inverseSqrt(l2);
}
"#;

/// Occlusion en pleine résolution (principe d'`ambientOcclusionUpsample` du jeu) : la lumière cachée,
/// trouvée à la moitié de la résolution, est relue avec la normale de chaque pixel. Le relief des
/// textures y compte, et un brin d'herbe, dont la normale est tirée vers la verticale, ne
/// s'assombrit que si quelque chose le couvre. Des quatre points voisins (un motif complet de
/// 2 × 2), ceux dont la normale s'écarte de celle du pixel pèsent moins.
const AO_FULL_SHADER: &str = r#"
@group(0) @binding(1) var t_half: texture_2d<f32>;
@group(0) @binding(2) var t_normal: texture_2d<f32>;

@fragment
fn fs_ao_full(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let n = scene_normal(vec2<i32>(fc.xy));
    let ratio = pu.size.xy / pu.size.zw;
    let corner = vec2<i32>(round(fc.xy / ratio));
    var sum = vec4<f32>(0.0);
    var weight = 0.0;
    for (var i = 0; i < 4; i++) {
        let q = clamp(corner - vec2<i32>(i & 1, i >> 1), vec2<i32>(0), vec2<i32>(pu.size.zw) - 1);
        let m = scene_normal(vec2<i32>((vec2<f32>(q) + 0.5) * ratio));
        let k = 0.01 + pow(max(dot(n, m), 0.0), 8.0);
        sum += ao_decode(textureLoad(t_half, q, 0)) * k;
        weight += k;
    }
    let h = sum / weight;
    // harmonique sphérique d'ordre 1 : ce que la surface perd de la lumière venue de tout son côté
    let hidden = h.w * 0.25 + 0.48860252 * 1.023217 * dot(h.xyz, n);
    return vec4<f32>(pow(clamp(1.0 - hidden, 0.0, 1.0), pu.params.x));
}
"#;

const SSAO_SHADER: &str = r#"
@group(0) @binding(3) var t_normal: texture_2d<f32>;

// Occlusion ambiante du jeu (shader `ambientOcclusion`, décompilé), à la moitié de la résolution.
// Autour du point, 24 points de l'écran sur une spirale : les `sampleOffsets32` du jeu (rayon
// 0,0625 √(2i + 1), angle (i + ½) π/16), dont il ne lit que trois sur quatre, réfléchis selon un
// motif de 2 × 2 pixels et décalés vers la normale vue à l'écran. Le disque mesure `a_fAOSize`
// (réglable, 1/8 au plus) de la hauteur de l'image, sans dépasser l'équivalent de 20 m au loin
// (projM00 × 20 / z). Chaque point au-dessus de la surface compte saturate(4 cos) × e^(−d²/σ²),
// σ = 4 z × taille (z : profondeur de vue) ; le premier de chaque trio, à demi-distance, a σ moitié
// et pèse `a_fAOSharpness`. Moyennes : part cachée `a`, direction cachée `b`. Leur lecture
// dans la direction de la normale (`ambientOcclusionUpsample`) : 1 − (a/4 + 0,4886 b·n), une
// harmonique sphérique d'ordre 1, à la puissance `g_strength`.
// Ces trois réglages viennent du ciel de la carte (`SkyAo`), sinon défauts du shader.
// La normale est celle que la scène enregistre, comme dans le jeu (à défaut, tirée de la profondeur).
// Cette passe garde `a` et `b` ; la lecture se fait en pleine résolution (`AO_FULL_SHADER`).
@fragment
fn fs_ssao(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let pix = vec2<i32>(fc.xy * (pu.size.xy / pu.size.zw));
    let c = world_at(pix);
    // (profondeur inversée : 0 = fond, rien de dessiné)
    if (c.w <= 0.0) { return ao_encode(vec4<f32>(0.0)); }
    var n = scene_normal(pix);
    if (dot(n, n) < 0.5) { n = normal_at(pix, c); }
    let to_eye = pu.eye.xyz - c.xyz;
    // droite et haut de l'écran (aussi pour une tuile décentrée), profondeur de vue
    let o0 = unproject(vec2<f32>(0.0));
    let right = normalize(unproject(vec2<f32>(1.0, 0.0)) - o0);
    let up = normalize(unproject(vec2<f32>(0.0, 1.0)) - o0);
    var fwd = normalize(cross(right, up));
    if (dot(fwd, to_eye) > 0.0) { fwd = -fwd; }
    let z = max(dot(-to_eye, fwd), 1e-3);
    // pixels par mètre à cette profondeur, parallèlement à l'écran
    let q0 = pu.view_proj * vec4<f32>(c.xyz, 1.0);
    let q1 = pu.view_proj * vec4<f32>(c.xyz + right, 1.0);
    let ppm = abs(q1.x / q1.w - q0.x / q0.w) * 0.5 * pu.size.x;
    // taille du disque en pixels (ceux de l'image entière, pour une photo par tuiles)
    let size_px = min(pu.params.y * pu.frame.w, 40.0 * ppm * pu.frame.w / pu.frame.z);
    let zr = z * size_px / pu.frame.w;
    let inv_far = 1.0 / max(16.0 * zr * zr, 1e-12);
    let inv_near = 4.0 * inv_far;
    // départ décalé le long de la normale (z/256)
    let p = c.xyz + n * (z / 256.0);
    // décalage vers la normale : sa part perpendiculaire au regard, vue à l'écran (y vers le bas)
    let v = normalize(to_eye);
    let np = n - v * dot(n, v);
    let bias = vec2<f32>(dot(np, right), -dot(np, up)) * 0.5;
    // axe de réflexion selon la parité du pixel (calée sur l'image entière)
    let gp = vec2<i32>(floor(fc.xy + pu.frame.xy * (pu.size.zw / pu.size.xy)));
    let ax = (vec2<f32>(gp & vec2<i32>(1)) - 0.5) * 1.4142135;
    let center = vec2<f32>(pix) + 0.5;
    var acc = vec4<f32>(0.0);
    for (var k = 0; k < 8; k++) {
        for (var j = 0; j < 3; j++) {
            let i = f32(4 * k + j);
            let th = (i + 0.5) * 0.19634954;
            var o = 0.0625 * sqrt(2.0 * i + 1.0) * vec2<f32>(cos(th), sin(th));
            o = 2.0 * dot(o, ax) * ax - o;
            let near = j == 0;
            let q = scene_at(center + (o + bias) * size_px * select(1.0, 0.5, near));
            if (q.w <= 0.0) { continue; }
            let dv = q.xyz - p;
            let d2 = dot(dv, dv);
            let dn = dv * inverseSqrt(max(d2, 1e-12));
            let w = clamp(4.0 * dot(dn, n), 0.0, 1.0) * exp(-d2 * select(inv_far, inv_near, near));
            acc += vec4<f32>(dn, 1.0) * (w * select(1.0, pu.guide.w, near));
        }
    }
    return ao_encode(acc / (8.0 * (2.0 + pu.guide.w)));
}
"#;

/// Force des reflets d'écran selon la rugosité (`SslrCompose` du jeu) : 0,19 au plus, nulle dès
/// 0,6. Le jeu la multiplie par un lobe spéculaire, qui sature à 1 sous cette rugosité.
const SSR_WEIGHT: &str = r#"
fn ssr_weight(rough: f32) -> f32 {
    return 0.19 * max(1.0 - pow(max(rough, 0.0) / 0.6, 0.55), 0.0);
}
"#;

/// Reflets d'écran, d'après le principe de `SslrCast` du jeu : du point vu part un rayon, renvoyé
/// par la surface, qu'on suit dans l'image déjà dessinée jusqu'à ce qu'il passe derrière quelque
/// chose. Comme dans la version de haute qualité du jeu, la normale est celle du décor, relief des
/// textures compris (il disperse les reflets), la couleur trouvée est ramenée sous le blanc sans
/// changer de teinte, et le reflet s'efface sur le dernier cinquième de l'image.
/// La marche est celle du studio : pas égaux à l'écran, puis dichotomie. Sortie : couleur trouvée,
/// alpha 1 si la surface reçoit des reflets.
const SSR_SHADER: &str = r#"
@group(0) @binding(3) var t_src: texture_2d<f32>;
@group(0) @binding(4) var t_amb: texture_2d<f32>;
// image entière réduite (photo par tuiles), sinon la même que `t_src`
@group(0) @binding(5) var t_guide_src: texture_2d<f32>;
@group(0) @binding(6) var s_lin: sampler;
@group(0) @binding(7) var t_normal: texture_2d<f32>;

// normale de la surface, relief des textures compris : moyenne des quatre points voisins d'un point
// de la demi-résolution, sans ceux d'une autre surface
fn ssr_normal(pix: vec2<i32>, c: vec4<f32>) -> vec3<f32> {
    let geo = normal_at(pix, c);
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let q = clamp(pix - vec2<i32>(i & 1, i >> 1), vec2<i32>(0), vec2<i32>(pu.size.xy) - 1);
        let near = max(1.0 - 20.0 * abs(world_at(q).w / c.w - 1.0), 0.0);
        sum += (textureLoad(t_normal, q, 0).rgb * 2.0 - 1.0) * near;
    }
    let len = length(sum);
    // (ni nulle, ni tournée à l'opposé de la surface vue)
    if (len < 1e-3 || dot(sum, geo) <= 0.0) { return geo; }
    return sum / len;
}

const SSR_STEPS: i32 = 48;
const SSR_REACH: f32 = 200.0;

// profondeur de l'image parcourue (l'image entière réduite, pour une tuile), 0 = fond
fn ssr_depth(uv: vec2<f32>) -> f32 {
    if (pu.guide.x > 0.5) {
        let s = pu.guide.yz;
        return textureLoad(t_guide, clamp(vec2<i32>(uv * s), vec2<i32>(0), vec2<i32>(s) - 1), 0);
    }
    return textureLoad(t_depth, clamp(vec2<i32>(uv * pu.size.xy), vec2<i32>(0), vec2<i32>(pu.size.xy) - 1), 0);
}

@fragment
fn fs_ssr(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let pix = vec2<i32>(fc.xy * (pu.size.xy / pu.size.zw));
    let c = world_at(pix);
    if (c.w <= 0.0 || ssr_weight(textureLoad(t_amb, pix, 0).a) <= 0.001) { return vec4<f32>(0.0); }
    let none = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let n = ssr_normal(pix, c);
    let to_p = c.xyz - pu.eye.xyz;
    let dist = length(to_p);
    let r = reflect(to_p / max(dist, 1e-4), n);
    var vp = pu.view_proj;
    if (pu.guide.x > 0.5) { vp = pu.full_vp; }
    let h0 = vp * vec4<f32>(c.xyz + n * (dist / 256.0), 1.0);
    let hd = vp * vec4<f32>(r, 0.0);
    // rayon arrêté avant de passer derrière la caméra
    var reach = SSR_REACH;
    if (hd.w < 0.0) { reach = min(reach, 0.95 * h0.w / -hd.w); }
    let h1 = h0 + hd * reach;
    // z de l'image = a + b / w (w : profondeur de vue) : le rayon le vérifie aussi, le long du
    // regard ; tiré ici de deux points de l'axe de la caméra
    let o0 = unproject(vec2<f32>(0.0));
    let axis = normalize(o0 - pu.eye.xyz);
    let q0 = vp * vec4<f32>(pu.eye.xyz + axis, 1.0);
    let q1 = vp * vec4<f32>(pu.eye.xyz + axis * 2.0, 1.0);
    let za = (q1.z - q0.z) / max(q1.w - q0.w, 1e-6);
    let zb = q0.z - za * q0.w;
    let s0 = h0.xy / h0.w * vec2<f32>(0.5, -0.5) + 0.5;
    let s1 = h1.xy / h1.w * vec2<f32>(0.5, -0.5) + 0.5;
    let ds = s1 - s0;
    // part du trajet qui reste dans l'image
    let edge = (select(vec2<f32>(0.0), vec2<f32>(1.0), ds > vec2<f32>(0.0)) - s0)
        / select(ds, vec2<f32>(1e-6), abs(ds) < vec2<f32>(1e-6));
    let last = clamp(min(edge.x, edge.y), 0.0, 1.0);
    // départ décalé d'un pixel à l'autre : les pas ne dessinent pas de bandes
    let gp = floor(fc.xy + pu.frame.xy * (pu.size.zw / pu.size.xy));
    let jitter = fract(52.982918 * fract(dot(gp, vec2<f32>(0.06711056, 0.00583715))));
    var lo = 0.0;
    var hit = -1.0;
    for (var i = 0; i < SSR_STEPS; i++) {
        let s = last * (f32(i) + 0.25 + 0.75 * jitter) / f32(SSR_STEPS);
        let d = ssr_depth(s0 + ds * s);
        // profondeur de vue du rayon à cette part du trajet à l'écran
        let t = s * h0.w / (h1.w + s * (h0.w - h1.w));
        let w = mix(h0.w, h1.w, t);
        if (d <= za + zb / w) { lo = s; continue; }
        // passé derrière quelque chose : croisement cherché entre les deux derniers pas
        var a = lo;
        var b = s;
        for (var k = 0; k < 5; k++) {
            let m = 0.5 * (a + b);
            let mt = m * h0.w / (h1.w + m * (h0.w - h1.w));
            if (ssr_depth(s0 + ds * m) <= za + zb / mix(h0.w, h1.w, mt)) { a = m; } else { b = m; }
        }
        let bt = b * h0.w / (h1.w + b * (h0.w - h1.w));
        let bw = mix(h0.w, h1.w, bt);
        let sw = zb / max(ssr_depth(s0 + ds * b) - za, 1e-9);
        // écart trop grand : le rayon passe loin derrière un objet, il continue
        if (bw - sw < 0.1 + 0.03 * bw) { hit = b; break; }
        lo = s;
    }
    if (hit < 0.0) { return none; }
    let uv = s0 + ds * hit;
    let fade = max(abs(uv - 0.5) - 0.3, vec2<f32>(0.0)) * 5.0;
    var col: vec3<f32>;
    if (pu.guide.x > 0.5) {
        col = textureSampleLevel(t_guide_src, s_lin, uv, 0.0).rgb;
    } else {
        col = textureSampleLevel(t_src, s_lin, uv, 0.0).rgb;
    }
    // (unités de l'image : 1 = blanc)
    col = max(col, vec3<f32>(0.0)) * pu.ssr.y;
    col = col / max(1.0, max(col.r, max(col.g, col.b)));
    return vec4<f32>(col * max(1.0 - fade.x - fade.y, 0.0), 1.0);
}
"#;

/// Ajout des reflets d'écran à la scène, d'autant plus flous que la surface est rugueuse (le jeu
/// lit pour cela un niveau réduit, 2^(1,6 (rugosité / 0,6)^1,8) fois plus petit) et que sa normale
/// change d'un point au suivant.
const SSR_ADD_SHADER: &str = r#"
@group(0) @binding(1) var t_ssr: texture_2d<f32>;
@group(0) @binding(2) var t_amb: texture_2d<f32>;
@group(0) @binding(3) var s_lin: sampler;
@group(0) @binding(4) var t_normal: texture_2d<f32>;

fn add_normal(pix: vec2<i32>) -> vec3<f32> {
    let n = textureLoad(t_normal, clamp(pix, vec2<i32>(0), vec2<i32>(pu.size.xy) - 1), 0).rgb * 2.0 - 1.0;
    return n * inverseSqrt(max(dot(n, n), 1e-6));
}

@fragment
fn fs_ssr_add(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let rough = textureLoad(t_amb, vec2<i32>(fc.xy), 0).a;
    let k = ssr_weight(rough) * pu.ssr.x / max(pu.ssr.y, 1e-4);
    if (k <= 0.0) { discard; }
    let uv = fc.xy / pu.size.xy;
    // le relief brouille le reflet autant que la rugosité : écart le plus grand avec un point voisin
    let p = vec2<i32>(fc.xy);
    let n = add_normal(p);
    let same = min(
        min(abs(dot(n, add_normal(p + vec2<i32>(1, 0)))), abs(dot(n, add_normal(p - vec2<i32>(1, 0))))),
        min(abs(dot(n, add_normal(p + vec2<i32>(0, 1)))), abs(dot(n, add_normal(p - vec2<i32>(0, 1))))),
    );
    let level = min(1.6 * pow(max(rough, 0.0) / 0.6, 1.8) + 10.0 * max(0.99 - same, 0.0), 5.0);
    let radius = 0.7 * exp2(level) * max(pu.frame.w / 1080.0, 0.5);
    var sum = textureSampleLevel(t_ssr, s_lin, uv, 0.0);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 2.3999632;
        let o = sqrt((f32(i) + 0.5) / 12.0) * radius * vec2<f32>(cos(a), sin(a));
        sum += textureSampleLevel(t_ssr, s_lin, uv + o / pu.size.zw, 0.0);
    }
    return vec4<f32>(sum.rgb / max(sum.a, 1e-3) * k, 0.0);
}
"#;

/// Lecture de l'occlusion par les passes qui assemblent l'image.
const AO_READ: &str = r#"
fn ao_at(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(t_ao, s_lin, uv, 0.0).r;
}

// couleur occultée : seule sa lumière d'ambiance `a` (ciel, reflets) est atténuée, comme dans
// l'éclairage du jeu (`globalLight`) ; soleil, lampes et lumières des textures restent entiers
fn occluded(c: vec3<f32>, a: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    return max(c - a * (1.0 - ao_at(uv)), vec3<f32>(0.0));
}
"#;

/// Masque des reflets du soleil (shader `SkyMask` du jeu, décompilé), au quart de la résolution :
/// le ciel (profondeur infinie : 0 ici, au-delà de 9999 m dans le jeu) × cos⁴ de l'angle entre
/// le regard et le soleil × (1 − r² / 2), r la distance au centre de l'image (−1..1), × le bruit
/// `noise.dds` (64 × 64, trois canaux indépendants) étiré sur l'écran (uv × 1/8). Le bruit est
/// tiré ici comme celui de la texture, texel par texel avec filtrage linéaire, pas lu dans le
/// fichier. Part du ciel du bloc : moyenne de 4 points. `DEPTH_TYPE` est remplacé selon
/// l'anticrénelage.
const FLARE_MASK_SHADER: &str = r#"
@group(0) @binding(3) var t_depth: DEPTH_TYPE;

fn fm_pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn fm_texel(x: u32, y: u32) -> vec3<f32> {
    let h = fm_pcg((x & 63u) ^ fm_pcg((y & 63u) ^ 0x51f3u));
    return vec3<f32>(f32(h & 255u), f32((h >> 8u) & 255u), f32((h >> 16u) & 255u)) / 255.0;
}
// la texture en texels (boucle de 64), filtrage bilinéaire
fn fm_noise(t: vec2<f32>) -> vec3<f32> {
    let q = t - 0.5;
    let i = floor(q);
    let f = q - i;
    let x = u32(i32(i.x) & 63);
    let y = u32(i32(i.y) & 63);
    let a = mix(fm_texel(x, y), fm_texel(x + 1u, y), f.x);
    let b = mix(fm_texel(x, y + 1u), fm_texel(x + 1u, y + 1u), f.x);
    return mix(a, b, f.y);
}

@fragment
fn fs_flare_mask(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    // uv de la cible ; `fu` : de l'image entière (vignettage et bruit), marge d'export à part
    let uv = fc.xy / pu.flare.zw;
    let fu = (uv * pu.size.xy + pu.frame.xy) / pu.frame.zw;
    let full = vec2<f32>(textureDimensions(t_depth));
    var sky = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<f32>(f32(k & 1), f32(k >> 1u)) * 0.5 - 0.25;
        let p = vec2<i32>(clamp((uv + o / pu.flare.zw) * full, vec2<f32>(0.0), full - 1.0));
        sky += select(0.0, 0.25, textureLoad(t_depth, p, 0) <= 0.0);
    }
    if (sky <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let w = pu.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    let d = normalize(w.xyz / w.w - pu.eye.xyz);
    var k = clamp(dot(d, pu.sun.xyz), 0.0, 1.0);
    k = k * k;
    k = k * k;
    let c = fu * 2.0 - 1.0;
    let v = 1.0 - dot(c, c) * 0.5;
    return vec4<f32>(sky * k * v * fm_noise(fu * 8.0), 1.0);
}
"#;

/// Profondeur de champ : rayon du cercle de confusion d'une lentille mince, proportionnel à
/// |1 − mise au point / distance| (0 sur le plan net, le maximum réglé à l'infini, plus devant).
/// Chaque pixel moyenne des points d'une spirale tournée au hasard dans son propre cercle ; un
/// point plus net que la distance qui le sépare du pixel n'y participe pas (un personnage net ne
/// bave pas sur le fond flou). L'occlusion est appliquée ici, avant le flou.
/// `DEPTH_TYPE` est remplacé selon l'anticrénelage.
const DOF_SHADER: &str = r#"
@group(0) @binding(1) var t_hdr: texture_2d<f32>;
@group(0) @binding(2) var t_ao: texture_2d<f32>;
@group(0) @binding(3) var t_depth: DEPTH_TYPE;
@group(0) @binding(4) var s_lin: sampler;
// lumière d'ambiance de la scène (résolue), que l'occlusion atténue
@group(0) @binding(5) var t_amb: texture_2d<f32>;

fn clamp_pix(p: vec2<i32>) -> vec2<i32> {
    return clamp(p, vec2<i32>(0), vec2<i32>(pu.size.xy) - 1);
}

fn coc_of(p: vec2<i32>, d: f32) -> f32 {
    var dist = 1e6;
    if (d > 0.0) {
        let uv = (vec2<f32>(p) + 0.5) / pu.size.xy;
        let w = pu.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
        dist = max(length(w.xyz / w.w - pu.eye.xyz), 1e-3);
    }
    return min(pu.dof.z * abs(1.0 - pu.dof.y / dist), pu.dof.z * 1.5);
}

// cercle le plus net parmi les échantillons du pixel (`DEPTH_SAMPLES` : ceux du MSAA). Un pixel
// du contour mêle le personnage net et le fond : il garde sa couleur anticrénelée, et le fond
// flou ne lui emprunte rien. Avec le seul premier échantillon, chaque pixel du bord était
// classé tout net ou tout flou : contour en escalier.
fn coc_at(p: vec2<i32>) -> f32 {
    var c = 1e6;
    for (var s = 0; s < DEPTH_SAMPLES; s++) {
        c = min(c, coc_of(p, textureLoad(t_depth, p, s)));
    }
    return c;
}

fn color_at(p: vec2<i32>) -> vec3<f32> {
    let uv = (vec2<f32>(p) + 0.5) / pu.size.xy;
    return occluded(textureLoad(t_hdr, p, 0).rgb, textureLoad(t_amb, p, 0).rgb, uv);
}

// couleur lue entre les pixels (filtrage bilinéaire) : des points arrondis au pixel près
// dessinaient un damier dans les zones floues et les reflets
fn color_lin(pos: vec2<f32>) -> vec3<f32> {
    let uv = clamp(pos, vec2<f32>(0.5), pu.size.xy - 0.5) / pu.size.xy;
    return occluded(textureSampleLevel(t_hdr, s_lin, uv, 0.0).rgb, textureSampleLevel(t_amb, s_lin, uv, 0.0).rgb, uv);
}

@fragment
fn fs_dof(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(fc.xy);
    let c0 = coc_at(p);
    let center = color_at(p);
    // (alpha : rayon du cercle, lu par le lissage)
    if (c0 < 0.5) { return vec4<f32>(center, c0); }
    let n = i32(pu.dof.w);
    let rot = fract(52.9829189 * fract(dot(fc.xy, vec2<f32>(0.06711056, 0.00583715)))) * 6.2831853;
    var sum = center;
    var wsum = 1.0;
    for (var i = 0; i < n; i++) {
        let t = (f32(i) + 0.5) / f32(n);
        let r = sqrt(t) * c0;
        let a = f32(i) * 2.399963 + rot;
        let off = vec2<f32>(cos(a), sin(a)) * r;
        let q = clamp_pix(p + vec2<i32>(round(off)));
        let w = clamp(coc_at(q) - r + 1.0, 0.0, 1.0);
        sum += color_lin(fc.xy + off) * w;
        wsum += w;
    }
    return vec4<f32>(sum / wsum, c0);
}

// Lissage du flou : les points de la spirale sont espacés d'environ √(π / n) × rayon (8 pixels
// pour un rayon de 30). Une petite lumière du fond n'est touchée que par certains d'entre eux,
// différents d'un pixel à l'autre : grain en damier. Chaque pixel flou est moyenné avec ses
// voisins aussi flous, dans un disque d'un demi-écart. Un voisin net (le personnage) n'y entre
// pas : le contour reste intact. `t_hdr` est ici l'image floutée, son alpha le rayon du cercle.
@fragment
fn fs_dof_smooth(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(t_hdr, vec2<i32>(fc.xy), 0);
    let c0 = c.a;
    if (c0 < 2.0) { return vec4<f32>(c.rgb, 1.0); }
    let k = clamp(c0 * sqrt(3.14159265 / pu.dof.w) * 0.5, 1.0, 6.0);
    var sum = c.rgb;
    var wsum = 1.0;
    for (var i = 0; i < 16; i++) {
        let r = sqrt((f32(i) + 0.5) / 16.0) * k;
        let a = f32(i) * 2.399963;
        let pos = clamp(fc.xy + vec2<f32>(cos(a), sin(a)) * r, vec2<f32>(0.5), pu.size.xy - 0.5);
        let s = textureSampleLevel(t_hdr, s_lin, pos / pu.size.xy, 0.0);
        let w = smoothstep(0.5, 0.8, s.a / c0);
        sum += s.rgb * w;
        wsum += w;
    }
    return vec4<f32>(sum / wsum, 1.0);
}
"#;

/// Flou de mouvement : shader `motionBlur` du jeu (décompilé), vitesses à la manière de son
/// `motionFixup`. La vitesse d'un pixel (uv pendant la pose) est celle des acteurs, écrite par leur
/// passe de vitesses (`t_vel`, os du début de la pose), sinon celle du décor, déduite de sa
/// profondeur reprojetée dans l'image précédente. Le jeu la range en 8 bits, encodée en racine
/// carrée : ses poids comparent ces racines, comme ici. Le pixel lit 4 points le long de sa vitesse
/// (−¼, 0, ¼, ½ : plus loin devant que derrière) ; chacun compte selon sa propre vitesse dans la
/// même direction, moins la moitié de celle du centre, et seulement à la même profondeur (0,5 m
/// près, ou centre au loin) : un objet rapide ne bave pas sur le fond immobile, le fond ne se
/// mélange pas à l'objet. Longueur bornée à 24 pixels du jeu ; en dessous de 12, le flou se mêle
/// à l'image nette (saturate(longueur / 12)²). Ici, les lectures sont plus nombreuses (une tous les
/// 1,5 pixel de rendu, de 4 à 64) au même endroit de la ligne : 4 lectures espacées de 6 pixels
/// faisaient un moiré sur les textures fines (tissu des tenues). `DEPTH_TYPE` est remplacé selon
/// l'anticrénelage.
const MOTION_SHADER: &str = r#"
@group(0) @binding(1) var t_src: texture_2d<f32>;
@group(0) @binding(2) var t_ao: texture_2d<f32>;
@group(0) @binding(3) var t_depth: DEPTH_TYPE;
@group(0) @binding(4) var s_lin: sampler;
@group(0) @binding(5) var t_amb: texture_2d<f32>;
@group(0) @binding(6) var t_vel: texture_2d<f32>;

fn clamp_pix(p: vec2<i32>) -> vec2<i32> {
    return clamp(p, vec2<i32>(0), vec2<i32>(pu.size.xy) - 1);
}

// vitesse (uv pendant la pose) et distance à l'œil (m ; très grande au loin)
fn motion_at(p: vec2<i32>) -> vec3<f32> {
    let d = textureLoad(t_depth, p, 0);
    let uv = (vec2<f32>(p) + 0.5) / pu.size.xy;
    // point du monde, homogène : le ciel (profondeur 0) est un point à l'infini, que la
    // reprojection fait tourner avec la caméra
    let h = pu.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let prev = pu.prev_vp * h;
    var cam = vec2<f32>(0.0);
    if (prev.w > 1e-6) {
        let ndc = prev.xy / prev.w;
        cam = uv - vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    }
    // acteurs : vitesse moyenne des échantillons qu'ils couvrent (alpha : leur part du pixel)
    let a = textureLoad(t_vel, p, 0);
    var dist = 1e9;
    if (d > 0.0) { dist = length(h.xyz / h.w - pu.eye.xyz); }
    return vec3<f32>(a.xy + (1.0 - a.w) * cam, dist);
}

// encodage du jeu : racine carrée de la vitesse, signe gardé
fn enc_speed(v: vec2<f32>) -> vec2<f32> {
    return sign(v) * sqrt(abs(v));
}

fn color_lin(pos: vec2<f32>) -> vec3<f32> {
    let uv = clamp(pos, vec2<f32>(0.5), pu.size.xy - 0.5) / pu.size.xy;
    let c = textureSampleLevel(t_src, s_lin, uv, 0.0).rgb;
    if (pu.motion.x < 0.5) { return c; }
    return occluded(c, textureSampleLevel(t_amb, s_lin, uv, 0.0).rgb, uv);
}

@fragment
fn fs_motion(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(fc.xy);
    let src = color_lin(fc.xy);
    let m0 = motion_at(p);
    let v0 = m0.xy;
    // longueur en pixels du jeu
    let len = max(abs(v0.x) * pu.size.x, abs(v0.y) * pu.size.y) / pu.motion.y;
    if (len < 0.5) { return vec4<f32>(src, 1.0); }
    let clen = min(len, pu.motion.z);
    // vitesse bornée, en pixels de rendu
    let v = v0 * (clen / len) * pu.size.xy;
    let dir = normalize(enc_speed(v0));
    let speed = dot(enc_speed(v0), dir);
    // de −¼ à ½ de la vitesse : une lecture tous les 1,5 pixel de rendu
    let n = clamp(i32(ceil(0.75 * clen * pu.motion.y / 1.5)) + 1, 4, i32(pu.motion.w));
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var i = 0; i < n; i++) {
        let pos = fc.xy + v * (-0.25 + 0.75 * f32(i) / f32(n - 1));
        let ms = motion_at(clamp_pix(vec2<i32>(floor(pos))));
        let same = select(0.0, 1.0, abs(ms.z - m0.z) <= 0.5 || m0.z > 1e8);
        let w = saturate(dot(enc_speed(ms.xy), dir) * same - 0.5 * speed);
        sum += color_lin(pos) * w;
        wsum += w;
    }
    if (wsum < 1.0 / 1024.0) { return vec4<f32>(src, 1.0); }
    let k = saturate(clen / MOTION_FULL_PX);
    return vec4<f32>(mix(src, sum / wsum, k * k), 1.0);
}
"#;

/// Courbe de tons du jeu : pour l'image finale, et pour les hologrammes (`forcefield.wgsl`).
pub(crate) const GAME_TONEMAP: &str = r#"
// Rendu des tons du jeu (`tonemap.fx` du jeu DirectX 11, lu dans son code compilé). L'entrée
// est la lumière déjà divisée par le point blanc de l'heure (les shaders d'éclairage du jeu
// divisent par `g_whitePoint`) : 1 y donne le gris 0,5 (linéaire).
// 1. une courbe en S sur le logarithme de la luminance (x = 0,4 · log2 L : un diaphragme vaut
//    0,4), x / (1 + |x|^p)^(1/p), plus douce dans les ombres (p = 3) que dans les lumières
//    (p = 4,5) ; la couleur est mise à l'échelle sans changer de teinte, puis écrêtée ;
// 2. au-dessus du gris (x > 0), les couleurs vives et chaudes glissent vers le jaune ;
// 3. puis tout tend vers le blanc avec x² : le blanc est atteint à 2^2,5 ≈ 5,7 × le gris. C'est
//    ce qui pâlit le sable du désert sans l'écrêter.
fn game_tonemap(c_in: vec3<f32>) -> vec3<f32> {
    let c = max(c_in, vec3<f32>(0.001));
    let l = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    let x = 0.4 * log2(l);
    let p = select(4.5, 3.0, x < 0.0);
    let t = 0.5 + 0.5 * x / pow(1.0 + pow(abs(x), p), 1.0 / p);
    var o = clamp(c * (t / l), vec3<f32>(0.0), vec3<f32>(1.0));
    let hi = clamp(x, 0.0, 1.0);
    let d = o - vec3<f32>((o.r + o.g + o.b) / 3.0);
    let warm = (dot(o, vec3<f32>(0.28, 0.22, -0.5)) + 0.5) * hi;
    o = o + 3.0 * warm * dot(d, d) * (vec3<f32>(1.0, 1.0, 0.0) - o);
    return clamp(o + hi * hi * (vec3<f32>(1.0) - o), vec3<f32>(0.0), vec3<f32>(1.0));
}
"#;

/// Part d'une couleur que le bloom diffuse, commune à l'extraction et à l'assemblage (qui la
/// retire de l'image avant d'y ajouter le halo).
const BLOOM_EXCESS: &str = r#"
// Plafond : le disque du soleil (très au-delà de 1) ne doit pas noyer l'image dans un halo
// blanc. Il ramène la couleur entière à l'échelle (et non chaque canal à part) : une lueur
// bleue très vive garde un halo bleu au lieu de virer au blanc.
const BLOOM_CAP: f32 = 16.0;

// ce qui dépasse le seuil `thr`, avec un genou progressif de largeur `knee`
fn bloom_excess(c: vec3<f32>, thr: f32, knee: f32) -> vec3<f32> {
    let m = max(c.r, max(c.g, c.b));
    let b = min(m, BLOOM_CAP);
    var soft = clamp(b - thr + knee, 0.0, 2.0 * knee);
    soft = soft * soft / (4.0 * knee + 1e-4);
    let w = max(soft, b - thr) / max(m, 1e-4);
    return c * max(w, 0.0);
}
"#;

const BLOOM_SHADER: &str = r#"
struct LevelU {
    // xy : texel de la source ; z : seuil ; w : genou
    src: vec4<f32>,
    // xy : texel de la destination ; z : 1 = halo du jeu (toute l'image, sans seuil)
    dst: vec4<f32>,
};
@group(0) @binding(0) var<uniform> lv: LevelU;
@group(0) @binding(1) var t_src: texture_2d<f32>;
@group(0) @binding(2) var s_lin: sampler;

// `extract` : extraction (seuil lu dans `lv.src`, appliqué à chaque lecture comme l'assemblage
// l'applique à chaque pixel)
// Halo du jeu : rgb garde toute l'image (au plafond près), et alpha l'intensité de ce qui dépasse
// le seuil, dont la saleté de l'objectif s'éclaire.
fn tap(uv: vec2<f32>, extract: bool) -> vec4<f32> {
    let c = textureSampleLevel(t_src, s_lin, uv, 0.0);
    if (!extract) { return c; }
    let e = bloom_excess(c.rgb, lv.src.z, lv.src.w);
    let a = max(e.r, max(e.g, e.b));
    if (lv.dst.z < 0.5) { return vec4<f32>(e, a); }
    let m = max(c.r, max(c.g, c.b));
    return vec4<f32>(c.rgb * min(1.0, BLOOM_CAP / max(m, 1e-4)), a);
}

// Réduction de moitié sur 13 lectures (Jimenez, « Next Generation Post Processing in Call of
// Duty: Advanced Warfare ») : chaque lecture bilinéaire moyenne 4 texels, l'ensemble couvre
// 6 × 6 texels de la source. Plus ronde que 4 lectures : pas de carrés ni de pulsation quand
// une petite lumière se déplace d'un pixel.
fn down13(uv: vec2<f32>, extract: bool) -> vec4<f32> {
    let o = lv.src.xy;
    let a = tap(uv + o * vec2<f32>(-2.0, -2.0), extract);
    let b = tap(uv + o * vec2<f32>(0.0, -2.0), extract);
    let c = tap(uv + o * vec2<f32>(2.0, -2.0), extract);
    let d = tap(uv + o * vec2<f32>(-2.0, 0.0), extract);
    let e = tap(uv, extract);
    let f = tap(uv + o * vec2<f32>(2.0, 0.0), extract);
    let g = tap(uv + o * vec2<f32>(-2.0, 2.0), extract);
    let h = tap(uv + o * vec2<f32>(0.0, 2.0), extract);
    let i = tap(uv + o * vec2<f32>(2.0, 2.0), extract);
    let j = tap(uv + o * vec2<f32>(-1.0, -1.0), extract);
    let k = tap(uv + o * vec2<f32>(1.0, -1.0), extract);
    let l = tap(uv + o * vec2<f32>(-1.0, 1.0), extract);
    let m = tap(uv + o * vec2<f32>(1.0, 1.0), extract);
    return e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
}

// extraction de ce qui dépasse le seuil, et première réduction
@fragment
fn fs_prefilter(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return down13(fc.xy * lv.dst.xy, true);
}

@fragment
fn fs_down(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return down13(fc.xy * lv.dst.xy, false);
}

// Remontée : le niveau plus petit, lissé par une tente 3 × 3, est mélangé au niveau de
// destination par le mélange (constante = diffusion, voir `bloom_shape`)
@fragment
fn fs_up(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = fc.xy * lv.dst.xy;
    let o = lv.src.xy;
    var c = textureSampleLevel(t_src, s_lin, uv, 0.0) * 4.0;
    c += (textureSampleLevel(t_src, s_lin, uv + vec2<f32>(-o.x, 0.0), 0.0)
        + textureSampleLevel(t_src, s_lin, uv + vec2<f32>(o.x, 0.0), 0.0)
        + textureSampleLevel(t_src, s_lin, uv + vec2<f32>(0.0, -o.y), 0.0)
        + textureSampleLevel(t_src, s_lin, uv + vec2<f32>(0.0, o.y), 0.0)) * 2.0;
    c += textureSampleLevel(t_src, s_lin, uv + vec2<f32>(-o.x, -o.y), 0.0)
        + textureSampleLevel(t_src, s_lin, uv + vec2<f32>(o.x, -o.y), 0.0)
        + textureSampleLevel(t_src, s_lin, uv + vec2<f32>(-o.x, o.y), 0.0)
        + textureSampleLevel(t_src, s_lin, uv + vec2<f32>(o.x, o.y), 0.0);
    return c / 16.0;
}
"#;

/// Résolution du MSAA : échantillons pondérés par 1 / (1 + luminosité) (Karis).
const RESOLVE_SHADER: &str = r#"
@group(0) @binding(0) var t_ms: texture_multisampled_2d<f32>;
// lumière d'ambiance des échantillons, moyennée avec les mêmes poids que leur couleur
@group(0) @binding(1) var t_ms_amb: texture_multisampled_2d<f32>;
@group(0) @binding(2) var t_ms_normal: texture_multisampled_2d<f32>;

struct Resolved {
    @location(0) color: vec4<f32>,
    @location(1) ambient: vec4<f32>,
    @location(2) normal: vec4<f32>,
};

@fragment
fn fs_resolve(@builtin(position) fc: vec4<f32>) -> Resolved {
    let p = vec2<i32>(fc.xy);
    let n = i32(textureNumSamples(t_ms));
    var sum = vec3<f32>(0.0);
    var amb = vec4<f32>(0.0);
    var normal = vec4<f32>(0.0);
    var wsum = 0.0;
    for (var s = 0; s < n; s++) {
        // borné : la déformation du décor vu à travers un bouclier (`screen_shift`) retire l'image
        // moyenne du pixel à chaque échantillon ; au bord d'une silhouette devant le soleil, un
        // échantillon sombre tombait sous −1, son poids divisait par zéro et le bloom étalait ce
        // pixel invalide en un grand carré noir
        let c = clamp(textureLoad(t_ms, p, s).rgb, vec3<f32>(0.0), vec3<f32>(6.0e4));
        let w = 1.0 / (1.0 + max(c.r, max(c.g, c.b)));
        sum += c * w;
        amb += textureLoad(t_ms_amb, p, s) * w;
        normal += textureLoad(t_ms_normal, p, s) * w;
        wsum += w;
    }
    let k = 1.0 / max(wsum, 1e-6);
    return Resolved(vec4<f32>(sum * k, 1.0), amb * k, normal * k);
}
"#;

/// Image finale sRGB lue par le FXAA et la netteté.
const LDR_INPUT: &str = r#"
@group(0) @binding(1) var t_ldr: texture_2d<f32>;
@group(0) @binding(2) var s_lin: sampler;
"#;

/// FXAA (d'après Timothy Lottes) sur l'image finale : cherche la direction du contour à partir
/// de la luminosité des voisins, puis mélange le long de ce contour. Les zones peu contrastées
/// (textures) ne sont pas touchées.
const FXAA_SHADER: &str = r#"
const SPAN_MAX: f32 = 8.0;
const REDUCE_MUL: f32 = 0.125;
const REDUCE_MIN: f32 = 0.0078125;

// luminosité perceptive (l'image lue est linéaire)
fn lum(c: vec3<f32>) -> f32 {
    return sqrt(dot(c, vec3<f32>(0.299, 0.587, 0.114)));
}

@fragment
fn fs_fxaa(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let inv = 1.0 / pu.size.xy;
    let uv = fc.xy * inv;
    let m = textureSampleLevel(t_ldr, s_lin, uv, 0.0).rgb;
    let nw = lum(textureSampleLevel(t_ldr, s_lin, uv + vec2<f32>(-1.0, -1.0) * inv, 0.0).rgb);
    let ne = lum(textureSampleLevel(t_ldr, s_lin, uv + vec2<f32>(1.0, -1.0) * inv, 0.0).rgb);
    let sw = lum(textureSampleLevel(t_ldr, s_lin, uv + vec2<f32>(-1.0, 1.0) * inv, 0.0).rgb);
    let se = lum(textureSampleLevel(t_ldr, s_lin, uv + vec2<f32>(1.0, 1.0) * inv, 0.0).rgb);
    let lm = lum(m);
    let lo = min(lm, min(min(nw, ne), min(sw, se)));
    let hi = max(lm, max(max(nw, ne), max(sw, se)));
    // contraste trop faible : pas un contour
    if (hi - lo < max(0.0312, hi * 0.125)) { return vec4<f32>(m, 1.0); }
    var dir = vec2<f32>(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    let reduce = max((nw + ne + sw + se) * (0.25 * REDUCE_MUL), REDUCE_MIN);
    let rcp_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * rcp_min, vec2<f32>(-SPAN_MAX), vec2<f32>(SPAN_MAX)) * inv;
    let a = 0.5 * (textureSampleLevel(t_ldr, s_lin, uv + dir * (1.0 / 3.0 - 0.5), 0.0).rgb
        + textureSampleLevel(t_ldr, s_lin, uv + dir * (2.0 / 3.0 - 0.5), 0.0).rgb);
    let b = a * 0.5 + 0.25 * (textureSampleLevel(t_ldr, s_lin, uv - dir * 0.5, 0.0).rgb
        + textureSampleLevel(t_ldr, s_lin, uv + dir * 0.5, 0.0).rgb);
    let lb = lum(b);
    if (lb < lo || lb > hi) { return vec4<f32>(a, 1.0); }
    return vec4<f32>(b, 1.0);
}
"#;

/// Netteté adaptative au contraste (d'après AMD FidelityFX CAS) : renforce l'écart d'un pixel à
/// ses 4 voisins, moins là où le contraste local est déjà fort (pas de halo sur les contours).
/// Même calcul que `sharpen` (côté processeur, pour les exports suréchantillonnés).
const CAS_SHADER: &str = r#"
fn ld(p: vec2<i32>) -> vec3<f32> {
    return textureLoad(t_ldr, clamp(p, vec2<i32>(0), vec2<i32>(pu.size.xy) - 1), 0).rgb;
}

@fragment
fn fs_cas(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(fc.xy);
    let b = ld(p + vec2<i32>(0, -1));
    let d = ld(p + vec2<i32>(-1, 0));
    let e = ld(p);
    let f = ld(p + vec2<i32>(1, 0));
    let h = ld(p + vec2<i32>(0, 1));
    let mn = min(min(min(d, e), min(f, b)), h);
    let mx = max(max(max(d, e), max(f, b)), h);
    let amp = sqrt(clamp(min(mn, 1.0 - mx) / max(mx, vec3<f32>(1e-4)), vec3<f32>(0.0), vec3<f32>(1.0)));
    let w = amp * (-1.0 / mix(8.0, 5.0, clamp(pu.grade3.w, 0.0, 1.0)));
    let o = (b * w + d * w + f * w + h * w + e) / (1.0 + 4.0 * w);
    return vec4<f32>(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;

const COMPOSITE_SHADER: &str = r#"
@group(0) @binding(1) var t_hdr: texture_2d<f32>;
@group(0) @binding(2) var t_bloom: texture_2d<f32>;
@group(0) @binding(3) var t_ao: texture_2d<f32>;
@group(0) @binding(4) var s_lin: sampler;
// tables d'étalonnage du jeu (`colorkey`) : deux tables de 256 × 16 l'une sous l'autre
@group(0) @binding(5) var t_lut: texture_2d<f32>;
// niveau large du bloom (1/16), qui éclaire la saleté de l'objectif
@group(0) @binding(6) var t_dirt_light: texture_2d<f32>;
// masque des reflets du soleil (`fs_flare_mask`, quart de la résolution)
@group(0) @binding(7) var t_flare: texture_2d<f32>;
// lumière d'ambiance de la scène (résolue), que l'occlusion atténue
@group(0) @binding(8) var t_amb: texture_2d<f32>;

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let c1 = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(c1, vec3<f32>(1.0 / 2.4)) - 0.055, c1 * 12.92, c1 <= vec3<f32>(0.0031308));
}
fn from_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

// une table (`row` : 0 ou 1) lue en trilinéaire : bilinéaire dans les tranches de bleu qui
// encadrent la valeur, puis mélange des deux
fn lut_read(s: vec3<f32>, row: f32) -> vec3<f32> {
    let v = clamp(s, vec3<f32>(0.0), vec3<f32>(1.0)) * 15.0;
    let b0 = floor(v.b);
    let b1 = min(b0 + 1.0, 15.0);
    let y = (v.g + 0.5 + row * 16.0) / 32.0;
    let c0 = textureSampleLevel(t_lut, s_lin, vec2<f32>((b0 * 16.0 + v.r + 0.5) / 256.0, y), 0.0).rgb;
    let c1 = textureSampleLevel(t_lut, s_lin, vec2<f32>((b1 * 16.0 + v.r + 0.5) / 256.0, y), 0.0).rgb;
    return mix(c0, c1, v.b - b0);
}

// épaule douce : identité jusqu'à 0,6, puis approche exponentielle du blanc (dérivée continue).
// Les ombres et les tons moyens ne bougent pas : seules les lumières fortes sont adoucies.
fn soft_shoulder(c: vec3<f32>) -> vec3<f32> {
    let t = 0.6;
    let x = max(c - t, vec3<f32>(0.0));
    return min(c, vec3<f32>(t)) + (1.0 - t) * (1.0 - exp(-x / (1.0 - t)));
}

// ACES approché (Narkowicz) : contrasté, assombrit nettement les tons très sombres (une scène
// de nuit demande alors +0,5 à +1 IL)
fn aces(c: vec3<f32>) -> vec3<f32> {
    return clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

// AgX (version minimale de Benjamin Wrensch) : courbe filmique qui désature doucement les
// très hautes lumières au lieu de les faire virer
fn agx(c: vec3<f32>) -> vec3<f32> {
    let inset = mat3x3<f32>(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let outset = mat3x3<f32>(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var v = inset * max(c, vec3<f32>(1e-10));
    v = clamp(log2(v), vec3<f32>(min_ev), vec3<f32>(max_ev));
    v = (v - min_ev) / (max_ev - min_ev);
    let v2 = v * v;
    let v4 = v2 * v2;
    v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
    v = outset * v;
    return pow(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(x: u32, y: u32, seed: u32) -> f32 {
    return f32(pcg(x ^ pcg(y ^ pcg(seed)))) / 4294967295.0;
}
// éclat de la saleté de l'objectif à pleine force
const DIRT_GAIN: f32 = 10.0;
// éclairage de la saleté par le ciel et opacité (`<Dirt SkyStr Alpha>` du ciel d'Indar de 2014)
const DIRT_SKY: f32 = 0.4;
const DIRT_ALPHA: f32 = 0.2;

fn rnd_cell(c: vec2<f32>, seed: u32) -> f32 {
    return rnd(bitcast<u32>(i32(c.x)), bitcast<u32>(i32(c.y)), seed);
}

// Saleté de l'objectif, comme la section `<Lens>` des ciels du jeu : deux couches de disques
// de taille et d'intensité aléatoires (`DirtLayer1`, `DirtLayer2`), rendues granuleuses par un
// bruit (`DirtNoise`). Le bloom l'éclaire (`<Dirt BloomStr>`) : une lumière forte dans le
// champ fait ressortir les cercles. Le ciel aussi (`SkyStr`, shader `LensEffects` du jeu) : la
// saleté prend la lumière du ciel dans la direction du regard × `SkyStr` (0,4), posée sur l'image
// avec l'opacité saleté × `Alpha` (0,2) ; les cercles restent ainsi visibles dans le noir (plus
// clairs) et sur un sol très clair (plus sombres). Le jeu lit sa sonde du ciel aux quatre coins de
// l'écran et interpole entre eux ; le studio lit la lumière du ciel (harmoniques sphériques) aux
// mêmes coins. `p` : position dans l'image entière, sa hauteur valant 1 (mêmes cercles dans une
// tuile, un aperçu ou un export).

// une couche : au plus un disque par case (`density` : probabilité), rayon au plus une case
fn dirt_layer(p: vec2<f32>, cell: f32, rmin: f32, rmax: f32, smin: f32, smax: f32, density: f32, seed: u32) -> f32 {
    let base = floor(p / cell);
    var sum = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = base + vec2<f32>(f32(i), f32(j));
            if (rnd_cell(c, seed) > density) { continue; }
            let centre = (c + vec2<f32>(rnd_cell(c, seed + 1u), rnd_cell(c, seed + 2u))) * cell;
            let r = mix(rmin, rmax, rnd_cell(c, seed + 3u));
            let d = length(p - centre) / r;
            // disque à bord doux, un peu plus clair sur son pourtour (comme un bokeh)
            let disc = (1.0 - smoothstep(0.8, 1.0, d)) * (0.7 + 0.3 * smoothstep(0.3, 0.92, d));
            sum += mix(smin, smax, rnd_cell(c, seed + 4u)) * disc;
        }
    }
    return sum;
}

fn value_noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = rnd_cell(i, seed);
    let b = rnd_cell(i + vec2<f32>(1.0, 0.0), seed);
    let c = rnd_cell(i + vec2<f32>(0.0, 1.0), seed);
    let d = rnd_cell(i + vec2<f32>(1.0, 1.0), seed);
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn lens_dirt(p: vec2<f32>) -> f32 {
    // grands cercles (`DirtLayer1` : tailles 1 à 3, forces 0,1 à 0,4), petits points
    // (`DirtLayer2` : tailles 0,01 à 1, forces 0,07 à 0,2, densité 0,9)
    let d = dirt_layer(p, 0.2, 0.025, 0.075, 0.1, 0.4, 1.0, 1013u)
        + dirt_layer(p, 0.06, 0.003, 0.03, 0.07, 0.2, 0.9, 2027u);
    // grain : taches fines et marbrure plus large
    let n = value_noise(p * 180.0, 3041u) * 0.6 + value_noise(p * 24.0, 4057u) * 0.4;
    return d * (0.45 + 1.1 * n);
}

// Visière de casque bombée : la saleté est posée sur une bulle (calotte sphérique de rayon R)
// vue de l'intérieur, centrée sur l'image. Un point de l'écran à la distance r du centre
// correspond sur la bulle à l'arc R·asin(r/R) : vers les bords, la surface est vue de biais, les
// cercles s'y aplatissent dans le sens du rayon et accrochent davantage la lumière (incidence
// rasante). `q` : position depuis le centre (hauteur de l'image = 1), `corner` : distance du
// coin, `curve` : bombé (0 plat, 1 : les coins presque rasants). Rend la position sur la bulle
// et le renfort de lumière.
fn visor(q: vec2<f32>, corner: f32, curve: f32) -> vec3<f32> {
    let r = length(q);
    if (curve <= 0.0 || r < 1e-5) { return vec3<f32>(q, 1.0); }
    // sinus de l'incidence dans les coins : 0,2 (presque plat) à 0,99 (rasant)
    let big_r = corner / mix(0.2, 0.99, clamp(curve, 0.0, 1.0));
    let s = min(r / big_r, 0.995);
    let cos_i = sqrt(1.0 - s * s);
    return vec3<f32>(q * (big_r * asin(s) / r), 1.0 + 1.5 * (1.0 - cos_i));
}

// L'image entière (`pu.frame` : origine de la cible dans l'image et taille de l'image) et la
// cible (`pu.size`, marge d'export comprise) : un point de l'image entière (uv, v vers le bas)
// en NDC de la cible, et la direction du regard qui y passe
fn full_to_ndc(u: vec2<f32>) -> vec2<f32> {
    let t = (u * pu.frame.zw - pu.frame.xy) / pu.size.xy;
    return vec2<f32>(t.x * 2.0 - 1.0, 1.0 - t.y * 2.0);
}
fn view_ray(ndc: vec2<f32>) -> vec3<f32> {
    let w = pu.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    return normalize(w.xyz / w.w - pu.eye.xyz);
}

// Reflets du soleil (shader `flare` du jeu, décompilé). Coordonnées du jeu : l'image entière sur
// 0..1, y vers le haut (`pix`), le soleil projeté en coordonnées homogènes (w : cosinus de son
// angle à l'axe de visée, comme le jeu qui projette sa direction). P = soleil − `g_flareZoom` ×
// (pixel − soleil), en homogène, puis ses x et y échangés ; le pas est (1 − P − pixel.yx) ×
// (−1/4, 1/4). Le jeu lit douze fois le masque depuis 1 − pixel, aux pas i + (2 × bruit − 6),
// pesés en triangle (1 − |(i + 0,5) / 6 − 1|) et moyennés ; × `g_flareColor` et × son opacité,
// 1 − cos⁴ de l'angle au centre de l'image. Ses douze lectures recopient douze fois le bord du
// ciel, et son bruit (`noise.dds` lu sur 512 × la tangente de l'angle au centre) les change
// d'anneau en anneau : des cercles nets sur toute l'image. Ici : `FLARE_TAPS` lectures sur la
// même plage, même triangle, au décalage moyen du bruit (−5 pas) : la limite continue du
// même filtre. Le masque est lu comme dans le jeu : ces coordonnées y vers le haut tombent sur
// une texture dont v descend, u en miroir une fois, v bornée.
fn sun_flare(fc: vec2<f32>) -> vec3<f32> {
    let fu = (fc + pu.frame.xy) / pu.frame.zw;
    let pix = vec2<f32>(fu.x, 1.0 - fu.y);
    let sc = pu.view_proj * vec4<f32>(pu.sun.xyz, 0.0);
    // NDC de la cible → image entière, y vers le haut (homogène)
    let hx = ((sc.x + sc.w) * 0.5 * pu.size.x + pu.frame.x * sc.w) / pu.frame.z;
    let hy = sc.w - ((sc.w - sc.y) * 0.5 * pu.size.y + pu.frame.y * sc.w) / pu.frame.w;
    let sun = vec3<f32>(hx, hy, sc.w);
    let r = sun - pu.flare.y * (vec3<f32>(pix, 1.0) - sun);
    if (abs(r.z) < 1e-6) { return vec3<f32>(0.0); }
    let p = r.yx / r.z;
    let stp = (vec2<f32>(1.0) - p - pix.yx) * vec2<f32>(-0.25, 0.25);
    let cs = clamp(dot(view_ray(full_to_ndc(fu)), view_ray(full_to_ndc(vec2<f32>(0.5)))), 1e-3, 1.0);
    let start = vec2<f32>(1.0) - pix - 5.0 * stp;
    var acc = vec3<f32>(0.0);
    for (var i = 0; i < FLARE_TAPS; i++) {
        // position sur les douze pas du jeu (centres des pas : 0,5 à 11,5)
        let fi = (f32(i) + 0.5) / f32(FLARE_TAPS) * 12.0;
        let w = (1.0 - abs(fi / 6.0 - 1.0)) * 12.0 / f32(FLARE_TAPS);
        let q = start + (fi - 0.5) * stp;
        // miroir une fois en u, v bornée (image entière), puis dans la cible
        var m = vec2<f32>(min(abs(q.x), 1.0), clamp(q.y, 0.0, 1.0));
        m = (m * pu.frame.zw - pu.frame.xy) / pu.size.xy;
        acc += w * textureSampleLevel(t_flare, s_lin, m, 0.0).rgb / 12.0;
    }
    let c2 = cs * cs;
    return acc * pu.flare_color.rgb * (1.0 - c2 * c2);
}

const FLARE_TAPS: i32 = 32;

// Vignettage du jeu (`g_enableVignette` de son `tonemap.fx`, 2019 comme 2026) : la lumière perd
// jusqu'aux trois quarts dans les coins, avant la courbe des tons. Le shader croise les axes (la
// hauteur est pesée par la largeur de l'image, et l'inverse) : le haut et le bas s'assombrissent
// donc bien plus que les côtés, ce que montrent les captures. `uv` : sur l'image entière.
fn game_vignette(uv: vec2<f32>, size: vec2<f32>, strength: f32) -> f32 {
    let p = (uv * 2.0 - 1.0) * size.yx;
    return 1.0 - 0.75 * strength * min(dot(p, p) / dot(size, size), 1.0);
}

// décalage du halo rouge et bleu du jeu (part de la hauteur), calé sur une capture d'Esamir : plus
// grand, un liseré vert absent du jeu apparaît au bout des lampes jaunes
const BLOOM_SHIFT: f32 = 0.0004;

// part d'un niveau du halo qui dépasse le seuil : tout avec le halo du studio ; avec celui du jeu,
// sa teinte, bleuie comme dans le jeu (`LensEffects`), à l'intensité gardée dans alpha
fn bright_part(b: vec4<f32>) -> vec3<f32> {
    if (pu.sun.w < 0.5) { return b.rgb; }
    let c = b.rgb * vec3<f32>(0.31, 0.93, 1.0);
    return c * b.a / max(max(c.r, max(c.g, c.b)), 1e-4);
}

@fragment
fn fs_composite(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = fc.xy / pu.size.xy;
    var c = textureLoad(t_hdr, vec2<i32>(fc.xy), 0).rgb;
    // l'occlusion est déjà appliquée par la profondeur de champ ou le flou de mouvement
    if (pu.dof.x < 0.5) { c = occluded(c, textureLoad(t_amb, vec2<i32>(fc.xy), 0).rgb, uv); }
    let bloom4 = textureSampleLevel(t_bloom, s_lin, uv, 0.0);
    let bloom = bloom4.rgb;
    // Un pixel ne s'éclaire pas de son propre halo : on lui retire la part du halo qui vient de
    // lui-même (au plus ce qui dépasse le seuil chez lui). Une grande zone claire (ciel autour du
    // soleil, lueur toute proche), dont le halo vaut à peu près son propre excès, ne blanchit
    // donc pas : seuls ses bords débordent. Une petite lumière, dont le halo étalé est bien plus
    // faible que son cœur, garde ce cœur intact et s'entoure du halo entier.
    if (pu.flare_color.w > 0.0) {
        // halo du jeu : l'image entière floutée, mêlée à la nette pour une petite part. La nette
        // s'efface d'autant là où elle est claire (jamais dans le noir).
        let m = max(c.r, max(c.g, c.b)) * pu.game.z;
        // Le flou se décale vers les bords de l'image : vers le centre pour le rouge, vers
        // l'extérieur pour le bleu, le vert à moitié de chaque côté.
        let fu = (fc.xy + pu.frame.xy) / pu.frame.zw;
        let d = fu * 2.0 - 1.0;
        let shift = (0.5 - fu) * (8.0 * dot(d, d) * BLOOM_SHIFT * pu.frame.w) / pu.size.xy;
        let red = textureSampleLevel(t_bloom, s_lin, uv - shift, 0.0).rgb;
        let blue = textureSampleLevel(t_bloom, s_lin, uv + shift, 0.0).rgb;
        let halo = vec3<f32>(red.r, 0.5 * (red.g + blue.g), blue.b);
        c = c * (1.0 - (1.0 - exp(-m)) * pu.flare_color.w) + halo * pu.flare_color.w;
    } else if (pu.params.z > 0.0) {
        let e = bloom_excess(c, pu.params.w, max(pu.params.w * 0.5, 0.05));
        c = c + bloom * pu.params.z - min(e, bloom) * min(pu.params.z, 1.0);
    }
    if (pu.lens.x > 0.0) {
        let h = max(pu.frame.w, 1.0);
        let q = (fc.xy + pu.frame.xy - pu.frame.zw * 0.5) / h;
        let v = visor(q, length(pu.frame.zw * 0.5) / h, pu.lens.w);
        // halo large surtout, plus un peu du proche (cercles plus vifs près de la lumière)
        let light = bright_part(textureSampleLevel(t_dirt_light, s_lin, uv, 0.0)) * pu.lens.z + bright_part(bloom4) * pu.lens.y * 0.25;
        let dirt = lens_dirt(v.xy) * v.z;
        c = c + light * dirt * pu.lens.x * DIRT_GAIN;
        let fu = clamp((fc.xy + pu.frame.xy) / pu.frame.zw, vec2<f32>(0.0), vec2<f32>(1.0));
        let sky = mix(mix(pu.dirt_sky[0].rgb, pu.dirt_sky[1].rgb, fu.x), mix(pu.dirt_sky[2].rgb, pu.dirt_sky[3].rgb, fu.x), fu.y);
        c = mix(c, sky * DIRT_SKY, clamp(dirt * DIRT_ALPHA, 0.0, 1.0) * pu.lens.x);
    }
    if (pu.flare.x > 0.5) {
        c = c + sun_flare(fc.xy);
    }

    // étalonnage : exposition et balance des blancs en lumière linéaire, puis rendu des tons
    c = max(c * pu.grade.x * pu.grade2.rgb, vec3<f32>(0.0));
    if (pu.game.x > 0.5) {
        // comme le jeu : lumière divisée par le point blanc de l'heure (`game.z` : la ramène aux
        // unités du jeu, puis la divise), sa courbe, puis la table d'étalonnage de l'heure, sur
        // l'image encodée sRGB
        c = game_tonemap(c * pu.game.z * game_vignette((fc.xy + pu.frame.xy) / pu.frame.zw, pu.frame.zw, pu.grade2.w));
        if (pu.game.w > 0.5) {
            let s = to_srgb(c);
            c = from_srgb(mix(lut_read(s, 0.0), lut_read(s, 1.0), pu.game.y));
        }
    } else {
        let tm = i32(pu.grade.w + 0.5);
        if (tm == 1) { c = aces(c); } else if (tm == 2) { c = agx(c); } else if (tm == 3) { c = soft_shoulder(c); }
    }
    // contraste autour du gris moyen (0,18), puis saturation
    c = 0.18 * pow(c / 0.18, vec3<f32>(pu.grade.y));
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = max(mix(vec3<f32>(l), c, pu.grade.z), vec3<f32>(0.0));

    // vignettage, sur l'image entière (une tuile n'en est qu'une partie)
    let full = fc.xy + pu.frame.xy;
    let aspect = pu.frame.z / max(pu.frame.w, 1.0);
    let d = (full / pu.frame.zw - 0.5) * vec2<f32>(aspect, 1.0);
    let r = length(d) / length(vec2<f32>(aspect, 1.0) * 0.5);
    // (celui du jeu, avec sa courbe, est déjà passé : voir `game_vignette`)
    if (pu.game.x < 0.5) { c = c * (1.0 - pu.grade2.w * 0.85 * smoothstep(0.3, 1.15, r)); }

    // grain : un tirage par pixel de l'image exportée, plus présent dans les tons moyens
    if (pu.grade3.x > 0.0) {
        let cell = vec2<u32>(max(floor(full / max(pu.grade3.y, 1.0)), vec2<f32>(0.0)));
        let seed = u32(pu.grade3.z);
        let n = rnd(cell.x, cell.y, seed) + rnd(cell.x, cell.y, seed + 7919u) - 1.0;
        c = max(c * (1.0 + n * pu.grade3.x * 0.35) + n * pu.grade3.x * 0.004, vec3<f32>(0.0));
    }
    return vec4<f32>(c, 1.0);
}
"#;

/// Rendu des tons (« tone mapping ») : comment les lumières au-delà du blanc sont ramenées à
/// l'écran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToneMap {
    /// écrêtage à 1 (rendu d'origine du studio)
    #[default]
    Clip,
    /// ombres et tons moyens intacts, hautes lumières ramenées en douceur vers le blanc
    Soft,
    /// courbe filmique contrastée
    Aces,
    /// courbe filmique douce, hautes lumières désaturées
    Agx,
}

impl ToneMap {
    pub const ALL: [Self; 4] = [Self::Clip, Self::Soft, Self::Aces, Self::Agx];

    pub fn label(self) -> &'static str {
        match self {
            Self::Clip => tr!("Aucun (écrêtage)", "None (clipping)"),
            Self::Soft => tr!("Filmique doux (hautes lumières)", "Soft filmic (highlights)"),
            Self::Aces => tr!("Filmique ACES (contrasté)", "ACES filmic (contrasty)"),
            Self::Agx => tr!("Filmique AgX (doux)", "AgX filmic (soft)"),
        }
    }

    fn index(self) -> f32 {
        match self {
            Self::Clip => 0.0,
            Self::Aces => 1.0,
            Self::Agx => 2.0,
            Self::Soft => 3.0,
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "aucun" | "clip" | "none" => Some(Self::Clip),
            "doux" | "soft" => Some(Self::Soft),
            "aces" => Some(Self::Aces),
            "agx" => Some(Self::Agx),
            _ => None,
        }
    }
}

/// Post-traitement artistique d'un projet : étalonnage, profondeur de champ, netteté. Les
/// valeurs par défaut laissent l'image telle quelle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PostFx {
    /// exposition (diaphragmes : +1 = deux fois plus clair)
    pub exposure: f32,
    pub tonemap: ToneMap,
    /// rendu des tons et étalonnage du jeu, selon l'heure du ciel de la carte (point blanc de
    /// `<Exposure>`, tables `<ColorGrading>`) : remplace `tonemap`
    pub game_grading: bool,
    /// contraste (1 = neutre)
    pub contrast: f32,
    /// saturation (1 = neutre, 0 = noir et blanc)
    pub saturation: f32,
    /// température (−1 froid, bleu ; +1 chaud, orangé)
    pub temperature: f32,
    /// teinte (−1 vert, +1 magenta)
    pub tint: f32,
    /// assombrissement des bords (0 à 1)
    pub vignette: f32,
    /// grain de pellicule (0 à 1)
    pub grain: f32,
    /// netteté (0 à 1)
    pub sharpen: f32,
    /// saleté de l'objectif (0 à 1) : cercles que les lumières fortes font apparaître
    pub lens_dirt: f32,
    /// bombé de la visière qui porte cette saleté (0 plat, 1 très bombé) : effet de casque
    pub lens_curve: f32,
    /// reflets du soleil dans l'objectif (0 à 1), d'après les shaders `SkyMask` et `flare` du jeu
    /// (que le jeu laisse éteints : leur couleur, `FlareColor`, vaut 0)
    pub sun_flare: f32,
    /// grossissement des reflets (`g_flareZoom` du jeu ; sa valeur dans le jeu est inconnue)
    pub flare_zoom: f32,
    /// profondeur de champ
    pub dof: bool,
    /// mise au point sur la cible de la caméra (sinon : `focus`)
    pub focus_auto: bool,
    /// distance de mise au point (m)
    pub focus: f32,
    /// flou de l'arrière-plan lointain, en % de la hauteur de l'image
    pub blur: f32,
    /// flou de mouvement (0 = aucun ; 1 = celui du jeu, pose d'une image à 60 images/s ; 2 : pose
    /// double)
    pub motion_blur: f32,
}

impl Default for PostFx {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            tonemap: ToneMap::Clip,
            game_grading: false,
            contrast: 1.0,
            saturation: 1.0,
            temperature: 0.0,
            tint: 0.0,
            vignette: 0.0,
            grain: 0.0,
            sharpen: 0.0,
            lens_dirt: 0.0,
            lens_curve: 0.9,
            sun_flare: 0.0,
            flare_zoom: FLARE_ZOOM,
            dof: false,
            focus_auto: true,
            focus: 5.0,
            blur: 1.0,
            motion_blur: 0.0,
        }
    }
}

impl PostFx {
    /// Rendu « cinéma » : hautes lumières adoucies, un peu de contraste, vignettage, grain et
    /// netteté. Les ombres restent lisibles (scènes de nuit).
    pub fn cinema() -> Self {
        Self {
            tonemap: ToneMap::Soft,
            contrast: 1.06,
            saturation: 1.1,
            vignette: 0.3,
            grain: 0.12,
            sharpen: 0.45,
            ..Self::default()
        }
    }

    /// Rendu « jeu » : le rendu des tons et l'étalonnage du jeu à l'heure du ciel de la carte
    /// (`game_grading`), à utiliser avec le ciel, le brouillard et le voile de la carte. Le
    /// contraste, la saturation et la teinte restent neutres : ils compensaient le Reinhard qui
    /// tenait lieu de la courbe du jeu avant qu'on la lise dans son shader. Les +0,8 IL viennent
    /// de captures d'Indar du serveur live : l'échelle entre la lumière du studio et celle du jeu
    /// n'est pas encore connue pour toutes les sources (ciel, lampes). Le vignettage est
    /// celui du jeu (`game_vignette`) ; pas de grain, absent du jeu.
    pub fn game() -> Self {
        Self { exposure: 0.8, game_grading: true, vignette: 1.0, ..Self::default() }
    }

    /// Multiplicateurs de la balance des blancs (luminosité conservée).
    fn white_balance(&self) -> [f32; 3] {
        let t = self.temperature.clamp(-1.0, 1.0) * 0.25;
        let g = self.tint.clamp(-1.0, 1.0) * 0.15;
        let c = [1.0 + t, 1.0 - g, 1.0 - t];
        let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        [c[0] / l, c[1] / l, c[2] / l]
    }
}

/// Occlusion ambiante réglée par le ciel d'une carte (`<Post><AmbientOcclusion>`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyAo {
    /// poids des lectures proches (`a_fAOSharpness`)
    pub sharpness: f32,
    /// taille du disque, part de la hauteur de l'image (`a_fAOSize`)
    pub size: f32,
    /// exposant (`g_strength`)
    pub strength: f32,
}

/// Défauts du shader du jeu, sans ciel de carte.
const NO_SKY_AO: SkyAo = SkyAo { sharpness: 1.5, size: AO_SIZE_MAX, strength: 1.0 };

/// Réglages du post-traitement pour une image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostSettings {
    /// force de l'occlusion ambiante (0 = désactivée)
    pub ao: f32,
    /// taille du disque de l'occlusion, part de la hauteur de l'image (`a_fAOSize` du jeu, 1/8
    /// au plus)
    pub ao_size: f32,
    /// occlusion du ciel de la carte : `ao` et `ao_size` en deviennent des parts (1 = comme le jeu)
    pub sky_ao: Option<SkyAo>,
    /// force des reflets d'écran (0 = désactivés, 1 = comme le jeu)
    pub ssr: f32,
    /// force du bloom (0 = désactivé)
    pub bloom: f32,
    /// luminosité à partir de laquelle une zone brille
    pub bloom_threshold: f32,
    /// force du halo du ciel de la carte, à l'heure du ciel : avec l'étalonnage du jeu, le halo
    /// suit alors la loi du jeu, et `bloom` en devient une part (1 = comme le jeu)
    pub sky_bloom: Option<f32>,
    /// FXAA sur l'image finale
    pub fxaa: bool,
    /// étalonnage, profondeur de champ et netteté du projet
    pub fx: PostFx,
    /// distance de mise au point (m), déjà choisie (cible de la caméra ou réglage du projet)
    pub focus: f32,
    /// netteté appliquée ici ; coupée quand l'export la fait après réduction (`sharpen`)
    pub gpu_sharpen: bool,
    /// image entière dont la cible est une tuile : origine de la tuile et taille de l'image
    /// (pixels de rendu) ; `None` : la cible est l'image entière
    pub frame: Option<[f32; 4]>,
    /// taille d'un grain (pixels de rendu) : le suréchantillonnage d'un export
    pub grain_cell: f32,
    /// graine du grain (change à chaque image d'une vidéo)
    pub seed: f32,
    /// rayon maximal du flou de profondeur de champ (pixels de rendu ; marge des tuiles)
    pub max_coc: f32,
    /// photo par tuiles : projection de l'image entière et taille de sa version réduite, dont la
    /// profondeur (liée par [`PostTargets::set_ao_guide`]) sert à l'occlusion hors de la tuile
    pub ao_guide: Option<(Mat4, [u32; 2])>,
    /// étalonnage du jeu (`PostFx::game_grading`) : point blanc de la carte à l'heure du ciel,
    /// tables d'étalonnage chargées (`Post::set_luts`) et part de la seconde
    pub white_point: f32,
    pub luts: bool,
    pub lut_mix: f32,
    /// soleil : direction (monde, vers lui) et lumière (linéaire, unités du studio), pour ses
    /// reflets dans l'objectif
    pub sun_dir: [f32; 3],
    pub sun_color: [f32; 3],
    /// lumière du ciel (harmoniques sphériques de `environment::sh_basis`, déjà × l'intensité)
    /// et rotation du panorama autour de la verticale (radians), pour la saleté de l'objectif
    pub sky_sh: Option<([[f32; 4]; 9], f32)>,
    /// flou de mouvement : projection de la caméra au début de la pose (sinon celle de l'image :
    /// seuls les acteurs bougent)
    pub prev_vp: Option<Mat4>,
}

impl Default for PostSettings {
    fn default() -> Self {
        Self {
            ao: 0.0,
            ao_size: AO_SIZE_MAX,
            sky_ao: None,
            ssr: 0.0,
            bloom: 0.0,
            bloom_threshold: 1.0,
            sky_bloom: None,
            fxaa: false,
            fx: PostFx::default(),
            focus: 5.0,
            gpu_sharpen: true,
            frame: None,
            grain_cell: 1.0,
            seed: 0.0,
            max_coc: 256.0,
            ao_guide: None,
            white_point: DEFAULT_WHITE_POINT,
            luts: false,
            lut_mix: 0.0,
            sun_dir: [0.0, 1.0, 0.0],
            sun_color: [1.0; 3],
            sky_sh: None,
            prev_vp: None,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    params: [f32; 4],
    size: [f32; 4],
    frame: [f32; 4],
    grade: [f32; 4],
    grade2: [f32; 4],
    grade3: [f32; 4],
    dof: [f32; 4],
    full_vp: [[f32; 4]; 4],
    full_inv: [[f32; 4]; 4],
    guide: [f32; 4],
    game: [f32; 4],
    lens: [f32; 4],
    flare: [f32; 4],
    flare_color: [f32; 4],
    sun: [f32; 4],
    dirt_sky: [[f32; 4]; 4],
    prev_vp: [[f32; 4]; 4],
    motion: [f32; 4],
    ssr: [f32; 4],
}

/// Pipelines et dispositions du post-traitement (partagés par toutes les cibles).
pub struct Post {
    samples: u32,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// tables d'étalonnage du jeu (deux de 256 × 16, l'une sous l'autre), réécrites selon l'heure
    lut: wgpu::Texture,
    lut_view: wgpu::TextureView,
    ssao_layout: wgpu::BindGroupLayout,
    ao_full: wgpu::RenderPipeline,
    ao_full_layout: wgpu::BindGroupLayout,
    ssr_layout: wgpu::BindGroupLayout,
    ssr_add_layout: wgpu::BindGroupLayout,
    ssr: wgpu::RenderPipeline,
    ssr_add: wgpu::RenderPipeline,
    dof_layout: wgpu::BindGroupLayout,
    bloom_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    resolve_layout: wgpu::BindGroupLayout,
    /// image finale lue par le FXAA et la netteté
    ldr_layout: wgpu::BindGroupLayout,
    ssao: wgpu::RenderPipeline,
    dof: wgpu::RenderPipeline,
    /// lissage du flou (grain des petites lumières)
    dof_smooth: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    fxaa: wgpu::RenderPipeline,
    cas: wgpu::RenderPipeline,
    /// format de l'image finale (et des images intermédiaires avant FXAA et netteté)
    final_format: wgpu::TextureFormat,
    prefilter: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    /// masque des reflets du soleil (mise en page de la profondeur de champ)
    flare_mask: wgpu::RenderPipeline,
    /// flou de mouvement : mise en page de la profondeur de champ plus les vitesses des acteurs
    motion_layout: wgpu::BindGroupLayout,
    motion: wgpu::RenderPipeline,
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, sample_type: wgpu::TextureSampleType, multisampled: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    source: String,
    layout: &wgpu::BindGroupLayout,
    entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    fullscreen_pipeline_to(device, label, source, layout, entry, &[format], blend)
}

/// Comme [`fullscreen_pipeline`], vers plusieurs cibles (mêmes mélanges).
fn fullscreen_pipeline_to(
    device: &wgpu::Device,
    label: &str,
    source: String,
    layout: &wgpu::BindGroupLayout,
    entry: &str,
    formats: &[wgpu::TextureFormat],
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let targets: Vec<_> =
        formats.iter().map(|&format| Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })).collect();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[layout],
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_full"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

impl Post {
    pub fn new(device: &wgpu::Device, samples: u32, final_format: wgpu::TextureFormat) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post"),
            size: std::mem::size_of::<PostUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[uniform_entry(0), texture_entry(1, float, false), sampler_entry(2)],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, float, false),
                texture_entry(2, float, false),
                texture_entry(3, float, false),
                sampler_entry(4),
                texture_entry(5, float, false),
                texture_entry(6, float, false),
                texture_entry(7, float, false),
                texture_entry(8, float, false),
            ],
        });
        let lut =device.create_texture(&wgpu::TextureDescriptor {
            label: Some("colorkey"),
            size: wgpu::Extent3d { width: LUT_W, height: LUT_H * 2, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let lut_view = lut.create_view(&Default::default());
        let bloom_src = format!("{FULLSCREEN}{BLOOM_EXCESS}{BLOOM_SHADER}");
        // remontée : niveau ← mix(niveau, plus petit lissé, constante de mélange)
        let scatter = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let prefilter =
            fullscreen_pipeline(device, "bloom_prefilter", bloom_src.clone(), &bloom_layout, "fs_prefilter", HDR_FORMAT, None);
        let down = fullscreen_pipeline(device, "bloom_down", bloom_src.clone(), &bloom_layout, "fs_down", HDR_FORMAT, None);
        let up = fullscreen_pipeline(device, "bloom_up", bloom_src, &bloom_layout, "fs_up", HDR_FORMAT, Some(scatter));
        let composite = fullscreen_pipeline(
            device,
            "composite",
            format!("{FULLSCREEN}{POST_UNIFORM}{BLOOM_EXCESS}{GAME_TONEMAP}{COMPOSITE_SHADER}{AO_READ}"),
            &composite_layout,
            "fs_composite",
            final_format,
            None,
        );
        let (ssao_layout, ssao) = Self::ssao_pipeline(device, samples);
        let ao_full_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ao_full"),
            entries: &[uniform_entry(0), texture_entry(1, float, false), texture_entry(2, float, false)],
        });
        let ao_full = fullscreen_pipeline(
            device,
            "ao_full",
            format!("{FULLSCREEN}{POST_UNIFORM}{AO_CODE}{AO_FULL_SHADER}"),
            &ao_full_layout,
            "fs_ao_full",
            AO_FORMAT,
            None,
        );
        let (ssr_layout, ssr) = Self::ssr_pipeline(device, samples);
        let ssr_add_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssr_add"),
            entries: &[uniform_entry(0), texture_entry(1, float, false), texture_entry(2, float, false), sampler_entry(3), texture_entry(4, float, false)],
        });
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let ssr_add = fullscreen_pipeline(
            device,
            "ssr_add",
            format!("{FULLSCREEN}{POST_UNIFORM}{SSR_WEIGHT}{SSR_ADD_SHADER}"),
            &ssr_add_layout,
            "fs_ssr_add",
            HDR_FORMAT,
            Some(wgpu::BlendState { color: add, alpha: add }),
        );
        let (dof_layout, dof, dof_smooth, flare_mask) = Self::dof_pipeline(device, samples);
        let (motion_layout, motion) = Self::motion_pipeline(device, samples);
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("msaa_resolve"),
            entries: &[
                texture_entry(0, wgpu::TextureSampleType::Float { filterable: false }, true),
                texture_entry(1, wgpu::TextureSampleType::Float { filterable: false }, true),
                texture_entry(2, wgpu::TextureSampleType::Float { filterable: false }, true),
            ],
        });
        let resolve = fullscreen_pipeline_to(
            device,
            "msaa_resolve",
            format!("{FULLSCREEN}{RESOLVE_SHADER}"),
            &resolve_layout,
            "fs_resolve",
            &[HDR_FORMAT, HDR_FORMAT, NORMAL_FORMAT],
            None,
        );
        let ldr_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ldr"),
            entries: &[uniform_entry(0), texture_entry(1, float, false), sampler_entry(2)],
        });
        let fxaa = fullscreen_pipeline(
            device,
            "fxaa",
            format!("{FULLSCREEN}{POST_UNIFORM}{LDR_INPUT}{FXAA_SHADER}"),
            &ldr_layout,
            "fs_fxaa",
            final_format,
            None,
        );
        let cas = fullscreen_pipeline(
            device,
            "cas",
            format!("{FULLSCREEN}{POST_UNIFORM}{LDR_INPUT}{CAS_SHADER}"),
            &ldr_layout,
            "fs_cas",
            final_format,
            None,
        );
        Self {
            samples,
            uniform,
            sampler,
            lut,
            lut_view,
            ssao_layout,
            ao_full,
            ao_full_layout,
            ssr_layout,
            ssr_add_layout,
            ssr,
            ssr_add,
            dof_layout,
            bloom_layout,
            composite_layout,
            resolve_layout,
            ldr_layout,
            ssao,
            dof,
            dof_smooth,
            resolve,
            fxaa,
            cas,
            final_format,
            prefilter,
            down,
            up,
            composite,
            flare_mask,
            motion_layout,
            motion,
        }
    }

    fn depth_type(samples: u32) -> &'static str {
        if samples > 1 { "texture_depth_multisampled_2d" } else { "texture_depth_2d" }
    }

    /// La lecture de la profondeur dépend de l'anticrénelage (texture multiéchantillonnée ou non).
    fn ssao_pipeline(device: &wgpu::Device, samples: u32) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssao"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, wgpu::TextureSampleType::Depth, samples > 1),
                texture_entry(2, wgpu::TextureSampleType::Depth, samples > 1),
                texture_entry(3, wgpu::TextureSampleType::Float { filterable: true }, false),
            ],
        });
        let src = format!("{FULLSCREEN}{POST_UNIFORM}{}{AO_CODE}{SSAO_SHADER}", DEPTH_READ.replace("DEPTH_TYPE", Self::depth_type(samples)));
        let pipeline = fullscreen_pipeline(device, "ssao", src, &layout, "fs_ssao", AO_HALF_FORMAT, None);
        (layout, pipeline)
    }

    /// Reflets d'écran : même dépendance à l'anticrénelage que l'occlusion.
    fn ssr_pipeline(device: &wgpu::Device, samples: u32) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssr"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, wgpu::TextureSampleType::Depth, samples > 1),
                texture_entry(2, wgpu::TextureSampleType::Depth, samples > 1),
                texture_entry(3, float, false),
                texture_entry(4, float, false),
                texture_entry(5, float, false),
                sampler_entry(6),
                texture_entry(7, float, false),
            ],
        });
        let depth = DEPTH_READ.replace("DEPTH_TYPE", Self::depth_type(samples));
        let src = format!("{FULLSCREEN}{POST_UNIFORM}{depth}{SSR_WEIGHT}{SSR_SHADER}");
        let pipeline = fullscreen_pipeline(device, "ssr", src, &layout, "fs_ssr", HDR_FORMAT, None);
        (layout, pipeline)
    }

    /// Profondeur de champ : même dépendance à l'anticrénelage que l'occlusion.
    fn dof_pipeline(
        device: &wgpu::Device,
        samples: u32,
    ) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline, wgpu::RenderPipeline, wgpu::RenderPipeline) {
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dof"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, float, false),
                texture_entry(2, float, false),
                texture_entry(3, wgpu::TextureSampleType::Depth, samples > 1),
                sampler_entry(4),
                texture_entry(5, float, false),
            ],
        });
        let src = format!(
            "{FULLSCREEN}{POST_UNIFORM}{}{AO_READ}",
            DOF_SHADER
                .replace("DEPTH_TYPE", Self::depth_type(samples))
                .replace("DEPTH_SAMPLES", &samples.max(1).to_string())
        );
        let pipeline = fullscreen_pipeline(device, "dof", src.clone(), &layout, "fs_dof", HDR_FORMAT, None);
        let smooth = fullscreen_pipeline(device, "dof_smooth", src, &layout, "fs_dof_smooth", HDR_FORMAT, None);
        let mask_src = format!("{FULLSCREEN}{POST_UNIFORM}{}", FLARE_MASK_SHADER.replace("DEPTH_TYPE", Self::depth_type(samples)));
        let flare_mask = fullscreen_pipeline(device, "flare_mask", mask_src, &layout, "fs_flare_mask", HDR_FORMAT, None);
        (layout, pipeline, smooth, flare_mask)
    }

    /// Flou de mouvement : même dépendance à l'anticrénelage que l'occlusion.
    fn motion_pipeline(device: &wgpu::Device, samples: u32) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("motion_blur"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, float, false),
                texture_entry(2, float, false),
                texture_entry(3, wgpu::TextureSampleType::Depth, samples > 1),
                sampler_entry(4),
                texture_entry(5, float, false),
                texture_entry(6, float, false),
            ],
        });
        let src = format!(
            "{FULLSCREEN}{POST_UNIFORM}{}{AO_READ}\nconst MOTION_FULL_PX: f32 = {MOTION_FULL_PX:?};\n",
            MOTION_SHADER.replace("DEPTH_TYPE", Self::depth_type(samples))
        );
        let pipeline = fullscreen_pipeline(device, "motion_blur", src, &layout, "fs_motion", HDR_FORMAT, None);
        (layout, pipeline)
    }

    /// Écrit les deux tables d'étalonnage (RGBA, 256 × 16 chacune) ; `None` : l'identité.
    pub fn set_luts(&self, queue: &wgpu::Queue, luts: Option<(&[u8], &[u8])>) {
        let identity = identity_lut();
        let (a, b) = luts.unwrap_or((&identity, &identity));
        for (row, data) in [a, b].into_iter().enumerate() {
            if data.len() != (LUT_W * LUT_H * 4) as usize {
                continue;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.lut,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: LUT_H * row as u32, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(LUT_W * 4), rows_per_image: Some(LUT_H) },
                wgpu::Extent3d { width: LUT_W, height: LUT_H, depth_or_array_layers: 1 },
            );
        }
    }

    pub fn set_samples(&mut self, device: &wgpu::Device, samples: u32) {
        if samples != self.samples {
            (self.ssao_layout, self.ssao) = Self::ssao_pipeline(device, samples);
            (self.ssr_layout, self.ssr) = Self::ssr_pipeline(device, samples);
            (self.dof_layout, self.dof, self.dof_smooth, self.flare_mask) = Self::dof_pipeline(device, samples);
            (self.motion_layout, self.motion) = Self::motion_pipeline(device, samples);
            self.samples = samples;
        }
    }
}

/// Liaison d'un niveau de bloom : texels de la source et de la destination ; seuil et genou
/// (extraction seulement, réécrits à chaque image).
fn level_bind(
    device: &wgpu::Device,
    post: &Post,
    src: &wgpu::TextureView,
    (sw, sh): (u32, u32),
    (dw, dh): (u32, u32),
) -> (wgpu::BindGroup, wgpu::Buffer) {
    let u: [f32; 8] = [1.0 / sw as f32, 1.0 / sh as f32, 0.9, 0.5, 1.0 / dw as f32, 1.0 / dh as f32, 0.0, 0.0];
    let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("bloom_level"),
        contents: bytemuck::cast_slice(&u),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bloom_level"),
        layout: &post.bloom_layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&post.sampler) },
        ],
    });
    (bind, buf)
}

/// Images lues par l'assemblage, hors la scène : bloom, occlusion, niveau de la saleté de
/// l'objectif, masque des reflets, lumière d'ambiance.
struct CompositeInputs<'a> {
    bloom: &'a wgpu::TextureView,
    ao: &'a wgpu::TextureView,
    dirt: &'a wgpu::TextureView,
    flare: &'a wgpu::TextureView,
    amb: &'a wgpu::TextureView,
}

fn composite_bind(device: &wgpu::Device, post: &Post, src: &wgpu::TextureView, i: &CompositeInputs) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("composite"),
        layout: &post.composite_layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(i.bloom) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(i.ao) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&post.sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&post.lut_view) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(i.dirt) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(i.flare) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(i.amb) },
        ],
    })
}

/// Images du flou de mouvement d'une cible, créées à sa première utilisation (une image HDR et
/// les vitesses des acteurs, multiéchantillonnées avec l'anticrénelage).
pub struct MotionTargets {
    /// vitesses des acteurs dessinées avec anticrénelage (absentes sans), résolues dans `vel_view`
    pub msaa_vel: Option<wgpu::TextureView>,
    pub vel_view: wgpu::TextureView,
    /// image floutée
    view: wgpu::TextureView,
    /// flou de la scène nette (0) ou floutée par la profondeur de champ (1)
    binds: [wgpu::BindGroup; 2],
    prefilter_bind: wgpu::BindGroup,
    prefilter_buf: wgpu::Buffer,
    composite_bind: wgpu::BindGroup,
}

/// Images intermédiaires d'une cible.
pub struct PostTargets {
    /// scène en HDR (résolue si anticrénelage)
    pub hdr: wgpu::Texture,
    pub hdr_view: wgpu::TextureView,
    /// lumière d'ambiance de la scène (résolue si anticrénelage), que l'occlusion atténue
    pub amb: wgpu::Texture,
    pub amb_view: wgpu::TextureView,
    /// normales du décor, pour les reflets d'écran et l'occlusion
    pub normal: wgpu::Texture,
    pub normal_view: wgpu::TextureView,
    /// scène floutée par la profondeur de champ (occlusion comprise)
    dof_view: wgpu::TextureView,
    /// flou avant lissage (alpha : rayon du cercle)
    dof_raw_view: wgpu::TextureView,
    /// lumière cachée autour de chaque point (demi-résolution), puis occlusion (pleine résolution)
    ao_half_view: wgpu::TextureView,
    ao_view: wgpu::TextureView,
    /// taille de la première
    ao_size: (u32, u32),
    /// niveaux de bloom (1/2, 1/4…) avec leur taille
    bloom: Vec<(wgpu::TextureView, u32, u32)>,
    ssao_bind: wgpu::BindGroup,
    ao_full_bind: wgpu::BindGroup,
    /// reflets d'écran (moitié de la résolution), leur calcul et leur ajout à la scène
    ssr_view: wgpu::TextureView,
    ssr_bind: wgpu::BindGroup,
    ssr_add_bind: wgpu::BindGroup,
    dof_bind: wgpu::BindGroup,
    dof_smooth_bind: wgpu::BindGroup,
    /// masque des reflets du soleil (quart de la résolution), sa taille et sa liaison (lit la
    /// profondeur)
    flare_view: wgpu::TextureView,
    flare_size: (u32, u32),
    flare_bind: wgpu::BindGroup,
    /// extraction du bloom depuis la scène nette (0) ou floutée (1)
    prefilter_binds: [wgpu::BindGroup; 2],
    /// paramètres de l'extraction : le seuil y est réécrit à chaque image
    prefilter_bufs: [wgpu::Buffer; 2],
    down_binds: Vec<wgpu::BindGroup>,
    up_binds: Vec<wgpu::BindGroup>,
    /// assemblage depuis la scène nette (0) ou floutée (1)
    composite_binds: [wgpu::BindGroup; 2],
    /// résolution du MSAA (absente sans anticrénelage)
    resolve_bind: Option<wgpu::BindGroup>,
    /// images finales intermédiaires (avant FXAA et netteté), et leur liaison en lecture
    ldr_views: [wgpu::TextureView; 2],
    ldr_binds: [wgpu::BindGroup; 2],
    /// flou de mouvement (créé au besoin, voir [`Self::motion`])
    motion: std::sync::OnceLock<MotionTargets>,
    width: u32,
    height: u32,
}

impl PostTargets {
    pub fn new(
        device: &wgpu::Device,
        post: &Post,
        width: u32,
        height: u32,
        depth: &wgpu::TextureView,
        // image, ambiance et normales multiéchantillonnées, à résoudre
        msaa: Option<[&wgpu::TextureView; 3]>,
    ) -> Self {
        let texture = |w: u32, h: u32, format, label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        let tex = |w: u32, h: u32, format, label| texture(w, h, format, label).create_view(&Default::default());
        let hdr = texture(width, height, HDR_FORMAT, "hdr");
        let hdr_view = hdr.create_view(&Default::default());
        let amb = texture(width, height, HDR_FORMAT, "ambiance");
        let amb_view = amb.create_view(&Default::default());
        let normal = texture(width, height, NORMAL_FORMAT, "normales");
        let normal_view = normal.create_view(&Default::default());
        let dof_view = tex(width, height, HDR_FORMAT, "dof");
        let dof_raw_view = tex(width, height, HDR_FORMAT, "dof_raw");
        let ao_size = ((width / 2).max(1), (height / 2).max(1));
        let ao_half_view = tex(ao_size.0, ao_size.1, AO_HALF_FORMAT, "ao_demi");
        let ao_view = tex(width, height, AO_FORMAT, "ao");
        let mut bloom = Vec::new();
        let (mut w, mut h) = (width, height);
        while bloom.len() < BLOOM_LEVELS && w > 8 && h > 8 {
            w = (w / 2).max(1);
            h = (h / 2).max(1);
            bloom.push((tex(w, h, HDR_FORMAT, "bloom"), w, h));
        }
        let level_bind = |src: &wgpu::TextureView, s: (u32, u32), d: (u32, u32)| level_bind(device, post, src, s, d);
        let first = bloom.first().map(|b| (b.1, b.2)).unwrap_or((1, 1));
        let (pb0, pf0) = level_bind(&hdr_view, (width, height), first);
        let (pb1, pf1) = level_bind(&dof_view, (width, height), first);
        let down_binds = (1..bloom.len())
            .map(|i| level_bind(&bloom[i - 1].0, (bloom[i - 1].1, bloom[i - 1].2), (bloom[i].1, bloom[i].2)).0)
            .collect();
        let up_binds = (0..bloom.len().saturating_sub(1))
            .map(|i| level_bind(&bloom[i + 1].0, (bloom[i + 1].1, bloom[i + 1].2), (bloom[i].1, bloom[i].2)).0)
            .collect();
        let ssao_bind = Self::ssao_bind(device, post, depth, depth, &normal_view);
        let ao_full_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ao_full"),
            layout: &post.ao_full_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&ao_half_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&normal_view) },
            ],
        });
        let ssr_view = tex(ao_size.0, ao_size.1, HDR_FORMAT, "ssr");
        let ssr_bind = Self::ssr_bind(device, post, depth, [&hdr_view, &amb_view, &normal_view], None);
        let ssr_add_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssr_add"),
            layout: &post.ssr_add_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&ssr_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&amb_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&post.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&normal_view) },
            ],
        });
        // flou : lit la scène ; lissage : lit le flou (même mise en page)
        let dof_bind_for = |src: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dof"),
                layout: &post.dof_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&ao_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&post.sampler) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&amb_view) },
                ],
            })
        };
        let dof_bind = dof_bind_for(&hdr_view);
        let dof_smooth_bind = dof_bind_for(&dof_raw_view);
        let flare_size = ((width / 4).max(1), (height / 4).max(1));
        let flare_view = tex(flare_size.0, flare_size.1, HDR_FORMAT, "flare_mask");
        // (même mise en page que la profondeur de champ : seule la profondeur y est lue)
        let flare_bind = dof_bind_for(&hdr_view);
        let bloom_view = bloom.first().map(|b| &b.0).unwrap_or(&hdr_view);
        let dirt_view = bloom.get(dirt_level(bloom.len())).map(|b| &b.0).unwrap_or(&hdr_view);
        let inputs = CompositeInputs { bloom: bloom_view, ao: &ao_view, dirt: dirt_view, flare: &flare_view, amb: &amb_view };
        let composite_binds = [composite_bind(device, post, &hdr_view, &inputs), composite_bind(device, post, &dof_view, &inputs)];
        let resolve_bind = msaa.map(|[ms, ms_amb, ms_normal]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("msaa_resolve"),
                layout: &post.resolve_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(ms) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(ms_amb) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(ms_normal) },
                ],
            })
        });
        let ldr_views = [tex(width, height, post.final_format, "ldr_a"), tex(width, height, post.final_format, "ldr_b")];
        let ldr_bind = |v: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ldr"),
                layout: &post.ldr_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(v) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&post.sampler) },
                ],
            })
        };
        let ldr_binds = [ldr_bind(&ldr_views[0]), ldr_bind(&ldr_views[1])];
        Self {
            hdr,
            normal,
            hdr_view,
            amb,
            amb_view,
            normal_view,
            dof_view,
            dof_raw_view,
            ao_half_view,
            ao_view,
            ao_size,
            bloom,
            ssao_bind,
            ao_full_bind,
            ssr_view,
            ssr_bind,
            ssr_add_bind,
            dof_bind,
            dof_smooth_bind,
            flare_view,
            flare_size,
            flare_bind,
            prefilter_binds: [pb0, pb1],
            prefilter_bufs: [pf0, pf1],
            down_binds,
            up_binds,
            composite_binds,
            resolve_bind,
            ldr_views,
            ldr_binds,
            motion: Default::default(),
            width,
            height,
        }
    }

    /// Images du flou de mouvement, créées au premier appel. `depth` : la profondeur de la cible,
    /// `samples` : son anticrénelage.
    pub fn motion(&self, device: &wgpu::Device, post: &Post, depth: &wgpu::TextureView, samples: u32) -> &MotionTargets {
        self.motion.get_or_init(|| {
            let (width, height) = (self.width, self.height);
            let texture = |samples: u32, format, usage, label| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: samples,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            let sampled = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let msaa_vel = (samples > 1)
                .then(|| texture(samples, VELOCITY_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT, "vitesses_msaa"));
            let vel_view = texture(1, VELOCITY_FORMAT, sampled, "vitesses");
            let view = texture(1, HDR_FORMAT, sampled, "flou_de_mouvement");
            let bind = |src: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("motion_blur"),
                    layout: &post.motion_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.ao_view) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&post.sampler) },
                        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&self.amb_view) },
                        wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&vel_view) },
                    ],
                })
            };
            let binds = [bind(&self.hdr_view), bind(&self.dof_view)];
            let first = self.bloom.first().map(|b| (b.1, b.2)).unwrap_or((1, 1));
            let (prefilter_bind, prefilter_buf) = level_bind(device, post, &view, (width, height), first);
            let inputs = CompositeInputs {
                bloom: self.bloom.first().map(|b| &b.0).unwrap_or(&self.hdr_view),
                ao: &self.ao_view,
                dirt: self.bloom.get(dirt_level(self.bloom.len())).map(|b| &b.0).unwrap_or(&self.hdr_view),
                flare: &self.flare_view,
                amb: &self.amb_view,
            };
            let composite_bind = composite_bind(device, post, &view, &inputs);
            MotionTargets { msaa_vel, vel_view, view, binds, prefilter_bind, prefilter_buf, composite_bind }
        })
    }

    fn ssao_bind(
        device: &wgpu::Device,
        post: &Post,
        depth: &wgpu::TextureView,
        guide: &wgpu::TextureView,
        normal: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssao"),
            layout: &post.ssao_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(guide) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(normal) },
            ],
        })
    }

    fn ssr_bind(
        device: &wgpu::Device,
        post: &Post,
        depth: &wgpu::TextureView,
        [hdr, amb, normal]: [&wgpu::TextureView; 3],
        guide: Option<(&wgpu::TextureView, &wgpu::TextureView)>,
    ) -> wgpu::BindGroup {
        let (guide_depth, guide_hdr) = guide.unwrap_or((depth, hdr));
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssr"),
            layout: &post.ssr_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: post.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(guide_depth) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(hdr) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(amb) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(guide_hdr) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&post.sampler) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(normal) },
            ],
        })
    }

    /// Profondeur et couleur de l'image entière réduite (photo par tuiles, même anticrénelage) que
    /// lisent l'occlusion, hors de la tuile, et les reflets d'écran ; `None` pour la délier.
    /// `depth` : celle de cette cible.
    pub fn set_ao_guide(
        &mut self,
        device: &wgpu::Device,
        post: &Post,
        depth: &wgpu::TextureView,
        guide: Option<(&wgpu::TextureView, &wgpu::TextureView)>,
    ) {
        self.ssao_bind = Self::ssao_bind(device, post, depth, guide.map_or(depth, |g| g.0), &self.normal_view);
        self.ssr_bind = Self::ssr_bind(device, post, depth, [&self.hdr_view, &self.amb_view, &self.normal_view], guide);
    }

    /// Encode résolution, occlusion, profondeur de champ, bloom, assemblage, FXAA et netteté
    /// vers `out` (l'image finale).
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &self,
        post: &Post,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        out: &wgpu::TextureView,
        view_proj: Mat4,
        eye: Vec3,
        settings: &PostSettings,
    ) {
        let fx = &settings.fx;
        let dirt = fx.lens_dirt.clamp(0.0, 1.0);
        // le bloom éclaire la saleté de l'objectif : il est calculé pour elle même s'il est coupé
        let bloom_on = (settings.bloom > 0.0 || dirt > 0.0) && !self.bloom.is_empty();
        // halo du jeu : sans seuil, à la force du ciel
        let game_bloom = settings.sky_bloom.filter(|_| fx.game_grading).map(|s| (s * settings.bloom.max(0.0)).min(1.0));
        let thr = settings.bloom_threshold.max(0.0);
        let (game_sharp, game_levels) = game_bloom_weights(settings.frame.map_or(self.height as f32, |f| f[3]), self.bloom.len());
        // genou de l'extraction : le même dans l'assemblage
        let knee = (thr * 0.5).max(0.05);
        let (gain, scatter) = bloom_shape(settings.bloom);
        let frame = settings.frame.unwrap_or([0.0, 0.0, self.width as f32, self.height as f32]);
        // flou à l'infini proportionnel à la hauteur de l'image entière, borné par la marge des tuiles
        let coc = (fx.blur.max(0.0) / 100.0 * frame[3]).min(settings.max_coc / 1.5);
        let dof_on = fx.dof && coc >= 0.5;
        let sharpen = if settings.gpu_sharpen { fx.sharpen.clamp(0.0, 1.0) } else { 0.0 };
        let wb = fx.white_balance();
        // reflets du soleil : leurs lectures parcourent toute l'image ; une photo en plusieurs
        // tuiles n'en a qu'une partie à chaque fois (sans reflets). Une seule tuile couvre l'image.
        let flare_on = fx.sun_flare > 0.0 && frame[2] <= self.width as f32 && frame[3] <= self.height as f32;
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        // flou de mouvement : ses images sont créées par le rendu avant (passe des vitesses)
        let strength = fx.motion_blur.clamp(0.0, 2.0);
        let motion = (strength > 0.0).then(|| self.motion.get()).flatten();
        // pixels de rendu par pixel du jeu
        let game_px = frame[3] / MOTION_REF_HEIGHT;
        let sky_ao = settings.sky_ao.unwrap_or(NO_SKY_AO);
        let u = PostUniform {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            eye: eye.extend(1.0).to_array(),
            params: [
                settings.ao.clamp(0.0, 1.0) * sky_ao.strength,
                (settings.ao_size / AO_SIZE_MAX * sky_ao.size).clamp(0.001, AO_SIZE_MAX),
                // la remontée rend une moyenne pondérée des niveaux (somme des poids = 1)
                if bloom_on && game_bloom.is_none() { gain } else { 0.0 },
                thr,
            ],
            size: [self.width as f32, self.height as f32, self.ao_size.0 as f32, self.ao_size.1 as f32],
            frame,
            grade: [
                2f32.powf(fx.exposure.clamp(-6.0, 6.0)),
                fx.contrast.clamp(0.3, 3.0),
                fx.saturation.clamp(0.0, 3.0),
                fx.tonemap.index(),
            ],
            grade2: [wb[0], wb[1], wb[2], fx.vignette.clamp(0.0, 1.0)],
            grade3: [fx.grain.clamp(0.0, 1.0), settings.grain_cell.max(1.0), settings.seed.max(0.0).floor(), sharpen],
            // x : occlusion déjà appliquée avant l'assemblage
            dof: [flag(dof_on || motion.is_some()), settings.focus.max(0.05), coc, DOF_SAMPLES],
            full_vp: settings.ao_guide.map_or(Mat4::IDENTITY, |g| g.0).to_cols_array_2d(),
            full_inv: settings.ao_guide.map_or(Mat4::IDENTITY, |g| g.0.inverse()).to_cols_array_2d(),
            guide: match settings.ao_guide {
                Some((_, [w, h])) => [1.0, w as f32, h as f32, sky_ao.sharpness],
                None => [0.0, 0.0, 0.0, sky_ao.sharpness],
            },
            game: [
                if fx.game_grading { 1.0 } else { 0.0 },
                settings.lut_mix.clamp(0.0, 1.0),
                // une intensité 1 du studio vaut `SUN_REFERENCE` dans le jeu
                crate::sky::SUN_REFERENCE / settings.white_point.max(0.1),
                if settings.luts { 1.0 } else { 0.0 },
            ],
            lens: [
                if bloom_on { dirt } else { 0.0 },
                if bloom_on { DIRT_BLOOM } else { 0.0 },
                // le niveau large est déjà une moyenne des niveaux de `dirt_level` au dernier
                if bloom_on { 1.0 } else { 0.0 },
                fx.lens_curve.clamp(0.0, 1.0),
            ],
            flare: [flag(flare_on), fx.flare_zoom, self.flare_size.0 as f32, self.flare_size.1 as f32],
            flare_color: {
                let k = fx.sun_flare.clamp(0.0, 1.0) * FLARE_GAIN;
                [settings.sun_color[0] * k, settings.sun_color[1] * k, settings.sun_color[2] * k, if bloom_on { game_bloom.unwrap_or(0.0) * (1.0 - game_sharp) } else { 0.0 }]
            },
            sun: {
                let d = Vec3::from(settings.sun_dir).normalize_or(Vec3::Y);
                [d.x, d.y, d.z, flag(game_bloom.is_some())]
            },
            dirt_sky: dirt_sky_corners(settings, view_proj, eye, frame, [self.width as f32, self.height as f32]),
            prev_vp: settings.prev_vp.unwrap_or(view_proj).to_cols_array_2d(),
            motion: [flag(!dof_on), game_px.max(1e-3), MOTION_MAX_PX * strength, MOTION_TAPS],
            // y : lumière du studio → unités de l'image (1 = blanc)
            ssr: [settings.ssr.max(0.0), crate::sky::SUN_REFERENCE / settings.white_point.max(0.1), 0.0, 0.0],
        };
        queue.write_buffer(&post.uniform, 0, bytemuck::bytes_of(&u));

        let pass = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>, label: &str| {
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            })
            .forget_lifetime()
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::WHITE);
        let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);

        // résolution du MSAA vers l'image HDR et sa lumière d'ambiance
        if let Some(bind) = &self.resolve_bind {
            let target = |view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: black, store: wgpu::StoreOp::Store },
                })
            };
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("msaa_resolve"),
                color_attachments: &[target(&self.hdr_view), target(&self.amb_view), target(&self.normal_view)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            p.set_pipeline(&post.resolve);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
        // reflets d'écran, ajoutés à la scène avant tout ce qui la lit
        if settings.ssr > 0.0 {
            {
                let mut p = pass(enc, &self.ssr_view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), "ssr");
                p.set_pipeline(&post.ssr);
                p.set_bind_group(0, &self.ssr_bind, &[]);
                p.draw(0..3, 0..1);
            }
            let mut p = pass(enc, &self.hdr_view, wgpu::LoadOp::Load, "ssr_add");
            p.set_pipeline(&post.ssr_add);
            p.set_bind_group(0, &self.ssr_add_bind, &[]);
            p.draw(0..3, 0..1);
        }
        // occlusion ambiante (blanche = aucune quand elle est coupée)
        if settings.ao > 0.0 {
            let mut p = pass(enc, &self.ao_half_view, black, "ssao");
            p.set_pipeline(&post.ssao);
            p.set_bind_group(0, &self.ssao_bind, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = pass(enc, &self.ao_view, clear, "ao_full");
            if settings.ao > 0.0 {
                p.set_pipeline(&post.ao_full);
                p.set_bind_group(0, &self.ao_full_bind, &[]);
                p.draw(0..3, 0..1);
            }
        }
        // profondeur de champ : la suite lit l'image floutée
        let src = if dof_on {
            {
                let mut p = pass(enc, &self.dof_raw_view, black, "dof");
                p.set_pipeline(&post.dof);
                p.set_bind_group(0, &self.dof_bind, &[]);
                p.draw(0..3, 0..1);
            }
            let mut p = pass(enc, &self.dof_view, black, "dof_smooth");
            p.set_pipeline(&post.dof_smooth);
            p.set_bind_group(0, &self.dof_smooth_bind, &[]);
            p.draw(0..3, 0..1);
            1
        } else {
            0
        };
        // flou de mouvement : la suite lit l'image floutée
        let (prefilter_bind, prefilter_buf, composite_bind) = match motion {
            Some(m) => {
                let mut p = pass(enc, &m.view, black, "motion_blur");
                p.set_pipeline(&post.motion);
                p.set_bind_group(0, &m.binds[src], &[]);
                p.draw(0..3, 0..1);
                (&m.prefilter_bind, &m.prefilter_buf, &m.composite_bind)
            }
            None => (&self.prefilter_binds[src], &self.prefilter_bufs[src], &self.composite_binds[src]),
        };
        if bloom_on {
            // seuil et genou de l'extraction (octets 8 à 16 du tampon du premier niveau)
            queue.write_buffer(prefilter_buf, 8, bytemuck::cast_slice(&[thr, knee]));
            queue.write_buffer(prefilter_buf, 24, bytemuck::cast_slice(&[flag(game_bloom.is_some())]));
            {
                let mut p = pass(enc, &self.bloom[0].0, black, "bloom_prefilter");
                p.set_pipeline(&post.prefilter);
                p.set_bind_group(0, prefilter_bind, &[]);
                p.draw(0..3, 0..1);
            }
            for (i, bind) in self.down_binds.iter().enumerate() {
                let mut p = pass(enc, &self.bloom[i + 1].0, black, "bloom_down");
                p.set_pipeline(&post.down);
                p.set_bind_group(0, bind, &[]);
                p.draw(0..3, 0..1);
            }
            for (i, bind) in self.up_binds.iter().enumerate().rev() {
                let mut p = pass(enc, &self.bloom[i].0, wgpu::LoadOp::Load, "bloom_up");
                p.set_pipeline(&post.up);
                // halo du jeu : part des niveaux plus petits dans ce qui reste
                let s = if game_bloom.is_some() {
                    let below: f32 = game_levels[i + 1..].iter().sum();
                    (below / (below + game_levels[i]).max(1e-6)) as f64
                } else {
                    scatter as f64
                };
                // alpha (lumière de la saleté de l'objectif) : toujours la diffusion large du studio
                p.set_blend_constant(wgpu::Color { r: s, g: s, b: s, a: scatter as f64 });
                p.set_bind_group(0, bind, &[]);
                p.draw(0..3, 0..1);
            }
        }
        if flare_on {
            let mut p = pass(enc, &self.flare_view, black, "flare_mask");
            p.set_pipeline(&post.flare_mask);
            p.set_bind_group(0, &self.flare_bind, &[]);
            p.draw(0..3, 0..1);
        }
        // assemblage, puis FXAA et netteté en relais entre les deux images intermédiaires
        let mut stages: Vec<(&wgpu::RenderPipeline, &str)> = Vec::new();
        if settings.fxaa {
            stages.push((&post.fxaa, "fxaa"));
        }
        if sharpen > 0.0 {
            stages.push((&post.cas, "cas"));
        }
        {
            let dst = if stages.is_empty() { out } else { &self.ldr_views[0] };
            let mut p = pass(enc, dst, black, "composite");
            p.set_pipeline(&post.composite);
            p.set_bind_group(0, composite_bind, &[]);
            p.draw(0..3, 0..1);
        }
        let n = stages.len();
        for (k, (pipeline, label)) in stages.into_iter().enumerate() {
            let dst = if k + 1 == n { out } else { &self.ldr_views[(k + 1) % 2] };
            let mut p = pass(enc, dst, black, label);
            p.set_pipeline(pipeline);
            p.set_bind_group(0, &self.ldr_binds[k % 2], &[]);
            p.draw(0..3, 0..1);
        }
    }
}

/// Lumière du ciel aux quatre coins de l'image entière (haut gauche, haut droite, bas gauche, bas
/// droite) : `frame` place la cible (`size`) dans l'image, comme dans le shader. Même évaluation
/// que `env_irradiance` de `render.rs`, rotation du panorama comprise ; noir sans ciel.
fn dirt_sky_corners(settings: &PostSettings, view_proj: Mat4, eye: Vec3, frame: [f32; 4], size: [f32; 2]) -> [[f32; 4]; 4] {
    let Some((sh, rot)) = settings.sky_sh else { return [[0.0; 4]; 4] };
    let inv = view_proj.inverse();
    let (c, s) = (rot.cos(), rot.sin());
    let mut out = [[0.0; 4]; 4];
    for (k, (u, v)) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
        let t = [(u * frame[2] - frame[0]) / size[0], (v * frame[3] - frame[1]) / size[1]];
        let w = inv * glam::Vec4::new(t[0] * 2.0 - 1.0, 1.0 - t[1] * 2.0, 0.5, 1.0);
        let d = (w.truncate() / w.w - eye).normalize_or(Vec3::Z);
        let d = [c * d.x - s * d.z, d.y, s * d.x + c * d.z];
        let b = crate::environment::sh_basis(d);
        for ch in 0..3 {
            out[k][ch] = (0..9).map(|i| sh[i][ch] * b[i]).sum::<f32>().max(0.0);
        }
    }
    out
}

/// Netteté d'une image RGBA8 sRGB, après la réduction d'un export suréchantillonné : même
/// calcul que le shader `fs_cas`, en lumière linéaire.
pub fn sharpen(rgba: &mut [u8], width: u32, height: u32, amount: f32) {
    use rayon::prelude::*;
    if amount <= 0.0 || width < 3 || height < 3 {
        return;
    }
    let lut: Vec<f32> = (0..256)
        .map(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        })
        .collect();
    let enc = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0).round() as u8
    };
    let (w, h) = (width as usize, height as usize);
    let src = rgba.to_vec();
    let peak = -1.0 / (8.0 + (5.0 - 8.0) * amount.clamp(0.0, 1.0));
    rgba.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        let at = |x: usize, y: usize, k: usize| lut[src[(y * w + x) * 4 + k] as usize];
        let (yu, yd) = (y.saturating_sub(1), (y + 1).min(h - 1));
        for x in 0..w {
            let (xl, xr) = (x.saturating_sub(1), (x + 1).min(w - 1));
            for k in 0..3 {
                let (b, d, e, f, hh) = (at(x, yu, k), at(xl, y, k), at(x, y, k), at(xr, y, k), at(x, yd, k));
                let mn = b.min(d).min(e).min(f).min(hh);
                let mx = b.max(d).max(e).max(f).max(hh);
                let amp = (mn.min(1.0 - mx) / mx.max(1e-4)).clamp(0.0, 1.0).sqrt();
                let wgt = amp * peak;
                let o = ((b + d + f + hh) * wgt + e) / (1.0 + 4.0 * wgt);
                row[x * 4 + k] = enc(o);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_bloom_keeps_its_size() {
        // même hauteur que la mesure : quatre niveaux égaux, rien d'autre
        let (sharp, w) = game_bloom_weights(GAME_BLOOM_HEIGHT, 6);
        assert_eq!((sharp, w), (0.0, vec![0.25, 0.25, 0.25, 0.25, 0.0, 0.0]));
        // image moitié moins haute : un niveau de moins, et la plus fine réduction devient l'image
        let (sharp, w) = game_bloom_weights(GAME_BLOOM_HEIGHT / 2.0, 6);
        assert!((sharp - 0.25).abs() < 1e-5 && w[3].abs() < 1e-5);
        for h in [200.0, 1080.0, 4320.0, 40000.0] {
            let (sharp, w) = game_bloom_weights(h, 6);
            assert!((sharp + w.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{h}");
        }
    }

    #[test]
    fn sharpen_keeps_flat_and_boosts_edges() {
        // image uniforme : inchangée
        let mut flat = vec![128u8; 8 * 8 * 4];
        sharpen(&mut flat, 8, 8, 1.0);
        assert!(flat.iter().all(|&v| v == 128));
        // bord vertical : le côté sombre s'assombrit près du bord, le clair s'éclaircit
        let mut img = Vec::new();
        for _ in 0..8 {
            for x in 0..8 {
                let v = if x < 4 { 80u8 } else { 160u8 };
                img.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let before = img.clone();
        sharpen(&mut img, 8, 8, 1.0);
        let px = |im: &[u8], x: usize| im[(4 * 8 + x) * 4];
        assert!(px(&img, 3) < px(&before, 3));
        assert!(px(&img, 4) > px(&before, 4));
        assert_eq!(px(&img, 0), px(&before, 0));
    }

    #[test]
    fn neutral_white_balance() {
        assert!(PostFx::default().white_balance().iter().all(|c| (c - 1.0).abs() < 1e-5));
        let warm = PostFx { temperature: 1.0, ..PostFx::default() }.white_balance();
        assert!(warm[0] > warm[2]);
    }
}
