//! Rendu 3D (wgpu) : maillages skinnés texturés + lignes (grille, squelette, gizmos).
//! Le rendu se fait dans une texture hors écran affichée par egui, ce qui permet
//! aussi l'export d'images.

use eframe::egui_wgpu;
use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use crate::camo::Camo;
use crate::decal::Decal;
use crate::post::{Post, PostSettings, PostTargets, HDR_FORMAT, NORMAL_FORMAT};
use forgelight::{dds, slot};
use glam::{Mat4, Vec3};
use std::collections::HashMap;

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// format des cartes de données (relief, spéculaire) : valeurs brutes, sans conversion sRGB
const DATA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// anticrénelage par défaut (multiéchantillonnage)
const DEFAULT_SAMPLES: u32 = 4;

const SHADER: &str = r#"
struct Globals {
    view_proj: mat4x4<f32>,
    // direction du soleil ; w : sinus de la hauteur minimale de la lumière sur les surfaces
    // (voir `MIN_LIGHT_ELEVATION`), 0 sans ciel de carte
    light_dir: vec4<f32>,
    cam_pos: vec4<f32>,
    // x : relief activé, y : émissif activé, z : intensité de l'éclairage studio
    flags: vec4<f32>,
    // ambiance : x active, y rotation (radians), z dernier mip utile, w intensité
    env: vec4<f32>,
    // éclairement diffus de l'ambiance (harmoniques sphériques, divisé par π)
    sh: array<vec4<f32>, 9>,
    // ombres du décor : projection du soleil (orthographique), couche 1 de la carte d'ombre
    light_vp: mat4x4<f32>,
    // x actives, y taille d'un texel en UV, z opacité de l'ombre des personnages au sol,
    // w décalage le long de la normale (m)
    shadow: vec4<f32>,
    // sol qui reçoit l'ombre : centre x, centre z, demi-côté, hauteur
    ground: vec4<f32>,
    // soleil : couleur × intensité (linéaire) ; w : gain sur les surfaces (voir `Sky::sun_gain`)
    sun: vec4<f32>,
    // qualité : x rayon du filtrage des ombres (texels), y luminosité, z biais de mip des
    // textures, w filtrage bicubique des gros plans
    quality: vec4<f32>,
    // brouillard du jeu : x actif, y `g_fogDensity` (par m), z `g_fogGradient` (par m), w
    // `g_fogFloor` (y du studio)
    fog: vec4<f32>,
    // x distance où le brouillard cesse de s'épaissir (m, milieu de `FadeRange`), y et z distances
    // où le décor se fond dans le ciel ; w 1 si l'image finale passe par la courbe de tons du jeu
    fog2: vec4<f32>,
    // `g_fogColor` (rgb, 0..1)
    fog_color: vec4<f32>,
    // ombres des personnages : projection du soleil cadrée sur eux seuls, couche 0
    char_vp: mat4x4<f32>,
    // x actives, w décalage le long de la normale (m)
    char_shadow: vec4<f32>,
    // ombres lointaines du décor : projection du soleil cadrée sur tout le décor proche de la
    // scène, couche 2 ; elle prend le relais de la couche 1 au-delà de sa zone
    far_vp: mat4x4<f32>,
    // x actives, y part du soleil que retire l'ombre du décor (des deux cartes), w décalage le
    // long de la normale (m)
    far_shadow: vec4<f32>,
    // qualité (suite) : x anticrénelage des reflets, y distance du détail du terrain (m),
    // z eau (0 simple, 1 vagues animées, 2 vagues + reflet du ciel de la carte), w temps (s)
    quality2: vec4<f32>,
    // rayons du soleil : x densité de l'air (par m, 0 = coupés), y portée (m), z anisotropie de
    // la diffusion, w nombre de pas
    vol: vec4<f32>,
    // ciel de la carte : x 1 s'il a une auréole, y unité de l'image du jeu dans celle du studio
    // (point blanc / 12), z saturation du terrain, w luminosité du dôme (`EvComp` du jeu à l'heure
    // du ciel, 0 = sans ciel de carte)
    skyp: vec4<f32>,
    // auréole du soleil : couleur de la queue (rgb), largeur en hauteur (radians) ; couleur du
    // centre, largeur en azimut
    glow: vec4<f32>,
    glow_core: vec4<f32>,
    // sillages des personnages dans l'eau (voir `wake.rs`) : x nombre de personnages
    wake_n: vec4<f32>,
    // par personnage : centre (x, z), rayon d'effet (m), hauteur de l'eau
    wake_head: array<vec4<f32>, 6>,
    // par personnage : premier point, points de la traînée, ronds, vitesse actuelle (m/s)
    wake_range: array<vec4<f32>, 6>,
    // traînée : x, z, âge (s), présence dans l'eau ; ronds : x, z, âge (s), force
    wake_pt: array<vec4<f32>, 256>,
    // lumières du décor (lampes, projecteurs de la carte) : x nombre, y part de rebond, z force des
    // lampes peintes sur les textures du décor (voir `SCENERY_EMISSIVE`)
    light_n: vec4<f32>,
    // par lumière, 3 vec4 : position, portée (m) ; couleur × force (linéaire), cosinus du demi-angle
    // intérieur (−2 : ponctuelle) ; direction du faisceau, cosinus du demi-angle extérieur
    lights: array<vec4<f32>, 384>,
    // balancement des plantes (voir `sway_offset`) : défilement du bruit (x, hauteur, z, en
    // périodes), force (0 : sans) ; espacement (m), front, direction (rad), niveau de mip
    sway: vec4<f32>,
    sway2: vec4<f32>,
    // taille de l'image (pixels) ; z : part de l'ombre du décor comptée dans la brume (0 à 1),
    // w : jusqu'où le rayon y est suivi (m)
    screen: vec4<f32>,
    // ombre des nuages (voir `cloud_shadow_at`) : poids des cumulus (rgb), `g_cloudShadowAlphaPower`
    // (0 : sans ombre) ; répétitions des cumulus et du bruit, défilement (u, v par seconde) ;
    // vitesse et force du bruit, hauteur du plafond (m) ; décalage du repère du studio à celui
    // du jeu (x, y, z ; aussi pour les nappes de brouillard, même sans nuages)
    cloud_sw: vec4<f32>,
    cloud_st: vec4<f32>,
    cloud_sa: vec4<f32>,
    cloud_so: vec4<f32>,
    // impacts posés (voir `impacts.rs` et `impacts_apply`) : x nombre ; 5 vec4 chacun
    impact_n: vec4<f32>,
    impacts: array<vec4<f32>, 1280>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var t_env: texture_2d<f32>;
@group(0) @binding(2) var s_env: sampler;
// couche 0 : personnages seuls (cadrage serré) ; couche 1 : décor (zone large) ; couche 2 : décor
// lointain (texels de l'ordre du mètre)
@group(0) @binding(3) var t_shadow: texture_depth_2d_array;
@group(0) @binding(4) var s_shadow: sampler_comparison;
// dôme du ciel de la carte (colonne u = cap / 360°, voir `sky_color`)
@group(0) @binding(5) var t_sky: texture_2d<f32>;
// sonde du ciel de la carte (`environment::from_sky`), même repère que le panorama d'ambiance
// couche 0 : avec la brume, pour le brouillard ; 1 : sans elle, pour éclairer la scène
@group(0) @binding(6) var t_probe: texture_2d_array<f32>;
// bruit 3D du jeu (`perlinNoise3D_Equalized`) : vent des plantes, nuages
@group(0) @binding(7) var t_noise3: texture_3d<f32>;
@group(0) @binding(8) var s_noise3: sampler;
// densité des nuages de la carte (`DensityTexture` du ciel), pour leur ombre au sol
@group(0) @binding(9) var t_cloud_density: texture_2d<f32>;

// Dôme du ciel. Colonne u = cap / 360° (cap du soleil des `<SunLight>`, `atan2(x, z)`) : les
// lueurs d'aube et de coucher peintes dans les dômes y tombent sous le soleil (Indar : coucher à
// u = 0,49 pour un cap de 176°, aube à u = 0,01 ; Esamir : aube à u = 0,89 pour −40° ; Amerish
// live : coucher à u = 0,55 pour ~190°). Avec u = cap / 360° + 0,5, elles se levaient à l'opposé
// du soleil. La texture boucle en u (cap négatif : u négatif).
fn sky_color(d: vec3<f32>) -> vec3<f32> {
    let uv = vec2<f32>(atan2(d.x, d.z) / 6.2831853, acos(clamp(d.y, -1.0, 1.0)) / 3.1415927);
    let t = textureSampleLevel(t_sky, s_env, uv, 0.0);
    // ciel de la carte : exposant HDR de l'alpha, 2^(16 a − 8), comme le shader `SkyDome` du jeu
    let hdr = select(1.0, exp2(16.0 * t.a - 8.0), g.skyp.w > 0.0);
    let dome = t.rgb * hdr * dome_exposure();
    return (dome + sun_aureole(d)) * g.quality.y;
}

// Auréole du soleil bas dans le ciel (`<Lens><Haze SunStr>`, approximation calée sur une capture
// du jeu, voir `sky::Sky::aureole`) : couleur (de la queue vers le centre) × profil elliptique
// (`sky::aureole_profile`)
fn sun_aureole(d: vec3<f32>) -> vec3<f32> {
    if (g.skyp.x < 0.5) { return vec3<f32>(0.0); }
    let s = normalize(-g.light_dir.xyz);
    let ed = asin(clamp(d.y, -1.0, 1.0));
    let es = asin(clamp(s.y, -1.0, 1.0));
    var daz = atan2(d.x, d.z) - atan2(s.x, s.z);
    daz -= round(daz / 6.2831853) * 6.2831853;
    let x = daz * cos((ed + es) * 0.5) / max(g.glow_core.w, 1e-4);
    let y = (ed - es) / max(g.glow.w, 1e-4);
    let k0 = 1.0 / (1.0 + x * x + y * y);
    let k = k0 * k0;
    return mix(g.glow.rgb, g.glow_core.rgb, k) * k;
}

// Matière du décor éclairée par une lumière : loi des shaders `globalLight` (soleil), `pointLight` et
// `spotLight` du jeu en haute qualité d'éclairage. La part métallique `mg.x` remplace le diffus par un
// reflet teinté, à lobe GGX, que le vernis élargit ; le vernis `mg.y` (glaze) ajoute un reflet blanc,
// de Beckmann, qui faiblit aux angles rasants (masquage de Smith). Les deux sont divisés par |L + V|².
// Ce qui est dessous perd le Fresnel du vernis, même sans vernis : à contre-jour rasant, presque tout.
// `mg.z` : largeur du lobe (rugosité⁴) ; `ndl` : cosinus vers la lumière, sans ombre ; `diff` : part
// diffuse (`ndl`, ou plus large pour une plante).
fn scenery_lit(base: vec3<f32>, mg: vec4<f32>, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, ndl: f32, diff: f32) -> vec3<f32> {
    let lv = l + v;
    let len2 = max(dot(lv, lv), 1e-3);
    let h = lv * inverseSqrt(len2);
    let nh = clamp(dot(n, h), 1e-3, 1.0);
    let f = pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
    let coat = 0.04 + 0.96 * f;
    // rugosité au carré, sans la rugosité minimale (`rough_floor`)
    let r2 = clamp((sqrt(mg.z) - 0.015625) / 0.984375, 0.0, 1.0);
    let am = rough_floor(mix(r2, 1.0, mg.y * (0.0625 + 0.9375 * pow(r2, 1.5))));
    let am2 = am * am;
    let q = nh * nh * (am2 - 1.0) + 1.0;
    let metal = mix(base, vec3<f32>(1.0), f) * (am2 / (q * q) / len2);
    // (deux mélanges, comme le jeu : ils ne diffèrent d'un seul que pour une feuille en partie métallique)
    let under = mix(base, metal, mg.x) * mix(diff, ndl, mg.x) * (1.0 - coat);
    let k1 = r2 * 0.984375 + 1.015625;
    let k = k1 * k1 * 0.125;
    let nv = max(dot(n, v), 0.0);
    let g1 = nv / (nv * (1.0 - k) + k) * ndl / (ndl * (1.0 - k) + k);
    let inh = 1.0 / (nh * nh);
    let glaze = exp((1.0 - inh) / mg.z) * inh * inh / mg.z * g1 * coat * mg.y / len2;
    return under + vec3<f32>(glaze * ndl);
}

// Occlusion ambiante sur la lumière directe du décor. Dans le jeu (`globalLight`, `pointLight`), une
// matière opaque garde √ao du soleil et des lampes, et une plante, sur sa part translucide s,
// ao + couleur × (1 − ao) ; seule la lumière qui la traverse à contre-jour reste entière. Ici, l'occlusion
// n'est connue qu'à l'assemblage, qui retire (1 − ao) × la seconde cible : la formule de la plante
// s'y ramène telle quelle, celle de l'opaque à 0,6 (1 − √ao ≈ 0,6 (1 − ao), à 0,03 près au-dessus de 0,3).
const OPAQUE_AO: f32 = 0.6;

// largeur du lobe d'un reflet du jeu d'après la rugosité au carré : jamais un miroir parfait
fn rough_floor(r2: f32) -> f32 {
    return r2 * 0.984375 + 0.015625;
}

// lampes et projecteurs du décor (lumières placées de la carte) : diffus et reflet, atténués
// jusqu'au bout de leur portée, dans le cône des projecteurs. Pas d'ombre : une lampe éclaire
// aussi à travers un mur proche, mais leurs portées sont courtes (10 m en médiane).
// `mg` : matière du décor (voir `scenery_lit`), w = 0 pour les personnages et l'eau ;
// `thin` : plante, part de lumière qui déborde sur les bords (x) et qui la traverse à contre-jour (y),
// comme au soleil (voir `fs_main`) ; 0 pour le reste. Ce qui traverse est aussi rendu dans
// `lamps_through` : l'occlusion ambiante ne le retire pas
fn decor_lamps(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, kd: vec3<f32>, f0: vec3<f32>, shin: f32, occ: f32, base: vec3<f32>, mg: vec4<f32>, thin: vec2<f32>) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    lamps_through = vec3<f32>(0.0);
    let s2 = thin.x * thin.x;
    let cnt = u32(g.light_n.x);
    for (var k = 0u; k < cnt; k = k + 1u) {
        let a = g.lights[k * 3u];
        let d = a.xyz - p;
        let dist = length(d);
        // portée négative : loi du jeu ; au-delà de −4096 : lampe du décor (sans rebond)
        let placed = a.w < -4096.0;
        let range = select(abs(a.w), -a.w - 4096.0, placed);
        if (dist >= range) { continue; }
        let b = g.lights[k * 3u + 1u];
        let s = g.lights[k * 3u + 2u];
        let l = d / max(dist, 1e-3);
        var att = 1.0 - dist / range;
        att = att * att;
        if (a.w < 0.0) {
            // éclair d'un tir : atténuation des shaders `pointLight` et `spotLight` de 2019 (1/d²
            // ramené à 0 au bout de la portée, × portée), et rebond sans direction la nuit
            let ir = 1.0 / max(range, 1.1);
            let fill = select(att * g.light_n.y, 0.0, placed);
            // (lampe du décor : loi du jeu actuel, (1 − d / portée)²)
            let near = min(max((1.0 / max(dist * dist, 1e-4) - ir * ir) / (1.0 - ir * ir), 0.0) / ir, 9999.0);
            att = select(near, att, placed);
            var reach = 1.0;
            if (b.w > -1.5) {
                // (la longueur de la direction porte l'exposant du faisceau)
                let e = max(length(s.xyz), 1e-3);
                reach = pow(clamp((dot(-l, s.xyz / e) - s.w) / max(b.w - s.w, 1e-4), 0.0, 1.0), e);
            }
            att = att * reach;
            acc = acc + b.rgb * kd * (fill * reach);
        } else if (b.w > -1.5) {
            att = att * smoothstep(s.w, b.w, dot(-l, s.xyz));
        }
        let nl0 = dot(n, l);
        let ndl = max(nl0, 0.0);
        let diff = clamp(nl0 + s2, 0.0, 1.0) / ((1.0 + s2) * (1.0 + s2));
        let back = clamp(-nl0, 0.0, 1.0) * thin.y;
        if (att * (diff + back) <= 0.0) { continue; }
        let through = b.rgb * (att * back) * select(kd, base * (1.0 - mg.x), mg.w > 0.5);
        lamps_through = lamps_through + through;
        acc = acc + through;
        if (mg.w > 0.5) {
            acc = acc + b.rgb * att * scenery_lit(base, mg, n, v, l, ndl, diff);
            continue;
        }
        let h = normalize(l + v);
        let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
        let spec = fres * ((shin + 2.0) / 8.0) * pow(max(dot(n, h), 0.0), shin) * occ;
        acc = acc + b.rgb * att * (kd * diff + spec * ndl);
    }
    return acc;
}

// luminosité du dôme à l'heure du ciel (`EvComp` du jeu, hors alpha) ; 1 sans ciel de carte
fn dome_exposure() -> f32 {
    return select(1.0, g.skyp.w, g.skyp.w > 0.0);
}

// Brouillard du jeu (shader `fog`, désassemblé par PlanetSideLocal) : couleur tirée de la sonde du
// ciel dans la direction du regard (plus floue pour les canaux peu saturés de `g_fogColor`) et
// diffusion du soleil selon l'angle, le tout à la luminosité de `g_fogColor` ; densité en hauteur
// intégrée le long du rayon (`Density`, `Gradient`, `Floor`), distance bornée au milieu de
// `FadeRange`.
struct FogParts {
    // soleil diffusé et lumière du ciel, à la luminosité de `g_fogColor`
    sun: vec3<f32>,
    sky: vec3<f32>,
    // opacité, épaisseur optique, distance comptée (bornée)
    f: f32,
    od: f32,
    dist: f32,
};

// sonde du ciel à la hauteur `h` (sinus de l'élévation) dans l'azimut de `d`
fn probe_radiance_h(d: vec3<f32>, h: f32, lod: f32) -> vec3<f32> {
    let u = atan2(d.x, d.z) / 6.2831853 + 0.5;
    let v = acos(clamp(h, -1.0, 1.0)) / 3.1415927;
    return textureSampleLevel(t_probe, s_env, vec2<f32>(u, v), 0, lod).rgb;
}

fn fog_parts(dir: vec3<f32>, dist0: f32) -> FogParts {
    // couleur
    let fc = clamp(g.fog_color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let chroma = fc - vec3<f32>(min(fc.r, min(fc.g, fc.b)));
    let lum = dot(fc, vec3<f32>(0.299, 0.587, 0.114));
    // niveaux du jeu (`log2(32 (chroma + 1)) − 2`) sur sa sonde de 256 px de large ; celle du
    // studio en fait 512 (`environment::from_sky`), d'où un niveau de plus
    let lod = log2(32.0 * (chroma + vec3<f32>(1.0))) - 1.0;
    // le jeu lit aussi chaque canal plus près de l'horizon (`SampleSkyProbe`, fog.fx) : hauteur ×
    // (0,75 − chroma / 4), même azimut
    let hy = vec3<f32>(dir.y) * (vec3<f32>(0.75) - chroma * 0.25);
    let probe = vec3<f32>(probe_radiance_h(dir, hy.r, lod.r).r, probe_radiance_h(dir, hy.g, lod.g).g, probe_radiance_h(dir, hy.b, lod.b).b);
    let ca = dot(dir, normalize(-g.light_dir.xyz));
    let a8 = pow(max(ca * 0.5 + 0.5, 0.0), 8.0);
    let mie = 0.809524 * (a8 * a8 + 0.25);
    let mie2 = 0.409091 * (a8 + 0.5);
    let ray_ = 0.1875 * (ca * ca + 1.0);
    let k = (chroma * 2.0 - vec3<f32>(1.0)) * (chroma * 2.0 - vec3<f32>(1.0));
    let phase = vec3<f32>(mie2) + k * (vec3<f32>(mie) + chroma * (ray_ - mie) - vec3<f32>(mie2));
    // densité
    let dist = min(dist0, g.fog2.x);
    let od = g.fog.y * dist * fog_mean(dir, dist);
    // gain du soleil et part de la lumière du ciel : voir `SUN_LIGHT` et `FOG_SKY` dans sky.rs ; il
    // descend sous 1 quand la lune est haute (0,5 à 0,6 sur Hossin)
    let gain = abs(g.fog.x);
    return FogParts(phase * g.sun.rgb * gain * lum, probe * lum * g.fog_color.w, max(1.0 - exp(-od), 0.0), od, dist);
}

// densité moyenne du rayon jusqu'à `dist`, relativement au plancher (plus dense en dessous)
fn fog_mean(dir: vec3<f32>, dist: f32) -> f32 {
    let y0 = g.cam_pos.y;
    let y1 = y0 + dir.y * dist;
    let e0 = exp(min(-(y0 - g.fog.w) * g.fog.z, 20.0));
    let e1 = exp(min(-(y1 - g.fog.w) * g.fog.z, 20.0));
    let kk = (y1 - y0) * g.fog.z;
    if (abs(kk) > 0.01) { return (e0 - e1) / kk; }
    return e1;
}

// couleur (rgb, sans la luminosité réglée) et opacité du brouillard dans une direction
fn fog_terms(dir: vec3<f32>, dist: f32) -> vec4<f32> {
    if (g.fog.x <= 0.0) { return vec4<f32>(0.0); }
    let p = fog_parts(dir, dist);
    return vec4<f32>(p.sun + p.sky, p.f);
}

// Part du brouillard éclairée par le soleil (variante ombrée du shader `fog` du jeu) : le rayon
// est parcouru à travers les cartes d'ombre du décor, la densité de chaque pas comptée éclairée ou
// non ; hors de ces cartes, tout est éclairé. Pas un peu plus serrés près de l'œil
// (t = L·s·(1 + s) / 2). Le jeu fait 24 pas réguliers puis floute sa carte de brume en étoile autour
// du soleil (`fogblur`) ; ici, sans carte à flouter, les quatre pixels d'un bloc de 2 × 2 se
// partagent les départs, puis prennent leur moyenne (dérivées d'écran). Le soleil diffusé est multiplié par (1 − e^(−épaisseur éclairée)) / (1 − e^(−totale)).
fn fog_sunlit(dir: vec3<f32>, dist: f32, od: f32, wpos: vec3<f32>) -> f32 {
    if (g.shadow.x < 0.5 || g.screen.z <= 0.0 || od < 0.005) { return 1.0; }
    let len = min(dist, g.screen.w);
    if (len <= 0.0) { return 1.0; }
    let n = i32(g.vol.w * 1.5);
    // décalage des pas : bruit de gradient entrelacé sur le bloc de 2 × 2, plus un quart de pas par pixel
    let clip = g.view_proj * vec4<f32>(wpos, 1.0);
    let px = floor((clip.xy / max(clip.w, 1e-4) * vec2<f32>(0.5, -0.5) + 0.5) * g.screen.xy);
    let block = floor(px * 0.5);
    let q = px - block * 2.0;
    let j = fract(52.982919 * fract(dot(block, vec2<f32>(0.06711056, 0.00583715))) + 0.25 * (q.x + 2.0 * q.y));
    var tot = 0.0;
    var shade = 0.0;
    for (var i = 0; i < n; i++) {
        let s = (f32(i) + j) / f32(n);
        let t = len * s * (0.5 + 0.5 * s);
        let p = g.cam_pos.xyz + dir * t;
        // densité × longueur du pas (dt = L (1/2 + s) / n)
        let w = exp(min(-(p.y - g.fog.w) * g.fog.z, 20.0)) * (len * (0.5 + s) / f32(n));
        tot += w;
        var v = decor_point(p);
        if (g.char_shadow.x > 0.5) { v = v * shadow_point(g.char_vp, 0, p, false); }
        shade += w * (1.0 - v);
    }
    // part d'ombre mesurée, sur le bout de rayon parcouru
    let od_shade = min(g.fog.y * len * fog_mean(dir, len) * shade / max(tot, 1e-6), od);
    let lit = clamp((1.0 - exp(-(od - od_shade))) / max(1.0 - exp(-od), 1e-5), 0.0, 1.0);
    // moyenne du bloc
    let row = lit + select(-0.5, 0.5, q.x < 0.5) * dpdxFine(lit);
    let mean = row + select(-0.5, 0.5, q.y < 0.5) * dpdyFine(row);
    return mix(1.0, clamp(mean, 0.0, 1.0), g.screen.z);
}

// brouillard sur une surface, puis fondu du décor dans le ciel (lui aussi dans le brouillard), là
// où le terrain s'arrête ; `sunlit` : part du soleil que la brume reçoit. Affine en `c`. Le fondu
// suit le shader `CompositeSky` du jeu : 6x⁵ − 15x⁴ + 10x³ sur `FadeRange` (`g_fogSkyNear`,
// `g_fogSkyFar`).
fn fog_over(c: vec3<f32>, p: FogParts, sunlit: f32, dir: vec3<f32>, dist: f32) -> vec3<f32> {
    let o = mix(c, (p.sun * sunlit + p.sky) * g.quality.y, p.f);
    let k = smooth5(clamp((dist - g.fog2.y) / max(g.fog2.z - g.fog2.y, 1e-3), 0.0, 1.0));
    if (k <= 0.0) { return o; }
    let far = fog_terms(dir, 1.0e6);
    return mix(o, mix(sky_color(dir), far.rgb * g.quality.y, far.a), k);
}

fn apply_fog(c: vec3<f32>, wpos: vec3<f32>) -> vec3<f32> {
    if (g.fog.x <= 0.0) { return c; }
    let ray = wpos - g.cam_pos.xyz;
    let dist = length(ray);
    let dir = ray / max(dist, 1e-4);
    return fog_over(c, fog_parts(dir, dist), 1.0, dir, dist);
}

// comme `apply_fog`, avec l'ombre que le décor fait dans la brume (surfaces opaques, ciel)
fn apply_fog_shadowed(c: vec3<f32>, wpos: vec3<f32>) -> vec3<f32> {
    if (g.fog.x <= 0.0) { return c; }
    let ray = wpos - g.cam_pos.xyz;
    let dist = length(ray);
    let dir = ray / max(dist, 1e-4);
    let p = fog_parts(dir, dist);
    return fog_over(c, p, fog_sunlit(dir, p.dist, p.od, wpos), dir, dist);
}

// Part de la couleur d'une surface que le brouillard laisse passer (`fog_over` est affine en `c` :
// c × cette part + la brume, puis le fondu dans le ciel).
fn fog_keep(wpos: vec3<f32>) -> f32 {
    if (g.fog.x <= 0.0) { return 1.0; }
    let ray = wpos - g.cam_pos.xyz;
    let dist = length(ray);
    let p = fog_parts(ray / max(dist, 1e-4), dist);
    let k = smooth5(clamp((dist - g.fog2.y) / max(g.fog2.z - g.fog2.y, 1e-3), 0.0, 1.0));
    return (1.0 - p.f) * (1.0 - k);
}

// part que laissent passer les rayons du soleil (`sun_shafts`, affine en `c` lui aussi)
fn shafts_keep(wpos: vec3<f32>) -> f32 {
    if (g.vol.x <= 0.0 || g.shadow.x < 0.5) { return 1.0; }
    return exp(-g.vol.x * min(distance(wpos, g.cam_pos.xyz), g.vol.y));
}

// rayons du soleil (« Fog Shadows » du jeu) : lumière du soleil diffusée par l'air le long du
// rayon caméra → surface, là seulement où le soleil arrive. Les points hors de la carte d'ombre
// du décor ne comptent pas (sinon tout le lointain s'éclairerait d'un voile uniforme).
fn sun_shafts(c: vec3<f32>, wpos: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    if (g.vol.x <= 0.0 || g.shadow.x < 0.5) { return c; }
    let ray = wpos - g.cam_pos.xyz;
    let dist = length(ray);
    let dir = ray / max(dist, 1e-4);
    let len = min(dist, g.vol.y);
    let n = i32(g.vol.w);
    let dt = len / f32(n);
    // départ décalé d'un pixel à l'autre (bruit de gradient entrelacé) : pas de bandes
    let jit = fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
    var lit = 0.0;
    for (var k = 0; k < n; k++) {
        let t = (f32(k) + jit) * dt;
        let p = g.cam_pos.xyz + dir * t;
        var v = shadow_point(g.light_vp, 1, p, true);
        if (g.char_shadow.x > 0.5) { v = v * shadow_point(g.char_vp, 0, p, false); }
        lit += v * exp(-g.vol.x * t);
    }
    // diffusion de Henyey-Greenstein, ramenée à 1 en moyenne : forte face au soleil
    let cs = dot(dir, normalize(-g.light_dir.xyz));
    let a = g.vol.z;
    let phase = (1.0 - a * a) / pow(max(1.0 + a * a - 2.0 * a * cs, 1e-4), 1.5);
    let scat = g.sun.rgb * g.quality.y * (g.vol.x * lit * dt * phase);
    return c * exp(-g.vol.x * len) + scat;
}

// soleil en un point de l'air (une seule lecture). `masked` : hors de la carte, 0 (le point ne
// compte pas) ; sinon 1 (rien n'y fait d'ombre)
fn shadow_point(vp: mat4x4<f32>, layer: i32, p: vec3<f32>, masked: bool) -> f32 {
    let lp = vp * vec4<f32>(p, 1.0);
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0 || lp.z >= 1.0) { return select(1.0, 0.0, masked); }
    let v = textureSampleCompareLevel(t_shadow, s_shadow, uv, layer, lp.z);
    if (!masked) { return v; }
    return v * smoothstep(0.0, 0.08, edge);
}

// soleil en un point de l'air à travers le décor (une lecture par carte) : la carte précise là où
// elle porte, la lointaine au-delà
fn decor_point(p: vec3<f32>) -> f32 {
    let near = shadow_weight(g.light_vp, p);
    var v = 1.0;
    if (near < 1.0 && g.far_shadow.x > 0.5) {
        v = mix(1.0, shadow_point(g.far_vp, 2, p, false), shadow_weight(g.far_vp, p));
    }
    if (near <= 0.0) { return v; }
    return mix(v, shadow_point(g.light_vp, 1, p, false), near);
}

// poids d'une carte d'ombre en un point : 1 dedans, fondu à 0 sur ses bords (pas de limite nette
// entre ombre et lumière)
fn shadow_weight(vp: mat4x4<f32>, p: vec3<f32>) -> f32 {
    let lp = vp * vec4<f32>(p, 1.0);
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    if (lp.z >= 1.0) { return 0.0; }
    return smoothstep(0.0, 0.08, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
}

// direction vers le soleil pour les surfaces, relevée comme celle des cartes d'ombre
// (`Renderer::surface_light`)
fn surface_light() -> vec3<f32> {
    let l = normalize(-g.light_dir.xyz);
    let y = g.light_dir.w;
    if (y <= 0.0 || l.y >= y) { return l; }
    return vec3<f32>(normalize(l.xz) * sqrt(1.0 - y * y), y).xzy;
}

// 1 = éclairé par le soleil, 0 = dans l'ombre ; filtrage 3×3 pour adoucir les bords
fn shadow_layer(vp: mat4x4<f32>, layer: i32, wpos: vec3<f32>) -> f32 {
    let lp = vp * vec4<f32>(wpos, 1.0);
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || lp.z >= 1.0) { return 1.0; }
    let r = i32(g.quality.x);
    var s = 0.0;
    for (var y = -r; y <= r; y++) {
        for (var x = -r; x <= r; x++) {
            s += textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2<f32>(f32(x), f32(y)) * g.shadow.y, layer, lp.z);
        }
    }
    let side = f32(2 * r + 1);
    return s / (side * side);
}

// Ombre sur une feuille, comme le shader `ShadowProjector` du jeu : chaque lecture de la carte avance
// un peu plus vers le soleil, jusqu'à `deep` mètres. Ce qui est tout près d'elle (les feuilles de sa
// propre couronne) ne la cache qu'en partie, et la lumière entre dans l'épaisseur du feuillage. Deux
// flous gaussiens, en largeur et en hauteur, de sept lectures chacun (écart type 2,16), multipliés.
//
// Le jeu avance de 2 × transparence × la longueur d'une ligne de la matrice de sa carte d'ombre : une
// ligne qui mêle largeur et profondeur, et vaut bien plus qu'un mètre de profondeur. `LEAF_DEPTH` (m)
// est donc mesurée, sur six captures, du buisson d'Amerish à 6 m aux arbres d'Indar à 175 m. Essayés :
// 0, 2, 6, 10, 20, 60, 200 et 2000 ; de 60 à 200, l'ombre des couronnes est celle du jeu.
const LEAF_DEPTH: f32 = 100.0;
fn shadow_deep(vp: mat4x4<f32>, layer: i32, wpos: vec3<f32>, deep: f32) -> f32 {
    if (deep <= 0.0) { return shadow_layer(vp, layer, wpos); }
    let lp = vp * vec4<f32>(wpos, 1.0);
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || lp.z >= 1.0) { return 1.0; }
    let dz = min(deep * length(vec3<f32>(vp[0].z, vp[1].z, vp[2].z)), lp.z);
    let h = g.shadow.y * 0.5;
    // ombres sans filtrage : la variante légère du jeu, quatre lectures
    if (g.quality.x < 0.5) {
        return 0.25 * (textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2<f32>(h, 0.5 * h), layer, lp.z - dz * 0.125)
            + textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2<f32>(-0.5 * h, h), layer, lp.z - dz * 0.375)
            + textureSampleCompareLevel(t_shadow, s_shadow, uv - vec2<f32>(h, 0.5 * h), layer, lp.z - dz * 0.625)
            + textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2<f32>(0.5 * h, -h), layer, lp.z - dz * 0.875));
    }
    let mid = 0.3124 * textureSampleCompareLevel(t_shadow, s_shadow, uv, layer, lp.z - dz * 0.0714);
    var s = vec2<f32>(mid);
    for (var k = 0; k < 6; k++) {
        let j = f32(k % 3);
        let side = select(1.0, -1.0, k > 2);
        let o = side * h * (1.42 + 1.908 * j);
        let w = select(select(0.014, 0.0877, j < 1.5), 0.2421, j < 0.5);
        let z = lp.z - dz * (0.2143 + 0.14286 * f32(k));
        s += w * vec2<f32>(
            textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2<f32>(o, 0.0), layer, z),
            textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2<f32>(0.0, o), layer, z));
    }
    return min(s.x * s.y, 1.0);
}

// ombre des personnages (la carte les contient tous : hors de la carte, rien ne fait d'ombre)
fn char_shadow_at(wpos: vec3<f32>, n: vec3<f32>) -> f32 {
    if (g.char_shadow.x < 0.5) { return 1.0; }
    return shadow_layer(g.char_vp, 0, wpos + n * g.char_shadow.w);
}

// courbe du shader `globalLight` du jeu : 6x⁵ − 15x⁴ + 10x³
fn smooth5(x: f32) -> f32 {
    return x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
}

// Ombre des nuages, comme le shader `globalLight` du jeu (sa variante choisie par le réglage
// `HighQualityLighting` ; l'autre n'en a pas) : du point éclairé, on remonte vers le soleil
// jusqu'au plafond des cumulus. Ce décalage s'efface quand le soleil descend (de 0,4 à −0,2 de
// hauteur, courbe `smooth5`). Le point du plafond lit le bruit 3D qui ronge les nuages et la
// densité des cumulus (le jeu la reçoit déjà pesée par `TextureDensityWeights`, voir son shader
// `CloudBlend`), aux mêmes coordonnées que les nuages du ciel (`clouds` du ciel). Opacité :
// densité rongée × 4, × `ShadowAlpha`. Elle ne retire que la lumière directe du soleil.
// 1 = pas de nuage, 0 = ombre pleine.
fn cloud_shadow_at(wpos: vec3<f32>) -> f32 {
    let power = g.cloud_sw.w;
    if (power <= 0.0) { return 1.0; }
    let t = g.quality2.w;
    let h = g.cloud_sa.z;
    let p = wpos + g.cloud_so.xyz;
    let sd = g.light_dir.xyz;
    let sy = select(sd.y, -1e-4, abs(sd.y) < 1e-4);
    let fade = smooth5(clamp((0.2 - sd.y) * 1.6666666, 0.0, 1.0));
    let q = (sd.xz / sy * max(h - p.y, 0.0) * fade + p.xz) / max(h, 1.0);
    let scroll = g.cloud_st.zw * t;
    // bruit : même tranche et même défilement que les nuages du ciel
    let nuv = vec3<f32>(q.x * g.cloud_st.y + scroll.x, 0.6 + g.cloud_sa.x * t * 0.01, q.y * g.cloud_st.y + scroll.y);
    let nz = textureSampleLevel(t_noise3, s_noise3, nuv, 0.0).r;
    let erode = smooth5(clamp(2.0 * nz * g.cloud_sa.y, 0.0, 1.0));
    let d = dot(textureSample(t_cloud_density, s_noise3, q * g.cloud_st.x * 0.1 + scroll).rgb, g.cloud_sw.rgb);
    let a = clamp(clamp((d - erode * d) * 4.0, 0.0, 1.0) * power, 0.0, 1.0);
    return 1.0 - a;
}

// ombre du décor, nuages compris : carte précise autour des personnages, fondue sur ses bords dans
// la carte lointaine
fn decor_shadow_at(wpos: vec3<f32>, n: vec3<f32>) -> f32 {
    return decor_shadow_deep(wpos, n, 0.0);
}

fn decor_shadow_deep(wpos: vec3<f32>, n: vec3<f32>, deep: f32) -> f32 {
    let clouds = cloud_shadow_at(wpos);
    if (g.shadow.x < 0.5) { return clouds; }
    let p = wpos + n * g.shadow.w;
    let near = shadow_weight(g.light_vp, p);
    var v = 1.0;
    if (near < 1.0 && g.far_shadow.x > 0.5) {
        let q = wpos + n * g.far_shadow.w;
        v = mix(1.0, shadow_deep(g.far_vp, 2, q, deep), shadow_weight(g.far_vp, q));
    }
    if (near > 0.0) { v = mix(v, shadow_deep(g.light_vp, 1, p, deep), near); }
    // l'ombre du jeu ne retire qu'une part du soleil (voir `sky::shadow_strength`)
    return clouds * mix(1.0, v, g.far_shadow.y);
}

// même base que environment::sh_basis
fn env_irradiance(d: vec3<f32>) -> vec3<f32> {
    let x = d.x; let y = d.y; let z = d.z;
    var e = g.sh[0].xyz * 0.282095;
    e += g.sh[1].xyz * (0.488603 * y);
    e += g.sh[2].xyz * (0.488603 * z);
    e += g.sh[3].xyz * (0.488603 * x);
    e += g.sh[4].xyz * (1.092548 * x * y);
    e += g.sh[5].xyz * (1.092548 * y * z);
    e += g.sh[6].xyz * (0.315392 * (3.0 * z * z - 1.0));
    e += g.sh[7].xyz * (1.092548 * x * z);
    e += g.sh[8].xyz * (0.546274 * (x * x - y * y));
    return max(e, vec3<f32>(0.0));
}

// rotation du panorama autour de la verticale
fn env_dir(d: vec3<f32>) -> vec3<f32> {
    let c = cos(g.env.y);
    let s = sin(g.env.y);
    return vec3<f32>(c * d.x - s * d.z, d.y, s * d.x + c * d.z);
}

// panorama équirectangulaire : u = 0,5 vers +Z, v = 0 au zénith ; `env.x` 2 : la sonde du ciel de
// la carte éclaire la scène
fn env_radiance(d: vec3<f32>, lod: f32) -> vec3<f32> {
    let u = atan2(d.x, d.z) / 6.2831853 + 0.5;
    let v = acos(clamp(d.y, -1.0, 1.0)) / 3.1415927;
    if (g.env.x > 1.5) { return textureSampleLevel(t_probe, s_env, vec2<f32>(u, v), 1, lod).rgb; }
    return textureSampleLevel(t_env, s_env, vec2<f32>(u, v), lod).rgb;
}

// part spéculaire intégrée sur l'environnement (approximation de Karis)
fn env_brdf(f0: vec3<f32>, rough: f32, ndv: f32) -> vec3<f32> {
    let r = rough * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

// Dose de reflet du ciel que donne la table du jeu (`g_brdfLookupTexture`), approchée à 0,025 près :
// bien plus forte que `env_brdf` sous un angle rasant. Pour l'eau des marais et le feuillage.
fn game_dose(f0: vec3<f32>, rough: f32, ndv: f32) -> vec3<f32> {
    let k = 1.0 - clamp(ndv, 0.0, 1.0);
    let b = k * k * k * k * k / (1.0 + 6.0 * rough * rough);
    return f0 * (1.0 - b) + b;
}

// Sortie des passes de la scène : la couleur, et la lumière d'ambiance (ciel, reflets) qu'elle
// contient, brouillard compris. L'occlusion ambiante du post-traitement ne retire que celle-ci,
// comme l'éclairage du jeu (`globalLight`) qui n'occulte pas le soleil. Les deux cibles sont
// mélangées de la même façon : une surface translucide estompe l'ambiance de ce qu'elle couvre.
struct SceneOut {
    @location(0) color: vec4<f32>,
    // (alpha : rugosité, pour les reflets d'écran du post-traitement ; 1 : aucun. Une surface
    // translucide la ramène vers 1 selon son alpha, ce qui estompe les reflets de ce qu'elle couvre)
    @location(1) ambient: vec4<f32>,
};
// passe sans lumière d'ambiance à occulter (translucides, lignes, ombre au sol)
fn scene_out(c: vec4<f32>) -> SceneOut {
    return SceneOut(c, vec4<f32>(0.0, 0.0, 0.0, c.a));
}
// ambiance de la surface que `shade` vient d'éclairer
var<private> shade_amb: vec3<f32>;
// feuille vue de dos : comme le jeu, d'après le sens de ses triangles et non sa normale, que les
// couronnes d'arbres ont tournée vers le ciel des deux côtés
var<private> leaf_back: bool = false;
// échantillons MSAA du pixel que la surface couvre (feuillages : ceux où l'alpha est opaque)
var<private> shade_mask: u32 = 0xffffffffu;
// sa rugosité si elle reçoit des reflets d'écran (décor), sinon 1
var<private> shade_rough: f32;
// sa normale, relief des textures compris, que suivent ces reflets
var<private> shade_n: vec3<f32>;
// sa dose de reflet non métallique (0 à 1), que l'eau des marais posée dessus reprend
var<private> shade_gloss: f32;
// lumière des lampes du décor qui traverse une plante à contre-jour (voir `decor_lamps`)
var<private> lamps_through: vec3<f32>;

// sortie des modèles : en plus de `SceneOut`, la normale ramenée de [−1, 1] à [0, 1] et la dose de
// reflet (`shade_gloss`)
struct MeshOut {
    @location(0) color: vec4<f32>,
    @location(1) ambient: vec4<f32>,
    @location(2) normal: vec4<f32>,
};
// comme `MeshOut`, avec les échantillons couverts du pixel
struct CutOut {
    @location(0) color: vec4<f32>,
    @location(1) ambient: vec4<f32>,
    @location(2) normal: vec4<f32>,
    @builtin(sample_mask) mask: u32,
};

struct ActorU {
    tint: vec4<f32>,
    flags: vec4<f32>,
    // camouflage : x intensité (0 = aucun), y répétitions sur le dépliage UV1, z opacité du jeu
    // (`g_TilingTintOpacity`), w rotation (radians)
    camo: vec4<f32>,
    // dégradé du camouflage (linéaire) : haute lumière (w : 1 si c'est le dégradé neutre du jeu),
    // ton moyen, ombre
    camo_hi: vec4<f32>,
    camo_mid: vec4<f32>,
    camo_sh: vec4<f32>,
    // décalcomanie : x opacité (0 = aucune)
    decal: vec4<f32>,
    // place de l'acteur dans le monde (racine)
    root: mat4x4<f32>,
    // déplacement : x distance parcourue le long de son axe +z (m, chenilles `TankTread`)
    motion: vec4<f32>,
};
@group(1) @binding(0) var<storage, read> bones: array<mat4x4<f32>>;
@group(1) @binding(1) var<uniform> actor: ActorU;

// matériau : couleur (sRGB), relief _N (linéaire, DXT5nm), _S (linéaire), motif de camouflage (sRGB)
@group(2) @binding(0) var t_diffuse: texture_2d<f32>;
@group(2) @binding(1) var t_normal: texture_2d<f32>;
@group(2) @binding(2) var t_spec: texture_2d<f32>;
@group(2) @binding(3) var s_tex: sampler;
@group(2) @binding(4) var t_camo: texture_2d<f32>;
struct MaterialU {
    // x : 1 si ce matériau reçoit un camouflage, y : 1 s'il reçoit une décalcomanie,
    // z : 1 s'il est découpé par l'alpha (feuillages), w : surface particulière (1 = terrain,
    // relief en repère du monde ; 2 = eau)
    flags: vec4<f32>,
    // terrain : côté d'une répétition du détail du sol (x) et de la roche (y), en m ; z et w :
    // 1 si ce détail est présent
    detail: vec4<f32>,
    // x : 1 si le détail répété du jeu est présent (choix `_DS` + cubemap), y : 1 s'il a une
    // couleur superposée, z : terrain, côtés où le détail s'estompe, w : 1 si `t_overlay` est
    // le masque de teinte de la flore du sol
    extra: vec4<f32>,
    // x : répétitions des motifs du détail sur UV1 (paramètre du matériau du jeu) ; y : 1 si le
    // terrain a sa carte de mélange des écosystèmes (`t_dsel`, couches dans `t_dcube` et `t_econ`)
    extra2: vec4<f32>,
    // terrain mélangé : écosystèmes des 4 tuiles du quart (5 chacune, la tuile (ligne x,
    // colonne z) en (ligne * 2 + colonne) * 5) : couche (−1 : aucune) et côté d'une répétition (m)
    eco_layer: array<vec4<f32>, 5>,
    eco_size: array<vec4<f32>, 5>,
    // contraste du mélange de chaque écosystème (`blendStrength`)
    eco_blend: array<vec4<f32>, 5>,
    // spéculaire min, max, brillance min, max de chaque écosystème (`specMinMax`)
    eco_spec: array<vec4<f32>, 20>,
    // chenilles (`TankTread`) : x défilement de u (UV0) par mètre parcouru par l'acteur ;
    // y et z : 1 si le relief, le `_S` a été chargé en sRGB (à relire en valeurs brutes) ;
    // w : 1 si le bleu du relief porte la lumière propre (feuillages)
    motion: vec4<f32>,
};
@group(2) @binding(5) var<uniform> mat: MaterialU;
@group(2) @binding(6) var t_decal: texture_2d<f32>;
// détail répété du jeu : choix `_DS` (UV0), six motifs (UV1), couleur superposée `_OC` (UV1)
@group(2) @binding(7) var t_dsel: texture_2d<f32>;
@group(2) @binding(8) var t_dcube: texture_2d_array<f32>;
@group(2) @binding(9) var t_overlay: texture_2d<f32>;
// couleur et relief du maillage (UV0) : comme `s_tex`, mais sans boucler pour le terrain
@group(2) @binding(10) var s_main: sampler;
// terrain mélangé : relief des détails d'écosystème (une couche chacun, comme un `_N`)
@group(2) @binding(11) var t_econ: texture_2d_array<f32>;
// structures : masque de mélange de `StructureBlend` (UV2)
@group(2) @binding(12) var t_blend: texture_2d<f32>;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) uv1: vec2<f32>,
    @location(7) uv2: vec2<f32>,
    // poids du balancement dans le vent (plantes, voir `forgelight::Vertex::color`)
    @location(8) color: vec4<f32>,
};

struct VOut {
    // (`invariant` : la scène repasse exactement sur la profondeur préalable)
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) wpos: vec3<f32>,
    @location(3) tangent: vec4<f32>,
    @location(4) uv1: vec2<f32>,
    @location(5) uv2: vec2<f32>,
    // teinte de l'instance (flore du sol), 0 = aucune
    @location(6) tint: vec3<f32>,
    // position du sommet dans le modèle, au repos (bruit de l'Auraxium)
    @location(7) opos: vec3<f32>,
    // `uv`, lue en un point du pixel que le triangle couvre vraiment (feuillages, voir `shade`)
    @location(8) @interpolate(perspective, centroid) uvc: vec2<f32>,
};

// terrain sans carte de relief : spéculaire et brillance moyens des écosystèmes du jeu (milieu de
// leurs bornes `specMinMax`). Les autres quarts ont les leurs (`decor::terrain_normals`)
const TERRAIN_FAR_SPEC: vec2<f32> = vec2<f32>(0.3, 0.25);
// camouflage en niveaux de gris : luminosité (linéaire) de _C pour laquelle le motif garde ses
// valeurs telles quelles (dégradé calé sur la tenue)
const CAMO_REF: f32 = 0.2;
// assombrissement des joints du détail répété (canal R de ses motifs)
const DETAIL_SEAMS: f32 = 0.35;
// couleur superposée : multiplication par 2 en sRGB, soit ≈ 2^2,2 en linéaire (gris = neutre)
const OVERLAY_GAIN: f32 = 4.59;
// luminosité (linéaire) d'une lumière de texture à pleine dose (canal B de _S = 1), avant
// l'intensité réglée dans la qualité graphique : 4 fois le seuil du bloom (les LED du jeu ont
// une dose de 0,5 à 0,7 : 2 à 3 en linéaire)
const EMISSIVE_GAIN: f32 = 4.0;
// plafond de cette lumière, sur son canal le plus fort (`g_emissiveCorrectionLimit`, ajouté au jeu
// après 2019) : une lampe jaune très vive reste jaune au lieu de virer au blanc. Sa valeur, fixée
// par le programme du jeu, est calée sur les lampes des ponts d'Esamir et d'Indar : 24 / 12
const SCENERY_EMISSIVE_MAX: f32 = 2.0;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// terrain mélangé (shader `Terrain5LayerLod` du jeu, désassemblé) : le détail est projeté sur un
// seul plan du monde, celui que la normale regarde le plus ; près des arêtes seulement, un second
// plan s'y fond. Plans : dessus (z, x), côtés x (z, −y) et z (x, −y). `ax`, `ay` : directions où
// penchent les composantes X et Y de la normale du détail (signées selon la face), à tourner
// autour de la normale (voir le dessin du terrain).
struct EcoPlane {
    uv: vec2<f32>,
    dx: vec2<f32>,
    dy: vec2<f32>,
    ax: vec3<f32>,
    ay: vec3<f32>,
};
fn eco_plane(axis: u32, sgn: f32, p: vec3<f32>, gx: vec3<f32>, gy: vec3<f32>) -> EcoPlane {
    var o: EcoPlane;
    if (axis == 1u) {
        o = EcoPlane(p.zx, gx.zx, gy.zx, vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0));
    } else if (axis == 0u) {
        o = EcoPlane(vec2<f32>(p.z, -p.y), vec2<f32>(gx.z, -gx.y), vec2<f32>(gy.z, -gy.y), vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0));
    } else {
        o = EcoPlane(vec2<f32>(p.x, -p.y), vec2<f32>(gx.x, -gx.y), vec2<f32>(gy.x, -gy.y), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0));
    }
    o.ax *= sgn;
    o.ay *= sgn;
    return o;
}

// détail d'un écosystème : `c` couleur du `_cnx` (RGB, sRGB, 0,5 = neutre) et hauteur de mélange
// (A) ; `s` spéculaire et brillance ramenés aux bornes de l'écosystème ; `d` penchée de la normale
struct EcoSample {
    c: vec4<f32>,
    s: vec2<f32>,
    d: vec3<f32>,
};
fn eco_tap(li: i32, sc: f32, pl: EcoPlane) -> EcoSample {
    let a = textureSampleGrad(t_dcube, s_tex, pl.uv * sc, li, pl.dx * sc, pl.dy * sc);
    let r = textureSampleGrad(t_econ, s_tex, pl.uv * sc, li, pl.dx * sc, pl.dy * sc);
    return EcoSample(a, r.rb, (r.a * 2.0 - 1.0) * pl.ax + (r.g * 2.0 - 1.0) * pl.ay);
}
// emplacement `k` du matériau, sur le plan principal et, avec le poids `w2`, le second
fn eco_sample(k: u32, p1: EcoPlane, p2: EcoPlane, w2: f32) -> EcoSample {
    var o = EcoSample(vec4<f32>(0.5), vec2<f32>(0.5), vec3<f32>(0.0));
    let layer = mat.eco_layer[k / 4u][k % 4u];
    if (layer > -0.5) {
        let li = i32(layer + 0.5);
        let sc = 1.0 / max(mat.eco_size[k / 4u][k % 4u], 0.1);
        o = eco_tap(li, sc, p1);
        if (w2 > 0.0) {
            let o2 = eco_tap(li, sc, p2);
            o = EcoSample(mix(o.c, o2.c, w2), mix(o.s, o2.s, w2), mix(o.d, o2.d, w2));
        }
    }
    let m = mat.eco_spec[k];
    o.s = vec2<f32>(mix(m.x, m.y, o.s.x), mix(m.z, m.w, o.s.y));
    return o;
}

// couleur et hauteur moyennes du détail de l'emplacement `k` (dernier niveau de sa texture)
fn eco_mean(k: u32) -> vec4<f32> {
    let layer = mat.eco_layer[k / 4u][k % 4u];
    if (layer < -0.5) { return vec4<f32>(0.5); }
    let top = f32(textureNumLevels(t_dcube) - 1u);
    return textureSampleLevel(t_dcube, s_tex, vec2<f32>(0.5), i32(layer + 0.5), top);
}

// teinte `t` telle que overlay(t, m) = b (voir `overlay`), par canal
fn overlay_inverse(b: vec3<f32>, m: vec3<f32>) -> vec3<f32> {
    let lo = b / max(2.0 * m, vec3<f32>(1e-3));
    let hi = (b - (2.0 * m - 1.0)) / max(2.0 - 2.0 * m, vec3<f32>(1e-3));
    return clamp(select(hi, lo, m < vec3<f32>(0.5)), vec3<f32>(0.0), vec3<f32>(1.0));
}

// mélange « overlay » du jeu (terrain) : `m` = 0 donne 0, 0,5 donne `b`, 1 donne 1
fn overlay(b: vec4<f32>, m: vec4<f32>) -> vec4<f32> {
    let lo = clamp(m * 2.0, vec4<f32>(0.0), vec4<f32>(1.0));
    return clamp(m * 2.0 - 1.0, vec4<f32>(0.0), vec4<f32>(1.0)) * (1.0 - b * lo) + b * lo;
}

// Détail de relief des structures du jeu (`Structure`, `StructureBlend`, désassemblés) : la
// direction `d` (`_DS` × 2 − 1) pèse jusqu'à trois faces de la cubemap de motifs (|d.x|, |d.y|,
// |d.z|), son signe choisit la face. Le jeu lit sa cubemap avec les directions ± (0,5 ; u ; v),
// ± (v ; 0,5 ; u) et ± (u ; v ; 0,5), (u, v) étant la place dans la répétition (fract(UV ×
// fréquence) − 0,5) : ici, les mêmes texels de chaque face (conventions des cubemaps D3D), donc
// des motifs transposés ou retournés selon la face. Renvoie le relief X, Y (A et G × 2 − 1) et
// les joints (R), pondérés.
fn structure_detail(d: vec3<f32>, uvf: vec2<f32>, bias: f32) -> vec3<f32> {
    let f = fract(uvf) - 0.5;
    let k = exp2(bias);
    let gx = dpdx(uvf) * k;
    let gy = dpdy(uvf) * k;
    // faces X et Y : u et v échangés
    let sx = textureSampleGrad(t_dcube, s_tex, vec2<f32>(0.5 - f.y, select(0.5 + f.x, 0.5 - f.x, d.x > 0.0)), select(1, 0, d.x > 0.0), gx.yx, gy.yx);
    let sy = textureSampleGrad(t_dcube, s_tex, vec2<f32>(select(0.5 - f.y, 0.5 + f.y, d.y > 0.0), 0.5 + f.x), select(3, 2, d.y > 0.0), gx.yx, gy.yx);
    let sz = textureSampleGrad(t_dcube, s_tex, vec2<f32>(0.5 + f.x, select(0.5 + f.y, 0.5 - f.y, d.z > 0.0)), select(5, 4, d.z > 0.0), gx, gy);
    let a = abs(d);
    let r = sx.agr * a.x + sy.agr * a.y + sz.agr * a.z;
    return vec3<f32>(r.xy * 2.0 - (a.x + a.y + a.z), r.z);
}

// couleur superposée des structures (« overlay » du jeu, sur la couleur et la rugosité, en valeurs
// sRGB) : texture `o` (gris 0,5 = neutre) dosée par le masque `k`
fn structure_overlay(b: vec4<f32>, o: vec4<f32>, k: f32) -> vec4<f32> {
    return overlay(b, k * (o - 0.5) + 0.5);
}

// texture lue en valeurs brutes : reconvertie si elle a été chargée en sRGB (`srgb` = 1)
fn raw_value(c: vec4<f32>, srgb: f32) -> vec4<f32> {
    return vec4<f32>(select(c.rgb, to_srgb(c.rgb), srgb > 0.5), c.a);
}

// nappe de brouillard (`GroundFog`, `mat.extra2.w` = 3) : le vertex shader du jeu la relève d'un
// mètre, après la matrice monde
fn fog_lift() -> vec4<f32> {
    return vec4<f32>(0.0, select(0.0, 1.0, abs(mat.extra2.w - 3.0) < 0.5), 0.0, 0.0);
}

@vertex
fn vs_main(v: VIn) -> VOut {
    let m = bones[v.joints.x] * v.weights.x
          + bones[v.joints.y] * v.weights.y
          + bones[v.joints.z] * v.weights.z
          + bones[v.joints.w] * v.weights.w;
    let wp = m * vec4<f32>(v.pos, 1.0) + fog_lift();
    var o: VOut;
    o.clip = g.view_proj * wp;
    o.normal = (m * vec4<f32>(v.normal, 0.0)).xyz;
    // chenilles : la texture défile avec la distance parcourue (`TankTread.efb` du jeu)
    o.uv = v.uv + vec2<f32>(mat.motion.x * actor.motion.x, 0.0);
    o.wpos = wp.xyz;
    o.tangent = vec4<f32>((m * vec4<f32>(v.tangent.xyz, 0.0)).xyz, v.tangent.w);
    o.uv1 = v.uv1;
    o.uv2 = v.uv2;
    o.uvc = o.uv;
    o.tint = vec3<f32>(0.0);
    o.opos = v.pos;
    return o;
}

// Flore du sol (shader `FloraModelInstanced` du jeu) : distance d'une plante, 1 = 60 m (la hauteur
// compte moitié moins). La plante rapetisse avec elle, jusqu'à la moitié de sa hauteur, s'efface
// à partir des trois quarts et n'est plus dessinée au-delà de 1.
fn flora_distance(p: vec3<f32>) -> f32 {
    return length((p - g.cam_pos.xyz) * vec3<f32>(1.0 / 60.0, 1.0 / 120.0, 1.0 / 60.0));
}
// décor : modèles rigides instanciés, une matrice monde par instance (dans `bones`) ; sa ligne w
// porte la teinte de la flore du sol
@vertex
fn vs_static(v: VIn, @builtin(instance_index) inst: u32) -> VOut {
    let raw = bones[inst];
    let m = mat4x4<f32>(vec4<f32>(raw[0].xyz, 0.0), vec4<f32>(raw[1].xyz, 0.0), vec4<f32>(raw[2].xyz, 0.0), raw[3]);
    let flora = raw[0].w + raw[1].w + raw[2].w > 0.0;
    var pos = v.pos;
    var far = 0.0;
    if (flora) {
        far = flora_distance(raw[3].xyz);
        pos.y *= 1.0 - 0.5 * min(far, 1.0);
    }
    var wp = m * vec4<f32>(pos, 1.0);
    // plantes : balancement dans le vent, à l'échelle de l'objet
    let k = length(raw[0].xyz);
    wp = wp + vec4<f32>(sway_offset(raw[3].xyz, wp.xyz, v.color.x * k, g.sway, g.sway2), 0.0) + fog_lift();
    var o: VOut;
    o.clip = g.view_proj * wp;
    o.normal = (m * vec4<f32>(v.normal, 0.0)).xyz;
    o.uv = v.uv;
    o.wpos = wp.xyz;
    o.tangent = vec4<f32>((m * vec4<f32>(v.tangent.xyz, 0.0)).xyz, v.tangent.w);
    o.uv1 = v.uv1;
    o.uv2 = v.uv2;
    o.uvc = o.uv;
    o.tint = vec3<f32>(raw[0].w, raw[1].w, raw[2].w);
    o.opos = v.pos;
    if (flora) {
        // la flore n'a pas d'Auraxium : la place porte la verticale de la plante
        o.opos = normalize(raw[1].xyz);
        // trop loin : triangles vides
        if (far > 1.0) { o.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    }
    return o;
}

// filtrage bicubique Catmull-Rom en 9 lectures bilinéaires (Jorge Jimenez, Matt Pettineo),
// au niveau 0 : seulement là où la texture est agrandie
fn catmull_rom(t: texture_2d<f32>, s: sampler, uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let sp = uv * size;
    let p1 = floor(sp - 0.5) + 0.5;
    let f = sp - p1;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (p1 - 1.0) / size;
    let p3 = (p1 + 2.0) / size;
    let p12 = (p1 + w2 / w12) / size;
    var r = textureSampleLevel(t, s, vec2<f32>(p0.x, p0.y), 0.0) * w0.x * w0.y;
    r += textureSampleLevel(t, s, vec2<f32>(p12.x, p0.y), 0.0) * w12.x * w0.y;
    r += textureSampleLevel(t, s, vec2<f32>(p3.x, p0.y), 0.0) * w3.x * w0.y;
    r += textureSampleLevel(t, s, vec2<f32>(p0.x, p12.y), 0.0) * w0.x * w12.y;
    r += textureSampleLevel(t, s, vec2<f32>(p12.x, p12.y), 0.0) * w12.x * w12.y;
    r += textureSampleLevel(t, s, vec2<f32>(p3.x, p12.y), 0.0) * w3.x * w12.y;
    r += textureSampleLevel(t, s, vec2<f32>(p0.x, p3.y), 0.0) * w0.x * w3.y;
    r += textureSampleLevel(t, s, vec2<f32>(p12.x, p3.y), 0.0) * w12.x * w3.y;
    r += textureSampleLevel(t, s, vec2<f32>(p3.x, p3.y), 0.0) * w3.x * w3.y;
    // Catmull-Rom dépasse un peu de part et d'autre d'un contraste fort
    return clamp(r, vec4<f32>(0.0), vec4<f32>(1.0));
}

// eau : pente d'une houle (somme de vagues directionnelles), animée par le temps. Chaque vague
// s'efface quand sa longueur d'onde approche la taille d'un pixel au sol (`fp`, m) : sans cela,
// l'eau lointaine se couvre de moiré.
fn wave(p: vec2<f32>, d: vec2<f32>, freq: f32, amp: f32, speed: f32, t: f32, fp: f32) -> vec2<f32> {
    let k = 1.0 - smoothstep(0.08, 0.3, freq * fp / 6.2831853);
    return d * cos(dot(p, d) * freq + t * speed) * amp * k;
}
// eau dont le relief est celui de ses rides et tourbillons : côté d'une répétition (m)
const RIPPLE_TILE: f32 = 3.1;
const TWIRL_TILE: f32 = 7.3;

fn hash2(c: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(c, vec2<f32>(127.1, 311.7)), dot(c, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

// Ronds dans l'eau (gouttes, poissons : les `Water_Ripple` du jeu) : sur une grille de cases de
// 4 m, chaque case fait naître de temps en temps un rond en un point tiré au hasard. Le rond
// s'élargit à 0,7 m/s et s'éteint en 3 s ; l'onde est un paquet de quelques crêtes derrière
// son front. Pente radiale, filtrée comme la houle quand ses crêtes deviennent plus fines
// qu'un pixel. Les cases voisines comptent aussi (un rond déborde de sa case).
const RING_CELL: f32 = 4.0;
const RING_PERIOD: f32 = 5.0;
fn water_rings(p: vec2<f32>, t: f32, fp: f32) -> vec2<f32> {
    // (crêtes de 0,2 m : effacées en dessous de 4 pixels environ par crête)
    let k = 1.0 - smoothstep(0.025, 0.06, fp);
    if (k <= 0.0) { return vec2<f32>(0.0); }
    let cell = floor(p / RING_CELL);
    var s = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = cell + vec2<f32>(f32(x), f32(y));
            let h = hash2(c);
            // une case sur deux seulement, et chacune à son rythme
            if (h.x > 0.55) { continue; }
            let period = RING_PERIOD * (0.7 + h.y);
            let phase = t / period + h.x * 7.31;
            let age = fract(phase) * period;
            // nouveau point à chaque rond
            let o = hash2(c + floor(phase) * 17.13);
            let d = p - (c + o) * RING_CELL;
            let r = length(d);
            let front = age * 0.7;
            let x0 = front - r;
            if (x0 < 0.0 || x0 > 0.6 || r < 1e-3) { continue; }
            // paquet de crêtes (longueur d'onde 0,2 m) derrière le front, qui s'éteint avec l'âge
            let env = smoothstep(0.0, 0.05, x0) * (1.0 - smoothstep(0.15, 0.6, x0));
            let a = 0.12 * env * exp(-age * 1.1) / (1.0 + r * 1.5);
            s += d / r * sin(x0 * 31.4) * a;
        }
    }
    return s * k;
}

// bruit de valeur lissé (0 à 1)
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i).x;
    let b = hash2(i + vec2<f32>(1.0, 0.0)).x;
    let c = hash2(i + vec2<f32>(0.0, 1.0)).x;
    let d = hash2(i + vec2<f32>(1.0, 1.0)).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Fond vu à travers l'eau (xyz) et hauteur d'eau au-dessus de lui (w, m), donnés par `fs_water`
// avant `shade` ; w < 0 : inconnus (l'eau n'est plus dessinée que par `fs_water`).
var<private> water_ground: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, -1.0);
// marais : normale (xyz) et dose de reflet (w) du fond, données par `fs_swamp`
var<private> water_bed: vec4<f32> = vec4<f32>(0.0, 1.0, 0.0, 0.09);
// marais : lumière que renvoie le fond, sans la brume ni l'exposition, et ce qu'y change la
// réfraction ; négative : pas de fond connu
var<private> water_behind: vec3<f32> = vec3<f32>(-1.0);
var<private> water_shift: vec3<f32> = vec3<f32>(0.0);

// Couleur de l'eau vue du dessus, comme la calcule le jeu sous la surface (passes
// `SubsurfaceOcean` et `SubsurfaceStream` de `Water2013`, désassemblées), en sRGB : 0,65 × `Tint`
// (gris 0,15 pour les rivières), plus les caustiques du fond (`Caustics`, deux couches qui
// défilent, plus grandes en eau profonde et modulées par un bruit lent), éclairées par le soleil
// (fond supposé plat, plus `Ambience`) et éteintes au-delà de `LightScattering` m de fond. En mer
// s'y ajoutent des éclats là où deux couches de `Caustics` (sur les UV) se renforcent, et l'écume
// (`Foam`, sur les UV) couvre le bord, sur les premiers centimètres de fond, de moins en moins
// au-delà de 15 m de la caméra. Les éclats des rivières, calculés de même sur `water_caustic`
// (gris presque uni), ne se voient pas et sont laissés. Rend la couleur (linéaire) et la part
// d'écume.
fn water_subsurface(i: VOut, t: f32) -> vec4<f32> {
    // WaterTiling, TexScrollU1, TexScrollV1, caustiques présentes
    let k0 = mat.eco_layer[0];
    // FoamDepthBias, FoamFallOff, FoamUVScale, écume présente
    let k1 = mat.eco_layer[1];
    // Ambience, LightScattering, technique (1 océan, 2 rivière)
    let k2 = mat.eco_layer[2];
    let d = water_ground.w;
    let gp = water_ground.xz;
    let river = k2.z > 1.5;
    var s = select(mat.detail.rgb, vec3<f32>(0.15), river) * 0.65;
    if (k0.w > 0.5) {
        let dc = clamp(d, 1.0, 10.0);
        var uv = gp * (0.05 / dc);
        if (river) { uv *= 0.5; }
        uv = (uv + k0.yz * t) * k0.x;
        let a0 = textureSample(t_decal, s_tex, uv * 0.15);
        let b = textureSample(t_decal, s_tex, uv * 0.14).rgb;
        let a = a0.rgb * a0.b;
        let m = dot(a, b) * 0.333;
        var c = (a * b - m) * 0.25 + m;
        c *= max(vnoise(gp * 0.15 + vec2<f32>(0.25 * t, 0.0)), 0.25);
        c *= c;
        if (river) { c *= c; }
        s += 3.5 * c;
    }
    s *= clamp(-normalize(g.light_dir.xyz).y + k2.x, 0.0, 1.0);
    s *= clamp(clamp((k2.y - d) / k2.y, 0.0, 1.0) + k2.x, 0.0, 1.0);
    if (!river && k0.w > 0.5) {
        let uv = (i.uv + k0.yz * (2.5 * t)) * k0.x;
        let a0 = textureSample(t_decal, s_tex, uv * 0.15);
        let b = textureSample(t_decal, s_tex, uv * 0.14).rgb;
        let m = pow(dot(a0.rgb * a0.b, b) * 0.11655, 4.5) * 10000.0 * clamp(2.0 * d, 0.0, 1.0);
        let c = textureSample(t_decal, s_tex, i.uv * (k0.x * 0.035) + k0.yz * (0.01 * t)).r;
        s += pow(max(m, 1e-6), 3.0 * c) * c;
    }
    var foam = 0.0;
    if (!river && k1.w > 0.5) {
        let fuv = i.uv.yx * (k0.x * 0.01);
        let sc = k0.yz * (k0.x * t);
        let f1 = to_srgb(textureSample(t_diffuse, s_tex, (fuv + sc * 0.0075) * k1.z).rgb);
        let f2 = to_srgb(textureSample(t_diffuse, s_tex, (fuv + sc * 0.015) * k1.z).rgb);
        let b = k1.x;
        let fc = mix(f2, f1, pow(clamp((2.5 * b - d) / (2.0 * b), 0.0, 1.0), 10.0));
        foam = min(pow(1.0 - clamp(d - b, 0.0, 1.0), k1.y) * 1.5, 1.0);
        let z = distance(g.cam_pos.xyz, i.wpos);
        foam *= min(clamp((15.0 - z) / 15.0, 0.0, 1.0) + 0.25, 1.0);
        s = mix(s, fc, foam);
    }
    return vec4<f32>(to_linear(s), foam);
}

// Eau des marais (matériau `SwampWater`), d'après les principes des passes `SubsurfaceSwamp` (couleur)
// et `Swamp` (surface) de l'effet `Water2013`, désassemblées. Tout se lit à la position dans la carte.
// La surface remplace le fond dans le G-buffer (couleur, relief, rugosité, métal), sauf l'alpha, que ses
// masques d'écriture (`ColorWrite` : 7) laissent intact : la dose de reflet non métallique reste celle
// du fond (`water_bed`). L'eau libre, noire et lisse, reflète donc peu, et les algues prennent le soleil.
struct Swamp {
    // couleur sous l'eau (linéaire), écume comprise
    base: vec3<f32>,
    n: vec3<f32>,
    // rugosité et métal, comme le A et le R d'un `_S`
    rough: f32,
    metal: f32,
    // part opaque de la surface (algues et écume)
    cover: f32,
    // algues de la couleur, qui éteignent la réfraction
    algae: f32,
};
// lecture sans filtre anisotrope, comme celles de l'eau du jeu : de biais, le relief fin s'y fond plus
// vite. `step` : répétitions de la texture que couvre un pixel
fn tex_even(t: texture_2d<f32>, uv: vec2<f32>, step: f32, bias: f32) -> vec4<f32> {
    let lod = log2(max(step * f32(textureDimensions(t).x), 1e-6)) + bias;
    return textureSampleLevel(t, s_tex, uv, lod);
}
// relief DXT5nm vu de dessus : x du monde dans G, z dans A
fn swamp_nm(t: texture_2d<f32>, uv: vec2<f32>, step: f32, bias: f32) -> vec2<f32> {
    return tex_even(t, uv, step, bias).ga * 2.0 - 1.0;
}
// part d'algues : le bruit `noise` du jeu (R), contrasté par la courbe 6x⁵ − 15x⁴ + 10x³ ; à moins de
// 30 m, un second bruit, plus fin, en ronge les bords. `vz` : profondeur de vue
fn swamp_algae(q: vec2<f32>, fine: vec2<f32>, vz: f32) -> f32 {
    let x = clamp(textureSampleLevel(t_spec, s_tex, q, 0.0).r, 0.0, 1.0);
    let s = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
    let c = s + 0.5 * pow(max(s, 1e-6), 1.25);
    let u = 1.0 - c;
    let bite = c * u * u * u * textureSampleLevel(t_spec, s_tex, fine, 0.0).r * 4.0;
    return clamp(c - bite * clamp((30.0 - vz) / 30.0, 0.0, 1.0), 0.0, 1.0);
}
// `foot` : taille d'un pixel sur l'eau (m) ; `wk` : sillage, qui écarte les algues et les amasse sur
// ses bords (propre au studio)
fn swamp_water(i: VOut, t: f32, foot: f32, bias: f32, wk: Wake) -> Swamp {
    let k0 = mat.eco_layer[0]; // WaterTiling, TexScrollU1, TexScrollV1
    let k1 = mat.eco_layer[1]; // FoamDepthBias, FoamFallOff, FoamUVScale
    let k2 = mat.eco_layer[2]; // Ambience, LightScattering
    let p = i.wpos.xz + g.cloud_so.xz;
    // (motifs de quelques cm : lus depuis le centre du décor, sinon les décimales manquent)
    let lp = i.wpos.xz;
    let tt = k0.x * k0.x;
    let vz = dot(transpose(g.view_proj)[3], vec4<f32>(i.wpos, 1.0));
    let dist = distance(g.cam_pos.xyz, i.wpos);
    let d = select(water_ground.w, 1.0e3, water_ground.w < 0.0);

    // algues de la couleur (taches de quelques dizaines de mètres), et de la surface (mouchetis de
    // quelques décimètres : le jeu ne les lit pas à la même échelle)
    let part = clamp(1.0 - (1.0 - swamp_algae(p * tt * 0.002, p * tt * 0.035, vz)) * (1.0 - wk.edge * 0.8), 0.0, 1.0) * (1.0 - wk.clear);
    let cov = clamp(1.0 - (1.0 - swamp_algae(p * 0.11, p * 1.925, vz)) * (1.0 - wk.edge * 0.8), 0.0, 1.0) * (1.0 - wk.clear);
    // motif de près et de loin, le premier ondulant lentement
    let near = clamp((120.0 - vz) / 120.0, 0.0, 1.0);
    let sway = (k0.yz + 0.1) * 0.1;
    let sc = 0.2 * (2.0 + abs(k0.y) + abs(k0.z));
    let w1 = textureSampleLevel(t_spec, s_tex, p * (tt * 0.01 * sc) + 0.01 * t, 0.0).r;
    let w2 = textureSampleLevel(t_spec, s_tex, p * (0.55 * sc) + 0.01 * t, 0.0).r;

    // écume du bord : deux lectures qui défilent (le jeu y ajoute des poussées de 1,6 cm, non reprises)
    let b = k1.x;
    let foam = min(1.5 * pow(1.0 - clamp(d - b, 0.0, 1.0), k1.y), 1.0) * min(clamp((15.0 - vz) / 15.0, 0.0, 1.0) + 0.25, 1.0);
    let fm = pow(clamp((2.5 * b - d) / (2.0 * b), 0.0, 1.0), 10.0);
    let fs = k0.yz * (k0.x * t * k1.z);

    // couleur, en sRGB : `Tint` éclairé par le soleil (selon le relief du fond) et éteint avec la
    // profondeur, les algues, puis l'écume
    var s = mat.detail.rgb * clamp(dot(water_bed.xyz, -normalize(g.light_dir.xyz)) + k2.x, 0.0, 1.0)
        * clamp(clamp((k2.y - d) / k2.y, 0.0, 1.0) + k2.x, 0.0, 1.0);
    let a1 = to_srgb(tex_even(t_overlay, p * (tt * 0.0075), foot * tt * 0.0075, bias).rgb);
    let a2 = to_srgb(tex_even(t_overlay, p * (tt * 0.2) + sway * w1, foot * tt * 0.2, bias).rgb);
    s = mix(s, mix(a1, a2, near) * (1.0 - 0.35 * clamp(vz * 0.002, 0.0, 1.0)), part);
    let fc = tt * 0.01 * k1.z;
    let f1 = to_srgb(tex_even(t_diffuse, p * fc + fs * 0.0075, foot * fc, bias).rgb);
    let f2 = to_srgb(tex_even(t_diffuse, p * fc + fs * 0.015, foot * fc, bias).rgb);
    s = mix(s, mix(f2, f1, fm), foam);

    // surface : rides de l'eau libre, très fines et qui s'effacent avec la distance (la troisième
    // couche du jeu, répétée tous les 0,3 mm, est toujours plate), relief des algues, puis des bulles
    let kd = max((30.0 - dist) / 30.0, 0.0);
    let ru = lp * 4.4 + k0.yz * (0.1 * t * k0.x);
    let r = mix(swamp_nm(t_dsel, ru * 5.0, foot * 22.0, bias), swamp_nm(t_dsel, ru * 40.0, foot * 176.0, bias), 0.333 * kd) * (1.0 - 0.333 * kd);
    let rs = r * (max(kd, 0.08) * 0.1);
    var n = vec3<f32>(rs.x, sqrt(1.0 - min(dot(r, r), 1.0)), rs.y);
    let au = lp * 11.0 + sway * w2;
    let q = mix(swamp_nm(t_normal, p * 0.4125, foot * 0.4125, bias), swamp_nm(t_normal, au, foot * 11.0, bias), near);
    let na = normalize(vec3<f32>(q.x, sqrt(1.0 - min(dot(q, q), 1.0)) + clamp(vz * 0.01, 0.0, 1.0), q.y));
    n = mix(n, na, cov * cov * cov);
    let fu = lp * (0.55 * k1.z);
    let fst = foot * 0.55 * k1.z;
    let e = mix(swamp_nm(t_camo, fu + fs * 0.015, fst, bias), swamp_nm(t_camo, fu + fs * 0.0075, fst, bias), fm);
    n = mix(n, vec3<f32>(e.x, sqrt(1.0 - min(dot(e, e), 1.0)), e.y), foam);

    // matière : l'eau libre est lisse, à demi métallique ; les algues, un peu mates
    let oa = mix(tex_even(t_overlay, p * 0.4125, foot * 0.4125, bias).a, tex_even(t_overlay, au, foot * 11.0, bias).a, near);
    let fa = clamp(1.5 * mix(tex_even(t_diffuse, fu + fs * 0.015, fst, bias).a, tex_even(t_diffuse, fu + fs * 0.0075, fst, bias).a, fm), 0.0, 1.0);
    return Swamp(
        to_linear(s),
        normalize(n),
        clamp(mix(cov * 0.55, 1.0 - fa, foam), 0.0, 1.0),
        clamp(mix(mix(0.5, oa, cov), fa, foam), 0.0, 1.0),
        cov + foam,
        part,
    );
}

// Sillage des personnages qui marchent dans l'eau (points calculés par `wake.rs` à partir de la
// timeline) : `foam` eau brassée et blanchie (0 à 1), `clear` algues écartées (0 à 1), `slope`
// pente des ronds et des remous.
struct Wake {
    foam: f32,
    churn: f32,
    clear: f32,
    // algues repoussées en bourrelet sur les bords du passage
    edge: f32,
    slope: vec2<f32>,
};
// bulles d'écume : blanc verdâtre ; eau brassée : vase soulevée, laiteuse
const WAKE_FOAM: vec3<f32> = vec3<f32>(0.34, 0.38, 0.34);
const WAKE_MILKY: vec3<f32> = vec3<f32>(0.10, 0.12, 0.10);
fn water_wake(p: vec2<f32>, y: f32, t: f32, fp: f32) -> Wake {
    var w = Wake(0.0, 0.0, 0.0, 0.0, vec2<f32>(0.0));
    let n = min(i32(g.wake_n.x), 6);
    // crêtes des ronds (0,25 m) : effacées quand elles ne font plus que quelques pixels
    let kr = 1.0 - smoothstep(0.03, 0.08, fp);
    var churn = 0.0;
    // bords irréguliers (sinon, une bande aux bords tirés au cordeau)
    let jit = 1.0 + (vnoise(p * 1.9 + vec2<f32>(t * 0.15, 0.0)) - 0.5) * 0.7 + (vnoise(p * 5.3) - 0.5) * 0.3;
    for (var c = 0; c < n; c++) {
        let h = g.wake_head[c];
        // autre nappe d'eau, ou trop loin
        if (abs(y - h.w) > 0.4 || distance(p, h.xy) > h.z) { continue; }
        let r = g.wake_range[c];
        let s0 = i32(r.x);
        let nt = i32(r.y);
        // traînée : distance au trajet des chevilles, morceau par morceau
        for (var k = 0; k < nt - 1; k++) {
            let a = g.wake_pt[s0 + k];
            let b = g.wake_pt[s0 + k + 1];
            if (a.w <= 0.0 && b.w <= 0.0) { continue; }
            let ab = b.xy - a.xy;
            let l2 = dot(ab, ab);
            var u = 0.0;
            if (l2 > 1e-6) { u = clamp(dot(p - a.xy, ab) / l2, 0.0, 1.0); }
            let d = length(p - a.xy - ab * u) * jit;
            let age = mix(a.z, b.z, u);
            let s = mix(a.w, b.w, u);
            // vitesse du personnage sur ce morceau (m/s) : debout, l'eau se calme
            let mv = smoothstep(0.3, 3.0, sqrt(l2) / max(b.z - a.z, 1e-3));
            // eau brassée derrière les jambes : elle s'élargit et retombe en quelques secondes
            let fw = 0.45 + 0.35 * age;
            churn = max(churn, s * mix(0.2, 1.0, mv) * exp(-age / 1.6) * (1.0 - smoothstep(fw * 0.25, fw, d)));
            // passage ouvert dans les algues, qui se referme lentement
            let cw = 0.7 + 0.08 * age;
            let keep = s * exp(-age / 9.0);
            w.clear = max(w.clear, keep * (1.0 - smoothstep(cw * 0.5, cw, d)));
            w.edge = max(w.edge, keep * smoothstep(cw * 0.7, cw, d) * (1.0 - smoothstep(cw, cw + 0.4, d)));
        }
        // ronds partis des jambes : ils s'élargissent à 1 m/s ; paquet de crêtes derrière le front
        let nr = i32(r.z);
        for (var k = 0; k < nr; k++) {
            let e = g.wake_pt[s0 + nt + k];
            if (e.w <= 0.0) { continue; }
            let dv = p - e.xy;
            let rr = length(dv);
            let x0 = 0.25 + e.z - rr;
            if (x0 < 0.0 || x0 > 0.75 || rr < 1e-3) { continue; }
            let env = smoothstep(0.0, 0.06, x0) * (1.0 - smoothstep(0.2, 0.75, x0));
            let amp = 0.45 * e.w * env * exp(-e.z * 0.8) / (1.0 + rr * 0.5);
            w.slope += dv / rr * sin(x0 * 25.1) * amp * kr;
        }
    }
    if (churn > 0.0) {
        // remous : bruit animé, en grandes et petites bulles
        let q = p * 4.1 + vec2<f32>(t * 0.37, -t * 0.29);
        let n1 = vnoise(q) + 0.5 * vnoise(q * 2.7 + 13.1);
        let n2 = vnoise(q + vec2<f32>(5.3, 9.7)) + 0.5 * vnoise(q * 2.7 + 41.7);
        w.slope += (vec2<f32>(n1, n2) - 0.75) * 0.8 * churn;
        // écume en plaques : elle couvre presque tout juste derrière les jambes, puis se
        // clairsème en retombant (seules les plus grosses plaques restent)
        // (les détails fins s'effacent quand ils deviennent plus petits qu'un pixel : sinon, du
        // scintillement au loin)
        let k29 = 1.0 - smoothstep(0.015, 0.04, fp);
        let k23 = 1.0 - smoothstep(0.02, 0.05, fp);
        let k61 = 1.0 - smoothstep(0.008, 0.02, fp);
        let f = vnoise(p * 3.7 - vec2<f32>(t * 0.6, t * 0.2)) * 0.5 + vnoise(p * 11.3 + vec2<f32>(t * 0.9, 0.0)) * 0.3
            + mix(0.5, vnoise(p * 29.0 - vec2<f32>(0.0, t * 1.4)), k29) * 0.2;
        let th = 1.0 - churn * 0.65;
        // grain des bulles : grosses et petites, claires et sombres
        let grain = mix(0.5, vnoise(p * 23.0 + vec2<f32>(t * 1.7, -t * 1.3)), k23) * 0.5
            + mix(0.5, vnoise(p * 61.0 - vec2<f32>(t * 2.1)), k61) * 0.5;
        w.foam = clamp(smoothstep(th - 0.05, th + 0.2, f) * (0.45 + 0.55 * churn) * (0.3 + 1.0 * grain), 0.0, 1.0);
    }
    w.churn = churn;
    return w;
}

// Personnage mouillé : sous la ligne d'eau (plus haut quand il court : éclaboussures), la tenue
// est plus sombre et plus brillante. 0 à 1.
fn water_wet(wp: vec3<f32>) -> f32 {
    var wet = 0.0;
    let n = min(i32(g.wake_n.x), 6);
    for (var c = 0; c < n; c++) {
        let r = g.wake_range[c];
        let cur = g.wake_pt[i32(r.x)];
        if (cur.w <= 0.0 || distance(wp.xz, cur.xy) > 1.0) { continue; }
        let lvl = g.wake_head[c].w;
        let line = lvl + 0.08 + 0.32 * smoothstep(0.5, 5.0, r.w) + (vnoise(wp.xz * 9.0 + wp.y * 3.0) - 0.5) * 0.08;
        wet = max(wet, cur.w * (1.0 - smoothstep(line - 0.04, line + 0.06, wp.y)));
    }
    return wet;
}

// relief d'une texture DXT5nm de l'eau (X dans A, Y dans G), en pente
fn water_nm(t: texture_2d<f32>, uv: vec2<f32>, bias: f32) -> vec2<f32> {
    let s = textureSampleBias(t, s_tex, uv, bias);
    return vec2<f32>(s.a * 2.0 - 1.0, s.g * 2.0 - 1.0);
}

fn water_slope(p: vec2<f32>, t: f32, fp: f32) -> vec2<f32> {
    // amplitudes proches d'une octave à l'autre et directions variées : une eau calme, sans
    // bandes régulières
    var s = wave(p, vec2<f32>(0.80, 0.60), 0.7, 0.022, 0.9, t, fp);
    s += wave(p, vec2<f32>(-0.40, 0.92), 1.3, 0.022, 1.3, t, fp);
    s += wave(p, vec2<f32>(0.97, -0.24), 2.3, 0.020, 1.9, t, fp);
    s += wave(p, vec2<f32>(-0.70, -0.71), 3.9, 0.018, 2.5, t, fp);
    s += wave(p, vec2<f32>(0.20, 0.98), 6.7, 0.015, 3.4, t, fp);
    s += wave(p, vec2<f32>(-0.95, 0.31), 11.3, 0.012, 4.4, t, fp);
    return s;
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let s = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(s, vec3<f32>(1.0 / 2.4)) - 0.055, s * 12.92, s <= vec3<f32>(0.0031308));
}
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let s = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
}

// Bandes `Glow` du jeu (technique `EmissiveWith3Textures`, désassemblée) : trois textures, chacune
// sur son jeu d'UV × `Scale`n, qui défilent de `Scroll`n par seconde, pesées par leur propre alpha,
// qui défile à part (`AScroll`n : les impulsions). Couleur = somme, en valeurs sRGB que l'éclairage
// du jeu décode ensuite ; émissif (a) = somme des alphas. La surface est opaque et sans reflet.
fn glow_bands(i: VOut, bias: f32) -> vec4<f32> {
    let t = g.quality2.w;
    let k = mat.eco_layer;
    let u1 = i.uv * k[0].xy;
    let u2 = i.uv1 * k[0].zw;
    let u3 = i.uv2 * k[1].xy;
    let c1 = to_srgb(textureSampleBias(t_diffuse, s_tex, u1 + t * k[1].zw, bias).rgb);
    let c2 = to_srgb(textureSampleBias(t_normal, s_tex, u2 + t * k[2].xy, bias).rgb);
    let c3 = to_srgb(textureSampleBias(t_spec, s_tex, u3 + t * k[2].zw, bias).rgb);
    let a1 = textureSampleBias(t_diffuse, s_tex, u1 + t * k[3].xy, bias).a;
    let a2 = textureSampleBias(t_normal, s_tex, u2 + t * k[3].zw, bias).a * k[4].z;
    let a3 = textureSampleBias(t_spec, s_tex, u3 + t * k[4].xy, bias).a * k[4].w;
    return vec4<f32>(to_linear(c1 * a1 + c2 * a2 + c3 * a3), clamp(a1 + a2 + a3, 0.0, 1.0));
}

// eau, notés par `shade` : part opaque de la surface (algues, écume), et algues des marais, qui
// éteignent la réfraction
var<private> water_cover: f32;
var<private> water_algae: f32;

// Auraxium : point de la table `AurLookup` lu pour le point `p` du bruit 3D (voir `shade`) :
// cos(bruit · π + `auNoiseBoilSpeed` · t) décale U de `auColorShiftStrength` et V de
// −`auBlackShiftStrength` (table bornée à ses bords)
fn aur_uv(p: vec3<f32>, base_uv: vec2<f32>, lsz: vec2<f32>, t: f32) -> vec2<f32> {
    let ak1 = mat.eco_layer[1];
    let nz = textureSample(t_noise3, s_noise3, p).r + textureSample(t_noise3, s_noise3, p * 3.0).r * ak1.w;
    let sh = cos((nz * (2.0 - ak1.w) - 1.0) * 3.14159265 + ak1.x * t);
    return clamp(base_uv + vec2<f32>(sh * ak1.y, -sh * ak1.z), 0.5 / lsz, 1.0 - 0.5 / lsz);
}

// éclairage d'une surface : opaque (`fs_main`), ou eau avant son mélange au décor (`fs_water`)
// impacts posés : planche `DecalSheet` du jeu, couleur (sRGB, forme dans l'alpha), relief (X dans
// A, Y dans G) et `_G` (son alpha : où le relief s'applique), lus sans mip comme dans le jeu
@group(0) @binding(10) var t_imp_c: texture_2d<f32>;
@group(0) @binding(11) var t_imp_n: texture_2d<f32>;
@group(0) @binding(12) var t_imp_g: texture_2d<f32>;
@group(0) @binding(13) var s_imp: sampler;

struct ImpactOut {
    base: vec3<f32>,
    n: vec3<f32>,
};

// Shader `ProjDecal` du jeu (décompilé) : le point de la surface est ramené dans la boîte de
// l'impact (u, v, w de −1 à 1) ; l'image de la planche y remplace la couleur (selon son alpha) et
// la normale (selon l'alpha de `_G`), avant l'éclairage, comme dans le `gbuffer` du jeu.
// Fondus du jeu : en profondeur (2 (1 − |w|))², plein jusqu'à mi-boîte ; selon l'angle entre la
// surface et la projection ; au loin, jusqu'à 50 fois la taille (au moins 50 m) ; et sur les
// surfaces vues de biais. (Non repris : la lueur que le jeu tire des couleurs de `_G` avec un
// facteur inconnu, et son tri des surfaces par catégorie : ici, tout le décor reçoit les impacts,
// pas les personnages.)
fn impacts_apply(p: vec3<f32>, base0: vec3<f32>, n0: vec3<f32>) -> ImpactOut {
    var base = base0;
    var n = n0;
    let cnt = u32(g.impact_n.x);
    let to_p = p - g.cam_pos.xyz;
    let dist = length(to_p);
    let view = to_p / max(dist, 1e-4);
    for (var k = 0u; k < cnt; k = k + 1u) {
        let c = g.impacts[k * 5u];
        let an = g.impacts[k * 5u + 3u];
        let d = p - c.xyz;
        let w = dot(d, an.xyz);
        if (abs(w) >= 1.0) { continue; }
        let au = g.impacts[k * 5u + 1u];
        let av = g.impacts[k * 5u + 2u];
        let uv = vec2<f32>(dot(d, au.xyz), dot(d, av.xyz));
        if (abs(uv.x) > 1.0 || abs(uv.y) > 1.0) { continue; }
        let col = g.impacts[k * 5u + 4u];
        let nd = normalize(an.xyz);
        let dw = 2.0 * (1.0 - abs(w));
        let facing = min(dw * dw * clamp(-dot(nd, n), 0.0, 1.0), 1.0);
        let ext = max(max(1.0 / length(au.xyz), 1.0 / length(av.xyz)), 1.0);
        let far = clamp((ext * 50.0 - dist) / (ext * 50.0), 0.0, 1.0);
        let grazing = min(exp2(ext) * clamp(-dot(view, n), 0.0, 1.0), 1.0);
        let fade = facing * far * grazing * clamp(col.a, 0.0, 1.0);
        let fuv = vec2<f32>(au.w, av.w) + (uv * 0.5 + 0.5) * vec2<f32>(an.w, c.w);
        let tc = textureSampleLevel(t_imp_c, s_imp, fuv, 0.0);
        base = mix(base, clamp(tc.rgb * col.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(tc.a, 0.0, 1.0) * fade);
        if (g.flags.x > 0.5) {
            let tn = textureSampleLevel(t_imp_n, s_imp, fuv, 0.0);
            let tg = textureSampleLevel(t_imp_g, s_imp, fuv, 0.0);
            let x = tn.a * 2.0 - 1.0;
            let y = tn.g * 2.0 - 1.0;
            let z = sqrt(max(1.0 - x * x - y * y, 0.0));
            let dn = normalize(x * normalize(au.xyz) + y * normalize(av.xyz) - nd * z);
            n = normalize(mix(n, dn, clamp(tg.a, 0.0, 1.0) * fade));
        }
    }
    return ImpactOut(base, n);
}

// Place de l'échantillon MSAA `j` dans le pixel (en pixels depuis son centre), parmi `n` = 2, 4 ou 8 :
// les motifs normalisés de Direct3D et de Vulkan, en seizièmes + 8, un chiffre hexadécimal chacun.
fn sample_pos(n: u32, j: u32) -> vec2<f32> {
    let p = select(select(vec2<u32>(0x4cu, 0x4cu), vec2<u32>(0xa2e6u, 0xea62u), n > 2u), vec2<u32>(0xfb135d79u, 0x1f7d39b5u), n > 4u);
    return (vec2<f32>((p >> vec2<u32>(j * 4u)) & vec2<u32>(15u)) - 8.0) / 16.0;
}

// Le matériau peut être découpé par son alpha ; faux dans le pipeline des surfaces pleines, dont le
// shader compilé ne contient alors plus aucune découpe.
override CUTS: bool = true;

// Échantillons du pixel que garde la découpe par l'alpha d'un feuillage, avec `n_s` échantillons MSAA :
// ceux où l'alpha atteint `lim`. `duv_k` : biais de mip compris dans `uvx` et `uvy` ; `back_blur` :
// flou d'une feuille vue de dos.
fn cut_samples(uv: vec2<f32>, uvx: vec2<f32>, uvy: vec2<f32>, duv_k: f32, back_blur: f32, n_s: u32, lim: f32) -> u32 {
    let k = exp2(back_blur) / sqrt(g.flags.w);
    var m = 0u;
    for (var j = 0u; j < n_s; j++) {
        let o = sample_pos(n_s, j);
        let a = textureSampleGrad(t_diffuse, s_main, uv + (uvx * o.x + uvy * o.y) / duv_k, uvx * k, uvy * k).a;
        m |= select(0u, 1u << j, a >= lim);
    }
    return m;
}
// seuil de la découpe : 0,5 comme le jeu ; pour la flore du sol, il monte de 0,5 à 1 entre 45 et 60 m
fn cut_limit(wpos: vec3<f32>, flora: bool) -> f32 {
    return 0.5 + select(0.0, 0.95 * 0.5 * clamp(flora_distance(wpos) * 4.0 - 3.0, 0.0, 1.0), flora);
}

fn shade(i: VOut) -> vec4<f32> {
    var v = normalize(g.cam_pos.xyz - i.wpos);
    // biais de mip (négatif : textures plus nettes, pour les images suréchantillonnées)
    let bias = g.quality.z;
    // Découpé par l'alpha : avec le MSAA, un pixel à cheval sur le bord d'un plan de feuilles a son
    // centre hors du plan. Lue là, la texture (répétée) rend la feuille du bord opposé : des
    // pointillés dans le ciel autour des arbres. On la lit donc au « centroïde », mais au niveau de
    // mip calculé avec `uv`, dont les écarts d'un pixel à l'autre restent réguliers.
    let cut = CUTS && abs(mat.flags.z) > 0.5;
    let uv = select(i.uv, i.uvc, cut);
    let duv_k = exp2(bias);
    let uvx = dpdx(i.uv) * duv_k;
    let uvy = dpdy(i.uv) * duv_k;
    var ts = textureSampleGrad(t_spec, s_tex, uv, uvx, uvy);
    // (feuille vue de dos : couleur plus floue, `BacksideBlur` × sa transparence)
    let back_blur = select(0.0, ts.b * mat.eco_size[1].y, leaf_back && mat.motion.w > 0.5);
    var dif = textureSampleGrad(t_diffuse, s_main, uv, uvx * exp2(back_blur), uvy * exp2(back_blur));
    var tn = textureSampleGrad(t_normal, s_main, uv, uvx, uvy);
    let tsz = vec2<f32>(textureDimensions(t_diffuse));
    let duvx = dpdx(i.uv * tsz);
    let duvy = dpdy(i.uv * tsz);
    // niveau de mip de la couleur (négatif : un texel couvre plusieurs pixels)
    let lod_d = 0.5 * log2(max(max(dot(duvx, duvx), dot(duvy, duvy)), 1e-12)) + bias;
    // taille d'un pixel au sol (m), pour filtrer les vagues de l'eau
    let foot = max(length(dpdx(i.wpos.xz)), length(dpdy(i.wpos.xz)));
    // gros plans : un texel couvre plusieurs pixels ; le filtrage bilinéaire y dessine des
    // losanges et des marches (surtout sur le relief). Filtrage bicubique (Catmull-Rom) à la
    // place, en fondu entre 0 et −1 niveau de mip. L'alpha garde le bilinéaire (découpe des
    // feuillages inchangée).
    if (g.quality.w > 0.5) {
        let nsz = vec2<f32>(textureDimensions(t_normal));
        let ssz = vec2<f32>(textureDimensions(t_spec));
        let kd = 1.0 - smoothstep(-1.0, 0.0, lod_d + back_blur);
        let kn = 1.0 - smoothstep(-1.0, 0.0, lod_d + log2(nsz.x / tsz.x));
        let ks = 1.0 - smoothstep(-1.0, 0.0, lod_d + log2(ssz.x / tsz.x));
        if (kd > 0.0) { dif = vec4<f32>(mix(dif.rgb, catmull_rom(t_diffuse, s_main, uv, tsz).rgb, kd), dif.a); }
        if (kn > 0.0) { tn = mix(tn, catmull_rom(t_normal, s_main, uv, nsz), kn); }
        if (ks > 0.0) { ts = mix(ts, catmull_rom(t_spec, s_tex, uv, ssz), ks); }
    }
    // relief et `_S` au nom de couleur (`norm.dds`, `glass.dds`…) : des données malgré tout. Lu en
    // sRGB, le 126 d'un relief plat penchait la normale de 35°. (Le `_S`, sur le décor seulement :
    // son canal B allume la surface, et aucune capture ne montre ces pièces sur un véhicule.)
    tn = raw_value(tn, mat.motion.y);
    ts = raw_value(ts, mat.motion.z * actor.flags.y);
    // bandes `Glow` : leurs textures prennent la place de la couleur, du relief et du `_S`
    let glowing = mat.extra2.w > 1.5;
    var glow_light = vec3<f32>(0.0);
    if (glowing) {
        let b = glow_bands(i, bias);
        // canal émissif e du shader `globalLight` : couleur × 2^(8 e − 4), éteint en douceur sous
        // 0,1875 ; une radiance, ramenée à l'échelle du studio (/ 12)
        var e = b.a;
        if (e < 0.1875) {
            let q = (e - 0.1875) * 5.333333;
            e = 0.1875 - q * q;
        }
        glow_light = b.rgb * exp2(e * 8.0 - 4.0) / 12.0;
        dif = vec4<f32>(b.rgb, 1.0);
        tn = vec4<f32>(0.5, 0.5, 0.0, 0.5);
        ts = vec4<f32>(0.0);
    }
    var base = dif.rgb * actor.tint.rgb;
    // couleur des lumières d'un personnage : celle de _C seule, avant camouflage, décalcomanie,
    // détail répété et couleur superposée (sinon la LED prend le grain du motif et s'assombrit avec
    // lui). Le décor prend la couleur finale, comme le jeu
    var emis_base = base;
    // flore du sol : couleur × teinte de la plante, là où le masque `_TM` est blanc (lu hors de
    // toute condition : la teinte varie d'une instance à l'autre)
    let tint_k = textureSampleBias(t_overlay, s_tex, i.uv, bias).r;
    if (i.tint.x + i.tint.y + i.tint.z > 0.0) {
        let k = select(1.0, tint_k, mat.extra.w > 0.5);
        base = base * mix(vec3<f32>(1.0), i.tint, k);
    }
    // feuillages : teinte de leur matériau (`OverlayB`), dosée par le rouge du relief et mélangée en
    // valeurs sRGB ; une feuille vue de dos tire vers le blanc de `BacksideDesat` × sa transparence
    // et reflète moins (`BacksideSpec`)
    if (mat.flags.z > 0.5 && mat.motion.w > 0.5) {
        let back_k = select(0.0, ts.b * mat.eco_size[0].w, leaf_back);
        base = to_linear(overlay(vec4<f32>(mix(to_srgb(base), vec3<f32>(1.0), back_k), 0.0), vec4<f32>(tn.r * (mat.eco_size[0].xyz - 0.5) + 0.5, 0.0)).rgb);
        if (leaf_back) {
            let k = 1.0 - 2.0 * ts.b * (1.0 - mat.eco_size[1].x);
            ts.g = clamp(ts.g * k, 0.0, 1.0);
            ts.a = clamp(1.0 - (1.0 - ts.a) * k, 0.0, 1.0);
        }
    }

    // camouflage : bloc `TilingTint` des shaders `Character` et `Vehicle` du jeu (décompilés).
    // Le motif est lu sur le dépliage UV1, mis à l'échelle, tourné puis décalé de 0,5. Chaque
    // canal passe par un dégradé ombre → ton moyen → haute lumière (Bézier quadratique
    // t² H + 2 t (1 − t) M + (1 − t)² S : l'identité avec les valeurs par défaut du jeu 1 ; 0,5 ;
    // 0). Masque m : canal B de _N (ici multiplié par l'intensité du studio). L'opacité du jeu
    // va d'une modulation de la couleur, × (1 + m (2 g − 1)) (opacité 0), au remplacement par le
    // motif, mix(couleur, g, m) (opacité 1, sa valeur par défaut).
    let camo_c = cos(actor.camo.w);
    let camo_s = sin(actor.camo.w);
    let camo_p = i.uv1 * actor.camo.y;
    let camo_t = textureSampleBias(t_camo, s_tex, vec2<f32>(camo_c * camo_p.x - camo_s * camo_p.y, camo_s * camo_p.x + camo_c * camo_p.y) + 0.5, bias);
    let camo_u = 1.0 - camo_t.rgb;
    var camo_g = camo_t.rgb * camo_t.rgb * actor.camo_hi.rgb + 2.0 * camo_t.rgb * camo_u * actor.camo_mid.rgb + camo_u * camo_u * actor.camo_sh.rgb;
    // motif en niveaux de gris (`mat.flags.x` = 2) avec le dégradé neutre : le jeu le colore avec
    // un dégradé envoyé par son serveur, absent du client. Le studio en prend un calé sur la
    // tenue : haute lumière s, ton moyen s / 2, ombre 0 (soit g = s t), s étant la luminosité de
    // _C en ce point rapportée à `CAMO_REF` : une tenue sombre garde un camouflage sombre, et ses
    // plis peints restent visibles.
    if (mat.flags.x > 1.5 && actor.camo_hi.w > 0.5) {
        camo_g = camo_t.rgb * clamp(luma(base) / CAMO_REF, 0.0, 2.0);
    }
    let camo_m = min(mat.flags.x, 1.0) * actor.camo.x * tn.b;
    let camo_op = actor.camo.z;
    let camo_mod = base * (1.0 + camo_m * (2.0 * camo_g - 1.0));
    base = camo_mod * (1.0 - camo_op) + camo_op * mix(base, camo_g, camo_m * camo_op);
    // l'alpha du motif règle le matériau de la tenue : 0,5 le laisse tel quel ; en dessous, il
    // ramène le métal (R), le glaze (G) et le lissé 1 − A de _S vers 0 (tissu mat), au-dessus vers 1
    // (les motifs du jeu ont un alpha de 105/255 : un peu plus mat)
    let camo_a = camo_m * (camo_t.a - 0.5) + 0.5;
    let camo_k = mix(saturate(camo_a * 2.0) * vec3<f32>(ts.r, ts.g, 1.0 - ts.a), vec3<f32>(1.0), saturate(camo_a * 2.0 - 1.0));
    ts = vec4<f32>(camo_k.x, camo_k.y, ts.b, 1.0 - camo_k.z);

    // armure Auraxium (technique `AuraxiumOpaque` de `Character.efb` du jeu, désassemblée, dans
    // sa version haute qualité, celle des personnages avec relief de détail) : là où le canal B
    // du relief le dit (le même masque que le camouflage), la couleur vient de la table
    // `AurLookup` (dans `t_overlay`), lue selon le reflet de la vue sur la normale géométrique :
    // en U son accord avec la direction avant du modèle, en V avec la direction de la caméra. Face
    // à la caméra, le haut de la table : noir ; sur les bords, les flammes aux couleurs de la
    // faction. Un bruit 3D lu à la position du point dans le modèle au repos (/ `auNoiseScale`),
    // qui dérive le long de la direction avant, décale la table point par point, en ondulant
    // avec le temps ; ses écarts d'un point à son voisin (1/64 de bruit le long de la tangente et
    // de la binormale, vues de la caméra) font le relief en vagues (`auBumpStrength`). L'alpha de
    // la table règle le métal, la brillance, les reflets et l'émissif (plus bas). La décalcomanie
    // reste par-dessus.
    // (`eco_layer` sert aussi au terrain, à l'eau et aux bandes `Glow`)
    let aur = mat.flags.w < 0.5 && mat.extra2.w < 0.5 && mat.eco_layer[4].x > 0.5;
    var aur_k = 0.0;
    var aur_l = vec4<f32>(0.0);
    var aur_n = vec3<f32>(0.0);
    if (aur) {
        let ak0 = mat.eco_layer[0];
        let ak1 = mat.eco_layer[1];
        let ak4 = mat.eco_layer[4];
        let at = g.quality2.w;
        // axes de la vue (repère de la caméra du jeu : x à droite, y en haut, z devant)
        let vx = normalize(vec3<f32>(g.view_proj[0].x, g.view_proj[1].x, g.view_proj[2].x));
        let vy = normalize(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
        let vz = normalize(vec3<f32>(g.view_proj[0].w, g.view_proj[1].w, g.view_proj[2].w));
        let n0w = normalize(i.normal);
        let r = reflect(-v, n0w);
        let fwd = normalize((actor.root * vec4<f32>(ak0.xyz, 0.0)).xyz);
        let base_uv = vec2<f32>(dot(r, fwd) * 0.5 + 0.5, dot(r, vz) * 0.5 + 0.5);
        let p = i.opos / max(ak4.y, 1e-3) + ak0.xyz * (at * ak0.w);
        let lsz = vec2<f32>(textureDimensions(t_overlay));
        aur_l = textureSampleBias(t_overlay, s_tex, aur_uv(p, base_uv, lsz, at), bias);
        // relief : la table relue en deux points voisins
        let tw = i.tangent.xyz - n0w * dot(n0w, i.tangent.xyz);
        let bw = cross(n0w, tw) * select(-1.0, 1.0, i.tangent.w >= 0.0);
        let tv = vec3<f32>(dot(tw, vx), dot(tw, vy), dot(tw, vz));
        let bv = vec3<f32>(dot(bw, vx), dot(bw, vy), dot(bw, vz));
        let at_t = textureSampleBias(t_overlay, s_tex, aur_uv(p + tv / 64.0, base_uv, lsz, at), bias).a;
        let at_b = textureSampleBias(t_overlay, s_tex, aur_uv(p + bv / 64.0, base_uv, lsz, at), bias).a;
        let gb = (tv * (at_t - aur_l.a) + bv * (at_b - aur_l.a)) * ak4.z * 32.0 * g.flags.x + vec3<f32>(0.0, 0.0, 1.0);
        aur_n = normalize(gb.x * tw + gb.y * bw + gb.z * n0w);
        // part couverte : canal B du relief (armures, armes), toute la pièce (garnitures
        // `Auraxium.efb`), ou B ramené de 0,5..1 à 0..1, sans ses 10 % les plus bas (`Vehicle.efb`)
        let veh_k = max(clamp(tn.b * 2.0 - 1.0, 0.0, 1.0) - 0.1, 0.0) / 0.9;
        aur_k = select(select(veh_k, 1.0, ak4.w < 1.5), tn.b, ak4.w < 0.5);
        base = mix(base, aur_l.rgb, aur_k);
        emis_base = mix(emis_base, aur_l.rgb, aur_k);
    }

    // décalcomanie : carré 0..1 du 3e jeu d'UV, posée par son alpha, par-dessus le camouflage
    let dec = textureSampleBias(t_decal, s_tex, i.uv2, bias);
    // Hors du carré, rien (le jeu lit la texture avec une bordure transparente), et le bord lui-même
    // est nul : la tenue sans décalcomanie y a toutes ses UV, repliées sur un coin, et des textures
    // (`decal_ACME_256.dds`) ont un liseré qui n'est pas transparent.
    let dec_px = max(1.0 / vec2<f32>(textureDimensions(t_decal)), fwidth(i.uv2));
    let dec_in = saturate(min(i.uv2, 1.0 - i.uv2) / dec_px);
    let inside = dec_in.x * dec_in.y;
    base = mix(base, dec.rgb, dec.a * inside * mat.flags.y * actor.decal.x);

    // détail répété du jeu (bâtiments, pads, véhicules, tenues) : `_DS` code une direction
    // (RGB) qui désigne une face de la cubemap de motifs, et la dose (A). La face est un motif
    // répété sur UV1, autant de fois que le dit le matériau (40 sur les tenues et les véhicules) :
    // relief fin (G, A) et joints (R). Sans lui, une texture étirée sur des
    // dizaines de mètres reste floue de près.
    var detail_xy = vec2<f32>(0.0);
    // (l'eau range ses propres réglages dans `extra`)
    let water = mat.flags.w > 1.5;
    if (mat.extra.x > 0.5 && mat.extra.x < 1.5 && !water) {
        let sel = textureSampleBias(t_dsel, s_tex, i.uv, bias);
        let d = sel.rgb * 2.0 - 1.0;
        let a = abs(d);
        var layer = select(5, 4, d.z > 0.0);
        if (a.x >= a.y && a.x >= a.z) {
            layer = select(1, 0, d.x > 0.0);
        } else if (a.y >= a.z) {
            layer = select(3, 2, d.y > 0.0);
        }
        let dt = textureSampleBias(t_dcube, s_tex, i.uv1 * mat.extra2.x, layer, bias);
        // (pas sur l'Auraxium)
        let k = sel.a * (1.0 - aur_k);
        detail_xy = vec2<f32>(dt.a * 2.0 - 1.0, dt.g * 2.0 - 1.0) * k;
        base = base * (1.0 - dt.r * DETAIL_SEAMS * k);
    }
    // couleur superposée (`_OC`, gris moyen = neutre, en sRGB) là où le canal B du relief l'autorise
    if (mat.extra.y > 0.5 && !water) {
        let oc = textureSampleBias(t_overlay, s_tex, i.uv1, bias).rgb;
        if (mat.extra.y > 1.5) {
            // (`TwoSided` : partout, par « overlay » en sRGB)
            base = to_linear(overlay(vec4<f32>(to_srgb(base), 0.0), vec4<f32>(to_srgb(oc), 0.0)).rgb);
        } else {
            base = base * mix(vec3<f32>(1.0), oc * OVERLAY_GAIN, tn.b);
        }
    }

    // structures du jeu (shaders `Structure`, `StructureBlend`, `StructureTint`, `StructureSnow` et
    // `Trunk`, désassemblés ; `mat.detail.w` = 2 à 6, réglages dans `mat.eco_size`, voir `StructureMat`).
    // Calculs en valeurs sRGB.
    // - détail de relief (`structure_detail`) sur UV1 × `DetailFrequency`, dosé par
    //   `DetailBumpiness` : il penche la normale (× 0,5) et ses joints (R² × dose × 0,5)
    //   s'ajoutent à la rugosité (A de _S) ;
    // - `TilingOverlay` (UV1) là où le dit le canal R du relief, puis `Overlay2` (UV2, `Structure`)
    //   là où le dit son canal B : mélange « overlay » de la couleur et de la rugosité ;
    // - `StructureBlend` : couche B (couleur et _S sur UV0 × `ScaleB`, détail de direction fixe
    //   `DetailSelectB`), posée selon la normale du monde (y / `TransitionWidth` ×
    //   `TransitionDirection` − `TransitionOffset` / `TransitionWidth`) et le masque `BlendMask`
    //   (UV2, × 2), adoucie par `TransitionSharpness` puis par 6x⁵ − 15x⁴ + 10x³. Le relief de
    //   base s'efface sous la couche B. (`TilingOverlayB` n'est pas repris : plus de place pour
    //   une texture, et peu de matériaux s'en servent.)
    // - `StructureTint` : avant `TilingOverlay`, dégradé `TilingTint` (UV0 × `TilingTintScale`,
    //   même formule que les camouflages) là où le dit le canal B du relief ; l'alpha de sa
    //   texture règle par « overlay » le lissé et les canaux R, G de _S. Émissif : √B.
    // - `StructureSnow` : neige `s` = √(normale du monde vers le haut) (le jeu prend l'axe haut
    //   de la caméra, le même quand elle est de niveau). Elle aplatit la carte de relief comme le
    //   jeu (A et G × (1 − s), avant le × 2 − 1), tourne le détail vers la face −X de la
    //   cubemap et pousse le masque d'`Overlay2` (« overlay » de s par le canal B).
    // - `Trunk` (écorce) : comme `Structure`, sans `Overlay2` ; sa couleur superposée (`Overlay`, un
    //   `_TC`) réchauffe le bois, et ses joints s'ajoutent à la rugosité comme pour le shader `bump`.
    var st_n = vec2<f32>(0.0);
    var st_base_k = 1.0;
    var st_snow = 0.0;
    let st_kind = select(0.0, mat.detail.w - 1.0, mat.flags.w < 0.5 && mat.detail.w > 1.5);
    if (st_kind > 0.5) {
        let sk0 = mat.eco_size[0];
        let sk1 = mat.eco_size[1];
        let sk2 = mat.eco_size[2];
        let sk3 = mat.eco_size[3];
        let sk4 = mat.eco_size[4];
        let tw = select(-1.0, 1.0, i.tangent.w >= 0.0);
        let nm = select(tn, raw_value(textureSampleBias(t_normal, s_main, i.uv1, bias), mat.motion.y), sk0.y > 0.5);
        let snowy = st_kind > 3.5 && st_kind < 4.5;
        st_snow = select(0.0, sqrt(saturate(normalize(i.normal).y)), snowy);
        let dsel01 = raw_value(textureSampleBias(t_dsel, s_tex, i.uv, bias), sk0.w).rgb;
        let dsel = mix(dsel01, vec3<f32>(0.0, 0.5, 0.5), st_snow) * 2.0 - 1.0;
        let da = structure_detail(dsel, select(i.uv1, i.uv, sk0.z > 0.5) * mat.extra2.x, bias) * mat.detail.z;
        let pa = da.xy * sk0.x * 0.5 * vec2<f32>(tw, 1.0);
        let seam = da.z * da.z * sk0.x;
        var ca = vec4<f32>(to_srgb(base), select(saturate(seam * 0.5 + ts.a), min(length(vec2<f32>(ts.a, seam * 0.25)), 1.0), st_kind > 4.5));
        // teinte de `StructureTint` (texture dans `t_overlay`)
        let tt = raw_value(textureSampleBias(t_overlay, s_tex, i.uv * sk1.y, bias), sk1.w);
        let tg = tt.rgb * tt.rgb * sk2.xyz + 2.0 * tt.rgb * (1.0 - tt.rgb) * sk3.xyz + (1.0 - tt.rgb) * (1.0 - tt.rgb) * sk4.xyz;
        let tm = nm.b;
        let top = sk2.w;
        let tc = ca.rgb * (1.0 + tm * (2.0 * tg - 1.0)) * (1.0 - top) + top * mix(ca.rgb, tg, tm * top);
        let tsp = structure_overlay(vec4<f32>(1.0 - ca.a, ts.g, ts.r, 0.0), vec4<f32>(tt.a), tm);
        let tinted = st_kind > 2.5 && st_kind < 3.5 && sk1.x > 0.5;
        ca = select(ca, vec4<f32>(tc, 1.0 - tsp.x), tinted);
        ts = select(ts, vec4<f32>(tsp.z, tsp.y, ts.b, ts.a), tinted);
        ts.b = select(ts.b, sqrt(max(ts.b, 0.0)), st_kind > 2.5 && st_kind < 3.5);
        ca = structure_overlay(ca, raw_value(textureSampleBias(t_camo, s_tex, i.uv1, bias), sk1.z), nm.r);
        let m2 = select(nm.b, overlay(vec4<f32>(st_snow), vec4<f32>(nm.b)).x, snowy && sk0.y < 0.5);
        let o2 = structure_overlay(ca, raw_value(textureSampleBias(t_overlay, s_tex, i.uv2, bias), sk1.w), m2);
        ca = select(ca, o2, st_kind < 1.5 || snowy);
        // couche B (lue dans tous les cas : dérivées en flot uniforme)
        let m = raw_value(textureSampleBias(t_blend, s_tex, i.uv2, bias), sk4.w).r;
        let tsh = max(1.0 - sk2.z, 1e-3);
        let tw_ = max(abs(sk2.x), 1e-3) * select(-1.0, 1.0, sk2.x >= 0.0);
        let ny = normalize(i.normal).y;
        let xd = saturate((ny / tw_ * sk2.w - sk2.y / tw_ + 2.0 * m - sk2.z) / (2.0 * tsh));
        let xm = saturate((m - sk2.z * 0.5) / tsh);
        let x = select(xm, xd, sk2.w != 0.0);
        let t = select(0.0, x * x * x * (x * (x * 6.0 - 15.0) + 10.0), st_kind > 1.5 && st_kind < 2.5);
        let uvb = i.uv * sk3.x;
        let cb = to_srgb(textureSampleBias(t_decal, s_tex, uvb, bias).rgb);
        let sb = textureSampleBias(t_overlay, s_tex, uvb, bias);
        let db = structure_detail(sk4.xyz * 2.0 - 1.0, i.uv1 * sk3.y, bias);
        let pb = db.xy * sk3.z * 0.5 * vec2<f32>(tw, 1.0);
        let sb_a = saturate(db.z * db.z * sk3.z * 0.5 + sb.a);
        base = to_linear(mix(ca.rgb, cb, t));
        ts = vec4<f32>(mix(ts.rg, sb.rg, t), mix(ts.b, select(sb.b, 0.0, sk3.w > 0.5), t), mix(ca.a, sb_a, t));
        st_n = pa * (1.0 - t) + pb * t;
        st_base_k = 1.0 - t;
    }

    // salles et mobilier (shader `bump` du jeu) : même relief de détail que les structures, en UV0. Il
    // penche la normale (× dose × 0,5) et rend la surface plus rugueuse : √(rugosité² + (R² × dose / 4)²)
    let bump_detail = mat.extra.x > 1.5 && !water;
    if (bump_detail) {
        let sel = raw_value(textureSampleBias(t_dsel, s_main, i.uv, bias), mat.detail.y).rgb;
        let db = structure_detail(sel * 2.0 - 1.0, i.uv * mat.extra2.x, bias);
        st_n = db.xy * mat.detail.z * 0.5 * vec2<f32>(select(-1.0, 1.0, i.tangent.w >= 0.0), 1.0);
        let r = db.z * db.z * mat.detail.z * 0.25;
        ts.a = min(sqrt(ts.a * ts.a + r * r), 1.0);
    }

    // normale géométrique, retournée pour les faces vues de dos
    let n0 = normalize(i.normal);
    var ng = n0;
    // (flore du sol : la même normale des deux côtés, comme le jeu)
    let flora = i.tint.x + i.tint.y + i.tint.z > 0.0;
    if (select(dot(ng, v) < 0.0 && !flora, leaf_back, mat.flags.z > 1.5)) { ng = -ng; }
    var n = ng;
    // relief : X dans A, Y dans G, convention « Y vers le haut de l'image » (= binormale)
    if (abs(i.tangent.w) > 0.001 && g.flags.x > 0.5) {
        let t = normalize(i.tangent.xyz - n0 * dot(n0, i.tangent.xyz));
        let b = cross(n0, t) * sign(i.tangent.w);
        let bx = tn.a * 2.0 - 1.0;
        let by = tn.g * 2.0 - 1.0;
        var x = bx + detail_xy.x;
        var y = by + detail_xy.y;
        var z = sqrt(max(1.0 - x * x - y * y, 0.0));
        // structures : le relief du détail s'ajoute à la normale de base, dont Z reste le sien
        // (neige : carte aplatie comme le fait le jeu)
        if (st_kind > 0.5 || bump_detail) {
            let sx = (tn.a * (1.0 - st_snow)) * 2.0 - 1.0;
            let sy = (tn.g * (1.0 - st_snow)) * 2.0 - 1.0;
            x = sx * st_base_k + st_n.x;
            y = sy * st_base_k + st_n.y;
            z = sqrt(max(1.0 - sx * sx - sy * sy, 0.0));
        }
        let p = normalize(t * x + b * y + n0 * z);
        // sur une face vue de dos, on garde la même perturbation de l'autre côté
        n = normalize(p - n0 * dot(p, n0) + ng * abs(dot(p, n0)));
    }
    // flore du sol (shader `floraModel`) : sa normale, relief compris, est ensuite tirée vers la
    // verticale de la plante, de `BiasNormals` + `Transmittance` × (1 − `BiasNormals`) : presque
    // tout pour l'herbe, qui s'éclaire alors comme le sol, un tiers pour les cailloux
    if (flora) {
        n = normalize(mix(n, normalize(i.opos), mat.eco_size[0].y));
    }
    // bandes `Glow` : le jeu les éclaire comme si elles faisaient face à la caméra
    if (glowing) {
        n = -normalize(vec3<f32>(g.view_proj[0].w, g.view_proj[1].w, g.view_proj[2].w));
    }
    // Auraxium : ses vagues remplacent le relief (retournées comme la normale sur une face vue
    // de dos)
    if (aur) {
        n = normalize(mix(n, select(aur_n, -aur_n, dot(n0, v) < 0.0), aur_k));
    }
    // terrain : la carte donne directement la normale du monde (X dans A, Z dans G), plus fine
    // que le maillage
    let terrain = mat.flags.w > 0.5 && mat.flags.w < 1.5;
    var water_rough = 0.05;
    var water_refl = 1.0;
    var water_metal = 0.0;
    // eau des marais (celle dont toutes les textures sont chargées)
    let swamp = water && mat.extra.w > 0.5;
    if (water) {
        // eau : sombre (couleur `Tint` du matériau), presque tout est reflet
        base = mat.detail.rgb * 0.1;
        // mer et rivières : couleur sous l'eau du jeu, caustiques et écume du bord
        var foam_part = 0.0;
        if (water_ground.w >= 0.0 && mat.eco_layer[2].z > 0.5 && mat.eco_layer[2].z < 2.5) {
            let sub = water_subsurface(i, select(0.0, g.quality2.w, g.quality2.z > 0.5));
            base = sub.rgb;
            foam_part = sub.a;
            water_cover = foam_part;
        }
        let p = i.wpos.xz;
        // sillage des personnages qui marchent dans l'eau
        var wk = Wake(0.0, 0.0, 0.0, 0.0, vec2<f32>(0.0));
        if (g.wake_n.x > 0.5) { wk = water_wake(p, i.wpos.y, g.quality2.w, foot); }
        var wslope = vec2<f32>(0.0);
        var wn = ng;
        if (swamp) {
            let t = select(0.0, g.quality2.w, g.quality2.z > 0.5);
            let sw = swamp_water(i, t, foot, bias, wk);
            base = sw.base;
            wn = select(sw.n, -sw.n, ng.y < 0.0);
            water_rough = sw.rough;
            water_refl = water_bed.w;
            water_metal = sw.metal * sw.metal;
            water_cover = sw.cover;
            water_algae = sw.algae;
            // ronds dans l'eau libre (gouttes, poissons), seulement si l'eau est animée
            if (g.quality2.z > 0.5) { wslope = water_rings(p, t, foot) * (1.0 - min(sw.cover, 1.0)); }
        } else if (mat.extra.x > 0.5 || mat.extra.y > 0.5) {
            // reliefs du jeu, répétés en mètres et animés par la timeline (qualité haute) :
            // deux couches de rides qui glissent en sens contraires, et les tourbillons
            // (`water_twirl90`, tournés d'un quart de tour)
            let t = select(0.0, g.quality2.w, g.quality2.z > 0.5);
            var rip = water_nm(t_normal, p / RIPPLE_TILE + vec2<f32>(0.031, 0.012) * t, bias);
            rip += water_nm(t_normal, vec2<f32>(p.y, -p.x) / (RIPPLE_TILE * 1.53) + vec2<f32>(-0.019, 0.027) * t, bias);
            let tw = water_nm(t_spec, vec2<f32>(-p.y, p.x) / TWIRL_TILE + vec2<f32>(0.0, 0.011) * t, bias) * mat.extra.y;
            wslope = rip * (0.17 * mat.extra.x) + tw * 0.3;
        } else if (g.quality2.z > 0.5) {
            // houle animée
            wslope = water_slope(p, g.quality2.w, foot);
        } else {
            // légères rides fixes
            let rx = sin(p.x * 1.7 + p.y * 0.6) * 0.5 + sin(p.x * 4.1 - p.y * 3.3) * 0.25;
            let rz = sin(p.y * 1.9 - p.x * 0.8) * 0.5 + sin(p.y * 3.7 + p.x * 2.9) * 0.25;
            wslope = -vec2<f32>(rx, rz) * 0.04;
        }
        // sillage par-dessus : ronds et remous, eau blanchie (plus mate, reflet moindre)
        wslope += wk.slope;
        base = mix(base, WAKE_MILKY, wk.churn * 0.5);
        base = mix(base, WAKE_FOAM, wk.foam);
        if (swamp) {
            // (eau blanchie : mate et opaque, sans le métal de l'eau libre)
            let white = max(wk.foam, wk.churn * 0.5);
            water_metal *= 1.0 - white;
            water_rough = mix(water_rough, 0.9, wk.foam);
            water_cover = max(water_cover, white);
        } else {
            water_rough = mix(water_rough, 0.35, max(wk.foam, foam_part));
            water_refl = mix(water_refl, 0.35, max(wk.foam, foam_part));
        }
        n = normalize(wn + vec3<f32>(-wslope.x, 0.0, -wslope.y));
    }
    // personnage mouillé sous la ligne d'eau (le décor a `actor.flags.y` à 1)
    var wet = 0.0;
    if (!water && !terrain && actor.flags.y < 0.5 && g.wake_n.x > 0.5) {
        wet = water_wet(i.wpos);
        base = base * mix(1.0, 0.55, wet);
    }
    if (terrain && g.flags.x > 0.5) {
        let x = tn.a * 2.0 - 1.0;
        let z = tn.g * 2.0 - 1.0;
        n = normalize(vec3<f32>(x, sqrt(max(1.0 - x * x - z * z, 0.0)), z));
    }
    // terrain : détail des écosystèmes de près (texture du sol vue de dessus, roche projetée
    // sur les trois axes dans les pentes). Seule la luminosité du détail module la couleur.
    // `terrain_spec` : spéculaire et brillance (voir `TERRAIN_FAR_SPEC`)
    // (bleu à 1 : carte plate par défaut, sans valeurs)
    let far_spec = select(TERRAIN_FAR_SPEC, tn.rb, tn.b < 0.999);
    var terrain_spec = far_spec;
    if (terrain) {
        // distance du détail réglée par la qualité du terrain. Le jeu garde le détail entier jusqu'à
        // une limite (vers 220 m au réglage le plus haut, mesuré sur des captures ; son shader
        // `Terrain5LayerLod` ne l'estompe pas), puis passe à la couleur cuite : ici sur 36 m
        var fade = 1.0 - smoothstep(g.quality2.y - 36.0, g.quality2.y, length(g.cam_pos.xyz - i.wpos));
        // bords du quart (128 m) dont le voisin a un autre détail : estompé sur 16 m, pour passer
        // de l'un à l'autre sans marche. UV : x suit z du monde, y suit x.
        let edges = u32(mat.extra.z + 0.5);
        let e = 16.0 / 128.0;
        if ((edges & 1u) != 0u) { fade *= smoothstep(0.0, e, i.uv.y); }
        if ((edges & 2u) != 0u) { fade *= smoothstep(0.0, e, 1.0 - i.uv.y); }
        if ((edges & 4u) != 0u) { fade *= smoothstep(0.0, e, i.uv.x); }
        if ((edges & 8u) != 0u) { fade *= smoothstep(0.0, e, 1.0 - i.uv.x); }
        // les textures du sol se lisent à la position dans la carte, comme dans le jeu : `i.wpos`
        // part du centre du décor, et leurs motifs (blocs de roche, fissures) glissaient avec lui
        let at = i.wpos + g.cloud_so.xyz;
        if (mat.extra2.y > 0.5) {
        // mélange au pixel près, comme le shader `Terrain5LayerLod` du jeu (carte de 1 m par
        // pixel) : l'écosystème de fond de la tuile, puis ceux de R, V, B, A peints l'un sur
        // l'autre. Chaque canal est combiné en « overlay » avec la hauteur de son détail
        // (cailloux, touffes : ils percent avant les creux du dessous), puis contrasté autour de
        // 0,5 par le `blendStrength` de l'écosystème : transitions découpées, pas un fondu.
        let cell = clamp(floor(i.uv * 2.0), vec2<f32>(0.0), vec2<f32>(1.0));
        let slot = (u32(cell.y) * 2u + u32(cell.x)) * 5u;
        // (lu dans sa tuile seulement : les canaux d'une tuile à l'autre ne désignent pas les
        // mêmes écosystèmes)
        let tp = clamp(i.uv * 128.0, cell * 64.0 + 0.5, cell * 64.0 + 63.5) / 128.0;
        // (la moitié basse de l'image est la teinte du sol, voir plus bas)
        let bw = textureSampleLevel(t_dsel, s_main, tp * vec2<f32>(1.0, 0.5), 0.0);
        // plans de projection, choisis par la normale du relief de la carte (plus fine que le
        // maillage, comme le maillage `.cnk0` que le jeu dessine de près) : la composante la plus
        // faible est écartée, les deux autres perdent 0,9375 fois la plus forte. Le plan qui
        // garde au moins la moitié du poids est le principal (x avant y avant z, comme le jeu).
        let an = abs(n);
        let mn = min(an.x, min(an.y, an.z));
        var pw = select(vec3<f32>(0.0), an, an != vec3<f32>(mn));
        let mx = max(pw.x, max(pw.y, pw.z));
        pw = clamp(pw - mx * 0.9375, vec3<f32>(0.0), vec3<f32>(1.0));
        pw = pw / max(pw.x + pw.y + pw.z, 1e-6);
        var a1 = 2u;
        if (pw.y >= 0.5) { a1 = 1u; }
        if (pw.x >= 0.5) { a1 = 0u; }
        var rest = pw;
        rest[a1] = 0.0;
        var a2 = 2u;
        if (rest.y > 0.0) { a2 = 1u; }
        if (rest.x > 0.0) { a2 = 0u; }
        let w2 = rest.x + rest.y + rest.z;
        let gs = exp2(bias);
        let gx = dpdx(i.wpos) * gs;
        let gy = dpdy(i.wpos) * gs;
        let p1 = eco_plane(a1, select(-1.0, 1.0, n[a1] > 0.0), at, gx, gy);
        let p2 = eco_plane(a2, select(-1.0, 1.0, n[a2] > 0.0), at, gx, gy);
        var col = vec3<f32>(0.5);
        var spc = far_spec;
        var dn = vec3<f32>(0.0);
        // couleur de près (sRGB)
        let far = to_srgb(base);
        var near = far;
        if (fade > 0.001) {
            // les écosystèmes peints d'abord (leur hauteur décide de leur part), le fond ensuite,
            // seulement s'il en reste quelque chose : c = fond · reste + peints
            var acc_c = vec3<f32>(0.0);
            var acc_s = vec2<f32>(0.0);
            var acc_d = vec3<f32>(0.0);
            var cover = 1.0;
            // même mélange avec les détails moyens (hauteur moyenne) : la couleur moyenne `mc`
            var acc_m = vec3<f32>(0.0);
            var cover_m = 1.0;
            for (var k = 0u; k < 4u; k++) {
                if (bw[k] > 0.003) {
                    let e = slot + k + 1u;
                    let bs = mat.eco_blend[e / 4u][e % 4u];
                    let sk = eco_sample(e, p1, p2, w2);
                    let f = overlay(vec4<f32>(sk.c.a), vec4<f32>(bw[k])).x;
                    let a = clamp(bs * (f - 0.5) + 0.5, 0.0, 1.0);
                    acc_c = mix(acc_c, sk.c.rgb, a);
                    acc_s = mix(acc_s, sk.s, a);
                    acc_d = mix(acc_d, sk.d, a);
                    cover *= 1.0 - a;
                    let mk = eco_mean(e);
                    let am = clamp(bs * (overlay(vec4<f32>(mk.a), vec4<f32>(bw[k])).x - 0.5) + 0.5, 0.0, 1.0);
                    acc_m = mix(acc_m, mk.rgb, am);
                    cover_m *= 1.0 - am;
                }
            }
            var s0 = EcoSample(vec4<f32>(0.5), far_spec, vec3<f32>(0.0));
            if (cover > 0.003) { s0 = eco_sample(slot, p1, p2, w2); }
            col = s0.c.rgb * cover + acc_c;
            spc = s0.s * cover + acc_s;
            dn = s0.d * cover + acc_d;
            let mc = eco_mean(slot).rgb * cover_m + acc_m;
            // teinte du jeu : la couleur des sommets de son maillage fin (0,5 = neutre), rangée sous
            // la carte de mélange, un point par mètre, le premier et le dernier sur les bords du
            // quart (voir `decor::quad_tint`)
            let tuv = clamp(i.uv, vec2<f32>(0.0), vec2<f32>(1.0)) * 127.0 + 0.5;
            let vt = textureSampleLevel(t_dsel, s_main, vec2<f32>(tuv.x, tuv.y + 128.0) / vec2<f32>(128.0, 256.0), 0.0);
            // sans elle : retrouvée de la texture de couleur du quart, que le jeu cuit à partir
            // des mêmes détails (couleur cuite = overlay(teinte, détail moyen)). Lue à 2 m, pour
            // ne pas reprendre le détail cuit dans la texture.
            let lv = max(log2(f32(textureDimensions(t_diffuse).x) / 64.0), 0.0);
            let guess = overlay_inverse(to_srgb(textureSampleLevel(t_diffuse, s_main, i.uv, lv).rgb), mc);
            let tint = select(guess, vt.rgb, vt.a > 0.99);
            near = overlay(vec4<f32>(tint, 0.0), vec4<f32>(col, 0.0)).rgb;
        }
        // au loin (réglage de qualité) et au bord des quarts, le détail s'efface : couleur cuite
        // du quart, sol plat, son propre spéculaire
        dn = dn * fade;
        terrain_spec = mix(far_spec, spc, fade);
        base = to_linear(mix(far, near, fade));
        if (g.flags.x > 0.5) {
            // normale du jeu : la normale tournée de la penchée du détail (axes échangés)
            let w = sqrt(max(1.0 - dot(dn, dn), 0.0));
            n = normalize(n * w + cross(dn.zyx, n));
        }
        } else {
        let ds = max(mat.detail.xy, vec2<f32>(0.1));
        let gd = textureSampleBias(t_spec, s_tex, at.xz / ds.x, bias);
        let rx = textureSampleBias(t_camo, s_tex, at.zy / ds.y, bias);
        let ry = textureSampleBias(t_camo, s_tex, at.xz / ds.y, bias);
        let rz = textureSampleBias(t_camo, s_tex, at.xy / ds.y, bias);
        var w = pow(abs(n0), vec3<f32>(4.0));
        w = w / max(w.x + w.y + w.z, 1e-4);
        let gk = mat.detail.z;
        let rk = (1.0 - smoothstep(0.62, 0.85, n.y)) * mat.detail.w;
        let lum_g = mix(1.0, gd.r * 2.0, gk);
        let lum_r = (rx.r * w.x + ry.r * w.y + rz.r * w.z) * 2.0;
        base = base * mix(1.0, mix(lum_g, lum_r, rk), fade * 0.85);
        if (g.flags.x > 0.5) {
            let pg = vec3<f32>(gd.a * 2.0 - 1.0, 0.0, gd.g * 2.0 - 1.0) * gk;
            let pr = vec3<f32>(0.0, rx.g * 2.0 - 1.0, rx.a * 2.0 - 1.0) * w.x
                + vec3<f32>(ry.a * 2.0 - 1.0, 0.0, ry.g * 2.0 - 1.0) * w.y
                + vec3<f32>(rz.a * 2.0 - 1.0, rz.g * 2.0 - 1.0, 0.0) * w.z;
            n = normalize(n + mix(pg, pr, rk) * fade * 0.8);
        }
        }
    }

    // saturation du terrain (réglage du décor)
    if (terrain && abs(g.skyp.z - 1.0) > 1e-3) {
        base = max(mix(vec3<f32>(luma(base)), base, g.skyp.z), vec3<f32>(0.0));
    }
    // impacts posés sur le décor (pas sur l'eau, les bandes lumineuses ni les personnages)
    if (g.impact_n.x > 0.5 && actor.flags.y > 0.5 && !water && !glowing) {
        let im = impacts_apply(i.wpos, base, n);
        base = im.base;
        n = im.n;
    }

    // _S, comme le lit l'éclairage du jeu (`globalLight`, qui reçoit R, G et A dans son
    // `gbuffer2`) : R métal et G « glaze », le reflet des matières non métalliques, tous deux au
    // carré ; B émissif ; A rugosité (l'effet décrit A comme le lissé inversé ; le jeu en fait,
    // au carré, la largeur de son lobe de Beckmann, comme ici rugosité² celle du GGX)
    // le feuillage du décor (`foliage`) la suit aussi, sauf B : sa transparence à la lumière
    // (l'herbe, les feuilles sans `_S`, celles des objets ajoutés et le terrain : ni métal ni émissif)
    let foliage = mat.flags.z > 1.5 && actor.flags.y > 0.5;
    let leaf = (mat.flags.z > 0.5 && !foliage) || terrain || water;
    var metal = select(select(ts.r * ts.r, 0.0, leaf), water_metal, water);
    // terrain : rugosité = 1 − brillance, comme le `gbuffer2` du jeu
    // flore du sol (shader `floraModel`) : G lissé, R reflet
    let rough_leaf = select(select(0.85, clamp(1.0 - terrain_spec.y, 0.08, 1.0), terrain), water_rough, water);
    // (bornes du matériau : `SpecMin` et `SpecMax`, `SpecSmoothnessMin` et `Max` ; sans carte, le maximum)
    let flora_s = mix(mat.eco_size[1].xz, mat.eco_size[1].yw, select(vec2<f32>(1.0), ts.rg, mat.eco_size[0].w > 0.5));
    let rough0 = select(select(clamp(ts.a, 0.08, 1.0), rough_leaf, leaf), clamp(1.0 - flora_s.y, 0.08, 1.0), flora);
    // tissu ou armure mouillés : film d'eau brillant
    var rough = mix(rough0, max(rough0 * 0.45, 0.12), wet);
    // (feuillage : le jeu range sa dose dans le bleu du relief, celui du `_S` dit combien la feuille
    // laisse passer la lumière ; seuls les bulbes et quelques fleurs en ont une)
    let bulbs = mat.motion.w > 0.5;
    var emis = select(select(ts.b, 0.0, leaf || foliage), clamp(tn.b, 0.0, 1.0), bulbs);
    // (le terrain : son spéculaire au carré, comme l'éclairage du jeu le lit dans le `gbuffer2`)
    // (glaze : `occ` règle tout le reflet, comme le glaze du jeu)
    let glaze = select(select(ts.g, flora_s.x, flora), terrain_spec.x, terrain);
    var occ = select(glaze * glaze, water_refl, water);
    // Auraxium : l'alpha de la table mêle `auMetallicMin` et `Max` (métal), `auSmoothnessMin` et
    // `Max` (brillance), `auDielectricMin` et `Max` (reflet des parties non métalliques, que le jeu
    // écrit avec le métal : ici l'occlusion des reflets) ; émissif `auEmissiveScale` × (1 ± alpha ×
    // |`auEmissiveSlope`|), soit, par défaut, seulement le haut noir de la table
    if (aur) {
        let la = aur_l.a;
        let ak2 = mat.eco_layer[2];
        let ak3 = mat.eco_layer[3];
        let m = mix(ak2.x, ak2.y, la);
        metal = mix(metal, m, aur_k);
        rough = mix(rough, max(1.0 - mix(ak2.z, ak2.w, la), 0.08), aur_k);
        occ = mix(occ, max(m, mix(ak3.x, ak3.y, la)), aur_k);
        let up = ak3.w > 0.0;
        let e = clamp(select(ak3.z, ak3.z * 0.1, up) * (1.0 + select(-la, la, up) * abs(ak3.w)), 0.0, 1.0);
        emis = mix(emis, e, aur_k);
    }

    // anticrénelage des reflets : là où la normale varie vite d'un pixel à l'autre (relief fin,
    // courbures, vagues au loin), la surface est traitée comme plus rugueuse. Sans cela, les
    // reflets du soleil scintillent en points isolés (Kaplanyan et Tokuyoshi).
    let dndx = dpdx(n);
    let dndy = dpdy(n);
    let n_var = 0.25 * (dot(dndx, dndx) + dot(dndy, dndy));
    let kernel = min(2.0 * n_var, 0.18) * g.quality2.x;

    let l = surface_light();
    // ombre portée : décalage le long de la normale géométrique tournée vers le soleil
    var nl = select(n0, n, flora);
    if (dot(nl, l) < 0.0) { nl = -nl; }
    let sun_c = char_shadow_at(i.wpos, nl);
    // part de lumière qui traverse une feuille (bleu de son `_S`) ou une plante du sol (la
    // `Transmittance` de son matériau) ; le jeu garde la partie fractionnaire de 1 + s : une feuille
    // toute blanche redevient opaque
    let leafy = mat.flags.z > 1.5 || flora;
    var see = clamp(select(ts.b, mat.eco_size[0].x, flora), 0.0, 1.0);
    if (!leafy || (!flora && see > 0.994)) { see = 0.0; }
    // (actor.flags.z : personnage que le décor n'ombre pas, éclairage de cinéma)
    let sun_d = select(decor_shadow_deep(i.wpos, nl, select(0.0, see * LEAF_DEPTH, foliage)), 1.0, actor.flags.z > 0.5);
    let ndl = max(dot(n, l), 0.0) * sun_c * sun_d;
    // feuille dont la normale fuit l'œil : le jeu l'éclaire comme vue de l'autre côté
    if (mat.flags.z > 1.5) { v = v - min(2.0 * dot(n, v), 0.0) * n; }
    // Feuilles : le bleu de leur `_S` dit combien elles laissent passer la lumière (shaders
    // `FoliageInstanced` et `globalLight` du jeu). Au soleil, l'éclairage déborde sur les bords ;
    // à contre-jour, la feuille s'allume de sa propre couleur, d'autant plus qu'elle est sombre.
    // Flore du sol : le même calcul, avec la `Transmittance` de son matériau (à contre-jour,
    // seulement s'il est `DoubleSided`).
    var sun_diff = ndl;
    // les mêmes sans ombre, pour la loi du décor ; `back` : lumière qui traverse
    let nl_sun = clamp(dot(n, l), 0.0, 1.0);
    var wrap_sun = nl_sun;
    var back = 0.0;
    // les mêmes règles pour les lampes du décor (voir `decor_lamps`)
    var thin = vec2<f32>(0.0);
    // part de la lumière directe que l'occlusion ambiante peut retirer (voir `OPAQUE_AO`)
    var ao_share = vec3<f32>(OPAQUE_AO);
    if (leafy) {
        let s = see;
        let nl0 = dot(n, l);
        let wrap = 1.0 + s * s;
        let dark = min(1.0 / max(max(base.r, max(base.g, base.b)), 1e-3) - 1.0, 2.0);
        thin = vec2<f32>(s, max(dot(n, v), 0.0) * s * dark * select(1.0, mat.eco_size[0].z, flora));
        let through = clamp(-nl0, 0.0, 1.0) * thin.y;
        wrap_sun = clamp(nl0 + s * s, 0.0, 1.0) / (wrap * wrap);
        back = through;
        ao_share = mix(ao_share, max(vec3<f32>(1.0) - base, vec3<f32>(0.0)), s);
        sun_diff = (wrap_sun + back) * sun_c * sun_d;
    }
    if (swamp && water_behind.x >= 0.0) {
        // Marais : le jeu mélange la couleur de l'eau à celle du fond dans son G-buffer, en valeurs
        // sRGB, puis éclaire le tout une seule fois. La couleur du fond est retrouvée en divisant ce
        // qu'il renvoie par la lumière reçue ici (une erreur sur celle-ci s'annule presque : le
        // mélange est de nouveau éclairé par elle)
        var e = vec3<f32>(0.32 * g.flags.z);
        if (g.env.x > 0.5) { e = env_irradiance(env_dir(n)) * g.env.w; }
        e = e + nl_sun * sun_c * sun_d * g.sun.rgb * g.sun.w;
        let bed = clamp((water_behind + water_shift * (1.0 - water_algae)) / max(e, vec3<f32>(1e-5)), vec3<f32>(0.0), vec3<f32>(1.0));
        base = to_linear(mix(to_srgb(bed), to_srgb(base), min(0.75 + 0.01 * max(water_ground.w, 0.0) + water_cover, 1.0)));
    }
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    // (l'eau des marais, écrite dans le G-buffer du jeu comme le décor, suit la même règle)
    let scenery = actor.flags.y > 0.5 && (!water || swamp) && !glowing && (!leaf || terrain || flora || swamp);
    let a = select(rough * rough, rough_floor(rough * rough), scenery);
    let a2 = min(a * a + kernel, 1.0);
    // rugosité élargie, pour les reflets d'ambiance
    let rough_r = sqrt(sqrt(a2));
    // (le plancher de rugosité du jeu ne vaut que pour le soleil et les lampes : l'eau des marais, lisse,
    // reflète le ciel sans lui)
    let rough_e = select(rough_r, sqrt(sqrt(min(rough * rough * rough * rough + kernel, 1.0))), swamp);
    let shin = clamp(2.0 / a2 - 2.0, 2.0, 4096.0);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    let spec = fres * ((shin + 2.0) / 8.0) * pow(ndh, shin) * ndl * occ * g.sun.rgb * g.sun.w;

    let kd = base * (1.0 - metal * 0.85);
    // matière du décor : règle du jeu (les personnages, sans capture pour en juger, et l'eau
    // gardent la leur)
    let mg = vec4<f32>(metal, occ, a2, select(0.0, 1.0, scenery));
    // (l'eau des marais : sa rugosité telle quelle, nulle entre les algues)
    shade_rough = select(1.0, select(rough_r, water_rough, swamp), scenery);
    shade_n = n;
    shade_gloss = occ;
    let lamps = decor_lamps(i.wpos, n, v, kd, f0, shin, occ, base, mg, thin);
    // eau de qualité haute avec le ciel de la carte : elle reflète ce ciel net (le panorama
    // d'ambiance n'a que 256×128 pixels) ; un rayon renvoyé vers le bas par une vague est
    // ramené juste au-dessus de l'horizon
    let water_sky = water && g.quality2.z > 1.5;
    var rw = reflect(-v, n);
    rw = normalize(vec3<f32>(rw.x, max(rw.y, 0.02), rw.z));
    let sky_refl = sky_color(rw) / max(g.quality.y, 1e-3);
    var c: vec3<f32>;
    // lumière d'ambiance (ciel et reflets), que l'occlusion ambiante atténue, et ce qu'elle retire de
    // la lumière directe du décor
    var amb: vec3<f32>;
    var hidden = vec3<f32>(0.0);
    if (g.env.x > 0.5) {
        // ambiance du jeu : diffus par harmoniques sphériques, reflets dans le panorama flouté
        let irr = env_irradiance(env_dir(n)) * g.env.w;
        let r = env_dir(reflect(-v, n));
        var pre = env_radiance(r, rough_e * g.env.z) * g.env.w;
        // (le marais, éclairé comme le décor, reflète comme lui la sonde du ciel)
        if (water_sky && !swamp) { pre = sky_refl; }
        let spec_env = pre * env_brdf(f0, rough_r, max(dot(n, v), 0.0)) * occ;
        if (scenery) {
            let nv = max(dot(n, v), 0.0);
            var dose_m = env_brdf(base, rough_r, nv);
            var dose_d = env_brdf(vec3<f32>(0.04), rough_r, nv);
            if (swamp || foliage) {
                dose_m = game_dose(base, rough_e, nv);
                dose_d = game_dose(vec3<f32>(0.04), rough_e, nv);
            }
            let am = mix(base * irr, pre * dose_m, metal);
            amb = mix(am, pre, clamp(dose_d * occ, vec3<f32>(0.0), vec3<f32>(1.0)));
            let front = scenery_lit(base, mg, n, v, l, nl_sun, wrap_sun);
            let sun = sun_c * sun_d * g.sun.rgb * g.sun.w;
            c = amb + (front + base * back * (1.0 - metal)) * sun;
            hidden = (front * sun + lamps - lamps_through) * ao_share;
        } else {
            c = kd * (irr + sun_diff * g.sun.rgb * g.sun.w) + spec + spec_env;
            amb = kd * irr + spec_env;
            // feuillage des arbres
            if (leaf && actor.flags.y > 0.5) {
                hidden = (kd * wrap_sun * sun_c * sun_d * g.sun.rgb * g.sun.w + lamps - lamps_through) * ao_share;
            }
        }
    } else {
        // éclairage fixe du studio, à l'échelle de l'intensité d'ambiance (flags.z, 1 = d'origine)
        let fill = max(dot(n, normalize(vec3<f32>(-0.5, 0.2, -0.6))), 0.0) * 0.22 * g.flags.z;
        let hemi = mix(0.22, 0.42, n.y * 0.5 + 0.5) * g.flags.z;
        // reflet d'ambiance approximatif : sans lui, le métal serait noir
        var env = f0 * hemi * occ * (1.0 - rough_r * 0.7) * 1.6;
        if (water_sky) { env = sky_refl * env_brdf(f0, rough_r, max(dot(n, v), 0.0)) * occ; }
        c = kd * (hemi + sun_diff * g.sun.rgb * g.sun.w + fill) + spec + env;
        amb = kd * (hemi + fill) + env;
    }
    c = c + lamps;
    // décor : l'ombre des personnages assombrit aussi l'ambiance, à l'opacité « Ombre au sol »
    // (comme le sol invisible du studio). Sans cela, elle ne retire que le soleil direct : presque
    // rien sur un sol sombre ou sous un soleil rasant. Seulement là où le soleil arrive (pas dans
    // l'ombre d'un bâtiment, pas sur une face tournée à l'opposé).
    let facing = smoothstep(0.0, 0.05, dot(ng, l));
    let char_dim = 1.0 - actor.flags.y * g.shadow.z * (1.0 - sun_c) * sun_d * facing;
    c = c * char_dim;
    amb = (amb + hidden) * char_dim;
    // lumières (néons, LED, voyants), portées au-delà de 1 pour que le bloom les auréole. Une
    // LED turquoise, rouge ou violette est peinte sombre dans _C (≈ 0,06 à 0,27 en linéaire) :
    // multipliée telle quelle, elle restait sous le seuil du bloom et paraissait mate. Sa teinte
    // est donc ramenée vers la pleine intensité, d'autant plus qu'elle est saturée ; une lumière
    // grise ou blanche garde la luminosité peinte (son dégradé fait le bord du trait). Le
    // plancher garde éteinte une zone presque noire. Pas sur l'Auraxium : le jeu y garde la
    // couleur de la table (presque noire là où elle s'allume) ; rehaussée, elle virait au rouge,
    // bleu ou violet vif, et ses blocs de compression DXT5 en marches d'escalier.
    let e_max = max(emis_base.r, max(emis_base.g, emis_base.b));
    let e_min = min(emis_base.r, min(emis_base.g, emis_base.b));
    let e_sat = (1.0 - e_min / max(e_max, 1e-4)) * (1.0 - aur_k);
    let e_col = emis_base * mix(1.0, 1.0 / max(e_max, 0.15), e_sat);
    var e_light = e_col * emis * EMISSIVE_GAIN;
    // décor : loi du jeu (`globalLight`), couleur × 2^(8 B − 4), avec un pied qui éteint les
    // petites valeurs de B, et sans rehausser la teinte. La couleur est celle de la surface finie :
    // sous la crasse et les motifs superposés, un métal peint d'une dose moyenne ne luit presque pas
    if (scenery || bulbs) {
        let ek = (emis - 0.1875) * 5.3333333;
        let e8 = select(emis, 0.1875 - ek * ek, emis < 0.1875);
        e_light = base * exp2(8.0 * e8 - 4.0) * g.light_n.z;
        e_light = e_light * min(1.0, SCENERY_EMISSIVE_MAX / max(max(e_light.r, max(e_light.g, e_light.b)), 1e-4));
    }
    c = c + e_light * g.flags.y + glow_light * g.flags.y;
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    c = c * g.quality.y;
    amb = amb * g.quality.y;
    c = c + actor.flags.x * rim * 0.45 * vec3<f32>(1.0, 0.75, 0.2);
    // feuillages : découpe par l'alpha de la couleur (en fin de shader : les lectures de
    // texture restent en flot de contrôle uniforme), à 0,5 comme dans le jeu. flags.w : 0 découpe
    // nette ; sinon le nombre d'échantillons MSAA, et l'alpha est lu à la place de chacun, d'autant
    // plus net : comme si l'image était calculée plus grande, puis réduite. (Un « alpha to
    // coverage » donnait à deux feuilles superposées les mêmes échantillons : le ciel perçait
    // entre elles, et les couronnes se dégarnissaient.)
    if (cut) {
        // (un peu sous le seuil de la profondeur préalable, qui a déjà découpé la feuille : les
        // arrondis ne peuvent pas laisser de trou)
        let lim = cut_limit(i.wpos, flora) - 0.0001;
        let n_s = u32(g.flags.w);
        if (n_s > 1u) {
            let m = cut_samples(i.uv, uvx, uvy, duv_k, back_blur, n_s, lim);
            if (m == 0u) { discard; }
            shade_mask = m;
        } else if (dif.a < lim) {
            discard;
        }
    }
    c = sun_shafts(c, i.wpos, i.clip.xy);
    shade_amb = max(amb * (shafts_keep(i.wpos) * fog_keep(i.wpos)), vec3<f32>(0.0));
    return vec4<f32>(apply_fog_shadowed(c, i.wpos), 1.0);
}

// Profondeur seule de l'eau des marais, écrite après sa couleur, comme dans le jeu : les reflets
// d'écran et l'occlusion la voient. Vue de dessous, elle ne cache rien.
@fragment
fn fs_swamp_depth(i: VOut) {
    if (g.cam_pos.y <= i.wpos.y) { discard; }
}

// Profondeur préalable des feuillages : c'est elle qui décide des échantillons couverts.
@fragment
fn fs_cut_depth(i: VOut, @builtin(front_facing) front: bool) -> @builtin(sample_mask) u32 {
    let duv_k = exp2(g.quality.z);
    let uvx = dpdx(i.uv) * duv_k;
    let uvy = dpdy(i.uv) * duv_k;
    let ts = textureSampleGrad(t_spec, s_tex, i.uvc, uvx, uvy);
    let back_blur = select(0.0, ts.b * mat.eco_size[1].y, front && mat.motion.w > 0.5);
    let lim = cut_limit(i.wpos, i.tint.x + i.tint.y + i.tint.z > 0.0);
    let n_s = u32(g.flags.w);
    if (n_s > 1u) {
        let m = cut_samples(i.uv, uvx, uvy, duv_k, back_blur, n_s, lim);
        if (m == 0u) { discard; }
        return m;
    }
    if (textureSampleGrad(t_diffuse, s_main, i.uvc, uvx * exp2(back_blur), uvy * exp2(back_blur)).a < lim) { discard; }
    return 0xffffffffu;
}

@fragment
fn fs_main(i: VOut, @builtin(front_facing) front: bool) -> CutOut {
    // (triangles du jeu dans le sens horaire, celui de Direct3D : l'inverse de la convention de wgpu)
    leaf_back = front;
    let c = shade(i);
    return CutOut(c, vec4<f32>(shade_amb, shade_rough), vec4<f32>(shade_n * 0.5 + 0.5, shade_gloss), shade_mask);
}

// Surface pleine (`CUTS` = faux) : sans `discard` ni masque d'échantillons, la carte graphique peut
// tester la profondeur avant de calculer le pixel, et saute ceux que la profondeur préalable cache.
@fragment
fn fs_solid(i: VOut, @builtin(front_facing) front: bool) -> MeshOut {
    leaf_back = front;
    let c = shade(i);
    return MeshOut(c, vec4<f32>(shade_amb, shade_rough), vec4<f32>(shade_n * 0.5 + 0.5, shade_gloss));
}

// Matériau lumineux (`GlowBlend*`, `SimpleEmissive`, écrans holographiques) : sa couleur s'ajoute à ce qui
// est derrière, au gain du matériau (extra2.z) et à l'intensité des zones émissives. Le brouillard
// l'atténue sans l'éclaircir (apply_fog est affine en la couleur). Les champs de force sont dans
// `forcefield.wgsl`.
@fragment
fn fs_self_lit(i: VOut) -> @location(0) vec4<f32> {
    let tex = textureSample(t_diffuse, s_tex, i.uv);
    let e = tex.rgb * tex.a * mat.extra2.z * g.flags.y * g.quality.y;
    let ce = apply_fog(e, i.wpos) - apply_fog(vec3<f32>(0.0), i.wpos);
    return vec4<f32>(max(ce, vec3<f32>(0.0)), 0.0);
}

// sol transparent qui ne montre que l'ombre des personnages
struct GOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
};
@vertex
fn vs_ground(@builtin(vertex_index) vi: u32) -> GOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi];
    let wp = vec3<f32>(g.ground.x + c.x * g.ground.z, g.ground.w, g.ground.y + c.y * g.ground.z);
    var o: GOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.wpos = wp;
    return o;
}
@fragment
fn fs_ground(i: GOut) -> SceneOut {
    let lit = char_shadow_at(i.wpos, vec3<f32>(0.0, 1.0, 0.0));
    return scene_out(vec4<f32>(0.0, 0.0, 0.0, (1.0 - lit) * g.shadow.z));
}

struct LIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};
struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};
@vertex
fn vs_line(v: LIn) -> LOut {
    var o: LOut;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.color = v.color;
    return o;
}
@fragment
fn fs_line(i: LOut) -> SceneOut {
    return scene_out(i.color);
}
"#;

/// Passe d'ombre : profondeur des personnages vue du soleil.
const SHADOW_SHADER: &str = r#"
struct ShadowU {
    light_vp: mat4x4<f32>,
    // balancement des plantes, comme `Globals`
    sway: vec4<f32>,
    sway2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> sg: ShadowU;
@group(0) @binding(1) var t_noise3: texture_3d<f32>;
@group(0) @binding(2) var s_noise3: sampler;
@group(1) @binding(0) var<storage, read> bones: array<mat4x4<f32>>;

// feuillages : couleur du matériau, dont l'alpha découpe les feuilles
@group(2) @binding(0) var t_leaf: texture_2d<f32>;
@group(2) @binding(1) var s_leaf: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
    @location(8) color: vec4<f32>,
};

@vertex
fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    let m = bones[v.joints.x] * v.weights.x
          + bones[v.joints.y] * v.weights.y
          + bones[v.joints.z] * v.weights.z
          + bones[v.joints.w] * v.weights.w;
    return sg.light_vp * (m * vec4<f32>(v.pos, 1.0));
}

fn static_clip(v: VIn, inst: u32) -> vec4<f32> {
    // (ligne w : teinte de la flore du sol, voir `vs_static`)
    let raw = bones[inst];
    let m = mat4x4<f32>(vec4<f32>(raw[0].xyz, 0.0), vec4<f32>(raw[1].xyz, 0.0), vec4<f32>(raw[2].xyz, 0.0), raw[3]);
    let wp = m * vec4<f32>(v.pos, 1.0);
    let k = length(raw[0].xyz);
    return sg.light_vp * (wp + vec4<f32>(sway_offset(raw[3].xyz, wp.xyz, v.color.x * k, sg.sway, sg.sway2), 0.0));
}

@vertex
fn vs_shadow_static(v: VIn, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    return static_clip(v, inst);
}

struct LeafOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_shadow_leaf(v: VIn, @builtin(instance_index) inst: u32) -> LeafOut {
    return LeafOut(static_clip(v, inst), v.uv);
}

// Découpe à 0,5 comme le jeu. Là où un texel de la carte couvre plusieurs feuilles (carte
// lointaine), la moyenne de l'alpha passe sous 0,5 et l'arbre perdrait son ombre : le texel est
// alors gardé au hasard, avec une probabilité égale à l'alpha ; le filtrage en fait une ombre à
// demi dense.
@fragment
fn fs_shadow_leaf(i: LeafOut) {
    let a = textureSample(t_leaf, s_leaf, i.uv).a;
    let size = vec2<f32>(textureDimensions(t_leaf));
    let dx = dpdx(i.uv * size);
    let dy = dpdy(i.uv * size);
    let mip = 0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-12));
    let noise = fract(52.982919 * fract(dot(floor(i.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
    if (a < mix(0.5, max(noise, 0.02), smoothstep(2.0, 4.0, mip))) { discard; }
}
"#;

/// Balancement des plantes dans le vent, commun à [`SHADER`] et [`SHADOW_SHADER`] (les ombres
/// suivent les feuilles) : celui des shaders du jeu (`floraModelInstanced`, `FoliageInstanced`,
/// `TrunkInstanced`), désassemblés par PlanetSideLocal.
const SWAY_SHADER: &str = r#"
// Bruit 3D (`perlinNoise3D_Equalized`) lu à la position monde du sommet, x et z divisés par (1 + front × sin, cos de la direction),
// le tout par l'espacement, décalé du défilement (s.xyz, vitesse × temps dans la direction du
// vent, frémissement en hauteur), au niveau de mip `Smoothing` ; ramené à [−1, 1], la part
// négative repliée (× −0,33) ; le sommet est poussé contre la direction (`Dir`) de
// force × bruit × poids : rouge des sommets (feuillages, troncs, en m) ou demi-hauteur du
// sommet au-dessus du pied (herbes, poids −1).
// s : décalage x, hauteur, z (périodes), force ; s2 : espacement, front, direction (rad), mip
fn sway_offset(o: vec3<f32>, p: vec3<f32>, w: f32, s: vec4<f32>, s2: vec4<f32>) -> vec3<f32> {
    if (w == 0.0 || s.w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let cs = vec2<f32>(cos(s2.z), sin(s2.z));
    var dx = cs.y * s2.y + 1.0;
    var dz = cs.x * s2.y + 1.0;
    if (abs(dx) < 1e-3) { dx = 1e-3; }
    if (abs(dz) < 1e-3) { dz = 1e-3; }
    let q = vec3<f32>(p.x / dx, p.y, p.z / dz) / s2.x + s.xyz;
    var n = textureSampleLevel(t_noise3, s_noise3, q, s2.w).r * 2.0 - 1.0;
    if (n < 0.0) { n = n * -0.33; }
    let amp = select(w, 0.5 * (p.y - o.y), w < 0.0);
    let d = -cs * (s.w * n * amp);
    return vec3<f32>(d.x, 0.0, d.y);
}
"#;

/// Luminosité du disque du soleil, de jour, sur les cartes à l'exposition du studio : assez pour sortir
/// blanc, sans l'auréole que le jeu n'a pas (la lune garde la couleur du fichier).
const SUN_DISC: f32 = 5.0;

/// Côté de la carte d'ombre par défaut (texels).
const DEFAULT_SHADOW_SIZE: u32 = 4096;
/// Cartes d'ombre : personnages (0), décor autour d'eux (1), décor lointain (2).
const SHADOW_LAYERS: usize = 3;
/// Demi-côté de la zone des ombres lointaines (m) : la carte de 4096 y a des texels de 73 cm.
const DECOR_SHADOW_FAR: f32 = 1500.0;
/// Pas (m) sur lequel son centre est calé : elle ne suit pas les personnages à chaque image.
const FAR_SHADOW_STEP: f32 = 64.0;
/// Distance (m) à un acteur où une grenade lancée a encore son ombre dans la carte des personnages.
const THROWN_SHADOW: f32 = 3.0;
/// Recul du plan proche des ombres du décor (m) : un soleil rasant porte l'ombre d'une montagne à
/// des kilomètres, et le terrain est chargé jusqu'à 2,5 km.
const DECOR_SHADOW_BACK: f32 = 4000.0;

/// Ciel : dôme équirectangulaire de la carte, dessiné en fond sur tout l'écran.
const SKY_SHADER: &str = r#"
struct SkyU {
    inv_view_proj: mat4x4<f32>,
    // caméra dans le repère du jeu (m) ; w : 1 s'il y a des nuages, plus la part dans laquelle ils
    // couvrent le ciel (`Clouds::cover`)
    eye: vec4<f32>,
    // nuages : poids des cumulus R, G, B et du stratus A (`TextureDensityWeights`)
    cloud_w: vec4<f32>,
    // `g_color` (fichier / 255), `g_cumulusContrast`
    cloud_color: vec4<f32>,
    // répétitions des cumulus et du stratus, défilement u, v (par seconde)
    cloud_tiling: vec4<f32>,
    // bruit 3D : répétitions, vitesse, force ; épaisseur du liseré
    cloud_anim: vec4<f32>,
    // luminosité du liseré ; yzw : vraie direction du soleil ou de la lune (sous l'horizon compris)
    cloud_light: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: SkyU;
@group(0) @binding(1) var t_cloud: texture_2d<f32>;
@group(0) @binding(2) var s_repeat: sampler;

// astre : direction (xyz) et largeur (w) ; case de texture ; couleur (rgb), w sinus de la hauteur où il
// a disparu (lois 0, 2 et 3) ou part du jour, où la brume épargne le soleil (loi 1) ; rotation (radians, x),
// part du ciel qu'il cache (y), loi (z : 0 étoile ou planète, 1 disque du soleil à l'exposition du studio,
// 2 astre à celle du jeu, 3 soleil de jour à celle du jeu), `Brightness` ou contraste du disque (w)
struct SatU {
    dir: vec4<f32>,
    uv: vec4<f32>,
    color: vec4<f32>,
    roll: vec4<f32>,
};
@group(1) @binding(0) var<uniform> sat: SatU;
@group(1) @binding(1) var t_sat: texture_2d<f32>;

struct SOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// un triangle qui couvre l'écran
@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var o: SOut;
    // (à la profondeur de l'infini : seulement là où la profondeur préalable est restée vide)
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

// B-spline cubique en 4 lectures bilinéaires (au niveau de mip `lod`) : sans arêtes
fn cloud_bicubic(uv: vec2<f32>, lod: f32) -> vec4<f32> {
    let l = i32(min(lod, f32(textureNumLevels(t_cloud) - 1u)));
    let size = vec2<f32>(textureDimensions(t_cloud, l));
    let st = uv * size - 0.5;
    let i = floor(st);
    let f = st - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w2 = (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let h0 = (i - 0.5 + w1 / g0) / size;
    let h1 = (i + 1.5 + w3 / g1) / size;
    let lf = f32(l);
    let a = textureSampleLevel(t_cloud, s_repeat, vec2<f32>(h0.x, h0.y), lf);
    let b = textureSampleLevel(t_cloud, s_repeat, vec2<f32>(h1.x, h0.y), lf);
    let c = textureSampleLevel(t_cloud, s_repeat, vec2<f32>(h0.x, h1.y), lf);
    let d = textureSampleLevel(t_cloud, s_repeat, vec2<f32>(h1.x, h1.y), lf);
    return g0.y * (g0.x * a + g1.x * b) + g1.y * (g0.x * c + g1.x * d);
}

// ---------------------------------------------------------------- nuages du jeu (shader `Cloud`)
//
// Densité (`CloudBlend`) : cumulus = R, V, B de la texture pesés par `TextureDensityWeights`,
// stratus = A × son poids. Cumulus projetés sur un plafond à 1 000 m, stratus à 8 000 m (valeurs
// par défaut du shader), vus depuis la caméra. Le bruit de Perlin 3D (`CumulusAnimation…`) les
// ronge et les fait bouillonner. Éclairage : 12 lectures de la densité vers le soleil donnent la
// lumière qui traverse le nuage, plus un liseré (`SilverLining`) et une lueur près du soleil,
// élevées à la puissance `CumulusContrast` ; la couleur va de l'ambiance (ciel flou dans la
// direction du regard × `g_color`) au soleil × `g_color`, le stratus prenant le soleil × 10 ×
// sa densité². Opacité : densités × 4, plus faibles loin du soleil, effacées sous l'horizon.
// Toutes les transitions (plafond rabattu, rongement, rayons, horizon) sont des courbes
// 6x⁵ − 15x⁴ + 10x³ dans le shader du jeu.
//
// Composition : d'après les états de rendu du fichier d'effet (DX9), le dôme n'écrit que ses couleurs,
// puis les nuages se mélangent en `SrcBlend` = InvDestAlpha, `DestBlend` = One : si l'alpha de
// l'image est nul, leur couleur (déjà multipliée par leur opacité) s'ajoute au dôme, sans le masquer.
// Le studio fait ainsi sur Indar et sur les cartes à son exposition ; sur Amerish, Esamir et Hossin en
// 2026, les captures les montrent opaques : ils couvrent le ciel (`cloud_cover`). Partout, leur opacité
// cache les astres. Le shader du jeu actuel (2026) lit la brume déjà dessinée (`fogMap`) : les nuages
// passent après elle, sans qu'elle les efface, et prennent sa couleur dans la proportion
// 1 000 × min(`Density`, 0,0008), soit 80 % sur Indar. En 2019 ils n'en savaient rien : à
// l'aube, la brume les effaçait et le ciel restait nu.
//
// La lumière vient de la vraie direction du soleil ou de la lune, même sous l'horizon (la lune
// d'Esamir est à −10° à minuit) ; l'éclairage du décor, lui, la garde au-dessus.

const CUMULUS_HEIGHT: f32 = 1000.0;
const STRATUS_HEIGHT: f32 = 8000.0;
const HORIZON_FADE: f32 = 0.3;
const LIGHTING_RADIUS: f32 = 2.5;
const GODRAY_START: f32 = 0.2;
const GODRAY_END: f32 = 0.8;
const CLARITY: f32 = 1.0;

fn cumulus_at(uv: vec2<f32>, lod: f32) -> f32 {
    return dot(textureSampleLevel(t_cloud, s_repeat, uv, lod).rgb, u.cloud_w.rgb);
}

// couleur prémultipliée (unités du studio) et opacité des nuages dans la direction `v`
fn clouds(v: vec3<f32>) -> vec4<f32> {
    let t = g.quality2.w;
    // hauteur et position du jeu (le studio ramène le lieu choisi à l'origine)
    let eye = u.eye.xyz;
    // vraie direction de l'astre (`g_sunLightDirWorldSpace`), sous l'horizon compris
    let l = u.cloud_light.yzw;
    let ls = l - v;
    let dist2 = dot(ls, ls);
    let dist = sqrt(dist2);
    let vy = select(v.y, 1e-4, abs(v.y) < 1e-4);
    let pr = v.xz / vy;
    // plafond des cumulus, rabattu vers la caméra sous l'horizon
    let hz = smooth5(clamp((v.y + 0.2) * 1.666667, 0.0, 1.0));
    let p = (pr * max(CUMULUS_HEIGHT - eye.y, 0.0) * hz + eye.xz) / CUMULUS_HEIGHT;
    let scroll = u.cloud_tiling.zw * t;
    // bruit 3D : ronge les cumulus. Le shader du jeu lit la tranche `g_animationShift` (0,6 par
    // défaut) ; le moteur la fait avancer selon `CumulusAnimationSpeed`, à un rythme absent des
    // shaders : 1 % de la vitesse par seconde (à 1,8, la nuit d'Esamir, une tranche du volume
    // de 64 par seconde). À vitesse × secondes, le volume défilait 2 fois par seconde : le voile
    // des nuages scintillait.
    let nuv = vec3<f32>(p.x * u.cloud_anim.x + scroll.x, 0.6 + u.cloud_anim.y * t * 0.01, p.y * u.cloud_anim.x + scroll.y);
    let nz = textureSampleLevel(t_noise3, s_noise3, nuv, 0.0).r;
    let erode = smooth5(clamp(2.0 * nz * u.cloud_anim.z * CLARITY, 0.0, 1.0));
    let uv = p * u.cloud_tiling.x * 0.1 + scroll;
    let sz = vec2<f32>(textureDimensions(t_cloud));
    let gr = max(length(dpdx(uv) * sz), length(dpdy(uv) * sz));
    let lod = max(log2(max(gr, 1e-6)), 0.0);
    let d0raw = dot(cloud_bicubic(uv, floor(lod) + 1.0).rgb, u.cloud_w.rgb);
    let d0 = clamp(d0raw - erode * d0raw, 0.0, 1.0);
    // lumière qui traverse : 12 lectures vers le soleil
    let toward = l.xz - v.xz;
    let dir = toward / max(length(toward), 1e-5) * 0.0125 * min(dist2, 1.0);
    let step = dir * max(1.0 - clamp(dist - 1.0, 0.0, 1.0), 0.5);
    var sum = d0;
    for (var k = 1; k < 12; k++) {
        sum += cumulus_at(uv + step * f32(k), lod);
    }
    let m = sum / 12.0;
    let tr = clamp(1.0 - m, 0.0, 1.0);
    let lit1 = tr + pow(tr, u.cloud_anim.w + 1.0) * u.cloud_light.x * max(1.0 - dist * 0.5, 0.0);
    let m4 = m * m * m * m;
    let a = m4 + clamp(lit1 - m4, 0.0, 1.0);
    let gf = clamp((2.0 * dist - GODRAY_START) / (GODRAY_END - GODRAY_START), 0.0, 1.0);
    let b = lit1 + a * (1.0 - smooth5(gf));
    let c = u.cloud_color.w;
    let lit = pow(max(d0 * b * c * (10.0 - c) * 0.1, 0.0), c);
    // stratus, caché par les cumulus
    let us = (pr * STRATUS_HEIGHT + eye.xz) / STRATUS_HEIGHT * u.cloud_tiling.y + scroll * 0.5;
    let gs = max(length(dpdx(us) * sz), length(dpdy(us) * sz));
    let st = cloud_bicubic(us, max(floor(log2(max(gs, 1e-6))), 0.0) + 1.0).a * u.cloud_w.a;
    let s = clamp(max(1.0 - 3.0 * d0, 0.0) * st, 0.0, 1.0);
    // couleur : ambiance (ciel flou du regard) vers le soleil
    let gcol = u.cloud_color.rgb;
    let amb = probe_radiance_h(v, v.y * 0.75 / max(length(vec3<f32>(v.x, v.y * 0.75, v.z)), 1e-4), 6.0) * gcol;
    // astre sous l'horizon (nuit d'Esamir : -10°) : il n'éclaire plus les nuages, sinon le terme
    // des stratus (10 × s² × soleil) peint tout le ciel de leur couleur (vert la nuit), ce que le
    // jeu ne montre pas ; fondu sur ±2° autour de l'horizon
    // l'astre les éclaire comme la brume et les surfaces (gain de `Sky::air_gain`), sans dépasser 1
    // là où ils couvrent le ciel (voir `cloud_haze_gain`)
    let gain = mix(abs(g.fog.x), min(abs(g.fog.x), 1.0), cloud_cover());
    let sun = g.sun.rgb * gain * gcol * clamp((l.y + 0.035) / 0.07, 0.0, 1.0);
    // `g_whitePoint` du jeu (`Clouds::white_gain`), à défaut le point blanc du fichier
    let wp = select(12.0 * g.skyp.y, g.cloud_sa.w, g.cloud_sa.w > 0.0);
    // `lit` dépasse 1 dans les cumulus épais : le mélange du jeu (non borné) sort alors de
    // l'intervalle. Avec l'astre coupé (couleur nulle), il devenait négatif et retirait du vert
    // au ciel : taches violet sombre passagères la nuit d'Esamir. Borné à 0.
    let col = min(max(mix(amb, sun, lit), vec3<f32>(0.0)) + s * s * sun * wp * 10.0, vec3<f32>(28.0 * g.skyp.y));
    let alpha = clamp((s + d0) * (LIGHTING_RADIUS - dist) / LIGHTING_RADIUS * smooth5(clamp(v.y / HORIZON_FADE, 0.0, 1.0)) * 4.0, 0.0, 1.0);
    return vec4<f32>(col * alpha, alpha);
}

// Gain de la brume dans la couleur des nuages : le shader `Cloud` divise par le point blanc une brume
// qui l'est déjà. La nuit, où il est sous 1, elle en sort six à neuf fois plus claire : c'est elle qui
// blanchit les nuages autour de la lune. Le jour, elle s'assombrit d'autant, et les captures ne le
// montrent que sur Indar : là où les nuages couvrent le ciel, elle ne descend pas sous 1 et leur propre
// lumière ne monte pas au-dessus (sinon, à midi sur Esamir, ils sortent deux fois trop contrastés).
fn cloud_haze_gain() -> f32 {
    return select(1.0, max(1.0 / g.cloud_sa.w, cloud_cover()), g.cloud_sa.w > 0.0);
}

// part dans laquelle les nuages couvrent le ciel au lieu de s'y ajouter (`Clouds::cover`)
fn cloud_cover() -> f32 {
    return clamp(u.eye.w - 1.0, 0.0, 1.0);
}

// ciel complet dans une direction : dôme, rayons du soleil, brume, nuages (`frag` : pixel)
fn sky_light(d: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    var c = sky_color(d);
    // rayons du soleil jusqu'au bout de leur portée, comme sur le décor (sinon les trouées de
    // ciel entre les feuilles restent nettes au milieu de l'air éclairé)
    let far = g.cam_pos.xyz + d * 1.0e5;
    c = sun_shafts(c, far, frag);
    // le brouillard du jeu s'applique aussi au ciel (distance bornée par `FadeRange`)
    var air = vec3<f32>(0.0);
    var tint = 0.0;
    if (g.fog.x > 0.0) {
        let p = fog_parts(d, 1.0e6);
        c = mix(c, (p.sun * fog_sunlit(d, p.dist, p.od, far) + p.sky) * g.quality.y, p.f);
        // la brume qui teinte les nuages : ils sont au-dessus du relief, son ombre ne les atteint pas
        air = (p.sun + p.sky) * cloud_haze_gain();
        tint = min(g.fog.y, 0.0008) * 1000.0;
    }
    if (u.eye.w > 0.5) {
        // à la couleur de la brume pour la plus grande part (voir plus haut) ; ils couvrent le ciel
        // embrumé, ou s'y ajoutent, selon la carte (`cloud_cover`)
        let n = clouds(d);
        c = c * (1.0 - n.a * cloud_cover()) + mix(n.rgb, air * n.a, tint) * g.quality.y;
    }
    return c;
}

@fragment
fn fs_sky(i: SOut) -> @location(0) vec4<f32> {
    let w = u.inv_view_proj * vec4<f32>(i.ndc, 0.5, 1.0);
    let d = normalize(w.xyz / w.w - g.cam_pos.xyz);
    return vec4<f32>(sky_light(d, i.clip.xy), 1.0);
}

// Astres : un carré dans la direction de l'astre, à l'infini (w = 0), toujours derrière la scène.
struct AOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) dir: vec3<f32>,
};
@vertex
fn vs_sat(@builtin(vertex_index) vi: u32) -> AOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi];
    let d = normalize(sat.dir.xyz);
    // droite de l'écran face à l'astre ; `Roll` tourne dans le sens horaire à l'écran. Calé sur une
    // capture du jeu à Esamir : la planète bleue (texture éclairée en haut à gauche, Roll 79°) y
    // est éclairée en haut à droite (le croisement inverse dessinait les astres en miroir)
    var right = cross(d, vec3<f32>(0.0, 1.0, 0.0));
    if (length(right) < 1e-4) {
        right = vec3<f32>(-1.0, 0.0, 0.0);
    }
    right = normalize(right);
    let up = cross(right, d);
    let cs = cos(sat.roll.x);
    let sn = -sin(sat.roll.x);
    let ax = right * cs + up * sn;
    let ay = up * cs - right * sn;
    let v = d + (ax * c.x + ay * c.y) * (sat.dir.w * 0.5);
    let clip = g.view_proj * vec4<f32>(v, 0.0);
    var o: AOut;
    // profondeur fixée dans l'intervalle visible (le point est à l'infini)
    o.clip = vec4<f32>(clip.xy, clip.w * 0.9999, clip.w);
    o.uv = sat.uv.xy + vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5) * sat.uv.zw;
    o.dir = v;
    return o;
}
// Étoiles, planètes et nébuleuses, comme le shader `Satellite` du jeu : couleur brute de la texture ×
// `Color` × 2^(moyenne de ses trois canaux × `Brightness` − 8), en unités de l'image. La
// luminosité est un exposant : le bord éclairé d'une planète brille des dizaines de fois plus que
// sa face sombre, qui disparaît le jour (il n'en reste qu'un mince croissant), et les étoiles
// (12 la nuit, 2 à 6 h) s'éteignent dès l'aube. Le jeu les ajoute au ciel (`DestAlpha`, One
// dans le fichier d'effet) ; les nuages les cachent, et l'opacité d'une planète ne cache que les astres plus
// lointains : le ciel est redessiné par-dessus elle.
// Sur une carte qui suit l'exposition du jeu, le soleil et la lune sont des astres comme les autres
// (`roll.z` = 2 ou 3) : la lune y vaut cent fois le blanc à minuit et le soleil mille, d'où un disque blanc
// et net dans la brume, même à l'aube.
const STAR_CAP: f32 = 6.0;
// linéaire → sRGB : la texture est chargée en sRGB, le shader du jeu la lit brute
fn sat_srgb(c: vec3<f32>) -> vec3<f32> {
    let k = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(k * 12.92, 1.055 * pow(max(k, vec3<f32>(1e-6)), vec3<f32>(1.0 / 2.4)) - 0.055, k > vec3<f32>(0.0031308));
}
fn star_or_planet(tex: vec4<f32>, d: vec3<f32>, frag: vec2<f32>) -> vec4<f32> {
    let raw = sat_srgb(tex.rgb);
    var c = raw * sat.color.rgb * exp2((raw.r + raw.g + raw.b) / 3.0 * sat.roll.w - 8.0);
    // (sous l'horizon, l'astre s'efface : le terrain lointain ne va pas jusqu'au bout du monde)
    let a = tex.a * smoothstep(sat.color.w, sat.color.w + 0.05, d.y);
    let haze = 1.0 - fog_terms(d, 1.0e6).a;
    var open = 1.0;
    if (u.eye.w > 0.5) { open = 1.0 - clouds(d).a; }
    // borné à `STAR_CAP`, où la courbe du jeu est au blanc : au-delà, le bloom gonflerait
    var seen = a * haze * open;
    if (sat.roll.z > 1.5) {
        // la brume et les nuages comptent deux fois devant l'astre (une : lune d'Hossin en aplat blanc,
        // planètes trop vives sur Hossin et Indar), sauf la brume devant le soleil (deux : à l'aube
        // d'Indar, il sort rose et marbré) : mesuré sur les captures, pas expliqué.
        // Bornés canal par canal, le soleil et la lune, teintés, sortent blancs
        let air = select(haze * haze, haze, sat.roll.z > 2.5);
        c = min(c * air * open * open, vec3<f32>(STAR_CAP));
        seen = a;
    } else {
        c = c * min(1.0, STAR_CAP / max(max(c.r, max(c.g, c.b)), 1e-4));
    }
    c = c * g.skyp.y * g.quality.y;
    let hide = a * sat.roll.y;
    return vec4<f32>(c * seen + sky_light(d, frag) * hide, hide);
}
@fragment
fn fs_sat(i: AOut) -> @location(0) vec4<f32> {
    let tex = textureSample(t_sat, s_repeat, i.uv);
    if (sat.roll.z != 1.0) { return star_or_planet(tex, normalize(i.dir), i.clip.xy); }
    // soleil et lune des cartes à l'exposition du studio
    // sous l'horizon, l'astre s'efface (le terrain lointain ne va pas jusqu'au bout du monde)
    let d = normalize(i.dir);
    var a = tex.a * smoothstep(-0.01, 0.03, d.y);
    // derrière le brouillard du ciel, et derrière les nuages, dont l'opacité les cache
    // (la brume épargne le soleil : le jeu le montre blanc et net même à l'aube ; les nuages non :
    // sur une vidéo d'Esamir, un nuage le cache tout entier, et des captures n'en laissent qu'un croissant)
    a = a * (1.0 - fog_terms(d, 1.0e6).a * (1.0 - sat.color.w));
    if (u.eye.w > 0.5) { a = a * (1.0 - clouds(d).a); }
    // disque du soleil et de la lune : sa texture est presque unie (211 à 222 en sRGB) alors que
    // les captures de nuit du jeu montrent des cratères bien marqués (×2 entre les taches et le
    // fond, en linéaire) ; le contraste est accentué autour de la valeur médiane (0,68)
    let t = pow(max(tex.rgb, vec3<f32>(0.0)) / 0.68, vec3<f32>(sat.roll.w)) * 0.68;
    let rgb = t * sat.color.rgb * g.quality.y * a;
    // la lumière du ciel est devant l'astre : il s'y ajoute (pâle le jour, jamais plus sombre
    // que le ciel) et ne cache le fond (étoiles, crépuscule) que dans la proportion `roll.y`
    return vec4<f32>(rgb, a * sat.roll.y);
}
"#;

/// Particules d'ambiance (voir `particles.rs`). Ce code suit le début de [`SHADER`] (globales,
/// brouillard, ombres, ambiance) : voir [`particle_shader_source`].
const PARTICLE_SHADER: &str = r#"
struct PartU {
    // demi-côtés de la boîte qui suit la caméra ; w : 1 si elle repose sur le sol
    half: vec4<f32>,
    // x hauteur du sol, y répartition en hauteur, z graine, w plancher des boîtes centrées sur la caméra
    place: vec4<f32>,
    // vitesse (m/s), w écart de vitesse d'une particule à l'autre
    vel: vec4<f32>,
    // balancement : amplitude (m), fréquence (Hz) ; rotation min et max (rad/s)
    motion: vec4<f32>,
    // côté min et max (m), flou de mouvement (s), images dans la bande
    size: vec4<f32>,
    // teinte (linéaire), opacité
    color: vec4<f32>,
    // temps (s), durée de vie (s), part du soleil, bascule
    misc: vec4<f32>,
    // taille de l'image (pixels), battement des images (images/s), lumière propre
    view: vec4<f32>,
};
@group(1) @binding(0) var<uniform> pu: PartU;
@group(1) @binding(1) var t_part: texture_2d<f32>;
@group(1) @binding(2) var s_part: sampler;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn pcg(x: u32) -> u32 {
    let s = x * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(s: ptr<function, u32>) -> f32 {
    *s = pcg(*s);
    return f32(*s >> 8u) / 16777216.0;
}

struct POut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wpos: vec3<f32>,
    @location(2) alpha: f32,
};

// Une particule = un carré (6 sommets). Sa position ne dépend que de son numéro et du temps :
// elle naît à un endroit tiré au hasard, vit `life` secondes (fondus d'entrée et de sortie),
// puis renaît ailleurs. La boîte suit la caméra : on ramène la position dans la boîte modulo
// sa taille.
@vertex
fn vs_particle(@builtin(vertex_index) vi: u32, @builtin(instance_index) inst: u32) -> POut {
    var o: POut;
    // par défaut hors champ (triangle dégénéré, éliminé)
    o.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.wpos = vec3<f32>(0.0);
    o.alpha = 0.0;

    let life = max(pu.misc.y, 0.1);
    var s0 = pcg(inst * 2654435761u ^ u32(pu.place.z));
    let tt = max(pu.misc.x, 0.0) / life + rnd(&s0);
    let cycle = u32(floor(tt));
    let age = fract(tt);
    var s = pcg(s0 ^ (cycle * 2246822519u));
    let r = vec3<f32>(rnd(&s), pow(rnd(&s), max(pu.place.y, 0.01)), rnd(&s));
    let spd = 1.0 + (rnd(&s) * 2.0 - 1.0) * pu.vel.w;
    let t = age * life;
    let span = pu.half.xyz * 2.0;
    let vel = pu.vel.xyz * spd;
    var p = r * span + vel * t;
    // balancement (feuilles qui se balancent en tombant, grains qui sautillent)
    let fa = pu.motion.x * (0.5 + rnd(&s));
    let fw = 6.2831853 * pu.motion.y * (0.7 + 0.6 * rnd(&s));
    let ph = rnd(&s) * 6.2831853;
    p += vec3<f32>(sin(fw * t + ph), 0.35 * sin(1.7 * fw * t + 2.0 * ph), cos(0.8 * fw * t + ph)) * fa;

    let cam = g.cam_pos.xyz;
    let ground = pu.half.w > 0.5;
    var center = cam;
    if (ground) {
        center.y = pu.place.x + pu.half.y;
    } else {
        center.y = max(cam.y, pu.place.w + pu.half.y);
    }
    let lo = center - pu.half.xyz;
    var q = lo + (p - lo) - span * floor((p - lo) / span);
    if (ground) {
        q.y = pu.place.x + p.y;
    }

    // fondus : bord de la boîte, naissance et fin de vie, tout près de la caméra
    var a = 1.0 - smoothstep(0.7, 1.0, length(q.xz - cam.xz) / pu.half.x);
    if (!ground) {
        let ey = min(q.y - lo.y, lo.y + span.y - q.y) / span.y;
        a *= smoothstep(0.0, 0.1, ey);
    }
    a *= smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(0.85, 1.0, age));
    let d = length(q - cam);
    a *= smoothstep(0.15, 0.6, d);

    // orientation : face à la caméra, tournée sur elle-même, ou étirée dans le sens du mouvement
    let frame_r = rnd(&s);
    let size_r = rnd(&s);
    let rate = mix(pu.motion.z, pu.motion.w, rnd(&s)) * select(-1.0, 1.0, rnd(&s) > 0.5);
    var ang0 = rnd(&s) * 6.2831853;
    let flap = pu.view.z;
    let flap_r = 0.8 + 0.4 * rnd(&s);
    if (flap > 0.0) {
        // papillon : à peu près droit à l'écran, penché de ±20°
        ang0 = (ang0 / 3.1415927 - 1.0) * 0.35;
    }
    let f = (cam - q) / max(d, 1e-3);
    var right = cross(vec3<f32>(0.0, 1.0, 0.0), f);
    if (length(right) < 1e-3) {
        right = vec3<f32>(1.0, 0.0, 0.0);
    }
    right = normalize(right);
    let up = cross(f, right);
    var ax = right;
    var ay = up;
    var hx = mix(pu.size.x, pu.size.y, size_r) * 0.5;
    var hy = hx;
    if (pu.size.z > 0.0) {
        let vp = vel - f * dot(vel, f);
        let lv = length(vp);
        if (lv > 1e-3) {
            ay = vp / lv;
            ax = normalize(cross(ay, f));
            // longueur : la largeur plus le chemin parcouru pendant le temps de pose ; la même
            // quantité de grain s'étale sur toute la traînée, plus pâle quand elle s'allonge
            hy = hx + 0.5 * lv * pu.size.z;
            a *= max(hx / hy, 0.2);
        }
    } else {
        let ang = ang0 + rate * t;
        let cs = cos(ang);
        let sn = sin(ang);
        ax = right * cs + up * sn;
        ay = up * cs - right * sn;
        if (pu.misc.w > 0.5) {
            // la feuille bascule : vue tantôt de face, tantôt par la tranche
            hx = hx * (0.15 + 0.85 * abs(cos(rate * 0.6 * t + ph)));
        }
    }

    // une particule plus petite qu'un pixel scintillerait : on la grossit en baissant son
    // opacité d'autant (même quantité de lumière à l'écran)
    let c0 = g.view_proj * vec4<f32>(q, 1.0);
    if (c0.w <= 0.05) { return o; }
    let c1 = g.view_proj * vec4<f32>(q + ax * hx, 1.0);
    let px = length((c1.xy / max(c1.w, 1e-3) - c0.xy / c0.w) * pu.view.xy * 0.5);
    if (px < 0.7) {
        let k = 0.7 / max(px, 1e-3);
        hx *= k;
        hy *= k;
        a /= k * k;
    }
    if (a <= 0.002) { return o; }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi % 6u];
    let wp = q + ax * (c.x * hx) + ay * (c.y * hy);
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    let frames = max(pu.size.w, 1.0);
    var frame = min(floor(frame_r * frames), frames - 1.0);
    if (flap > 0.0) {
        // battement : la bande défile, chaque particule à son rythme et à sa phase
        frame = floor(t * flap * flap_r + frame_r * frames) % frames;
    }
    o.uv = vec2<f32>((frame + c.x * 0.5 + 0.5) / frames, 0.5 - c.y * 0.5);
    o.wpos = q;
    o.alpha = min(a, 1.0) * pu.color.a;
    return o;
}

// Éclairage sans normale : ambiance (vers le haut et vers la caméra) et part du soleil, avec les
// ombres du décor et des personnages ; brouillard de la carte. Sortie prémultipliée.
@fragment
fn fs_particle(i: POut) -> SceneOut {
    let tex = textureSample(t_part, s_part, i.uv);
    let a = clamp(tex.a * i.alpha, 0.0, 1.0);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let lit = char_shadow_at(i.wpos, up) * decor_shadow_at(i.wpos, up);
    let v = normalize(g.cam_pos.xyz - i.wpos);
    var amb: vec3<f32>;
    if (g.env.x > 0.5) {
        amb = (env_irradiance(env_dir(up)) + env_irradiance(env_dir(v))) * 0.5 * g.env.w;
    } else {
        amb = vec3<f32>(0.32 * g.flags.z);
    }
    var c = tex.rgb * pu.color.rgb * (amb + g.sun.rgb * pu.misc.z * lit + vec3<f32>(pu.view.w)) * g.quality.y;
    c = apply_fog(c, i.wpos);
    return scene_out(vec4<f32>(c * a, a));
}
"#;

/// Source du ciel : les déclarations communes de [`SHADER`] (globales, brouillard, ombres, sonde)
/// dans le groupe 2, puis [`SKY_SHADER`].
fn sky_shader_source() -> String {
    let common = SHADER.split("struct ActorU").next().unwrap_or(SHADER).replace("@group(0)", "@group(2)");
    format!("{common}\n{SKY_SHADER}")
}

/// Maillages du ciel (aurore d'Esamir) : shader `BumpRigidHologram.fx` du jeu (et `Hologram.fxh`),
/// désassemblé par PlanetSideLocal (voir [`crate::sky::Holo`]). Dessinés autour de la caméra, à
/// l'infini, en lumière ajoutée (SrcAlpha, One). Suit les déclarations communes de [`SHADER`].
const HOLO_SHADER: &str = r#"
struct HoloU {
    // `HoloColor`, `HoloContrast`
    color: vec4<f32>,
    // `HoloHottness` / `ReduceBloom`, `HoloOpacity`, `HoloTilingRateU`, `V`
    a: vec4<f32>,
    // `ScrollU`, `V`, `HoloNoise`, `HoloNoiseTiling`
    b: vec4<f32>,
    // `HoloNoiseSpeed`, `HoloPow`, `HoloEdge`, `HoloScanIntensity`
    c: vec4<f32>,
    // `HoloScanSpacing`, `HoloScanSpeed`, opacité (`Sky::mesh_opacity`), inutilisé
    d: vec4<f32>,
};
@group(1) @binding(0) var<uniform> h: HoloU;
@group(1) @binding(1) var t_holo: texture_2d<f32>;
// `noise.dds` du moteur (`g_noiseSampler`)
@group(1) @binding(2) var t_hnoise: texture_2d<f32>;
@group(1) @binding(3) var s_holo: sampler;

struct HIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct HOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wpos: vec3<f32>,
    @location(2) nrm: vec3<f32>,
    // hauteur dans le modèle (lignes de balayage)
    @location(3) my: f32,
};

@vertex
fn vs_holo(i: HIn) -> HOut {
    let w = g.cam_pos.xyz + i.pos;
    let c = g.view_proj * vec4<f32>(w, 1.0);
    var o: HOut;
    // (dessinés avant la scène, sans test de profondeur)
    o.clip = vec4<f32>(c.xy, c.w * 0.5, c.w);
    // UV défilées (`g_scrollU`, `g_scrollV` × secondes)
    o.uv = i.uv + h.b.xy * g.quality2.w;
    o.wpos = w;
    o.nrm = i.nrm;
    o.my = i.pos.y;
    return o;
}

@fragment
fn fs_holo(i: HOut) -> @location(0) vec4<f32> {
    let t = textureSample(t_holo, s_holo, i.uv * h.a.zw);
    // couleur : (t × HoloColor)^contraste × chaleur / ReduceBloom × 2^(8 a − 4) : le shader la
    // multiplie par le point blanc puis la divise par lui (`ApplyExposure`, comme les nuages) :
    // directement en unités de l'image, ramenées à celles du studio (`skyp.y`)
    let rgb = pow(max(t.rgb * h.color.rgb, vec3<f32>(1e-6)), vec3<f32>(h.color.w)) * h.a.x * exp2(t.a * 8.0 - 4.0) * g.skyp.y;
    // (× part de nuit : l'aurore s'efface à l'aube et revient au crépuscule)
    var a = clamp(t.a + 2.0 * (h.a.y - 0.5), 0.0, 1.0) * h.d.z;
    // bruit : deux lectures qui glissent en sens contraires
    let tt = g.quality2.w;
    let s = tt * h.c.x;
    let nuv = i.uv * h.b.w;
    let n = textureSample(t_hnoise, s_holo, nuv + vec2<f32>(0.0, s)).r + textureSample(t_hnoise, s_holo, nuv - vec2<f32>(0.0, s)).r;
    a *= clamp(n * h.b.z + select(0.0, 1.0, h.b.z >= 1.0), 0.0, 1.0);
    // lignes de balayage
    a *= clamp(fract(i.my * h.d.x + tt * h.d.y) + h.c.w, 0.0, 1.0);
    // bord : s'efface vu de biais
    if (h.c.z > 0.0 && dot(i.nrm, i.nrm) > 0.25) {
        let v = normalize(i.wpos - g.cam_pos.xyz);
        a *= clamp(pow(max(abs(dot(v, normalize(i.nrm)) * h.c.y), 1e-6), h.c.z), 0.0, 1.0);
    }
    // brume : opacité réduite d'autant, à la distance du maillage ; les nuages passent devant
    let ray = i.wpos - g.cam_pos.xyz;
    let d = normalize(ray);
    a *= 1.0 - fog_terms(d, length(ray)).a;
    if (u.eye.w > 0.5) { a *= 1.0 - clouds(d).a; }
    return vec4<f32>(rgb * g.quality.y, a);
}
"#;

fn holo_shader_source() -> String {
    format!("{}\n{HOLO_SHADER}", sky_shader_source())
}

/// Source des particules : les déclarations communes de [`SHADER`] (globales, brouillard, ombres,
/// ambiance, jusqu'aux liaisons des acteurs exclues), puis [`PARTICLE_SHADER`].
fn particle_shader_source() -> String {
    let common = SHADER.split("struct ActorU").next().unwrap_or(SHADER);
    format!("{common}\n{PARTICLE_SHADER}")
}

/// Lueurs attachées aux objets (voir [`crate::particles::Glow`]) : comme [`PARTICLE_SHADER`], mais
/// chaque particule appartient à un objet (`anchors` : position, échelle) au lieu d'une boîte qui
/// suit la caméra. Points de lumière sans éclairage (`LitMode` 0 du jeu), ronds et doux.
const GLOW_SHADER: &str = r#"
struct GlowU {
    // rayon du disque d'apparition, sa hauteur, vitesse de montée max, accélération vers le haut
    spawn: vec4<f32>,
    // vie min et max (s), temps (s), particules par objet
    life: vec4<f32>,
    // orbite : rayon min et max (m), vitesse max (rad/s) ; lumière propre
    orbit: vec4<f32>,
    // côté min et max (m), taille de l'image (pixels)
    size: vec4<f32>,
    // taille au début, au milieu et à la fin de la vie ; distance d'affichage (m)
    scale: vec4<f32>,
    // couleur (linéaire) et opacité au début, au milieu et à la fin de la vie
    c0: vec4<f32>,
    c1: vec4<f32>,
    c2: vec4<f32>,
    // x : part de la vie où la particule est allumée (1 : toujours) ; grossissement avec la
    // distance : de ×1 à y m jusqu'à ×w à z m
    extra: vec4<f32>,
};
@group(1) @binding(0) var<uniform> gu: GlowU;
// position (repère du studio) et échelle de chaque objet
@group(1) @binding(1) var<storage, read> anchors: array<vec4<f32>>;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn pcg(x: u32) -> u32 {
    let s = x * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(s: ptr<function, u32>) -> f32 {
    *s = pcg(*s);
    return f32(*s >> 8u) / 16777216.0;
}
// courbe du jeu : début → milieu → fin, linéaire par moitié
fn curve3(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, x: f32) -> vec4<f32> {
    if (x < 0.5) {
        return mix(a, b, x * 2.0);
    }
    return mix(b, c, x * 2.0 - 1.0);
}

struct GOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wpos: vec3<f32>,
    @location(2) color: vec4<f32>,
};

// Une particule = un carré (6 sommets). Elle ne dépend que de son objet, de son numéro et du
// temps : la graine vient de la position de l'objet (l'ordre des objets change d'une image à
// l'autre, pas leur place).
@vertex
fn vs_glow(@builtin(vertex_index) vi: u32, @builtin(instance_index) inst: u32) -> GOut {
    var o: GOut;
    o.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.wpos = vec3<f32>(0.0);
    o.color = vec4<f32>(0.0);

    let per = max(u32(gu.life.w), 1u);
    let an = anchors[inst / per];
    let k = inst % per;
    let sc = max(an.w, 0.01);
    var s0 = pcg(bitcast<u32>(an.x) ^ pcg(bitcast<u32>(an.z) ^ pcg(bitcast<u32>(an.y) + k * 2654435761u)));
    let life = max(mix(gu.life.x, gu.life.y, rnd(&s0)), 0.1);
    let tt = max(gu.life.z, 0.0) / life + rnd(&s0);
    let cycle = u32(floor(tt));
    // éteinte après sa part allumée de la boucle (balises clignotantes)
    let duty = clamp(gu.extra.x, 0.01, 1.0);
    if (fract(tt) > duty) { return o; }
    let age = fract(tt) / duty;
    var s = pcg(s0 ^ (cycle * 2246822519u));
    let t = age * life;

    // naissance sur le disque, orbite autour de l'axe vertical, montée qui s'accélère
    let rr = gu.spawn.x * sqrt(rnd(&s));
    let th = rnd(&s) * 6.2831853;
    let orb_r = mix(gu.orbit.x, gu.orbit.y, rnd(&s));
    let orb_w = gu.orbit.z * rnd(&s);
    let ph = rnd(&s) * 6.2831853;
    let v0 = gu.spawn.z * rnd(&s);
    var p = vec3<f32>(cos(th) * rr, gu.spawn.y, sin(th) * rr);
    p += vec3<f32>(cos(ph + orb_w * t), 0.0, sin(ph + orb_w * t)) * orb_r;
    p.y += v0 * t + 0.5 * gu.spawn.w * t * t;
    let q = an.xyz + p * sc;

    let cam = g.cam_pos.xyz;
    let d = length(q - cam);
    let col = curve3(gu.c0, gu.c1, gu.c2, age);
    var a = col.a * smoothstep(0.0, 0.04, age);
    a *= 1.0 - smoothstep(gu.scale.w * 0.85, gu.scale.w, d);
    a *= smoothstep(0.1, 0.4, d);

    let size_r = rnd(&s);
    let sz_k = curve3(vec4<f32>(gu.scale.x), vec4<f32>(gu.scale.y), vec4<f32>(gu.scale.z), age).x;
    let grow = mix(1.0, gu.extra.w, clamp((d - gu.extra.y) / max(gu.extra.z - gu.extra.y, 1e-3), 0.0, 1.0));
    var h = mix(gu.size.x, gu.size.y, size_r) * 0.5 * sz_k * sc * grow;

    let f = (cam - q) / max(d, 1e-3);
    var right = cross(vec3<f32>(0.0, 1.0, 0.0), f);
    if (length(right) < 1e-3) {
        right = vec3<f32>(1.0, 0.0, 0.0);
    }
    right = normalize(right);
    let up = cross(f, right);

    // un point plus petit qu'un pixel scintillerait : on le grossit en baissant son opacité
    // d'autant (même quantité de lumière à l'écran)
    let p0 = g.view_proj * vec4<f32>(q, 1.0);
    if (p0.w <= 0.05) { return o; }
    let p1 = g.view_proj * vec4<f32>(q + right * h, 1.0);
    let px = length((p1.xy / max(p1.w, 1e-3) - p0.xy / p0.w) * gu.size.zw * 0.5);
    if (px < 1.0) {
        let kk = 1.0 / max(px, 1e-3);
        h *= kk;
        a /= kk * kk;
    }
    if (a <= 0.0005) { return o; }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi % 6u];
    let wp = q + right * (c.x * h) + up * (c.y * h);
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.uv = c;
    o.wpos = q;
    o.color = vec4<f32>(col.rgb * gu.orbit.w, min(a, 1.0));
    return o;
}

// Sortie prémultipliée : un disque doux (le carré blanc du jeu, vu de loin, n'est qu'un point).
@fragment
fn fs_glow(i: GOut) -> SceneOut {
    let r2 = dot(i.uv, i.uv);
    let shape = exp(-r2 * 3.0) * (1.0 - smoothstep(0.7, 1.0, r2));
    let a = clamp(shape * i.color.a, 0.0, 1.0);
    let c = apply_fog(i.color.rgb * g.quality.y, i.wpos);
    return scene_out(vec4<f32>(c * a, a));
}
"#;

/// Source des lueurs : les déclarations communes de [`SHADER`], puis [`GLOW_SHADER`].
fn glow_shader_source() -> String {
    let common = SHADER.split("struct ActorU").next().unwrap_or(SHADER);
    format!("{common}\n{GLOW_SHADER}")
}

/// Objets à lueur dessinés au plus par effet (les plus proches de la caméra).
const MAX_GLOW_OBJECTS: usize = 2048;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GlowUniform {
    spawn: [f32; 4],
    life: [f32; 4],
    orbit: [f32; 4],
    size: [f32; 4],
    scale: [f32; 4],
    c0: [f32; 4],
    c1: [f32; 4],
    c2: [f32; 4],
    extra: [f32; 4],
}

/// Un effet de lueur prêt à dessiner : ses paramètres et les objets qui le jouent.
struct GpuGlow {
    uniform: wgpu::Buffer,
    anchors: wgpu::Buffer,
    /// objets que `anchors` peut contenir
    cap: usize,
    bind: wgpu::BindGroup,
}

impl GpuGlow {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, cap: usize) -> Self {
        let cap = cap.max(1);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lueurs"),
            size: std::mem::size_of::<GlowUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let anchors = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lueurs : objets"),
            size: (cap * 16) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lueurs"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: anchors.as_entire_binding() },
            ],
        });
        Self { uniform, anchors, cap, bind }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ParticleUniform {
    half: [f32; 4],
    place: [f32; 4],
    vel: [f32; 4],
    motion: [f32; 4],
    size: [f32; 4],
    color: [f32; 4],
    misc: [f32; 4],
    view: [f32; 4],
}

/// Couche de particules prête à dessiner.
struct GpuParticles {
    layer: crate::particles::Layer,
    buf: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SkyUniform {
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    cloud_w: [f32; 4],
    cloud_color: [f32; 4],
    cloud_tiling: [f32; 4],
    cloud_anim: [f32; 4],
    cloud_light: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct HoloUniform {
    color: [f32; 4],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
}

/// Maillage du ciel prêt à dessiner (voir [`crate::sky::SkyMesh`]).
struct GpuSkyMesh {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    count: u32,
    bind: wgpu::BindGroup,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SatUniform {
    dir: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    roll: [f32; 4],
}

/// Astre prêt à dessiner (voir [`crate::sky::Satellite`]).
struct GpuSatellite {
    sat: crate::sky::Satellite,
    buf: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

struct ScenePipelines {
    mesh: wgpu::RenderPipeline,
    /// décor instancié (`vs_static`)
    decor: wgpu::RenderPipeline,
    /// champs de force (translucides, sans écriture de profondeur) : acteurs et décor
    ff_mesh: wgpu::RenderPipeline,
    ff_decor: wgpu::RenderPipeline,
    /// champs de force du jeu, qui lisent la profondeur : acteurs et décor
    field_mesh: wgpu::RenderPipeline,
    field_decor: wgpu::RenderPipeline,
    field_layout: wgpu::BindGroupLayout,
    /// eau du décor, mélangée au décor qu'elle recouvre (lit la profondeur) : acteurs et décor
    water_mesh: wgpu::RenderPipeline,
    water_decor: wgpu::RenderPipeline,
    swamp: [wgpu::RenderPipeline; 2],
    swamp_depth: [wgpu::RenderPipeline; 2],
    first_depth: [wgpu::RenderPipeline; 4],
    /// surfaces pleines (`fs_solid`) : acteurs, décor
    solid: [wgpu::RenderPipeline; 2],
    line_depth: wgpu::RenderPipeline,
    line_overlay: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
}
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// plafond des cumulus (m, `g_cumulusHeight` par défaut des shaders du jeu), comme dans [`SKY_SHADER`]
const CUMULUS_HEIGHT: f32 = 1000.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    light_dir: [f32; 4],
    cam_pos: [f32; 4],
    flags: [f32; 4],
    env: [f32; 4],
    sh: [[f32; 4]; 9],
    light_vp: [[f32; 4]; 4],
    shadow: [f32; 4],
    ground: [f32; 4],
    sun: [f32; 4],
    quality: [f32; 4],
    fog: [f32; 4],
    fog2: [f32; 4],
    fog_color: [f32; 4],
    char_vp: [[f32; 4]; 4],
    char_shadow: [f32; 4],
    far_vp: [[f32; 4]; 4],
    far_shadow: [f32; 4],
    quality2: [f32; 4],
    vol: [f32; 4],
    skyp: [f32; 4],
    glow: [f32; 4],
    glow_core: [f32; 4],
    wake_n: [f32; 4],
    wake_head: [[f32; 4]; crate::wake::MAX_CHARS],
    wake_range: [[f32; 4]; crate::wake::MAX_CHARS],
    wake_pt: [[f32; 4]; crate::wake::MAX_POINTS],
    light_n: [f32; 4],
    lights: [[f32; 4]; MAX_LIGHTS * 3],
    sway: [f32; 4],
    sway2: [f32; 4],
    screen: [f32; 4],
    cloud_sw: [f32; 4],
    cloud_st: [f32; 4],
    cloud_sa: [f32; 4],
    cloud_so: [f32; 4],
    impact_n: [f32; 4],
    impacts: [[f32; 4]; crate::impacts::MAX_DRAWN * crate::impacts::GPU_VEC4],
}

/// Amplitude du balancement sous un vent de `Strength` 1 (PlanetSideLocal l'a calée sur une vidéo
/// du jeu, à Hossin).
const SWAY_GAIN: f32 = 0.1;

/// Lumières du décor envoyées au shader : les plus proches de la caméra parmi celles qui
/// éclairent quelque chose dans le champ.
pub const MAX_LIGHTS: usize = 128;

/// Les lumières en limite de liste s'éteignent en fondu sur cette distance (m) : sans lui, une
/// lampe qui sortait de la liste quand la caméra avançait s'éteignait d'une image à l'autre (la
/// lumière des arches de la piste clignotait pendant un travelling).
const LIGHT_FADE: f32 = 20.0;

/// Force d'une lueur d'objet (bulbes des marais…) d'intensité 1 et de couleur blanche (le soleil de
/// midi vaut environ 1,1). Les lampes de la carte suivent la loi du jeu, voir [`PLACED_LIGHT`].
const LIGHT_STRENGTH: f32 = 4.0;

/// Lumière placée du décor, dans le repère du studio.
#[derive(Clone, Copy, Debug)]
pub struct DecorLight {
    pub pos: Vec3,
    pub range: f32,
    /// couleur linéaire × intensité
    pub color: Vec3,
    /// projecteur : direction du faisceau et cosinus des demi-angles intérieur et extérieur
    pub spot: Option<(Vec3, f32, f32)>,
    /// lumière aux valeurs du jeu ; contient l'exposant du faisceau d'un projecteur. `None` : lueur
    /// d'objet, à l'échelle du studio ([`LIGHT_STRENGTH`]).
    pub game_law: Option<f32>,
    /// lampe du décor, posée sur la carte ou jouée par un effet : loi du jeu actuel
    /// ([`PLACED_LIGHT`]). Sinon, éclair d'un tir : celle de 2019, avec un rebond la nuit
    pub placed: bool,
}

/// Force des lampes peintes du décor (canal B de `_S`) à l'aube, dans les unités du jeu : calée avec
/// `sky::lamp_gains` sur leurs lampes en gros plan dans une douzaine de captures d'Indar et d'Esamir.
const SCENERY_EMISSIVE: f32 = 26.0;
/// Leur force sans ciel de carte, donc sans heure.
const SCENERY_EMISSIVE_NO_SKY: f32 = 20.0;

/// Force des lampes de la carte à l'aube, dans les unités du jeu ; `sky::lamp_gains` donne celle des
/// autres heures. Leur loi (celle du jeu actuel, qui n'est plus celle de 2019) et leurs valeurs sont
/// celles du jeu ; ce facteur est calé sur deux captures de la salle de réapparition de la porte sud-est d'Indar
/// (2026), avec ses textures : le même y convient aux lampes orange, blanches et bleues.
const PLACED_LIGHT: f32 = 30.0;
/// Avec les textures de 2019, dont les sols sont mats, la même force brûle les salles : part qui
/// rapproche le plus de ces deux captures.
const PLACED_LIGHT_OLD: f32 = 2.0 / 3.0;

/// Part de rebond sans direction des éclairs de tirs, la nuit.
const EFFECT_LIGHT_FILL: f32 = 0.5;

impl DecorLight {
    /// Part de leur force que gardent les lampes du décor selon ses textures ([`PLACED_LIGHT_OLD`]).
    pub fn textures_force(recent: bool) -> f32 {
        if recent { 1.0 } else { PLACED_LIGHT_OLD }
    }

    /// Lumière de la carte ramenée au repère du studio (`origin` : origine du studio dans le jeu).
    /// `recent` : les bâtiments ont les textures du jeu actuel.
    pub fn from_zone(l: &forgelight::zone::Light, origin: Vec3, recent: bool) -> Self {
        // couleur prise telle quelle, sans décodage sRGB, comme celle du soleil : mesuré sur une
        // capture (la lampe « Orange » 255, 210, 149 y donne un sol gris neutre, pas orangé)
        let force = l.inner_range.max(0.0) * Self::textures_force(recent);
        let color = Vec3::from(l.color.map(|c| c as f32 / 255.0)) * force;
        let spot = l.spot.then(|| {
            let inner = (l.cone[0].abs() * 0.5).min(1.55);
            let outer = (l.cone[1].abs() * 0.5).clamp(inner + 0.02, 1.57);
            (l.direction(), inner.cos(), outer.cos())
        });
        Self { pos: l.position - origin, range: l.range.max(0.1), color, spot, game_law: Some(if l.spot { l.cone[2].clamp(0.1, 16.0) } else { 1.0 }), placed: true }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ActorUniform {
    tint: [f32; 4],
    flags: [f32; 4],
    camo: [f32; 4],
    camo_hi: [f32; 4],
    camo_mid: [f32; 4],
    camo_sh: [f32; 4],
    decal: [f32; 4],
    root: [[f32; 4]; 4],
    motion: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

/// Lignes à dessiner pour une image.
#[derive(Default)]
pub struct Lines {
    /// testées en profondeur (grille)
    pub depth: Vec<LineVertex>,
    /// toujours visibles (squelette, gizmos)
    pub overlay: Vec<LineVertex>,
}

impl Lines {
    pub fn line(&mut self, a: Vec3, b: Vec3, color: [f32; 4], overlay: bool) {
        let v = if overlay { &mut self.overlay } else { &mut self.depth };
        v.push(LineVertex { pos: a.to_array(), color });
        v.push(LineVertex { pos: b.to_array(), color });
    }
    pub fn circle(&mut self, center: Vec3, axis: Vec3, radius: f32, color: [f32; 4]) {
        let (u, w) = axis.normalize().any_orthonormal_pair();
        let n = 48;
        for i in 0..n {
            let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
            let p0 = center + (u * a0.cos() + w * a0.sin()) * radius;
            let p1 = center + (u * a1.cos() + w * a1.sin()) * radius;
            self.line(p0, p1, color, true);
        }
    }
}

struct GpuMesh {
    vbuf: wgpu::Buffer,
    /// triangles à l'envers pour l'opaque (voir [`draw_order`])
    ibuf: wgpu::Buffer,
    index_count: u32,
    /// où commencent, dans `ibuf`, ceux que la passe des vitesses dessine
    vel_first: u32,
    /// textures (noms en minuscules) : couleur, relief, spéculaire
    diffuse: Option<String>,
    normal: Option<String>,
    specular: Option<String>,
    /// camouflage par défaut du matériau, et si le matériau en accepte un
    camo_default: Option<String>,
    accepts_camo: bool,
    /// décalcomanie par défaut du matériau (sans `white.dds`), et si le matériau en accepte une
    decal_default: Option<String>,
    accepts_decal: bool,
    /// clé du matériau dans le cache des bind groups (sans le camouflage)
    material: String,
    /// découpé par l'alpha de la couleur (feuillages), jusque dans son ombre
    alpha_test: bool,
    /// tôle ajourée ou marquage (voir `forgelight::Mesh::is_two_sided`)
    two_sided: bool,
    /// shader `Lava` (veines lumineuses des rochers d'Esamir), que le studio ne reproduit pas
    lava: bool,
    /// vrai feuillage (`Foliage…`) : le bleu de son `_S` est sa transparence à la lumière
    leaf: bool,
    /// terrain : relief en repère du monde, sol mat
    terrain: bool,
    /// eau : surface sombre et lisse qui reflète le ciel ; ne projette pas d'ombre
    water: bool,
    /// champ de force (boucliers, portes IFF) : réglages du shader du jeu ; translucide et
    /// lumineux, dessiné après les surfaces opaques, sans ombre portée
    ff: Option<ForceField>,
    /// matériau lumineux (voir [`self_lit_gain`]) : sa couleur s'ajoute, sans éclairage, dans la
    /// passe des champs de force ; 0 pour les autres
    self_lit: f32,
    /// bandes `Glow` (voir [`glow_params`])
    glow_bands: Option<[[f32; 4]; 5]>,
    /// terrain : textures de détail (minuscules) du sol et de la roche, avec le côté d'une
    /// répétition (m)
    detail: Vec<(String, f32)>,
    /// terrain : côtés du quart où le voisin a un autre détail
    detail_edges: u8,
    /// terrain : carte de mélange des écosystèmes, tableaux de leurs détails (couleur, relief)
    /// et écosystèmes des tuiles (couche, côté d'une répétition), voir `forgelight::Mesh`
    blend: Option<String>,
    blend_layers: Option<[String; 2]>,
    blend_ecos: Vec<forgelight::TerrainEco>,
    /// détail répété des matériaux du jeu (minuscules) : choix `_DS`, cubemap de relief, couleur
    /// superposée (voir `forgelight::slot`)
    detail_select: Option<String>,
    detail_cube: Option<String>,
    /// répétitions des motifs du détail sur UV1
    detail_repeat: f32,
    /// dose du relief de détail des salles et du mobilier (`forgelight::Mesh::bump_detail`)
    detail_dose: Option<f32>,
    overlay: Option<String>,
    /// flore du sol : masque de teinte `_TM` (minuscules)
    tint_mask: Option<String>,
    /// eau des marais : rides, tourbillons, relief des bulles, nappe d'algues (minuscules), et
    /// couleur de l'eau (linéaire)
    water_bump1: Option<String>,
    water_bump2: Option<String>,
    water_foam_n: Option<String>,
    water_overlay: Option<String>,
    /// relief des algues (marais)
    water_overlay_n: Option<String>,
    water_tint: [f32; 3],
    /// eau : caustiques et leur relief (minuscules), réglages du jeu (voir `water_params`)
    water_caustics: Option<String>,
    water_caustics_nm: Option<String>,
    water_k: [f32; 12],
    /// eau des marais (`SwampWater`)
    swamp: bool,
    /// eau récente : troisième relief (minuscules) et réglages (voir `recent_water_params`)
    water_bump3: Option<String>,
    recent_water: Option<[f32; 36]>,
    /// armure Auraxium : table de couleur (minuscules) et réglages (voir `aur_params`)
    aur_lookup: Option<String>,
    aur_k: Option<[f32; 20]>,
    /// structures du jeu (`Structure`, `StructureBlend`, `StructureTint`, `StructureSnow`), voir
    /// [`StructureMat`]
    structure: Option<StructureMat>,
    /// flore du sol : réglages de la plante (voir [`flora_params`])
    flora: Option<[f32; 8]>,
    /// feuillage : teinte et règles de ses faces de dos (voir [`foliage_params`])
    foliage: Option<[f32; 8]>,
    /// chenilles : défilement de u par mètre parcouru (`forgelight::Mesh::tread`)
    tread: f32,
}

/// Matériau d'un shader de structure du jeu (`Structure`, `StructureBlend`, `StructureTint`,
/// `StructureSnow`, désassemblés), ou écorce d'arbre (`Trunk`, presque le même shader).
#[derive(Clone, Debug)]
struct StructureMat {
    /// 1 : `Structure`, 2 : `StructureBlend`, 3 : `StructureTint`, 4 : `StructureSnow`, 5 : `Trunk`
    kind: u8,
    /// `DetailFrequency` (20 par défaut dans les shaders du jeu)
    detail_freq: f32,
    /// réglages, rangés dans `mat.eco_size` (les indicateurs « sRGB » sont remplis par
    /// `make_material`, selon les textures chargées) :
    /// 0..4 `DetailBumpiness`, `UseUV1ForOverlayMask`, `UseUV0ForDetailBump`, `DetailMask` en sRGB ;
    /// 4..8 `ShowTilingTint`, `TilingTintScale`, `TilingOverlay` en sRGB, `Overlay2` (ou
    /// `TilingTint`) en sRGB ;
    /// `StructureBlend` : 8..12 `TransitionWidth`, `TransitionOffset`, `TransitionSharpness`,
    /// `TransitionDirection` ; 12..16 `ScaleB`, `DetailFrequencyB`, `DetailBumpinessB`,
    /// `EmissiveIsTransB` ; 16..20 `DetailSelectB` (RGB), `BlendMask` en sRGB ;
    /// `StructureTint` : 8..12 `TilingTintHighlight` (RGB), `TilingTintOpacity` ; 12..15
    /// `TilingTintMidtone` ; 16..19 `TilingTintShadow`
    k: [f32; 20],
    /// textures (minuscules) : `TilingOverlay` (`Overlay` de `Trunk`), `Overlay2` (`Structure`, `StructureSnow`),
    /// `TilingTint` (`StructureTint`) et la couche B de `StructureBlend`
    tiling_overlay: Option<String>,
    overlay2: Option<String>,
    tiling_tint: Option<String>,
    diffuse_b: Option<String>,
    spec_b: Option<String>,
    blend_mask: Option<String>,
}

/// Réglages d'un matériau de structure (valeurs par défaut : celles des shaders du jeu).
fn structure_params(m: &forgelight::Mesh) -> Option<StructureMat> {
    let kind = m.structure_kind();
    if kind == 0 {
        return None;
    }
    let f = |name: &str, default: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(default);
    // booléens et entiers : leurs bits (0 = faux)
    let b = |name: &str| if m.param(name).and_then(|v| v.first()).is_some_and(|x| x.to_bits() != 0) { 1.0 } else { 0.0 };
    let rgb = |name: &str, default: [f32; 3]| m.param(name).filter(|v| v.len() >= 3).map_or(default, |v| [v[0], v[1], v[2]]);
    let mut k = [0.0; 20];
    k[0] = f("DetailBumpiness", 0.0);
    k[1] = b("UseUV1ForOverlayMask");
    k[2] = b("UseUV0ForDetailBump");
    if kind == 3 {
        // vrai par défaut
        k[4] = if m.param("ShowTilingTint").and_then(|v| v.first()).is_some_and(|x| x.to_bits() == 0) { 0.0 } else { 1.0 };
        k[5] = f("TilingTintScale", 1.0);
        k[8..11].copy_from_slice(&rgb("TilingTintHighlight", [1.0; 3]));
        k[11] = f("TilingTintOpacity", 1.0);
        k[12..15].copy_from_slice(&rgb("TilingTintMidtone", [0.5; 3]));
        k[16..19].copy_from_slice(&rgb("TilingTintShadow", [0.0; 3]));
    } else {
        k[8..12].copy_from_slice(&[f("TransitionWidth", 0.5), f("TransitionOffset", 0.0), f("TransitionSharpness", 0.25), f("TransitionDirection", 1.0)]);
        k[12..16].copy_from_slice(&[f("ScaleB", 1.0), f("DetailFrequencyB", 20.0), f("DetailBumpinessB", 0.0), b("EmissiveIsTransB")]);
        k[16..19].copy_from_slice(&rgb("DetailSelectB", [0.5; 3]));
    }
    let tex = |s: u32| m.slot_texture(s).map(|t| t.to_ascii_lowercase());
    Some(StructureMat {
        kind,
        detail_freq: Some(f("DetailFrequency", 20.0)).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(20.0),
        k,
        tiling_overlay: tex(if kind == 5 { slot::WATER_OVERLAY } else { slot::TILING_OVERLAY }),
        overlay2: if matches!(kind, 1 | 4) { tex(slot::OVERLAY) } else { None },
        tiling_tint: if kind == 3 { tex(slot::TILING_TINT) } else { None },
        diffuse_b: if kind == 2 { tex(slot::DIFFUSE_B) } else { None },
        spec_b: if kind == 2 { tex(slot::SPEC_B) } else { None },
        blend_mask: if kind == 2 { tex(slot::BLEND_MASK) } else { None },
    })
}

/// Décor d'une carte : toutes les matrices d'instance dans un seul tampon, dessinées par lots
/// (un lot = un modèle et une plage d'instances).
struct GpuDecor {
    bind: wgpu::BindGroup,
    buf: wgpu::Buffer,
    _uniform: wgpu::Buffer,
    /// les seules instances que la vue courante peut montrer (voir [`Self::cull`])
    seen_bind: wgpu::BindGroup,
    seen_buf: wgpu::Buffer,
    /// boîte de chaque instance, dans l'ordre de `mats`
    boxes: Vec<crate::cull::Bounds>,
    batches: Vec<DecorBatch>,
    /// boîte englobante des instances (monde)
    bounds: (Vec3, Vec3),
    /// matrices telles que chargées (avant décalage en hauteur)
    mats: Vec<[[f32; 4]; 4]>,
    /// décalage en hauteur appliqué aux matrices du tampon
    lift: f32,
}

struct DecorBatch {
    asset: String,
    first: u32,
    count: u32,
    /// la plage projette une ombre
    shadow: bool,
    /// la part visible du lot, dans `GpuDecor::seen_buf` : instances à l'envers, pour l'opaque
    seen: std::ops::Range<u32>,
    /// les mêmes dans leur ordre, pour les surfaces mélangées ; vide si le modèle n'en a pas
    seen_blend: std::ops::Range<u32>,
    /// le modèle a de l'eau, un champ de force ou un matériau lumineux (ou n'est pas encore chargé)
    blend: bool,
}

impl GpuDecor {
    /// Ne garde pour cette vue que les instances qu'elle peut montrer. `wind` : force du vent.
    fn cull(&mut self, queue: &wgpu::Queue, view_proj: &Mat4, eye: Vec3, wind: f32) {
        let keep = crate::cull::View::new(view_proj, eye, wind, self.lift).select(&self.boxes);
        let mut seen: Vec<[[f32; 4]; 4]> = Vec::new();
        for b in &mut self.batches {
            let start = seen.len();
            for k in (b.first as usize..(b.first + b.count) as usize).rev().filter(|&k| keep[k]) {
                let mut m = self.mats[k];
                m[3][1] += self.lift;
                seen.push(m);
            }
            let end = seen.len();
            b.seen = start as u32..end as u32;
            if b.blend {
                seen.extend_from_within(start..end);
                seen[end..].reverse();
            }
            b.seen_blend = end as u32..seen.len() as u32;
        }
        if !seen.is_empty() {
            queue.write_buffer(&self.seen_buf, 0, bytemuck::cast_slice(&seen));
        }
    }
}

/// Une instance du décor à dessiner.
pub struct DecorInstance {
    pub asset: String,
    pub matrix: Mat4,
    pub cast_shadow: bool,
    /// teinte (linéaire) de la flore du sol, multipliée là où le masque `_TM` du matériau est
    /// blanc ; `None` : aucune. Envoyée au GPU dans la ligne w de la matrice (0, 0, 0 pour une
    /// matrice affine), que le vertex shader remet ensuite à (0, 0, 0, 1).
    pub tint: Option<[f32; 3]>,
}

impl GpuMesh {
    /// Toutes les textures (minuscules) que ce maillage lit.
    fn texture_refs(&self) -> impl Iterator<Item = &str> {
        [
            &self.diffuse,
            &self.normal,
            &self.specular,
            &self.camo_default,
            &self.decal_default,
            &self.blend,
            &self.detail_select,
            &self.detail_cube,
            &self.overlay,
            &self.tint_mask,
            &self.water_bump1,
            &self.water_bump2,
            &self.water_foam_n,
            &self.water_overlay,
            &self.water_overlay_n,
            &self.water_caustics,
            &self.water_caustics_nm,
            &self.water_bump3,
            &self.aur_lookup,
        ]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .chain(self.detail.iter().map(|d| d.0.as_str()))
        .chain(self.blend_layers.iter().flatten().map(String::as_str))
        .chain(self.structure.iter().flat_map(|s| [&s.tiling_overlay, &s.overlay2, &s.tiling_tint, &s.diffuse_b, &s.spec_b, &s.blend_mask]).flatten().map(String::as_str))
        .chain((self.ff.as_ref().is_some_and(|f| f.kind.reads_noise()) || self.swamp).then_some(forgelight::FORCEFIELD_DISTORTION_TEXTURE))
    }

    /// Texture de camouflage pour un acteur (minuscules), si ce maillage en reçoit une.
    fn camo_texture(&self, camo: &Camo) -> Option<String> {
        if !self.accepts_camo || !camo.is_active() {
            return None;
        }
        camo.texture_for(self.camo_default.as_deref()).map(|t| t.to_ascii_lowercase())
    }

    /// Texture de décalcomanie pour un acteur (minuscules), si ce maillage en reçoit une.
    fn decal_texture(&self, decal: &Decal) -> Option<String> {
        if !self.accepts_decal || !decal.is_active() {
            return None;
        }
        decal.texture_for(self.decal_default.as_deref()).map(|t| t.to_ascii_lowercase())
    }

    /// Champ de force du jeu, dessiné dans la passe qui lit la profondeur du décor.
    fn field(&self) -> bool {
        self.ff.is_some()
    }

    /// Dessiné après l'opaque, sans écrire la profondeur ni projeter d'ombre : champ de force ou
    /// matériau lumineux.
    fn translucent(&self) -> bool {
        self.ff.is_some() || self.self_lit > 0.0
    }

    /// Découpé par l'alpha de sa couleur (comme `mat.flags.z` du shader).
    fn cut(&self) -> bool {
        self.alpha_test || self.two_sided || self.leaf
    }

    fn material_key(&self, camo: Option<&str>, decal: Option<&str>) -> String {
        format!("{}|{}|{}", self.material, camo.unwrap_or(""), decal.unwrap_or(""))
    }

    /// Clé du matériau et textures de camouflage et de décalcomanie pour un acteur.
    fn resolve(&self, item: &DrawItem) -> (String, Option<String>, Option<String>) {
        let camo = self.camo_texture(&item.camo);
        let decal = self.decal_texture(&item.decal);
        (self.material_key(camo.as_deref(), decal.as_deref()), camo, decal)
    }
}

/// Maillages que le jeu ne dessine jamais : volumes de collision ou d'occlusion laissés dans
/// les modèles du décor (comme les plaques sous les arbres mutants du Biolab), et géométrie
/// d'aide « Designer » (occluders) : sans texture, ou peinte de la couleur de remplissage
/// `medium_slate_blue.dds` comme les `Common_Structures_CourtyardBuilding_A_Occluder*`, qui
/// bouchaient les fenêtres des bâtiments de cour d'un panneau lavande uni.
fn is_hidden(m: &forgelight::Mesh) -> bool {
    matches!(m.material_definition.as_str(), "Invisible" | "OcclusionModel")
        || (m.material_definition == "Designer"
            && (m.diffuse.as_deref().is_none_or(|t| t.to_ascii_lowercase().contains("slate_blue"))
                // (aide restée dans la nappe d'eau géante d'Esamir, avec les textures de l'eau)
                || m.slot_texture(slot::WATER_BUMP3).is_some()))
}

/// Shader du jeu que suit une surface translucide de la passe des champs de force (`mat.extra2.w` dans
/// `forcefield.wgsl` ; 2 est pris par les bandes `Glow`, opaques).
#[derive(Clone, Copy, Debug, PartialEq)]
enum FieldKind {
    /// `ForceFieldColor` et `ForceFieldColor_planar` : boucliers, portes IFF
    Shield = 0,
    /// `AdditiveGlow` : bouclier du stand de tir de la VR, faisceau des antennes d'Esamir
    AdditiveGlow = 1,
    /// `GroundFog` : nappe de brouillard `Common_Props_Vol_Fog`
    GroundFog = 3,
    /// technique `Hologram` de `Character.efb` et `Vehicle.efb` : plaques des armures Hardlight
    Hologram = 4,
}

impl FieldKind {
    /// Lit `noise.dds` (distorsion des boucliers, scintillement des hologrammes).
    fn reads_noise(self) -> bool {
        matches!(self, Self::Shield | Self::Hologram)
    }
}

/// Réglages d'un champ de force, shader `ForceFieldColor` ou `AdditiveGlow` du jeu : ceux du matériau
/// (couleur de faction donnée par la palette de l'acteur), valeurs par défaut du shader sinon.
#[derive(Clone, Debug, PartialEq)]
struct ForceField {
    /// `ShieldColor`, et 1 quand la lumière s'ajoute au décor (`ForceFieldAdditive` : mélange
    /// `BlendMode[…]` = INVSRCALPHA pour 0, ONE pour 1)
    color: [f32; 4],
    /// `NoiseSpeed`, `NoiseThickness`, `NoiseTiling`, `NoiseAlpha` ; `Hottness`, `BackFaceFadeDis`,
    /// `ForceFieldOpacity`, `ReduceBloom` ; `FadeModelMaterial`, `ColorMapTiling`, `AutoTileFreq`,
    /// libre ; `ColorMapScrollX`, `ColorMapScrollY`, variante `_planar` (portes), texture de
    /// distorsion présente (remplie à la liaison) ; `DistortionSpeedU`, `DistortionSpeedV`,
    /// `DistortionScaleU`, `DistortionScaleV`.
    /// `AdditiveGlow` : `Tint`n et `Boost`n des trois textures, leurs défilements `Scroll`n, ceux de
    /// leur alpha `AScroll`n, `Background` et `BackgroundBoost`, `BackgroundAlpha`.
    /// `GroundFog` : `k[0]` = `DepthImpact`, `ScrollU`, `ScrollV`, `Scale` ; `k[1]` = `DetailScale`,
    /// `PeakAlphaFromTexture`, `AlphaContrast`.
    /// `Hologram` : `HoloColor`, `HoloContrast` ; `HoloHottness` / `ReduceBloom`, `HoloOpacity`,
    /// `HoloTilingRateU`, `V` ; `HoloNoise`, `HoloNoiseTiling`, `HoloNoiseSpeed`, `HoloEdge` ;
    /// `HoloScanIntensity`, `HoloScanSpacing`, `HoloScanSpeed`, `FadeModelMaterial` ;
    /// `HologramUVSet`, `DetailBumpiness`, relief présent, motif en sRGB (remplis à la liaison)
    k: [[f32; 4]; 10],
    kind: FieldKind,
}

impl ForceField {
    fn of(m: &forgelight::Mesh) -> Option<Self> {
        let def = m.material_definition.to_ascii_lowercase();
        let one = |name: &str, d: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(d);
        if def == "groundfog" {
            // (défauts du shader du jeu ; la nappe du jeu n'a pas `DepthImpact`)
            let mut k = [[0.0; 4]; 10];
            k[0] = [one("DepthImpact", 0.2), one("ScrollU", 0.025), one("ScrollV", 0.025), one("Scale", 2.0)];
            k[1] = [one("DetailScale", 4.0), one("PeakAlphaFromTexture", 0.65).max(1e-3), one("AlphaContrast", 1.0), 0.0];
            return Some(Self { color: [1.0, 1.0, 1.0, 0.0], k, kind: FieldKind::GroundFog });
        }
        if m.is_hologram() {
            // (défauts du bloc `hologram_fxh` du shader ; les entiers gardent leurs bits)
            let c = m.param("HoloColor").filter(|v| v.len() >= 3).map_or([0.0; 3], |v| [v[0], v[1], v[2]]);
            // le shader des véhicules n'a que UV0
            let uv_set = if def == "vehiclehologram" { 1 } else { m.param("HologramUVSet").and_then(|v| v.first()).map_or(1, |v| v.to_bits()) };
            let mut k = [[0.0; 4]; 10];
            k[..5].copy_from_slice(&[
                [c[0], c[1], c[2], one("HoloContrast", 4.0)],
                [one("HoloHottness", 12.5) / one("ReduceBloom", 0.1).max(1e-3), one("HoloOpacity", 0.5), one("HoloTilingRateU", 1.0), one("HoloTilingRateV", 1.0)],
                [one("HoloNoise", 0.3), one("HoloNoiseTiling", 68.0), one("HoloNoiseSpeed", 1.5), one("HoloEdge", 10.0)],
                [one("HoloScanIntensity", 0.25), one("HoloScanSpacing", 40.0), one("HoloScanSpeed", 1.5), one("FadeModelMaterial", 1.0)],
                [uv_set as f32, one("DetailBumpiness", 0.0), 0.0, 0.0],
            ]);
            return Some(Self { color: [1.0; 4], k, kind: FieldKind::Hologram });
        }
        if !m.is_forcefield() {
            return None;
        }
        if def == "additiveglow" {
            let rgb = |name: &str| std::array::from_fn::<f32, 3, _>(|i| m.param(name).and_then(|v| v.get(i).copied()).unwrap_or(1.0));
            let mut k = [[0.0; 4]; 10];
            for i in 0..3 {
                let [r, g, b] = rgb(&format!("Tint{}", i + 1));
                k[i] = [r, g, b, one(&format!("Boost{}", i + 1), 1.0)];
            }
            k[3] = ["Scroll1_U", "Scroll1_V", "Scroll2_U", "Scroll2_V"].map(|n| one(n, 0.0));
            k[4] = ["Scroll3_U", "Scroll3_V", "AScroll1_U", "AScroll1_V"].map(|n| one(n, 0.0));
            k[5] = ["AScroll2_U", "AScroll2_V", "AScroll3_U", "AScroll3_V"].map(|n| one(n, 0.0));
            let [r, g, b] = rgb("Background");
            k[6] = [r, g, b, one("BackgroundBoost", 1.0)];
            k[7][0] = one("BackgroundAlpha", 0.0);
            return Some(Self { color: [1.0; 4], k, kind: FieldKind::AdditiveGlow });
        }
        // (entier : seuls ses bits comptent)
        let additive = m.param("ForceFieldAdditive").and_then(|v| v.first()).is_none_or(|v| v.to_bits() != 0);
        let c = m.param("ShieldColor").filter(|v| v.len() >= 3).map_or([1.0; 3], |v| [v[0], v[1], v[2]]);
        let mut k = [[0.0; 4]; 10];
        k[..4].copy_from_slice(&[
            [one("NoiseSpeed", 1.3), one("NoiseThickness", 0.5), one("NoiseTiling", 0.5), one("NoiseAlpha", 1.0)],
            [one("Hottness", 3.0), one("BackFaceFadeDis", 100.0), one("ForceFieldOpacity", 0.0), one("ReduceBloom", 0.99)],
            [one("FadeModelMaterial", 1.0), one("ColorMapTiling", 1.0), one("AutoTileFreq", 1.0), 0.0],
            [one("ColorMapScrollX", 0.0), one("ColorMapScrollY", 0.0), def.ends_with("_planar") as u8 as f32, 0.0],
        ]);
        k[4] = [one("DistortionSpeedU", -0.075), one("DistortionSpeedV", 0.3), one("DistortionScaleU", 0.04), one("DistortionScaleV", 0.04)];
        Some(Self { color: [c[0], c[1], c[2], additive as u8 as f32], k, kind: FieldKind::Shield })
    }
}

/// Réglages des bandes `Glow` pour `glow_bands` : `Scale`n, `Scroll`n et `AScroll`n des trois
/// textures (U, V), puis la présence des deux dernières.
fn glow_params(m: &forgelight::Mesh) -> Option<[[f32; 4]; 5]> {
    if !m.is_glow() {
        return None;
    }
    let uv = |name: &str, k: u32, d: f32| ["U", "V"].map(|a| m.param(&format!("{name}{k}_{a}")).and_then(|v| v.first().copied()).unwrap_or(d));
    let pair = |a: [f32; 2], b: [f32; 2]| [a[0], a[1], b[0], b[1]];
    let has = m.glow_textures().map(|t| t.is_some() as u8 as f32);
    Some([
        pair(uv("Scale", 1, 1.0), uv("Scale", 2, 1.0)),
        pair(uv("Scale", 3, 1.0), uv("Scroll", 1, 0.0)),
        pair(uv("Scroll", 2, 0.0), uv("Scroll", 3, 0.0)),
        pair(uv("AScroll", 1, 0.0), uv("AScroll", 2, 0.0)),
        pair(uv("AScroll", 3, 0.0), [has[1], has[2]]),
    ])
}

/// Matériaux lumineux du jeu, dessinés en lumière ajoutée (sans éclairage) : leur couleur est
/// celle de la lumière, le noir est transparent. Ils n'ont pas de `_S` (dont le canal B porte les
/// lumières des autres matériaux) : rendus comme une surface ordinaire, ils restaient mats, même
/// de nuit. Renvoie le gain de leur couleur (linéaire), 0 pour les autres matériaux.
/// - `GlowBlend*` : grille des bacs du Biolab (les bandes `Glow` des portails sont opaques, voir
///   [`glow_params`]) ;
/// - `SimpleEmissive` : ampoules unies (`yellow.dds` des mâts d'éclairage) ;
/// - `BumpRigidHologram*` : écrans des consoles et des murs de moniteurs
///   (`Common_Props_MonitorScreenAtlas_01.dds`), plus doux.
fn self_lit_gain(material_definition: &str) -> f32 {
    let m = material_definition.to_ascii_lowercase();
    if m.starts_with("bumprigidhologram") {
        1.2
    } else if m == "simpleemissive" {
        3.0
    } else if m.starts_with("glowblend") {
        2.5
    } else {
        0.0
    }
}

/// Matériaux d'eau (ruisseaux, bassins) : leur couleur est un simple `grey.dds`.
fn is_water(material_definition: &str) -> bool {
    material_definition.to_ascii_lowercase().contains("water")
}

/// Texture d'un emplacement de l'eau (minuscules), sans les remplissages.
fn water_slot(m: &forgelight::Mesh, slot: u32) -> Option<String> {
    if !is_water(&m.material_definition) {
        return None;
    }
    m.water_slot(slot).map(|t| t.to_ascii_lowercase())
}

/// Réglages des matériaux Auraxium (technique `AuraxiumOpaque` de `Character.efb`), aux défauts de
/// l'effet quand le matériau ne les donne pas (aucune armure n'en donne, les armes si) : direction avant
/// du modèle (`Forward`, codée en couleur : (0,5 ; 0,5 ; 1) = +Z), `auNoiseDriftSpeed` ;
/// `auNoiseBoilSpeed`, `auColorShiftStrength`, `auBlackShiftStrength`, `auBumpClean` ;
/// `auMetallicMin`, `auMetallicMax`, `auSmoothnessMin`, `auSmoothnessMax` ; `auDielectricMin`,
/// `auDielectricMax`, `auEmissiveScale`, `auEmissiveSlope` ; 1, `auNoiseScale`,
/// `auBumpStrength`, masque. Les trois effets du jeu (`Character.efb`, `Auraxium.efb`,
/// `Vehicle.efb`) ont les mêmes réglages et les mêmes défauts ; ils ne diffèrent que par la part
/// de la surface couverte (le masque) : 0 armures et armes (canal B du relief), 1 toute la pièce
/// (`AuraxiumRigid`, `AuraxiumSkinned`), 2 véhicules (B du relief ramené de 0,5..1 à 0..1, sans
/// ses 10 % les plus bas).
fn aur_params(m: &forgelight::Mesh) -> Option<[f32; 20]> {
    if !m.is_auraxium() {
        return None;
    }
    let p = |name: &str, def: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(def);
    let f = m.param("Forward").filter(|v| v.len() >= 3).map_or(glam::Vec3::new(0.5, 0.5, 1.0), |v| glam::Vec3::new(v[0], v[1], v[2]));
    let f = (f * 2.0 - 1.0).try_normalize().unwrap_or(glam::Vec3::Z);
    Some([
        f.x,
        f.y,
        f.z,
        p("auNoiseDriftSpeed", 0.1),
        p("auNoiseBoilSpeed", 0.25),
        p("auColorShiftStrength", 0.1),
        p("auBlackShiftStrength", 0.25),
        p("auBumpClean", 0.1),
        p("auMetallicMin", 0.0),
        p("auMetallicMax", 1.0),
        p("auSmoothnessMin", 1.0),
        p("auSmoothnessMax", 0.6),
        p("auDielectricMin", 1.0),
        p("auDielectricMax", 0.0),
        p("auEmissiveScale", 1.0),
        p("auEmissiveSlope", -7.0),
        // (présence)
        1.0,
        p("auNoiseScale", 2.0),
        p("auBumpStrength", 1.0),
        aur_mask_mode(&m.material_definition),
    ])
}

/// Masque Auraxium d'un matériau (voir [`aur_params`]).
fn aur_mask_mode(material_definition: &str) -> f32 {
    let d = material_definition.to_ascii_lowercase();
    if d.starts_with("auraxiumcharacter") {
        0.0
    } else if d.starts_with("auraxiumvehicle") {
        2.0
    } else {
        1.0
    }
}

/// Réglages de l'eau du jeu (`Water2013`), aux défauts de l'effet quand le matériau ne les donne
/// pas : `WaterTiling`, `TexScrollU1`, `TexScrollV1`, (caustiques présentes), `FoamDepthBias`,
/// `FoamFallOff`, `FoamUVScale`, (écume présente), `Ambience`, `LightScattering`, technique
/// (1 océan, 2 ruisseau ou rivière, 3 marais), 0. Les présences sont remplies à la liaison.
fn water_params(m: &forgelight::Mesh) -> [f32; 12] {
    let p = |name: &str, def: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(def);
    let def = m.material_definition.to_ascii_lowercase();
    let kind = if def.contains("swamp") {
        3.0
    } else if def.contains("stream") || def.contains("river") {
        2.0
    } else {
        1.0
    };
    [
        p("WaterTiling", 1.0),
        p("TexScrollU1", 0.0),
        p("TexScrollV1", 0.0),
        0.0,
        p("FoamDepthBias", 0.05).max(1e-3),
        p("FoamFallOff", 60.0),
        p("FoamUVScale", 30.0),
        0.0,
        p("Ambience", 0.25),
        p("LightScattering", 2.0).max(1e-3),
        kind,
        0.0,
    ]
}

/// Eau récente du jeu : matériaux `Water2019` (`water.efb`) et `Water2022` (`Water2022.efb`), qui ont
/// remplacé `Water2013` sur les cartes d'aujourd'hui. Les rivières (`StreamWater2019`) ont un autre
/// shader.
fn is_recent_water(material_definition: &str) -> bool {
    matches!(material_definition.to_ascii_lowercase().as_str(), "water2019" | "water2022")
}

/// Couleur de l'eau récente (`TintSemantic`, donnée en sRGB), en linéaire comme la lit son shader.
fn recent_water_tint(m: &forgelight::Mesh) -> Option<[f32; 3]> {
    if !is_recent_water(&m.material_definition) {
        return None;
    }
    let t = m.param("TintSemantic").filter(|v| v.len() >= 3).map_or([0.35, 0.3, 0.1], |v| [v[0], v[1], v[2]]);
    Some(t.map(|c| {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }))
}

/// Réglages de l'eau récente, aux défauts de l'effet quand le matériau ne les donne pas : pour chacun
/// des trois reliefs, `TexScale`, `TexScrollX`, `TexScrollZ`, `Bumpiness` ; `Density`, `Reflection`,
/// `Refraction`, biais d'opacité ; `ScatterLight`, `ScatterWashBias`, `FoamEnabled`, (reliefs chargés
/// en sRGB) ; part de la couleur gardée (jour fort, jour faible, nuit claire, nuit noire) ; la même
/// pour l'écume ; `FoamUVScale`, `FoamFallOff`, `FoamDepthBias`, `FoamWaterTiling` ; défilement de
/// l'écume, 0, 0.
fn recent_water_params(m: &forgelight::Mesh) -> Option<[f32; 36]> {
    if !is_recent_water(&m.material_definition) {
        return None;
    }
    let p = |name: &str, def: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(def);
    // booléens : l'entier 1, relu ici comme un nombre à virgule minuscule
    let b = |name: &str, def: bool| m.param(name).and_then(|v| v.first().copied()).map_or(def, |v| v.to_bits() != 0) as u8 as f32;
    let mut k = [0.0; 36];
    for (i, k) in k.chunks_exact_mut(4).take(3).enumerate() {
        let n = i + 1;
        k[0] = p(&format!("TexScale{n}"), 0.05);
        k[1] = p(&format!("TexScrollX{n}"), 0.0);
        k[2] = p(&format!("TexScrollZ{n}"), 0.0);
        k[3] = p(&format!("Bumpiness{n}"), 1.0);
    }
    k[12..16].copy_from_slice(&[p("Density", 0.125), p("Reflection", 0.75), p("Refraction", 3.0), p("DepthOpacityBias", 0.0)]);
    k[16..19].copy_from_slice(&[b("ScatterLight", true), p("ScatterWashBias", 0.0), b("FoamEnabled", false)]);
    for (i, (n, def)) in [("MaxDay", 1.0), ("MinDay", 0.45), ("MaxNight", 0.1), ("MinNight", 0.08)].into_iter().enumerate() {
        k[20 + i] = p(&format!("{n}Color"), def);
        k[24 + i] = p(&format!("{n}FoamC"), def);
    }
    k[28..32].copy_from_slice(&[p("FoamUVScale", 30.0), p("FoamFallOff", 60.0), p("FoamDepthBias", 0.05), p("FoamWaterTiling", 1.0)]);
    k[32..34].copy_from_slice(&[p("FoamScrollU1", 0.1), p("FoamScrollV1", 0.1)]);
    Some(k)
}

/// Couleur de l'eau (linéaire) d'après le paramètre `Tint` du matériau : olive sombre sur les
/// marais d'Hossin et d'Amerish (0,18 / 0,18 / 0). Sans lui, le vert-bleu sombre d'origine.
fn water_color(tint: Option<[f32; 4]>) -> [f32; 3] {
    match tint {
        Some([r, g, b, _]) if r + g + b > 1e-3 => [r, g, b],
        _ => [0.15, 0.3, 0.3],
    }
}

/// Matériaux découpés par l'alpha de la couleur (feuillages, herbes, tôles ajourées).
fn is_alpha_tested(material_definition: &str) -> bool {
    let m = material_definition.to_ascii_lowercase();
    // (`FloraModel` : herbes et plantes de la flore du sol)
    // (`TwoSided` : caillebotis et marquages des bases)
    ["foliage", "grass", "leaves", "leaf", "alphatest", "cutout", "flora", "twosided"].iter().any(|k| m.contains(k))
}

/// Feuilles des arbres et des buissons (effets `Foliage` et `FoliageInstanced` du jeu). L'herbe
/// (`FloraModel`) a ses propres réglages, voir [`flora_params`].
fn is_leaf(material_definition: &str) -> bool {
    material_definition.to_ascii_lowercase().starts_with("foliage")
}

/// Exposant appliqué à la texture du disque du soleil et de la lune, sur les cartes à l'exposition du
/// studio (voir `fs_sat` ; ailleurs, `star_or_planet` suit la loi du jeu) : les taches
/// de `esamir_planets.dds` (0,65 à 0,80 en linéaire) passent de ×1,23 à ×3,5 environ : après
/// l'étalonnage de nuit, l'écart entre taches et fond rejoint celui des captures du jeu.
const MOON_CONTRAST: f32 = 6.0;

/// Sommets d'un maillage, poids du vent compris (`Vertex::color`). Les herbes de la flore du sol
/// (`floraModelInstanced`) se balancent selon leur hauteur : poids −1, voir `sway_offset`. Celles
/// que leur matériau en dispense (`EnableSway` à 0 : cailloux, blocs de neige) ne bougent pas.
fn wind_vertices(m: &forgelight::Mesh) -> std::borrow::Cow<'_, [forgelight::Vertex]> {
    if !is_flora_model(m) {
        return std::borrow::Cow::Borrowed(&m.vertices);
    }
    let sway = m.param("EnableSway").and_then(|v| v.first()).is_none_or(|x| x.to_bits() != 0);
    let mut v = m.vertices.clone();
    v.iter_mut().for_each(|v| v.color = [if sway { -1.0 } else { 0.0 }; 4]);
    std::borrow::Cow::Owned(v)
}

/// Triangles d'un maillage dans l'ordre où la carte graphique les reçoit : à l'envers pour l'opaque. La scène
/// passe sur une profondeur déjà écrite, où la dernière surface dessinée l'emporte à égalité ; tout
/// dessiner à l'envers (voir [`Renderer::render`]) laisse gagner la première, celle du dessus dans les
/// fichiers du jeu. Les surfaces mélangées à ce qu'elles couvrent gardent leur ordre.
///
/// `twice` : puis les mêmes dans l'ordre du fichier, pour la passe des vitesses d'un modèle à squelette,
/// qui n'écrit pas la profondeur et garde la dernière surface à la profondeur de la scène.
fn draw_order(m: &forgelight::Mesh, twice: bool) -> std::borrow::Cow<'_, [u32]> {
    if is_water(&m.material_definition) || ForceField::of(m).is_some() || self_lit_gain(&m.material_definition) > 0.0 {
        return std::borrow::Cow::Borrowed(&m.indices);
    }
    let file = if twice { &m.indices[..] } else { &[] };
    m.indices.chunks_exact(3).rev().flatten().chain(file).copied().collect()
}

fn is_flora_model(m: &forgelight::Mesh) -> bool {
    m.material_definition.to_ascii_lowercase().starts_with("floramodel")
}

/// Réglages d'une plante de la flore du sol, écrits dans son matériau et propres à chacune : part
/// de lumière qui traverse (`Transmittance` : 0,7 à 0,85 pour l'herbe, 0,3 pour un caillou
/// d'Esamir), part de la verticale dans la normale (`BiasNormals`, à laquelle le shader ajoute la
/// transmission), deux faces, carte spéculaire présente ; puis bornes du reflet et du lissé.
fn flora_params(m: &forgelight::Mesh) -> Option<[f32; 8]> {
    if !is_flora_model(m) {
        return None;
    }
    let f = |name: &str, default: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(default);
    let through = f("Transmittance", 0.0).clamp(0.0, 1.0);
    let bias = f("BiasNormals", 0.0).clamp(0.0, 1.0);
    let two_sided = m.param("DoubleSided").and_then(|v| v.first()).is_some_and(|x| x.to_bits() != 0);
    Some([
        through,
        bias + through * (1.0 - bias),
        if two_sided { 1.0 } else { 0.0 },
        if m.specular.is_some() { 1.0 } else { 0.0 },
        f("SpecMin", 0.0),
        f("SpecMax", 0.0),
        f("SpecSmoothnessMin", 0.0),
        f("SpecSmoothnessMax", 0.0),
    ])
}

/// Réglages d'un feuillage (`Foliage`), écrits dans son matériau : teinte `OverlayB` (0,5 = neutre),
/// puis, pour les faces vues de dos, `BacksideDesat` (vers le blanc), `BacksideSpec` (part du reflet
/// gardée) et `BacksideBlur` (niveaux de mip en plus), dosés par la transparence de la feuille.
///
/// Le jeu dessine les objets d'une carte avec `FoliageInstanced`, qui prend `OverlayB` seule ; l'autre
/// variante la mêle à `OverlayA` par un bruit (sur les captures, les arbres du Biolab, les parapluies
/// d'Amerish à l'aube, les roseaux et les fougères d'Hossin ont la teinte d'`OverlayB`, pas du mélange).
fn foliage_params(m: &forgelight::Mesh) -> Option<[f32; 8]> {
    if !is_leaf(&m.material_definition) {
        return None;
    }
    let f = |name: &str, default: f32| m.param(name).and_then(|v| v.first().copied()).unwrap_or(default);
    let t = m.param("OverlayB").filter(|v| v.len() >= 3).map_or([0.5; 3], |v| [v[0], v[1], v[2]]);
    Some([t[0], t[1], t[2], f("BacksideDesat", 0.0), f("BacksideSpec", 1.0), f("BacksideBlur", 0.0), 0.0, 0.0])
}

/// Les cartes de données (relief, spéculaire) ne sont pas en sRGB.
fn is_linear_texture(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    // (relief, spéculaire, choix et relief du détail : des données, pas des couleurs)
    // (les reliefs de l'eau, `water_ripple.dds` et `water_twirl90.dds`, n'ont pas le suffixe)
    n.ends_with("_n.dds")
        || n.ends_with("_s.dds")
        || n.ends_with("_ds.dds")
        || n.ends_with("_dn.dds")
        || n.starts_with("detail_cube")
        // (terrain : cartes de mélange et détails des écosystèmes, voir `decor::quad_blend`)
        || n.ends_with("_mel.dds")
        || n.starts_with("water_ripple")
        // (caustiques de l'eau : le jeu s'en sert comme de nombres)
        || n.contains("caustic")
        // (bruit de la distorsion des champs de force)
        || n == forgelight::FORCEFIELD_DISTORTION_TEXTURE
        || n.starts_with("water_twirl")
}

pub struct GpuModel {
    meshes: Vec<GpuMesh>,
    /// lueur jouée par l'objet (indice dans [`crate::particles::GLOWS`])
    glow: Option<usize>,
    /// positions de repos des os (pour cadrer l'ombre : os courant = skin × repos)
    bind_bones: Vec<Vec3>,
    bounds: (Vec3, Vec3),
    /// place réelle des sommets dessinés, pour le tri du décor
    reach: crate::cull::Reach,
}

struct GpuActor {
    bone_buf: wgpu::Buffer,
    bone_cap: usize,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// Un acteur à dessiner.
#[derive(Clone)]
pub struct DrawItem {
    pub id: u64,
    pub asset: String,
    pub skin: Vec<Mat4>,
    /// place de l'acteur dans le monde (sa racine), pour les shaders qui suivent son orientation
    pub root: Mat4,
    pub highlight: bool,
    pub camo: Camo,
    pub decal: Decal,
    /// distance parcourue le long de son axe +z (m), pour le défilement des chenilles (voir
    /// `Actor::tread_distance`)
    pub tread: f32,
    /// os au début de la pose du flou de mouvement (vide : immobile, ceux de `skin`)
    pub prev_skin: Vec<Mat4>,
}

pub struct Target {
    pub width: u32,
    pub height: u32,
    samples: u32,
    /// scène HDR multiéchantillonnée (absente sans anticrénelage : on dessine dans `post.hdr_view`)
    msaa: Option<wgpu::TextureView>,
    /// lumière d'ambiance de la scène, multiéchantillonnée (sinon `post.amb_view`)
    msaa_amb: Option<wgpu::TextureView>,
    /// normales du décor, multiéchantillonnées (sinon `post.normal_view`)
    msaa_normal: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    /// images intermédiaires du post-traitement (HDR résolue, occlusion, bloom)
    post: PostTargets,
    /// image finale sRGB (affichée par egui, relue pour les exports)
    pub resolve: wgpu::Texture,
    pub resolve_view: wgpu::TextureView,
    /// scène copiée sans anticrénelage, pour les effets qui déforment ce qu'ils recouvrent (créée au
    /// besoin)
    scene_copy: std::sync::OnceLock<(wgpu::Texture, wgpu::TextureView)>,
    /// normales et doses de reflet copiées de même, pour l'eau des marais (créée au besoin)
    normal_copy: std::sync::OnceLock<(wgpu::Texture, wgpu::TextureView)>,
    /// de même, la lumière d'ambiance
    amb_copy: std::sync::OnceLock<(wgpu::Texture, wgpu::TextureView)>,
}

impl Target {
    fn scene_copy(&self, device: &wgpu::Device) -> &wgpu::TextureView {
        self.copy_target(device, &self.scene_copy, HDR_FORMAT, "copie de la scène")
    }

    /// Normales et lumière d'ambiance du fond, copiées pour l'eau des marais.
    fn bed_copies(&self, device: &wgpu::Device) -> [&wgpu::TextureView; 2] {
        [
            self.copy_target(device, &self.normal_copy, NORMAL_FORMAT, "copie des normales"),
            self.copy_target(device, &self.amb_copy, HDR_FORMAT, "copie de l'ambiance"),
        ]
    }

    fn copy_target<'a>(&self, device: &wgpu::Device, slot: &'a std::sync::OnceLock<(wgpu::Texture, wgpu::TextureView)>, format: wgpu::TextureFormat, label: &str) -> &'a wgpu::TextureView {
        let c = slot.get_or_init(|| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let v = t.create_view(&Default::default());
            (t, v)
        });
        &c.1
    }

    /// Copie la scène dessinée jusqu'ici dans `to` (voir [`Self::scene_copy`]).
    fn copy_scene(&self, enc: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        Self::copy_image(enc, self.msaa.as_ref(), &self.post.hdr, to, &self.scene_copy);
    }

    /// Copie le fond dessiné jusqu'ici (voir [`Self::bed_copies`]).
    fn copy_bed(&self, enc: &mut wgpu::CommandEncoder, [normal, amb]: [&wgpu::TextureView; 2]) {
        Self::copy_image(enc, self.msaa_normal.as_ref(), &self.post.normal, normal, &self.normal_copy);
        Self::copy_image(enc, self.msaa_amb.as_ref(), &self.post.amb, amb, &self.amb_copy);
    }

    fn copy_image(enc: &mut wgpu::CommandEncoder, msaa: Option<&wgpu::TextureView>, from: &wgpu::Texture, to: &wgpu::TextureView, slot: &std::sync::OnceLock<(wgpu::Texture, wgpu::TextureView)>) {
        match msaa {
            Some(ms) => {
                enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("copie d'une image de la scène"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: ms,
                        resolve_target: Some(to),
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
            }
            None => {
                if let Some((t, _)) = slot.get() {
                    enc.copy_texture_to_texture(from.as_image_copy(), t.as_image_copy(), t.size());
                }
            }
        }
    }

    fn new(device: &wgpu::Device, width: u32, height: u32, samples: u32, post: &Post) -> Self {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let mk = |format, samples, usage, label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        // relue par la résolution du post-traitement (moyenne pondérée des échantillons)
        let msaa = (samples > 1).then(|| {
            mk(HDR_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, "msaa")
                .create_view(&Default::default())
        });
        let msaa_amb = (samples > 1).then(|| {
            mk(HDR_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, "msaa_ambiance")
                .create_view(&Default::default())
        });
        let msaa_normal = (samples > 1).then(|| {
            mk(NORMAL_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, "msaa_normales")
                .create_view(&Default::default())
        });
        // la profondeur est relue par l'occlusion ambiante
        let depth = mk(
            DEPTH_FORMAT,
            samples,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            "depth",
        );
        let depth_view = depth.create_view(&Default::default());
        let ms = msaa.as_ref().zip(msaa_amb.as_ref()).zip(msaa_normal.as_ref()).map(|((c, a), n)| [c, a, n]);
        let post = PostTargets::new(device, post, width, height, &depth_view, ms);
        let resolve = mk(
            COLOR_FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            "resolve",
        );
        Self {
            width,
            height,
            samples,
            msaa,
            msaa_amb,
            msaa_normal,
            depth: depth_view,
            post,
            resolve_view: resolve.create_view(&Default::default()),
            resolve,
            scene_copy: Default::default(),
            normal_copy: Default::default(),
            amb_copy: Default::default(),
        }
    }
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    mesh_pipeline: wgpu::RenderPipeline,
    line_depth_pipeline: wgpu::RenderPipeline,
    line_overlay_pipeline: wgpu::RenderPipeline,
    globals_buf: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    actor_layout: wgpu::BindGroupLayout,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// même réglage, sans boucler : couleur et relief des quarts de terrain
    clamp_sampler: wgpu::Sampler,
    /// textures par défaut : couleur grise, relief plat, spéculaire neutre
    default_diffuse: wgpu::TextureView,
    default_normal: wgpu::TextureView,
    default_spec: wgpu::TextureView,
    default_camo: wgpu::TextureView,
    default_decal: wgpu::TextureView,
    /// choix du détail par défaut (sans effet : A = 0) et cubemap de détail par défaut (une
    /// couche plate)
    default_detail_select: wgpu::TextureView,
    default_detail_cube: wgpu::TextureView,
    /// couleur superposée sans effet (gris 0,5 partout, alpha compris), en valeurs brutes
    default_neutral: wgpu::TextureView,
    textures: HashMap<String, wgpu::TextureView>,
    /// textures à plusieurs couches (cubemaps de détail), vues comme tableaux de textures
    layered: std::collections::HashSet<String>,
    /// textures en niveaux de gris (motifs de camouflage que le serveur du jeu colore)
    grey: std::collections::HashSet<String>,
    /// bind groups des matériaux (couleur + relief + spéculaire), vidé à chaque nouvelle texture
    materials: HashMap<String, wgpu::BindGroup>,
    models: HashMap<String, GpuModel>,
    actors: HashMap<u64, GpuActor>,
    line_buf: wgpu::Buffer,
    line_cap: usize,
    pub viewport: Option<Target>,
    pub egui_tex: Option<eframe::egui::TextureId>,
    /// moniteur de la caméra de prise (incrusté dans la vue de travail)
    pub monitor: Option<Target>,
    pub monitor_tex: Option<eframe::egui::TextureId>,
    /// aperçu d'un asset survolé dans la liste (bulle au curseur)
    preview: Option<Target>,
    pub preview_tex: Option<eframe::egui::TextureId>,
    pub clear_color: [f64; 3],
    /// applique les cartes de relief (_N)
    pub normal_maps: bool,
    /// intensité des zones émissives (canal B de _S) ; 0 = éteintes
    pub emissive: f32,
    /// direction de la lumière principale (vers laquelle elle éclaire)
    pub light_dir: Vec3,
    /// couleur × intensité du soleil (linéaire)
    pub sun_color: Vec3,
    globals_layout: wgpu::BindGroupLayout,
    env_sampler: wgpu::Sampler,
    /// ambiance active : éclairement SH, facteur de niveau, nombre de mips
    env: Option<GpuEnv>,
    /// rotation du panorama d'ambiance (degrés)
    pub env_rotation_deg: f32,
    /// multiplicateur de l'ambiance
    pub env_intensity: f32,
    /// ombres portées du soleil
    pub shadows: bool,
    /// opacité de l'ombre sur le sol (0 = pas d'ombre au sol)
    pub ground_shadow: f32,
    /// le décor fait de l'ombre aux personnages (sinon, ils gardent le soleil sous les arbres)
    pub decor_shades_actors: bool,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_static_pipeline: wgpu::RenderPipeline,
    /// ombre des feuillages, découpée par l'alpha de leur couleur
    shadow_leaf_pipeline: wgpu::RenderPipeline,
    leaf_layout: wgpu::BindGroupLayout,
    /// texture de chaque feuillage pour cette passe ; vidé avec `materials`
    leaf_binds: HashMap<String, wgpu::BindGroup>,
    decor_pipeline: wgpu::RenderPipeline,
    /// champs de force translucides (acteurs, décor)
    ff_mesh_pipeline: wgpu::RenderPipeline,
    ff_decor_pipeline: wgpu::RenderPipeline,
    field_mesh_pipeline: wgpu::RenderPipeline,
    field_decor_pipeline: wgpu::RenderPipeline,
    /// groupe 3 des champs de force et de l'eau : profondeur de l'image
    field_layout: wgpu::BindGroupLayout,
    water_mesh_pipeline: wgpu::RenderPipeline,
    water_decor_pipeline: wgpu::RenderPipeline,
    /// eau des marais (acteurs, décor) : couleur, ambiance et relief, puis profondeur seule
    swamp_pipelines: [wgpu::RenderPipeline; 2],
    swamp_depth_pipelines: [wgpu::RenderPipeline; 2],
    /// profondeur préalable de la scène : pleins (acteurs, décor), puis découpés par l'alpha
    first_depth_pipelines: [wgpu::RenderPipeline; 4],
    solid_pipelines: [wgpu::RenderPipeline; 2],
    /// décor chargé d'une carte (instances regroupées par modèle)
    decor: Option<GpuDecor>,
    /// flore du sol autour de la caméra (même repère que `decor`, remplacée quand la caméra se
    /// déplace : voir [`crate::decor::GroundFlora`])
    flora: Option<GpuDecor>,
    /// affiche le décor
    pub decor_visible: bool,
    /// lumières placées du décor (repère du studio, avant le relèvement du sol)
    decor_lights: Vec<DecorLight>,
    /// lampes approchées des bâtons lumineux, quand les effets sont masqués
    stick_lights: Vec<DecorLight>,
    /// effets animés du décor (voir [`crate::fx`]) : particules, lumières, objets qu'ils posent
    fx: crate::fx::gpu::FxRenderer,
    /// effets des tirs : à part de ceux du décor, ils jouent aussi sans lui
    shot_fx: crate::fx::gpu::FxRenderer,
    shot_lights: Vec<DecorLight>,
    /// trous de balles des tirs à cette image (repère du jeu)
    shot_marks: Vec<crate::impacts::Drawn>,
    /// aperçu d'un modèle seul : sans les tirs de la scène
    shots_hidden: bool,
    fx_lights: Vec<DecorLight>,
    fx_decor: Option<GpuDecor>,
    pub effects_on: bool,
    /// les lampes du décor éclairent la scène, et leur force (1 = réglage d'origine)
    pub decor_lights_on: bool,
    pub decor_lights_strength: f32,
    /// demi-côté (m) de la zone du décor couverte par la carte d'ombre, autour des personnages
    pub decor_shadow_range: f32,
    /// demi-côté (m) des ombres lointaines du décor, au-delà de cette zone (0 = sans)
    pub decor_shadow_far: f32,
    /// ce que contient la carte des ombres lointaines : le décor est fixe, elle n'est redessinée
    /// que si l'un d'eux change
    far_shadow_drawn: Option<FarShadowKey>,
    /// pendant [`Self::render_image`] : les cartes d'ombre des personnages et du décor proche sont
    /// déjà celles de cette image
    image_shadows: Option<bool>,
    /// numéro du décor posé (change à chaque [`Self::set_decor`])
    decor_serial: u64,
    /// le décor a son terrain : le sol invisible qui reçoit l'ombre n'est plus dessiné
    pub decor_terrain: bool,
    ground_pipeline: wgpu::RenderPipeline,
    /// cartes d'ombre lues par les maillages (tableau de [`SHADOW_LAYERS`] couches)
    shadow_view: wgpu::TextureView,
    /// mêmes couches, une vue chacune pour y dessiner : personnages (0), décor (1),
    /// décor lointain (2)
    shadow_layers: [wgpu::TextureView; SHADOW_LAYERS],
    shadow_sampler: wgpu::Sampler,
    /// côté des cartes d'ombre (texels)
    shadow_size: u32,
    /// rayon du filtrage des ombres en texels (0 = bords nets, 1 = 3×3, 2 = 5×5)
    pub shadow_filter: u32,
    /// multiplicateur final de la luminosité
    pub brightness: f32,
    /// anticrénelage : échantillons par pixel (1, 2, 4 ou 8)
    samples: u32,
    /// nombres d'échantillons que la carte graphique accepte (1 et 4 toujours)
    sample_counts: Vec<u32>,
    /// anticrénelage des reflets (rugosité élargie là où la normale varie vite)
    pub specular_aa: bool,
    /// feuillages de qualité haute : bords lissés avec le MSAA
    pub foliage_aa: bool,
    /// distance (m) jusqu'où le détail des écosystèmes du terrain est visible
    pub terrain_detail: f32,
    /// eau de qualité haute : houle animée, reflet du ciel de la carte
    pub water_quality: bool,
    /// multiplicateur du nombre de particules d'ambiance
    pub particle_quality: f32,
    /// filtrage bicubique des textures agrandies (gros plans)
    pub texture_hq: bool,
    /// netteté des textures (0 à 1) : biais de mip négatif quand l'image est suréchantillonnée
    pub texture_sharpness: f32,
    /// suréchantillonnage de l'image en cours (export, ou résolution de la vue) : décide du biais
    pub render_ss: f32,
    /// cible réutilisée par les exports (`render_image`)
    export_target: Option<Target>,
    /// image entière réduite que lisent les tuiles (voir [`Self::render_image`]), et tampons de relecture
    export_guide: Option<Target>,
    export_buffers: Vec<wgpu::Buffer>,
    post: Post,
    /// vitesses des acteurs pour le flou de mouvement
    velocity: crate::velocity::Velocity,
    /// occlusion ambiante et bloom
    pub post_settings: PostSettings,
    /// niveaux de mip ignorés sur les textures (0 = pleine résolution)
    texture_lod: f32,
    /// panorama d'ambiance courant (pour reconstruire les liaisons globales)
    env_view: wgpu::TextureView,
    shader: wgpu::ShaderModule,
    line_layout: wgpu::PipelineLayout,
    shadow_bufs: [wgpu::Buffer; SHADOW_LAYERS],
    shadow_binds: [wgpu::BindGroup; SHADOW_LAYERS],
    sky_shader: wgpu::ShaderModule,
    sky_layout: wgpu::PipelineLayout,
    sky_bind_layout: wgpu::BindGroupLayout,
    sky_pipeline: wgpu::RenderPipeline,
    /// groupe vide à l'index 1 du ciel (celui des astres, que le ciel n'utilise pas)
    sky_empty_bind: wgpu::BindGroup,
    sky_buf: wgpu::Buffer,
    /// dôme du ciel de la carte (dessiné avec le décor)
    sky: Option<wgpu::BindGroup>,
    /// même dôme, lu par les maillages pour le fondu du décor lointain
    sky_view: wgpu::TextureView,
    /// sonde du ciel (voir `environment::from_sky`) : couleur du brouillard, ambiance de la scène
    probe_view: wgpu::TextureView,
    probe: Option<GpuEnv>,
    /// la sonde du ciel éclaire la scène, à la place du panorama d'ambiance ou du studio
    pub sky_light: bool,
    /// brouillard de la carte à l'heure du ciel
    fog: Option<crate::sky::Fog>,
    /// brouillard affiché, et multiplicateur de sa densité
    pub fog_enabled: bool,
    pub fog_density: f32,
    /// auréole du soleil (`sky::Sky::aureole`)
    aureole: Option<([f32; 3], [f32; 3])>,
    /// soleil du ciel à son heure, sous l'horizon compris
    sky_sun: Option<crate::sky::Sun>,
    /// gain du soleil sur les surfaces (voir `Sky::sun_gain`), 1 sans ciel
    sun_gain: f32,
    /// gain du soleil dans la brume et les nuages (voir `Sky::air_gain`), 1 sans ciel
    air_gain: f32,
    /// part de la lumière du ciel dans la brume (voir `Sky::fog_sky`)
    fog_sky: f32,
    /// part du soleil que retire l'ombre du décor (voir `Sky::shadow_strength`), 1 sans ciel
    shadow_strength: f32,
    /// multiplicateurs des nuages : cumulus, stratus, clarté
    pub cloud_gain: [f32; 3],
    /// saturation du terrain (1 = celle du jeu)
    pub ground_saturation: f32,
    /// luminosité du dôme du ciel à son heure (`EvComp` du jeu)
    dome_exposure: f32,
    /// assombrissement de l'air la nuit (`sky::Sky::night_air`), appliqué aux rayons du soleil
    night_air: f32,
    /// part de nuit de l'heure, pour les éclairs des tirs (`sky::Sky::lamp_night`)
    lamp_night: f32,
    /// force des lampes du décor à l'heure du ciel (`sky::lamp_gains`), `None` sans ciel de carte
    lamp_gains: Option<[f32; 2]>,
    /// force des rayons du soleil (0 = coupés)
    pub sun_rays: f32,
    /// hauteur du jeu ramenée à y = 0 (le plancher du brouillard est en mètres du jeu)
    decor_ground: f32,
    /// lieu du jeu (x, z) ramené à l'origine du studio
    decor_center: [f32; 2],
    /// hauteur du jeu ramenée à y = 0 dans les matrices du décor chargé
    decor_base_ground: f32,
    /// distance où s'arrête le terrain chargé (le décor doit s'être fondu dans le ciel avant)
    decor_reach: f32,
    /// particules d'ambiance : pipeline, liaisons, textures (gardées à part : le retrait du décor
    /// n'y touche pas)
    particle_shader: wgpu::ShaderModule,
    particle_layout: wgpu::PipelineLayout,
    particle_bind_layout: wgpu::BindGroupLayout,
    particle_pipeline: wgpu::RenderPipeline,
    particle_sampler: wgpu::Sampler,
    particle_textures: HashMap<String, wgpu::TextureView>,
    /// couches de l'effet `particle_kind`
    particles: Vec<GpuParticles>,
    particle_kind: Option<crate::particles::Kind>,
    particle_settings: crate::particles::Particles,
    glow_layout: wgpu::PipelineLayout,
    glow_bind_layout: wgpu::BindGroupLayout,
    glow_shader: wgpu::ShaderModule,
    glow_pipeline: wgpu::RenderPipeline,
    /// un par effet de [`crate::particles::GLOWS`]
    glows: Vec<GpuGlow>,
    /// objets du décor qui jouent une lueur : effet, position (repère du décor), échelle
    decor_glows: Vec<(usize, Vec3, f32)>,
    /// balancement des plantes de la carte du décor (`None` : sans décor)
    decor_sway: Option<crate::sky::Sway>,
    /// temps de la timeline (s) : position des particules, défilement des nuages
    pub particle_time: f32,
    /// sillages des personnages dans l'eau du décor, à l'image courante (voir `wake.rs`)
    pub wakes: crate::wake::Wakes,
    /// astres du ciel de la carte (soleil, planètes, étoiles), du plus lointain au plus proche
    sat_bind_layout: wgpu::BindGroupLayout,
    sat_layout: wgpu::PipelineLayout,
    sat_pipeline: wgpu::RenderPipeline,
    sky_repeat_sampler: wgpu::Sampler,
    satellites: Vec<GpuSatellite>,
    /// couche de nuages du ciel et sa texture de densité
    clouds: Option<crate::sky::Clouds>,
    /// maillages du ciel (aurore d'Esamir)
    holo_bind_layout: wgpu::BindGroupLayout,
    holo_layout: wgpu::PipelineLayout,
    holo_shader: wgpu::ShaderModule,
    holo_pipeline: wgpu::RenderPipeline,
    sky_meshes: Vec<GpuSkyMesh>,
    /// bruit 3D du jeu (vent des plantes, nuages), voir [`Self::set_noise`]
    noise_view: wgpu::TextureView,
    /// densité des nuages de la carte (leur ombre au sol), 1×1 vide sans nuages
    cloud_view: wgpu::TextureView,
    /// planche des impacts (`DecalSheet_C`, `_N`, `_G`), voir [`Self::set_impact_sheet`]
    impact_views: [wgpu::TextureView; 3],
    impact_sampler: wgpu::Sampler,
    /// impacts posés sur le décor de la carte affichée (repère du jeu)
    pub impacts: Vec<crate::impacts::Drawn>,
    shadow_bind_layout: wgpu::BindGroupLayout,
}

struct GpuEnv {
    sh: [[f32; 4]; 9],
    scale: f32,
    mip_count: u32,
}

impl GpuEnv {
    fn of(e: &crate::environment::EnvMap) -> Self {
        Self { sh: e.sh.map(|c| [c[0], c[1], c[2], 0.0]), scale: e.scale, mip_count: e.mips.len() as u32 }
    }
}

impl Renderer {
    pub fn new(rs: &egui_wgpu::RenderState) -> Self {
        let mut r = Self::from_device(rs.device.clone(), rs.queue.clone());
        r.detect_sample_counts(&rs.adapter);
        r
    }

    /// Nombres d'échantillons MSAA possibles : 1 et 4 sont garantis ; 2 et 8 dépendent de la
    /// carte (il faut alors la fonction `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` de l'appareil).
    pub fn detect_sample_counts(&mut self, adapter: &wgpu::Adapter) {
        let mut counts = vec![1, 4];
        if self.device.features().contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
            let hdr = adapter.get_texture_format_features(HDR_FORMAT).flags;
            let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
            let normal = adapter.get_texture_format_features(NORMAL_FORMAT).flags;
            for n in [2, 8] {
                if [hdr, depth, normal].iter().all(|f| f.sample_count_supported(n)) {
                    counts.push(n);
                }
            }
        }
        counts.sort_unstable();
        self.sample_counts = counts;
    }

    /// Nombres d'échantillons MSAA proposés.
    pub fn sample_counts(&self) -> &[u32] {
        &self.sample_counts
    }

    pub fn from_device(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("studio"),
            source: wgpu::ShaderSource::Wgsl(format!("{SHADER}
{SWAY_SHADER}").into()),
        });
        // bruit 3D du jeu : mêmes entrées pour la scène (7, 8) et la passe d'ombre (1, 2)
        let texture_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let noise_layout = |first: u32| {
            let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT;
            [
                wgpu::BindGroupLayoutEntry {
                    binding: first,
                    visibility,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: first + 1,
                    visibility,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ]
        };
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // panorama d'ambiance
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // cartes d'ombre (personnages, décor)
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                // dôme du ciel (fondu du décor lointain)
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // sonde du ciel (brouillard, ambiance)
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                // bruit 3D (vent des plantes, nuages) et son échantillonneur
                noise_layout(7)[0],
                noise_layout(7)[1],
                // densité des nuages (leur ombre au sol)
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // planche des impacts (couleur, relief, masque du relief) et son échantillonneur
                texture_entry(10),
                texture_entry(11),
                texture_entry(12),
                wgpu::BindGroupLayoutEntry {
                    binding: 13,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let actor_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("actor"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // motif de camouflage
                tex_entry(4),
                // décalcomanie
                tex_entry(6),
                // détail répété : choix `_DS`, cubemap des motifs (tableau de six couches),
                // couleur superposée
                tex_entry(7),
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                tex_entry(9),
                // structures : masque de mélange de `StructureBlend`
                tex_entry(12),
                // terrain mélangé : relief des détails d'écosystème (tableau)
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // paramètres du matériau
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    // (aussi lu par les vertex shaders : nappe de brouillard relevée d'un mètre)
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let line_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lines"),
            bind_group_layouts: &[&globals_layout],
            push_constant_ranges: &[],
        });

        let ScenePipelines {
            mesh: mesh_pipeline,
            decor: decor_pipeline,
            ff_mesh: ff_mesh_pipeline,
            ff_decor: ff_decor_pipeline,
            field_mesh: field_mesh_pipeline,
            field_decor: field_decor_pipeline,
            field_layout,
            water_mesh: water_mesh_pipeline,
            water_decor: water_decor_pipeline,
            swamp: swamp_pipelines,
            swamp_depth: swamp_depth_pipelines,
            first_depth: first_depth_pipelines,
            solid: solid_pipelines,
            line_depth: line_depth_pipeline,
            line_overlay: line_overlay_pipeline,
            ground: ground_pipeline,
        } = Self::scene_pipelines(&device, &shader, [&globals_layout, &actor_layout, &tex_layout], &line_layout, DEFAULT_SAMPLES);

        // passe d'ombre : profondeur seule, vue du soleil
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow"),
            source: wgpu::ShaderSource::Wgsl(format!("{SHADOW_SHADER}
{SWAY_SHADER}").into()),
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                noise_layout(1)[0],
                noise_layout(1)[1],
            ],
        });
        let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[&shadow_layout, &actor_layout],
            push_constant_ranges: &[],
        });
        // feuillages : la passe lit aussi l'alpha de leur couleur
        let leaf_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow leaf"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shadow_leaf_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow leaf"),
            bind_group_layouts: &[&shadow_layout, &actor_layout, &leaf_layout],
            push_constant_ranges: &[],
        });
        // mêmes sommets que le rendu, seuls position, UV, os et poids sont lus
        let shadow_attrs = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: std::mem::offset_of!(forgelight::Vertex, uv) as u64,
                shader_location: 2,
            },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32x4, offset: 32, shader_location: 3 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 48, shader_location: 4 },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: std::mem::offset_of!(forgelight::Vertex, color) as u64,
                shader_location: 8,
            },
        ];
        let mk_shadow = |entry: &str, leaf: Option<&str>| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(if leaf.is_some() { &shadow_leaf_pipeline_layout } else { &shadow_pipeline_layout }),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<forgelight::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &shadow_attrs,
                }],
            },
            fragment: leaf.map(|f| wgpu::FragmentState {
                module: &shadow_shader,
                entry_point: Some(f),
                compilation_options: Default::default(),
                targets: &[],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                // évite l'« acné » d'ombre sur les surfaces éclairées
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let shadow_pipeline = mk_shadow("vs_shadow", None);
        let shadow_static_pipeline = mk_shadow("vs_shadow_static", None);
        let shadow_leaf_pipeline = mk_shadow("vs_shadow_leaf", Some("fs_shadow_leaf"));
        let (shadow_view, shadow_layers) = Self::make_shadow_maps(&device, DEFAULT_SHADOW_SIZE);
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        // une projection par carte
        let shadow_bufs: [wgpu::Buffer; SHADOW_LAYERS] = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow"),
                // projection du soleil (64 octets), balancement des plantes (2 × 16)
                size: 96,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        // échantillonneur qui répète (nuages, aurore, bruit du vent)
        let sky_repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nuages"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let noise_view = Self::make_noise(&device, &queue, None);
        let shadow_binds = Self::make_shadow_binds(&device, &shadow_layout, &shadow_bufs, &noise_view, &sky_repeat_sampler);

        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // le panorama boucle horizontalement et s'arrête aux pôles
        let env_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("env"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let env_view = Self::make_texture(&device, &queue, 1, 1, &[vec![0, 0, 0, 255]], COLOR_FORMAT);
        let sky_view = Self::make_texture(&device, &queue, 1, 1, &[vec![0, 0, 0, 255]], COLOR_FORMAT);
        let probe_view = Self::probe_texture(&device, &queue, None);
        let cloud_view = Self::make_texture(&device, &queue, 1, 1, &[vec![0, 0, 0, 0]], DATA_FORMAT);
        // planche des impacts : vide (transparente) tant que le jeu ne l'a pas donnée
        let impact_views = [
            Self::make_texture(&device, &queue, 1, 1, &[vec![0, 0, 0, 0]], COLOR_FORMAT),
            Self::make_texture(&device, &queue, 1, 1, &[vec![128, 128, 255, 128]], DATA_FORMAT),
            Self::make_texture(&device, &queue, 1, 1, &[vec![0, 0, 0, 0]], DATA_FORMAT),
        ];
        // comme le jeu : filtrage linéaire, sans mip, bornée
        let impact_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("impacts"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let globals_bind = Self::make_globals_bind(
            &device,
            &globals_layout,
            &globals_buf,
            &env_view,
            &env_sampler,
            &shadow_view,
            &shadow_sampler,
            [&sky_view, &probe_view],
            (&noise_view, &sky_repeat_sampler),
            &cloud_view,
            (&impact_views, &impact_sampler),
        );
        let sampler = Self::material_sampler(&device, 0.0);
        let clamp_sampler = Self::material_sampler_with(&device, 0.0, wgpu::AddressMode::ClampToEdge);
        let line_cap = 1 << 16;
        let line_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lines"),
            size: (line_cap * std::mem::size_of::<LineVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // ciel des cartes
        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky"),
            source: wgpu::ShaderSource::Wgsl(sky_shader_source().into()),
        });
        let sky_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // nuages (texture de densité) et échantillonneur qui répète
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // astres : paramètres et texture de chacun
        let sat_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("astres"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
            ],
        });
        let sat_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("astres"),
            bind_group_layouts: &[&sky_bind_layout, &sat_bind_layout, &globals_layout],
            push_constant_ranges: &[],
        });
        let sat_pipeline = Self::sat_pipeline(&device, &sky_shader, &sat_layout, DEFAULT_SAMPLES);
        // ciel et astres : groupe 2 = globales du décor (dôme, brouillard, rayons du soleil) ; le 1 (celui des astres) ne
        // sert pas, mais wgpu veut un groupe lié à chaque index : un groupe vide
        let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("vide"), entries: &[] });
        let sky_empty_bind =
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("vide"), layout: &empty_layout, entries: &[] });
        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[&sky_bind_layout, &empty_layout, &globals_layout],
            push_constant_ranges: &[],
        });
        let sky_pipeline = Self::sky_pipeline(&device, &sky_shader, &sky_layout, DEFAULT_SAMPLES);
        let sky_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky"),
            size: std::mem::size_of::<SkyUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // maillages du ciel (aurore) : paramètres, texture, bruit, échantillonneur qui répète
        let holo_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("aurore"),
            source: wgpu::ShaderSource::Wgsl(holo_shader_source().into()),
        });
        let holo_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aurore"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let holo_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("aurore"),
            bind_group_layouts: &[&sky_bind_layout, &holo_bind_layout, &globals_layout],
            push_constant_ranges: &[],
        });
        let holo_pipeline = Self::holo_pipeline(&device, &holo_shader, &holo_layout, DEFAULT_SAMPLES);

        // particules d'ambiance
        let particle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particules"),
            source: wgpu::ShaderSource::Wgsl(particle_shader_source().into()),
        });
        let particle_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particules"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let particle_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particules"),
            bind_group_layouts: &[&globals_layout, &particle_bind_layout],
            push_constant_ranges: &[],
        });
        let particle_pipeline =
            Self::particle_pipeline(&device, &particle_shader, &particle_layout, DEFAULT_SAMPLES, ["vs_particle", "fs_particle"]);

        // lueurs attachées aux objets (bulbes des marais d'Hossin)
        let glow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lueurs"),
            source: wgpu::ShaderSource::Wgsl(glow_shader_source().into()),
        });
        let glow_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lueurs"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let glow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lueurs"),
            bind_group_layouts: &[&globals_layout, &glow_bind_layout],
            push_constant_ranges: &[],
        });
        let glow_pipeline = Self::particle_pipeline(&device, &glow_shader, &glow_layout, DEFAULT_SAMPLES, ["vs_glow", "fs_glow"]);
        let glows = crate::particles::GLOWS.iter().map(|_| GpuGlow::new(&device, &glow_bind_layout, 64)).collect();
        let common = SHADER.split("struct ActorU").next().unwrap_or(SHADER);
        let fx = crate::fx::gpu::FxRenderer::new(&device, &globals_layout, common, DEFAULT_SAMPLES);
        let shot_fx = crate::fx::gpu::FxRenderer::new(&device, &globals_layout, common, DEFAULT_SAMPLES);
        // les bandes d'images ne bouclent pas : pas de bavure d'une image sur l'autre au bord
        let particle_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("particules"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let post = Post::new(&device, DEFAULT_SAMPLES, COLOR_FORMAT);
        let velocity = crate::velocity::Velocity::new(&device, &actor_layout, DEFAULT_SAMPLES);
        post.set_luts(&queue, None);
        let px = |rgba: [u8; 4], format| Self::make_texture(&device, &queue, 1, 1, &[rgba.to_vec()], format);
        let mut r = Self {
            default_diffuse: px([200, 200, 200, 255], COLOR_FORMAT),
            // relief plat (X = A, Y = G à 0,5)
            default_normal: px([128, 128, 255, 128], DATA_FORMAT),
            // sans _S : diélectrique moyennement rugueux (A = 0,45), reflet plein (glaze 1), sans
            // émissif
            default_spec: px([0, 255, 0, 115], DATA_FORMAT),
            // gris moyen : sans effet, le camouflage étant coupé par le matériau
            default_camo: px([128, 128, 128, 255], COLOR_FORMAT),
            // transparente
            default_decal: px([0, 0, 0, 0], COLOR_FORMAT),
            default_detail_select: px([128, 128, 255, 0], DATA_FORMAT),
            default_detail_cube: Self::make_texture_layers(&device, &queue, 1, 1, 1, true, &[vec![0, 128, 0, 128]], DATA_FORMAT),
            default_neutral: px([128, 128, 128, 128], DATA_FORMAT),
            device,
            queue,
            mesh_pipeline,
            line_depth_pipeline,
            line_overlay_pipeline,
            globals_buf,
            globals_bind,
            actor_layout,
            tex_layout,
            sampler,
            clamp_sampler,
            textures: HashMap::new(),
            layered: Default::default(),
            grey: Default::default(),
            materials: HashMap::new(),
            models: HashMap::new(),
            actors: HashMap::new(),
            line_buf,
            line_cap,
            viewport: None,
            egui_tex: None,
            monitor: None,
            monitor_tex: None,
            preview: None,
            preview_tex: None,
            clear_color: [0.11, 0.12, 0.14],
            normal_maps: true,
            emissive: 1.0,
            light_dir: Vec3::new(-0.4, -0.8, -0.45),
            sun_color: Vec3::splat(0.95),
            globals_layout,
            env_sampler,
            env: None,
            env_rotation_deg: 0.0,
            env_intensity: 1.0,
            shadows: true,
            ground_shadow: 0.6,
            decor_shades_actors: true,
            shadow_pipeline,
            shadow_static_pipeline,
            shadow_leaf_pipeline,
            leaf_layout,
            leaf_binds: HashMap::new(),
            decor_pipeline,
            ff_mesh_pipeline,
            ff_decor_pipeline,
            field_mesh_pipeline,
            field_decor_pipeline,
            field_layout,
            water_mesh_pipeline,
            water_decor_pipeline,
            swamp_pipelines,
            swamp_depth_pipelines,
            first_depth_pipelines,
            solid_pipelines,
            decor: None,
            flora: None,
            decor_visible: true,
            decor_lights: Vec::new(),
            decor_lights_on: true,
            decor_lights_strength: 1.0,
            decor_shadow_range: 60.0,
            decor_shadow_far: DECOR_SHADOW_FAR,
            far_shadow_drawn: None,
            image_shadows: None,
            decor_serial: 0,
            decor_terrain: false,
            ground_pipeline,
            shadow_view,
            shadow_layers,
            shadow_sampler,
            shadow_size: DEFAULT_SHADOW_SIZE,
            shadow_filter: 1,
            brightness: 1.0,
            samples: DEFAULT_SAMPLES,
            sample_counts: vec![1, 4],
            specular_aa: true,
            foliage_aa: true,
            terrain_detail: 110.0,
            water_quality: true,
            particle_quality: 1.0,
            texture_hq: true,
            texture_sharpness: 0.5,
            render_ss: 1.0,
            export_target: None,
            export_guide: None,
            export_buffers: Vec::new(),
            velocity,
            post,
            post_settings: PostSettings::default(),
            texture_lod: 0.0,
            env_view,
            shader,
            line_layout,
            shadow_bufs,
            shadow_binds,
            sky_shader,
            sky_layout,
            sky_bind_layout,
            sky_pipeline,
            sky_empty_bind,
            sky_buf,
            sky: None,
            sky_view,
            probe_view,
            probe: None,
            sky_light: true,
            fog: None,
            fog_enabled: true,
            fog_density: 1.0,
            aureole: None,
            sky_sun: None,
            sun_gain: 1.0,
            air_gain: 1.0,
            fog_sky: 1.0,
            shadow_strength: 1.0,
            cloud_gain: [1.0; 3],
            ground_saturation: 1.0,
            dome_exposure: 1.0,
            night_air: 1.0,
            lamp_night: 0.0,
            lamp_gains: None,
            sun_rays: 1.0,
            decor_ground: 0.0,
            decor_center: [0.0; 2],
            decor_base_ground: 0.0,
            decor_reach: f32::MAX,
            particle_shader,
            particle_layout,
            particle_bind_layout,
            particle_pipeline,
            particle_sampler,
            particle_textures: HashMap::new(),
            particles: Vec::new(),
            particle_kind: None,
            particle_settings: Default::default(),
            fx,
            fx_lights: Vec::new(),
            shot_fx,
            shot_lights: Vec::new(),
            shot_marks: Vec::new(),
            shots_hidden: false,
            fx_decor: None,
            effects_on: true,
            stick_lights: Vec::new(),
            glow_layout,
            glow_bind_layout,
            glow_shader,
            glow_pipeline,
            glows,
            decor_glows: Vec::new(),
            decor_sway: None,
            particle_time: 0.0,
            wakes: Default::default(),
            sat_bind_layout,
            sat_layout,
            sat_pipeline,
            sky_repeat_sampler,
            satellites: Vec::new(),
            clouds: None,
            holo_bind_layout,
            holo_layout,
            holo_shader,
            holo_pipeline,
            sky_meshes: Vec::new(),
            noise_view,
            cloud_view,
            impact_views,
            impact_sampler,
            impacts: Vec::new(),
            shadow_bind_layout: shadow_layout,
        };
        r.textures.clear();
        r
    }

    /// Pipelines de la scène pour un niveau d'anticrénelage (maillages, lignes, sol).
    /// Cibles des passes de la scène : l'image HDR et sa lumière d'ambiance (`SceneOut` des
    /// shaders), mélangées de la même façon. `ambient` : le shader écrit la seconde sortie ; sinon
    /// elle reste telle quelle (ciel, sur une ambiance nulle ; lumières additives). La troisième
    /// cible, la normale, n'est écrite que par les modèles opaques (voir [`Self::mesh_targets`]).
    pub(crate) fn scene_targets(blend: wgpu::BlendState, ambient: bool) -> [Option<wgpu::ColorTargetState>; 3] {
        let mask = if ambient { wgpu::ColorWrites::ALL } else { wgpu::ColorWrites::empty() };
        [
            Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(blend), write_mask: mask }),
            Some(wgpu::ColorTargetState { format: NORMAL_FORMAT, blend: None, write_mask: wgpu::ColorWrites::empty() }),
        ]
    }

    /// Cibles d'un matériau de modèle : opaque et éclairé, il donne aussi sa normale ; lumineux, il
    /// n'a pas d'ambiance (alpha nul, rien n'est estompé).
    fn mesh_targets(translucent: bool, lit: bool) -> [Option<wgpu::ColorTargetState>; 3] {
        let blend = if translucent { wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING } else { wgpu::BlendState::REPLACE };
        let mut targets = Self::scene_targets(blend, lit);
        if let Some(normal) = targets[2].as_mut().filter(|_| lit && !translucent) {
            normal.write_mask = wgpu::ColorWrites::ALL;
        }
        targets
    }

    fn scene_pipelines(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        mesh_groups: [&wgpu::BindGroupLayout; 3],
        line_layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> ScenePipelines {
        let mesh_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32x4, 4 => Float32x4, 5 => Float32x4,
            6 => Float32x2, 7 => Float32x2, 8 => Float32x4
        ];
        let mesh_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh"),
            bind_group_layouts: &mesh_groups,
            push_constant_ranges: &[],
        });
        // champs de force du jeu : même module, plus la profondeur de l'image (groupe 3)
        let ms = samples > 1;
        // profondeur de l'image, copie de la scène sous l'eau (réfraction), relief et ambiance du fond (marais)
        let field_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("champs de force et eau : profondeur, scène"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: ms,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let field_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("champs de force"),
            bind_group_layouts: &[mesh_groups[0], mesh_groups[1], mesh_groups[2], &field_layout],
            push_constant_ranges: &[],
        });
        let depth_type = if ms { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
        let field_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("champs de force"),
            source: wgpu::ShaderSource::Wgsl(
                format!("{SHADER}\n{SWAY_SHADER}\n{}\n{}\n{}", crate::post::GAME_TONEMAP, include_str!("forcefield.wgsl").replace("__DEPTH_TYPE__", depth_type), include_str!("water.wgsl"))
                    .into(),
            ),
        });
        let (all_cuts, no_cuts) = (HashMap::new(), HashMap::from([("CUTS".to_string(), 0.0)]));
        // `translucent` (`mk_mesh_with`) : champs de force, mélangés (couleur prémultipliée) sans écrire
        // la profondeur ; `depth_write` : profondeur écrite
        let mk_mesh_to = |shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, entry: &str, fs: &str, depth_write: bool, targets: &[Option<wgpu::ColorTargetState>]| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<forgelight::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &mesh_attrs,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fs),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: if fs == "fs_solid" { &no_cuts } else { &all_cuts },
                    ..Default::default()
                },
                targets,
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: depth_write,
                depth_compare: match fs {
                    // l'opaque repasse sur la profondeur préalable. Feuillages : égalité stricte, car
                    // ce qu'elle a découpé d'une feuille est devant la profondeur gardée là
                    "fs_main" => wgpu::CompareFunction::Equal,
                    "fs_solid" => wgpu::CompareFunction::GreaterEqual,
                    _ => wgpu::CompareFunction::Greater,
                },
                stencil: Default::default(),
                bias: Default::default(),
            }),
            // (feuillages : le shader choisit lui-même les échantillons couverts, `CutOut::mask`)
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview: None,
            cache: None,
        });
        let mk_mesh_with = |shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, entry: &str, fs: &str, translucent: bool| {
            mk_mesh_to(shader, layout, entry, fs, false, &Self::mesh_targets(translucent, fs != "fs_self_lit"))
        };
        let mk_mesh = |entry: &str, fs: &str, translucent: bool| mk_mesh_with(shader, &mesh_layout, entry, fs, translucent);
        let field_mesh = mk_mesh_with(&field_shader, &field_pl, "vs_main", "fs_field", true);
        let field_decor = mk_mesh_with(&field_shader, &field_pl, "vs_static", "fs_field", true);
        let water_mesh = mk_mesh_with(&field_shader, &field_pl, "vs_main", "fs_water", true);
        let water_decor = mk_mesh_with(&field_shader, &field_pl, "vs_static", "fs_water", true);
        // eau des marais : couleur mélangée au fond, mais ambiance, rugosité et relief à la place des
        // siens ; sa profondeur, que ce shader lit, est écrite ensuite
        let swamp_targets = [
            Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: NORMAL_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL }),
        ];
        let swamp = ["vs_main", "vs_static"].map(|vs| mk_mesh_to(&field_shader, &field_pl, vs, "fs_swamp", false, &swamp_targets));
        let swamp_depth = ["vs_main", "vs_static"].map(|vs| mk_mesh_to(shader, &mesh_layout, vs, "fs_swamp_depth", true, &[]));
        let mesh_pipeline = mk_mesh("vs_main", "fs_main", false);
        let decor_pipeline = mk_mesh("vs_static", "fs_main", false);
        let solid = ["vs_main", "vs_static"].map(|vs| mk_mesh(vs, "fs_solid", false));
        // profondeur préalable : pleins (acteurs, décor), puis découpés
        let first_depth = [("vs_main", None), ("vs_static", None), ("vs_main", Some("fs_cut_depth")), ("vs_static", Some("fs_cut_depth"))].map(|(vs, fs)| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("profondeur préalable"),
                layout: Some(&mesh_layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<forgelight::Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attrs,
                    }],
                },
                fragment: fs.map(|f| wgpu::FragmentState { module: shader, entry_point: Some(f), compilation_options: Default::default(), targets: &[] }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Greater,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview: None,
                cache: None,
            })
        });
        let ff_mesh = mk_mesh("vs_main", "fs_self_lit", true);
        let ff_decor = mk_mesh("vs_static", "fs_self_lit", true);

        let line_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let mk_line = |depth: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lines"),
                layout: Some(line_layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_line"),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<LineVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &line_attrs,
                    }],
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_line"),
                    compilation_options: Default::default(),
                    targets: &Self::scene_targets(wgpu::BlendState::ALPHA_BLENDING, true),
                }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::LineList, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: false,
                    depth_compare: if depth { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::Always },
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview: None,
                cache: None,
            })
        };
        let line_depth_pipeline = mk_line(true);
        let line_overlay_pipeline = mk_line(false);

        // sol attrape-ombre : transparent, testé en profondeur sans l'écrire
        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground"),
            layout: Some(line_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_ground"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_ground"),
                compilation_options: Default::default(),
                targets: &Self::scene_targets(wgpu::BlendState::ALPHA_BLENDING, true),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview: None,
            cache: None,
        });

        ScenePipelines { mesh: mesh_pipeline, decor: decor_pipeline, ff_mesh, ff_decor, field_mesh, field_decor, field_layout, water_mesh, water_decor, swamp, swamp_depth, first_depth, solid, line_depth: line_depth_pipeline, line_overlay: line_overlay_pipeline, ground: ground_pipeline }
    }

    /// Fond de ciel, dessiné avant la scène là où la profondeur préalable n'a rien.
    fn sky_pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &Self::scene_targets(wgpu::BlendState::REPLACE, false),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Equal,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview: None,
            cache: None,
        })
    }

    /// Particules : carrés mélangés (couleur prémultipliée), testés en profondeur sans l'écrire.
    /// `entry` : points d'entrée du sommet et du fragment (particules d'ambiance ou lueurs).
    pub(crate) fn particle_pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
        entry: [&str; 2],
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry[0]),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(entry[0]),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry[1]),
                compilation_options: Default::default(),
                targets: &Self::scene_targets(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, true),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Greater,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview: None,
            cache: None,
        })
    }

    pub fn has_particle_texture(&self, name: &str) -> bool {
        self.particle_textures.contains_key(&name.to_ascii_lowercase())
    }

    /// Texture d'un effet de particules (voir [`crate::particles::prepare`]).
    pub fn upload_particle_texture(&mut self, name: &str, img: &dds::Image) {
        self.upload_texture(name, img);
        let key = name.to_ascii_lowercase();
        if let Some(v) = self.textures.get(&key) {
            self.particle_textures.insert(key, v.clone());
        }
        // les couches seront reconstruites avec cette texture
        self.particle_kind = None;
        self.particles.clear();
    }

    /// Effet de particules à dessiner (`None` : aucun) et ses réglages. Les textures doivent
    /// avoir été chargées ; une couche dont la texture manque n'est pas dessinée.
    pub fn set_particles(&mut self, kind: Option<crate::particles::Kind>, settings: &crate::particles::Particles) {
        self.particle_settings = settings.clone();
        if kind == self.particle_kind && !(kind.is_some() && self.particles.is_empty()) {
            return;
        }
        self.particle_kind = kind;
        self.particles = kind
            .map(|k| k.layers())
            .unwrap_or_default()
            .iter()
            .filter_map(|layer| {
                let view = self.particle_textures.get(&layer.texture.to_ascii_lowercase())?;
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("particules"),
                    size: std::mem::size_of::<ParticleUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("particules"),
                    layout: &self.particle_bind_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.particle_sampler) },
                    ],
                });
                Some(GpuParticles { layer: *layer, buf, bind })
            })
            .collect();
    }

    /// Paramètres d'une couche pour cette image ; nombre de particules à dessiner.
    fn particle_uniform(&self, i: usize, layer: &crate::particles::Layer, width: u32, height: u32) -> (ParticleUniform, u32) {
        let s = &self.particle_settings;
        let [wx, wz] = s.wind_vector();
        let size = s.size.clamp(0.1, 10.0);
        let count = (layer.count as f32 * s.density.clamp(0.0, 10.0) * self.particle_quality.clamp(0.0, 4.0)).round() as u32;
        let terrain = self.decor_terrain && self.decor_active();
        let u = ParticleUniform {
            half: [layer.half[0], layer.half[1], layer.half[2], if layer.ground { 1.0 } else { 0.0 }],
            // sans terrain, le sol est la grille (y = 0) : rien ne tombe dessous ; avec le terrain,
            // le relief cache ce qui passe sous le sol
            place: [0.0, layer.height_bias, (i as f32 + 1.0) * 7919.0, if terrain { -1.0e6 } else { 0.0 }],
            vel: [wx * layer.wind, -layer.fall, wz * layer.wind, layer.speed_var],
            motion: [layer.flutter[0], layer.flutter[1], layer.spin[0].to_radians(), layer.spin[1].to_radians()],
            size: [layer.size[0] * size, layer.size[1] * size, layer.stretch, layer.frames.max(1) as f32],
            color: [layer.color[0], layer.color[1], layer.color[2], layer.alpha],
            misc: [self.particle_time.max(0.0), layer.life, layer.sun, if layer.tumble { 1.0 } else { 0.0 }],
            view: [width as f32, height as f32, layer.flap.max(0.0), layer.glow.max(0.0)],
        };
        (u, count)
    }

    /// Ciel de la carte (`None` : fond uni, sans brouillard). Il n'est dessiné qu'avec le décor.
    pub fn set_sky(&mut self, sky: Option<&crate::sky::Sky>) {
        self.fog = sky.and_then(|s| s.fog.clone());
        self.dome_exposure = sky.map_or(1.0, |s| s.dome_exposure);
        self.night_air = sky.map_or(1.0, |s| s.night_air);
        self.lamp_night = sky.map_or(0.0, |s| s.lamp_night);
        // exposition et étalonnage du jeu à l'heure du ciel (servent si l'ambiance les demande)
        let grading = sky.and_then(|s| s.grading.as_ref());
        let luts = grading.and_then(|g| g.luts.as_ref());
        self.post.set_luts(&self.queue, luts.map(|(a, b, _)| (a.as_slice(), b.as_slice())));
        self.lamp_gains = grading.map(|g| crate::sky::lamp_gains(g.white_point));
        self.post_settings.white_point = grading.map_or(crate::post::DEFAULT_WHITE_POINT, |g| g.white_point);
        self.post_settings.sky_bloom = grading.and_then(|g| g.bloom);
        self.post_settings.luts = luts.is_some();
        self.post_settings.sky_ao = sky.and_then(|s| s.ao);
        self.post_settings.lut_mix = luts.map_or(0.0, |l| l.2);
        self.aureole = sky.and_then(|s| s.aureole());
        self.sky_sun = sky.and_then(|s| s.sun.clone());
        self.sun_gain = sky.map_or(1.0, |s| s.sun_gain);
        self.air_gain = sky.map_or(1.0, |s| s.air_gain);
        self.fog_sky = sky.map_or(1.0, |s| s.fog_sky);
        self.shadow_strength = sky.map_or(1.0, |s| s.shadow_strength);
        self.sky_view = match sky.map(|s| &s.image) {
            Some(img) => Self::make_texture(&self.device, &self.queue, img.width, img.height, &img.mips[..1], COLOR_FORMAT),
            None => Self::make_texture(&self.device, &self.queue, 1, 1, &[vec![0, 0, 0, 255]], COLOR_FORMAT),
        };
        let probes = sky.and_then(|s| s.env.as_ref());
        self.probe_view = Self::probe_texture(&self.device, &self.queue, probes);
        self.probe = probes.map(|(_, light)| GpuEnv::of(light));
        // textures des astres (couleurs), des nuages et de l'aurore (valeurs brutes, sans décodage
        // sRGB, comme les lisent leurs shaders du jeu)
        let textures = sky.map(|s| s.textures.as_slice()).unwrap_or_default();
        let find = |name: &str, linear: bool| {
            let (n, img) = textures.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))?;
            self.gpu_texture(n, img, linear)
        };
        let none = Self::make_texture(&self.device, &self.queue, 1, 1, &[vec![0, 0, 0, 0]], DATA_FORMAT);
        let clouds = sky.and_then(|s| s.clouds.clone()).and_then(|c| Some((find(&c.texture, true)?, c)));
        // la même densité sert à l'ombre des nuages (liaisons communes)
        let cloud_view = clouds.as_ref().map_or_else(|| none.clone(), |(v, _)| v.clone());
        let bind = sky.map(|_| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky"),
                layout: &self.sky_bind_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.sky_buf.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(clouds.as_ref().map_or(&none, |(v, _)| v)),
                    },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sky_repeat_sampler) },
                ],
            })
        });
        let satellites = sky
            .map(|s| s.satellites.as_slice())
            .unwrap_or_default()
            .iter()
            .filter_map(|sat| {
                let view = find(&sat.texture, false)?;
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("astre"),
                    size: std::mem::size_of::<SatUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("astre"),
                    layout: &self.sat_bind_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    ],
                });
                Some(GpuSatellite { sat: sat.clone(), buf, bind })
            })
            .collect();
        let noise = sky.and_then(|s| s.holo_noise.as_ref()).and_then(|i| self.gpu_texture("noise.dds", i, true));
        let opacity = sky.map_or(0.0, |s| s.mesh_opacity);
        let meshes = sky
            .map(|s| s.meshes.as_slice())
            .unwrap_or_default()
            .iter()
            .filter_map(|m| {
                let view = find(&m.texture, true)?;
                let h = &m.holo;
                let u = HoloUniform {
                    color: [h.color[0], h.color[1], h.color[2], h.contrast],
                    a: [h.hottness / h.reduce_bloom, h.opacity, h.tiling[0], h.tiling[1]],
                    b: [h.scroll[0], h.scroll[1], h.noise[0], h.noise[1]],
                    c: [h.noise[2], h.edge[0], h.edge[1], h.scan[0]],
                    d: [h.scan[1], h.scan[2], opacity, 0.0],
                };
                let buffer = |contents: &[u8], usage| {
                    self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("maillage du ciel"), contents, usage })
                };
                let ubuf = buffer(bytemuck::bytes_of(&u), wgpu::BufferUsages::UNIFORM);
                let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("maillage du ciel"),
                    layout: &self.holo_bind_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(noise.as_ref().unwrap_or(&none)) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sky_repeat_sampler) },
                    ],
                });
                Some(GpuSkyMesh {
                    vbuf: buffer(bytemuck::cast_slice(&m.verts), wgpu::BufferUsages::VERTEX),
                    ibuf: buffer(bytemuck::cast_slice(&m.idx), wgpu::BufferUsages::INDEX),
                    count: m.idx.len() as u32,
                    bind,
                })
            })
            .collect();
        self.sky = bind;
        self.cloud_view = cloud_view;
        self.rebuild_globals_bind();
        self.clouds = clouds.map(|(_, c)| c);
        self.satellites = satellites;
        self.sky_meshes = meshes;
    }

    /// Bruit 3D du jeu ([`crate::sky::noise_volume`] ; `None` : uni, ni vent ni nuages rongés).
    pub fn set_noise(&mut self, volume: Option<&[u8]>) {
        self.noise_view = Self::make_noise(&self.device, &self.queue, volume);
        self.shadow_binds =
            Self::make_shadow_binds(&self.device, &self.shadow_bind_layout, &self.shadow_bufs, &self.noise_view, &self.sky_repeat_sampler);
        self.rebuild_globals_bind();
    }

    fn make_noise(device: &wgpu::Device, queue: &wgpu::Queue, volume: Option<&[u8]>) -> wgpu::TextureView {
        let (data, mut n) = volume.map_or((&[128u8][..], 1), |v| (v, crate::sky::NOISE_SIZE));
        let levels = n.ilog2() + 1;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bruit 3D"),
            size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut at = 0;
        for level in 0..levels {
            let size = (n * n * n) as usize;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &data[at..at + size],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n), rows_per_image: Some(n) },
                wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n },
            );
            at += size;
            n = (n / 2).max(1);
        }
        tex.create_view(&Default::default())
    }

    fn make_shadow_binds(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        bufs: &[wgpu::Buffer; SHADOW_LAYERS],
        noise: &wgpu::TextureView,
        repeat: &wgpu::Sampler,
    ) -> [wgpu::BindGroup; SHADOW_LAYERS] {
        std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: bufs[i].as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(noise) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(repeat) },
                ],
            })
        })
    }

    /// Maillages du ciel (aurore) : lumière ajoutée au dôme et aux astres, sans profondeur.
    fn holo_pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> wgpu::RenderPipeline {
        let add = |src_factor| wgpu::BlendComponent { src_factor, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("aurore"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_holo"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<crate::sky::SkyVtx>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_holo"),
                compilation_options: Default::default(),
                targets: &Self::scene_targets(wgpu::BlendState { color: add(wgpu::BlendFactor::SrcAlpha), alpha: add(wgpu::BlendFactor::Zero) }, false),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview: None,
            cache: None,
        })
    }

    /// Direction de la lumière sur les surfaces et dans les cartes d'ombre : celle du soleil,
    /// relevée à [`MIN_LIGHT_ELEVATION`] avec un ciel de carte. Le disque, lui, reste où il est.
    fn surface_light(&self) -> Vec3 {
        if self.sky.is_none() || !self.decor_active() {
            return self.light_dir;
        }
        raise_light(self.light_dir)
    }

    /// Direction de la lumière des nuages et du disque : celle du soleil du studio. Elle s'arrête à 1°
    /// au-dessus de l'horizon ; tant qu'elle y suit celle du ciel, c'est la vraie, plus bas (la lune
    /// d'Esamir est à −10° à minuit).
    fn cloud_light(&self) -> Vec3 {
        let to_sun = -self.light_dir.normalize_or(Vec3::NEG_Y);
        let dir = |heading: f32, pitch: f32| {
            let (h, p) = (heading.to_radians(), pitch.to_radians());
            Vec3::new(p.cos() * h.sin(), p.sin(), p.cos() * h.cos())
        };
        match &self.sky_sun {
            Some(s) if s.pitch < 1.0 && dir(s.heading, 1.0).dot(to_sun) > 0.999_99 => dir(s.heading, s.pitch),
            _ => to_sun,
        }
    }

    /// Paramètres d'un astre pour cette image. Le disque du soleil suit la lumière du studio
    /// (heure du ciel, réglage à la main ou clés de soleil) : il est là où sont les ombres, et
    /// descend sous l'horizon quand l'astre du ciel s'y couche (les ombres, elles, s'arrêtent à 1°).
    fn sat_uniform(&self, s: &crate::sky::Satellite) -> SatUniform {
        let dir = if s.sun {
            self.cloud_light()
        } else {
            let (h, p) = (s.heading.to_radians(), s.pitch.to_radians());
            Vec3::new(p.cos() * h.sin(), p.sin(), p.cos() * h.cos())
        };
        if !s.sun || s.game_law {
            // une planète cache les astres derrière elle, un fond d'étoiles non
            let hide = if s.additive() { 0.0 } else { 1.0 };
            // sinus de la hauteur où il a disparu : le soleil se couche, le croissant déborde un peu
            let low = if s.sun { -0.01 } else { -0.1 };
            // le même astre porte la lune (`Brightness` 16 à 18 dans `indar_starfield.xml`, qui sert à
            // trois des quatre cartes) puis le soleil (24) ; celui d'Esamir garde 20 : toujours soleil
            let law = match s.game_law {
                false => 0.0,
                true if s.sun && s.brightness > 19.0 => 3.0,
                true => 2.0,
            };
            return SatUniform {
                dir: [dir.x, dir.y, dir.z, s.size],
                uv: s.uv,
                color: [s.tint[0], s.tint[1], s.tint[2], low],
                roll: [s.roll.to_radians(), hide, law, s.brightness],
            };
        }
        // Le disque du soleil s'ajoute au ciel le jour (la lumière de l'atmosphère, devant lui,
        // l'emporte) ; la nuit (c'est la lune) il cache les nuages et le halo, sinon il n'était
        // qu'un aplat clair sans ses taches.
        let sun_lum = self.sun_color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let occlusion = (1.0 - sun_lum * 1.6).clamp(0.0, 1.0);
        // le soleil est un disque blanc pur sur toutes les captures du jeu, même à l'aube ; la lune
        // (faible, ou bleutée) garde sa couleur et ses taches
        let warm = ((s.color[0] / s.color[2].max(1e-4) - 0.5) / 0.4).clamp(0.0, 1.0);
        let day = ((sun_lum - 0.08) / 0.06).clamp(0.0, 1.0) * warm;
        let c = Vec3::from(s.color).lerp(Vec3::splat(SUN_DISC), day);
        SatUniform {
            dir: [dir.x, dir.y, dir.z, s.size],
            uv: s.uv,
            color: [c.x, c.y, c.z, day],
            roll: [s.roll.to_radians(), occlusion, 1.0, MOON_CONTRAST],
        }
    }

    /// Astres : mélangés par-dessus le dôme, sans profondeur.
    fn sat_pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("astres"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_sat"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_sat"),
                compilation_options: Default::default(),
                targets: &Self::scene_targets(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, false),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview: None,
            cache: None,
        })
    }

    /// Réglages du brouillard venant du décor (affichage, densité, repère).
    pub fn set_fog_settings(&mut self, s: &crate::decor::DecorSettings) {
        self.fog_enabled = s.fog;
        self.fog_density = s.fog_density.max(0.0);
        self.sky_light = s.sky_light;
        self.cloud_gain = [s.cumulus, s.stratus, s.clouds_light].map(|v| v.max(0.0));
        self.ground_saturation = s.ground_saturation.max(0.0);
        self.decor_center = s.center;
        self.sun_rays = if s.sun_rays { s.sun_rays_strength.max(0.0) } else { 0.0 };
        self.decor_lights_on = s.lamps;
        self.effects_on = s.effects;
        self.decor_lights_strength = s.lamps_strength.max(0.0);
        self.set_decor_ground(s.ground.unwrap_or(0.0));
        self.decor_reach = if s.terrain { crate::decor::terrain_reach(s) } else { f32::MAX };
    }

    #[allow(clippy::too_many_arguments)]
    fn make_globals_bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        buf: &wgpu::Buffer,
        env: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        shadow: &wgpu::TextureView,
        shadow_sampler: &wgpu::Sampler,
        // dôme, sonde du ciel
        [sky, probe]: [&wgpu::TextureView; 2],
        // bruit 3D, échantillonneur qui répète
        (noise, repeat): (&wgpu::TextureView, &wgpu::Sampler),
        // densité des nuages
        cloud: &wgpu::TextureView,
        // planche des impacts et son échantillonneur
        (impact, impact_sampler): (&[wgpu::TextureView; 3], &wgpu::Sampler),
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(env) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(shadow) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(shadow_sampler) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(sky) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(probe) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(noise) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(repeat) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(cloud) },
                wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&impact[0]) },
                wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&impact[1]) },
                wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&impact[2]) },
                wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::Sampler(impact_sampler) },
            ],
        })
    }

    fn rebuild_globals_bind(&mut self) {
        self.globals_bind = Self::make_globals_bind(
            &self.device,
            &self.globals_layout,
            &self.globals_buf,
            &self.env_view,
            &self.env_sampler,
            &self.shadow_view,
            &self.shadow_sampler,
            [&self.sky_view, &self.probe_view],
            (&self.noise_view, &self.sky_repeat_sampler),
            &self.cloud_view,
            (&self.impact_views, &self.impact_sampler),
        );
    }

    /// Anticrénelage : 1 (aucun), 2, 4 ou 8 échantillons par pixel, ramené au plus grand nombre
    /// accepté par la carte. Les cibles se recréent d'elles-mêmes.
    pub fn set_msaa(&mut self, samples: u32) {
        let samples = self.sample_counts.iter().copied().filter(|&n| n <= samples.max(1)).max().unwrap_or(1);
        if samples == self.samples {
            return;
        }
        let groups = [&self.globals_layout, &self.actor_layout, &self.tex_layout];
        let p = Self::scene_pipelines(&self.device, &self.shader, groups, &self.line_layout, samples);
        self.mesh_pipeline = p.mesh;
        self.decor_pipeline = p.decor;
        self.ff_mesh_pipeline = p.ff_mesh;
        self.ff_decor_pipeline = p.ff_decor;
        self.field_mesh_pipeline = p.field_mesh;
        self.field_decor_pipeline = p.field_decor;
        self.field_layout = p.field_layout;
        self.water_mesh_pipeline = p.water_mesh;
        self.water_decor_pipeline = p.water_decor;
        self.swamp_pipelines = p.swamp;
        self.swamp_depth_pipelines = p.swamp_depth;
        self.first_depth_pipelines = p.first_depth;
        self.solid_pipelines = p.solid;
        self.line_depth_pipeline = p.line_depth;
        self.line_overlay_pipeline = p.line_overlay;
        self.ground_pipeline = p.ground;
        self.sky_pipeline = Self::sky_pipeline(&self.device, &self.sky_shader, &self.sky_layout, samples);
        self.sat_pipeline = Self::sat_pipeline(&self.device, &self.sky_shader, &self.sat_layout, samples);
        self.holo_pipeline = Self::holo_pipeline(&self.device, &self.holo_shader, &self.holo_layout, samples);
        self.particle_pipeline =
            Self::particle_pipeline(&self.device, &self.particle_shader, &self.particle_layout, samples, ["vs_particle", "fs_particle"]);
        self.glow_pipeline = Self::particle_pipeline(&self.device, &self.glow_shader, &self.glow_layout, samples, ["vs_glow", "fs_glow"]);
        self.fx.set_samples(&self.device, &self.globals_layout, samples);
        self.shot_fx.set_samples(&self.device, &self.globals_layout, samples);
        self.post.set_samples(&self.device, samples);
        self.velocity.set_samples(&self.device, samples);
        self.samples = samples;
    }

    /// Côté de la carte d'ombre (texels, borné à la limite du GPU).
    pub fn set_shadow_size(&mut self, size: u32) {
        let size = size.clamp(256, self.device.limits().max_texture_dimension_2d);
        if size == self.shadow_size {
            return;
        }
        (self.shadow_view, self.shadow_layers) = Self::make_shadow_maps(&self.device, size);
        self.shadow_size = size;
        self.far_shadow_drawn = None;
        self.rebuild_globals_bind();
    }

    /// Cartes d'ombre : [`SHADOW_LAYERS`] couches.
    fn make_shadow_maps(device: &wgpu::Device, size: u32) -> (wgpu::TextureView, [wgpu::TextureView; SHADOW_LAYERS]) {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: SHADOW_LAYERS as u32 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let all = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layers = std::array::from_fn(|i| {
            tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        (all, layers)
    }

    /// Qualité des textures : niveaux de mip ignorés (0 = pleine résolution, 1 = moitié…).
    pub fn set_texture_lod(&mut self, lod: f32) {
        if lod == self.texture_lod {
            return;
        }
        self.sampler = Self::material_sampler(&self.device, lod);
        self.clamp_sampler = Self::material_sampler_with(&self.device, lod, wgpu::AddressMode::ClampToEdge);
        self.texture_lod = lod;
        // les matériaux référencent l'échantillonneur
        self.materials.clear();
        self.leaf_binds.clear();
    }

    fn material_sampler(device: &wgpu::Device, lod: f32) -> wgpu::Sampler {
        Self::material_sampler_with(device, lod, wgpu::AddressMode::Repeat)
    }

    fn material_sampler_with(device: &wgpu::Device, lod: f32, mode: wgpu::AddressMode) -> wgpu::Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("diffuse"),
            address_mode_u: mode,
            address_mode_v: mode,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 16,
            lod_min_clamp: lod,
            ..Default::default()
        })
    }


    /// Active une ambiance (panorama du jeu) ou revient à l'éclairage studio (`None`).
    pub fn set_environment(&mut self, env: Option<&crate::environment::EnvMap>) {
        (self.env_view, self.env) = self.env_texture(env);
        self.rebuild_globals_bind();
    }

    /// Texture et paramètres d'un panorama (un texel noir sans lui).
    fn env_texture(&self, env: Option<&crate::environment::EnvMap>) -> (wgpu::TextureView, Option<GpuEnv>) {
        let Some(e) = env else {
            return (Self::make_texture(&self.device, &self.queue, 1, 1, &[vec![0, 0, 0, 255]], COLOR_FORMAT), None);
        };
        let format = if e.float { wgpu::TextureFormat::Rgba16Float } else { COLOR_FORMAT };
        (Self::make_texture(&self.device, &self.queue, e.width, e.height, &e.mips, format), Some(GpuEnv::of(e)))
    }

    /// Les deux sondes du ciel (voir `environment::from_sky`) en une texture à deux couches : le
    /// shader de la scène n'a plus de place pour une texture de plus. Noires sans ciel.
    fn probe_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        probes: Option<&(crate::environment::EnvMap, crate::environment::EnvMap)>,
    ) -> wgpu::TextureView {
        let Some((fog, light)) = probes else {
            return Self::make_texture_layers(device, queue, 1, 1, 2, true, &[vec![0; 8]], COLOR_FORMAT);
        };
        let mips: Vec<Vec<u8>> = fog.mips.iter().zip(&light.mips).map(|(a, b)| [a.as_slice(), b].concat()).collect();
        Self::make_texture_layers(device, queue, fog.width, fog.height, 2, true, &mips, wgpu::TextureFormat::Rgba16Float)
    }

    fn make_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        mips: &[Vec<u8>],
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        Self::make_texture_layers(device, queue, width, height, 1, false, mips, format)
    }

    /// Texture à `layers` couches (chaque niveau de `mips` les contient à la suite) ; `array` :
    /// vue en tableau de textures (cubemaps de détail).
    #[allow(clippy::too_many_arguments)]
    fn make_texture_layers(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        layers: u32,
        array: bool,
        mips: &[Vec<u8>],
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("material"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: layers },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // formats compressés : copie par blocs, sur la taille « physique » du niveau (arrondie au
        // bloc, pour les derniers mips de moins de 4 pixels)
        let (bw, bh) = format.block_dimensions();
        let block_bytes = format.block_copy_size(None).unwrap_or(4);
        let (mut w, mut h) = (width, height);
        for (level, data) in mips.iter().enumerate() {
            let (cols, rows) = (w.div_ceil(bw), h.div_ceil(bh));
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(cols * block_bytes), rows_per_image: Some(rows) },
                wgpu::Extent3d { width: cols * bw, height: rows * bh, depth_or_array_layers: layers },
            );
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        let dimension = if array { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 };
        tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(dimension), ..Default::default() })
    }

    /// Bind group d'un matériau ; une texture absente est remplacée par sa valeur par défaut.
    /// Le camouflage et la décalcomanie ne sont actifs que si leur texture est chargée.
    fn make_material(&self, mesh: &GpuMesh, camo: Option<&str>, decal: Option<&str>) -> wgpu::BindGroup {
        // (une texture à couches ne peut servir que de cubemap de détail)
        let flat = |n: &str| self.textures.get(n).filter(|_| !self.layered.contains(n));
        let get = |name: Option<&str>, default| name.and_then(flat).unwrap_or(default);
        let d = get(mesh.diffuse.as_deref(), &self.default_diffuse);
        let n_given = mesh.normal.as_deref().and_then(flat).is_some();
        let n = get(mesh.normal.as_deref(), &self.default_normal);
        // terrain : le détail du sol prend la place du `_S`, celui de la roche celle du camouflage
        let detail = |k: usize| mesh.detail.get(k).and_then(|d| self.textures.get(&d.0).map(|v| (v, d.1)));
        let (ground, rock) = (detail(0), detail(1));
        let s = ground.map(|g| g.0).unwrap_or_else(|| get(mesh.specular.as_deref(), &self.default_spec));
        let camo_view = camo.and_then(flat);
        let c = rock.map(|r| r.0).or(camo_view).unwrap_or(&self.default_camo);
        let decal_view = decal.and_then(flat);
        // détail répété : il faut le choix `_DS` et la cubemap (six motifs)
        let cube = mesh.detail_cube.as_deref().filter(|c| self.layered.contains(*c)).and_then(|c| self.textures.get(c));
        let select = mesh.detail_select.as_deref().and_then(flat);
        let (select, cube) = match (select, cube) {
            (Some(s), Some(c)) => (Some(s), Some(c)),
            _ => (None, None),
        };
        // terrain mélangé : carte de mélange (à la place du choix `_DS`) et tableaux des détails
        // d'écosystème (couleur à la place de la cubemap, relief en liaison 11)
        let layer = |n: &String| self.textures.get(n).filter(|_| self.layered.contains(n));
        let blend = match (mesh.terrain, mesh.blend.as_deref().and_then(flat), mesh.blend_layers.as_ref()) {
            (true, Some(b), Some([c, r])) => layer(c).zip(layer(r)).map(|(c, r)| (b, c, r)),
            _ => None,
        };
        let overlay = mesh.overlay.as_deref().and_then(flat);
        // la flore n'a pas de couleur superposée : son masque de teinte prend l'emplacement
        let tint_mask = mesh.tint_mask.as_deref().and_then(flat);
        let mut dv = decal_view.unwrap_or(&self.default_decal);
        let on = |v: Option<&wgpu::TextureView>| if v.is_some() { 1.0 } else { 0.0 };
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let surface = if mesh.water { 2.0 } else { flag(mesh.terrain) };
        let detail_params = [ground.map_or(1.0, |g| g.1), rock.map_or(1.0, |r| r.1), flag(ground.is_some()), flag(rock.is_some())];
        // camouflage : 2 si son motif est en niveaux de gris (dégradé calé sur la tenue)
        let camo_grey = camo.is_some_and(|n| self.grey.contains(&n.to_ascii_lowercase()));
        let params: [f32; 16] = [
            on(camo_view) * if camo_grey { 2.0 } else { 1.0 },
            on(decal_view),
            // (−1 : découpé, mais éclairé comme le reste du décor)
            if mesh.two_sided { -1.0 } else { flag(mesh.alpha_test) + flag(mesh.leaf && mesh.specular.as_deref().and_then(flat).is_some()) },
            surface,
            detail_params[0],
            detail_params[1],
            detail_params[2],
            detail_params[3],
            on(cube),
            // la couleur superposée suit le masque du relief (canal B) : il faut la carte
            if mesh.two_sided { 2.0 * on(overlay) } else { flag(overlay.is_some() && n_given) },
            // terrain : côtés où le détail s'estompe (bits, voir `forgelight::Mesh::terrain_edges`)
            mesh.detail_edges as f32,
            // masque de teinte de la flore (dans l'emplacement de la couleur superposée)
            flag(overlay.is_none() && tint_mask.is_some()),
            mesh.detail_repeat,
            flag(blend.is_some()),
            mesh.self_lit,
            0.0,
        ];
        let mut params: Vec<f32> = params.to_vec();
        // écosystèmes des tuiles : couches, côtés d'une répétition, contrastes du mélange, puis
        // bornes du spéculaire
        params.extend((0..20).map(|k| mesh.blend_ecos.get(k).map_or(-1.0, |e| e.layer as f32)));
        params.extend((0..20).map(|k| mesh.blend_ecos.get(k).map_or(1.0, |e| e.size)));
        params.extend((0..20).map(|k| mesh.blend_ecos.get(k).map_or(1.0, |e| e.blend_strength)));
        params.extend((0..20).flat_map(|k| mesh.blend_ecos.get(k).map_or([0.0, 1.0, 0.0, 1.0], |e| e.spec)));
        // eau des marais : rides (à la place du relief), tourbillons (du `_S`), relief des bulles
        // (du camouflage) et nappe d'algues (de la couleur superposée) ; `detail` : couleur de
        // l'eau, `extra` : textures présentes. La couleur reste la mousse des algues.
        let (mut n, mut s, mut c) = (n, s, c);
        let mut ov = overlay.or(tint_mask).unwrap_or(&self.default_camo);
        let mut sel = blend.map(|b| b.0).or(select).unwrap_or(&self.default_detail_select);
        if mesh.water {
            let bump1 = mesh.water_bump1.as_deref().and_then(flat);
            let bump2 = mesh.water_bump2.as_deref().and_then(flat);
            let foam_n = mesh.water_foam_n.as_deref().and_then(flat);
            let algae = mesh.water_overlay.as_deref().and_then(flat);
            let foam = mesh.diffuse.as_deref().and_then(flat).is_some();
            n = bump1.unwrap_or(&self.default_normal);
            s = bump2.unwrap_or(&self.default_normal);
            c = foam_n.unwrap_or(&self.default_normal);
            ov = algae.unwrap_or(&self.default_camo);
            // marais : relief des algues et bruit du jeu à la place des rides et des tourbillons, que son
            // shader ne lit pas
            let caustics_nm = mesh.water_caustics_nm.as_deref().and_then(flat);
            let algae_n = mesh.water_overlay_n.as_deref().and_then(flat);
            let mut swamp = false;
            if let (true, Some(an), Some(noise)) = (mesh.swamp && foam && foam_n.is_some() && algae.is_some() && caustics_nm.is_some(), algae_n, flat(forgelight::FORCEFIELD_DISTORTION_TEXTURE)) {
                n = an;
                s = noise;
                swamp = true;
            }
            let [r, g, b] = mesh.water_tint;
            params[4..12].copy_from_slice(&[r, g, b, 0.0, on(bump1), on(bump2), on(foam_n), flag(swamp)]);
            // réglages du jeu (couleur sous l'eau, caustiques, écume) ; caustiques à la place de
            // la décalcomanie
            let caustics = mesh.water_caustics.as_deref().and_then(flat);
            params[16..28].copy_from_slice(&mesh.water_k);
            params[16 + 3] = on(caustics);
            params[16 + 7] = flag(foam);
            if let Some(c) = caustics {
                dv = c;
            }
            // relief des caustiques (réfraction) à la place du choix `_DS`
            if let Some(c) = caustics_nm {
                sel = c;
            }
            // eau récente : son troisième relief à la place de celui des bulles. Une texture chargée
            // en sRGB (selon son nom) est signalée (bits 1, 2, 4), le shader la relit en valeurs
            // brutes ; sans texture, relief plat.
            if let Some(k) = &mesh.recent_water {
                let bump3 = mesh.water_bump3.as_deref().and_then(flat);
                c = bump3.unwrap_or(&self.default_normal);
                params[7] = 1.0;
                params[16..52].copy_from_slice(k);
                let mut srgb = 0.0;
                for (i, (name, view)) in [(&mesh.water_bump1, bump1), (&mesh.water_bump2, bump2), (&mesh.water_bump3, bump3)].into_iter().enumerate() {
                    match view {
                        Some(_) => srgb += flag(name.as_deref().is_some_and(|n| !is_linear_texture(n))) * (1 << i) as f32,
                        None => params[16 + i * 4 + 3] = 0.0,
                    }
                }
                params[16 + 19] = srgb;
                params[16 + 18] *= flag(foam);
            }
        }
        // champ de force du jeu : `detail` porte sa couleur, `eco_layer` ses réglages
        if let Some(ff) = &mesh.ff {
            params[4..8].copy_from_slice(&ff.color);
            params[15] = ff.kind as u8 as f32;
            params[16..56].copy_from_slice(ff.k.as_flattened());
            if ff.kind == FieldKind::Hologram {
                params[16 + 18] = flag(n_given);
                // motif chargé en sRGB : le shader le relit en valeurs brutes
                params[16 + 19] = flag(mesh.diffuse.as_deref().is_some_and(|n| !is_linear_texture(n)));
                // bruit du scintillement à la place de la couleur superposée (le relief de détail
                // garde son choix `_DS`)
                match flat(forgelight::FORCEFIELD_DISTORTION_TEXTURE) {
                    Some(v) => ov = v,
                    None => ov = &self.default_camo,
                }
            }
            if ff.kind == FieldKind::Shield {
                params[16 + 11] = on(mesh.diffuse.as_deref().and_then(flat));
                // bruit de la distorsion à la place du choix `_DS`
                if let Some(v) = flat(forgelight::FORCEFIELD_DISTORTION_TEXTURE) {
                    sel = v;
                    params[16 + 15] = 1.0;
                }
            }
        }
        // armure Auraxium : sa table de couleur à la place de la couleur superposée, ses réglages
        // dans `eco_layer` (le décor seul s'en sert)
        if let (Some(k), Some(v)) = (&mesh.aur_k, mesh.aur_lookup.as_deref().and_then(flat)) {
            ov = v;
            params[9] = 0.0;
            params[11] = 0.0;
            params[16..36].copy_from_slice(k);
        }
        if let Some(k) = mesh.flora.as_ref().or(mesh.foliage.as_ref()) {
            params[36..44].copy_from_slice(k);
        }
        if let Some(k) = &mesh.glow_bands {
            params[15] = 2.0;
            params[16..36].copy_from_slice(k.as_flattened());
        }
        // salles et mobilier : leur propre règle de détail, dose dans `detail.z` ; `detail.y` dit si
        // le choix `_DM` a été chargé en sRGB
        if let (Some(k), true) = (mesh.detail_dose, cube.is_some()) {
            params[5] = flag(mesh.detail_select.as_deref().is_some_and(|n| !is_linear_texture(n)));
            params[6] = k;
            params[8] = 2.0;
        }
        // structures du jeu : genre dans `detail.w` (2 : `Structure`, 3 : `StructureBlend`),
        // détail présent dans `detail.z`, réglages dans `eco_size` ; le détail répété et la
        // couleur superposée génériques sont coupés. Textures : `TilingOverlay` à la place du
        // camouflage ; `Overlay2` (`Structure`) ou `SpecB` à la place de la couleur superposée ;
        // `DiffuseB` à la place de la décalcomanie ; `BlendMask` en liaison 12. Une texture
        // chargée en sRGB (selon son nom) est signalée, le shader la relit en valeurs brutes.
        let mut blend_mask = &self.default_neutral;
        if let Some(st) = &mesh.structure {
            let srgb = |n: &Option<String>| n.as_deref().filter(|n| flat(n).is_some()).map_or(0.0, |n| flag(!is_linear_texture(n)));
            let view = |n: &Option<String>| n.as_deref().and_then(flat);
            let mut k = st.k;
            k[3] = srgb(&mesh.detail_select);
            k[6] = srgb(&st.tiling_overlay);
            k[7] = srgb(&st.overlay2) + srgb(&st.tiling_tint);
            if st.kind == 2 {
                k[19] = srgb(&st.blend_mask);
            }
            // `StructureTint` sans texture de teinte : pas de teinte
            if st.kind == 3 && view(&st.tiling_tint).is_none() {
                k[4] = 0.0;
            }
            params[6] = on(cube);
            params[7] = st.kind as f32 + 1.0;
            params[8] = 0.0;
            params[9] = 0.0;
            params[12] = st.detail_freq;
            params[36..56].copy_from_slice(&k);
            c = view(&st.tiling_overlay).unwrap_or(&self.default_neutral);
            match st.kind {
                2 => {
                    ov = view(&st.spec_b).unwrap_or(&self.default_spec);
                    dv = view(&st.diffuse_b).unwrap_or(&self.default_diffuse);
                    blend_mask = view(&st.blend_mask).unwrap_or(&self.default_neutral);
                }
                3 => ov = view(&st.tiling_tint).unwrap_or(&self.default_neutral),
                _ => ov = view(&st.overlay2).unwrap_or(&self.default_neutral),
            }
        }
        // chenilles : défilement par mètre parcouru (`motion`) ; relief et `_S` chargés en sRGB à cause
        // de leur nom (l'eau, le terrain, la lave et les matières lumineuses y rangent autre chose)
        let plain = !mesh.water && !mesh.terrain && !mesh.lava && mesh.ff.is_none() && mesh.glow_bands.is_none();
        let srgb = |n: &Option<String>| flag(plain && n.as_deref().is_some_and(|n| flat(n).is_some() && !is_linear_texture(n)));
        // (sans relief chargé, le bleu de sa valeur par défaut allumerait la plante)
        params.extend([mesh.tread, srgb(&mesh.normal), srgb(&mesh.specular), flag(mesh.leaf && n_given)]);
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("material"),
            contents: bytemuck::cast_slice(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.tex_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(d) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(n) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(s) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(c) },
                wgpu::BindGroupEntry { binding: 5, resource: buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(dv) },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(sel),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(blend.map(|b| b.1).or(cube).unwrap_or(&self.default_detail_cube)),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(blend.map(|b| b.2).unwrap_or(&self.default_detail_cube)),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(ov),
                },
                wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(blend_mask) },
                // couleur et relief propres au maillage : chaque quart de terrain a sa texture, qui
                // ne boucle pas (sinon son bord opposé déborde et dessine les carrés)
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::Sampler(if mesh.terrain { &self.clamp_sampler } else { &self.sampler }),
                },
            ],
        })
    }

    /// Noms (en minuscules) des textures déjà envoyées au GPU.
    pub fn texture_names(&self) -> std::collections::HashSet<String> {
        self.textures.keys().cloned().collect()
    }

    /// Planche des impacts du jeu : couleur (sRGB), relief et `_G` (valeurs brutes).
    pub fn set_impact_sheet(&mut self, [c, n, g]: [&dds::Image; 3]) {
        let (Some(c), Some(n), Some(g)) =
            (self.gpu_texture("DecalSheet_C.dds", c, false), self.gpu_texture("DecalSheet_N.dds", n, true), self.gpu_texture("DecalSheet_G.dds", g, true))
        else {
            return;
        };
        self.impact_views = [c, n, g];
        self.rebuild_globals_bind();
    }

    pub fn has_texture(&self, name: &str) -> bool {
        self.textures.contains_key(&name.to_ascii_lowercase())
    }

    pub fn upload_texture(&mut self, name: &str, img: &dds::Image) {
        let Some(view) = self.gpu_texture(name, img, is_linear_texture(name)) else { return };
        let key = name.to_ascii_lowercase();
        if img.layers > 1 {
            self.layered.insert(key.clone());
        } else {
            self.layered.remove(&key);
        }
        if img.layers == 1 && is_greyscale(img) {
            self.grey.insert(key.clone());
        } else {
            self.grey.remove(&key);
        }
        self.textures.insert(key, view);
        // les matériaux qui attendaient cette texture seront recréés
        self.materials.clear();
        self.leaf_binds.clear();
    }

    /// Textures des feuillages du décor pour la passe d'ombre.
    fn prepare_leaf_binds(&mut self) {
        let Some(d) = &self.decor else { return };
        for b in d.batches.iter().filter(|b| b.shadow) {
            let Some(model) = self.models.get(&b.asset) else { continue };
            for t in model.meshes.iter().filter(|m| m.alpha_test).filter_map(|m| m.diffuse.as_ref()) {
                if self.leaf_binds.contains_key(t) || self.layered.contains(t) {
                    continue;
                }
                let Some(view) = self.textures.get(t) else { continue };
                let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shadow leaf"),
                    layout: &self.leaf_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                });
                self.leaf_binds.insert(t.clone(), bind);
            }
        }
    }

    /// Texture envoyée au GPU ; `linear` : valeurs brutes, sinon couleurs sRGB.
    fn gpu_texture(&self, name: &str, img: &dds::Image, linear: bool) -> Option<wgpu::TextureView> {
        // blocs BC envoyés tels quels si le GPU sait les lire, sinon décompressés
        let format = match (img.encoding, self.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC)) {
            (dds::Encoding::Rgba8, _) | (_, false) => None,
            (dds::Encoding::Bc1, true) => Some(if linear { wgpu::TextureFormat::Bc1RgbaUnorm } else { wgpu::TextureFormat::Bc1RgbaUnormSrgb }),
            (dds::Encoding::Bc2, true) => Some(if linear { wgpu::TextureFormat::Bc2RgbaUnorm } else { wgpu::TextureFormat::Bc2RgbaUnormSrgb }),
            (dds::Encoding::Bc3, true) => Some(if linear { wgpu::TextureFormat::Bc3RgbaUnorm } else { wgpu::TextureFormat::Bc3RgbaUnormSrgb }),
            (dds::Encoding::Bc7, true) => Some(if linear { wgpu::TextureFormat::Bc7RgbaUnorm } else { wgpu::TextureFormat::Bc7RgbaUnormSrgb }),
        };
        let decoded;
        let (img, format) = match format {
            Some(f) => (img, f),
            None if img.encoding != dds::Encoding::Rgba8 => match img.to_rgba() {
                Ok(mut d) => {
                    // décompressée, elle prend 4 à 8 fois plus de place
                    crate::decor::limit_mips(&mut d, crate::decor::MAX_TEXTURE);
                    decoded = d;
                    (&decoded, if linear { DATA_FORMAT } else { COLOR_FORMAT })
                }
                Err(e) => {
                    eprintln!("texture {name} : {e:#}");
                    return None;
                }
            },
            None => (img, if linear { DATA_FORMAT } else { COLOR_FORMAT }),
        };
        // niveaux de mip valides uniquement (taille cohérente)
        let mut mips = Vec::new();
        let (mut w, mut h) = (img.width, img.height);
        for m in &img.mips {
            if m.len() != img.encoding.level_size(w, h) * img.layers as usize {
                break;
            }
            mips.push(m.clone());
            if w == 1 && h == 1 {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        if mips.is_empty() {
            return None;
        }
        Some(Self::make_texture_layers(&self.device, &self.queue, img.width, img.height, img.layers, img.layers > 1, &mips, format))
    }

    pub fn has_model(&self, asset: &str) -> bool {
        self.models.contains_key(asset)
    }

    pub fn upload_model(&mut self, asset: &str, model: &forgelight::Model) {
        let skinned = !model.skeleton.bones.is_empty();
        let meshes = model
            .meshes
            .iter()
            .filter(|m| !m.indices.is_empty() && !m.vertices.is_empty() && !is_hidden(m))
            .map(|m| {
                // `AdditiveGlow` et `Glow` : leurs trois textures prennent la place de la couleur, du relief et
                // du `_S`
                let glow = m.glow_textures();
                let tex = [&m.diffuse, &m.normal_map, &m.specular];
                let [diffuse, normal, specular] = std::array::from_fn(|k| glow[k].or(tex[k].as_ref()).map(|t| t.to_ascii_lowercase()));
                let order = draw_order(m, skinned);
                GpuMesh {
                    vbuf: self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("vertices"),
                        contents: bytemuck::cast_slice(&wind_vertices(m)),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    ibuf: self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("indices"),
                        contents: bytemuck::cast_slice(&order),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                    index_count: m.indices.len() as u32,
                    vel_first: (order.len() - m.indices.len()) as u32,
                    diffuse,
                    normal,
                    specular,
                    camo_default: m.camo.as_ref().map(|t| t.to_ascii_lowercase()),
                    accepts_camo: m.accepts_camo(),
                    decal_default: m
                        .decal
                        .as_ref()
                        .filter(|t| !crate::decal::is_blank(t))
                        .map(|t| t.to_ascii_lowercase()),
                    accepts_decal: m.accepts_decal(),
                    material: [&m.diffuse, &m.normal_map, &m.specular]
                        .map(|t| t.as_deref().unwrap_or("").to_ascii_lowercase())
                        .join("|")
                        + if is_alpha_tested(&m.material_definition) { "|a" } else { "" }
                        + if is_leaf(&m.material_definition) { "|l" } else { "" }
                        + if m.material_definition.eq_ignore_ascii_case("Lava") { "|lv" } else { "" }
                        + &m.two_sided_overlay().map_or(String::new(), |t| format!("|ts{}", t.to_ascii_lowercase()))
                        + if m.material_definition == "Terrain" { "|t" } else { "" }
                        + if is_water(&m.material_definition) { "|w" } else { "" }
                        + &glow.iter().flatten().map(|t| format!("|{}", t.to_ascii_lowercase())).collect::<String>()
                        + &glow_params(m).map_or(String::new(), |k| format!("|gl{k:?}"))
                        + &ForceField::of(m).map_or(String::new(), |f| format!("|ff{f:?}"))
                        + &if self_lit_gain(&m.material_definition) > 0.0 { format!("|sl{}", self_lit_gain(&m.material_definition)) } else { String::new() }
                        + &m.terrain_detail.iter().map(|d| format!("|{}", d.0.to_ascii_lowercase())).collect::<String>()
                        + &if m.terrain_edges != 0 { format!("|e{}", m.terrain_edges) } else { String::new() }
                        + &m.terrain_blend.as_ref().map_or(String::new(), |t| format!("|{}", t.to_ascii_lowercase()))
                        + &m.terrain_layers.as_ref().map_or(String::new(), |l| format!("|{}", l[0].to_ascii_lowercase()))
                        + &[slot::DETAIL_SELECT, slot::DETAIL, slot::OVERLAY]
                            .map(|s| m.slot_texture(s).map_or(String::new(), |t| format!("|{}", t.to_ascii_lowercase())))
                            .concat()
                        + &format!("|r{}", m.detail_repeat)
                        + &m.bump_detail().map_or(String::new(), |(cube, k)| format!("|b{k}{}", cube.to_ascii_lowercase()))
                        + &if m.tread != 0.0 { format!("|tr{}", m.tread) } else { String::new() }
                        + &structure_params(m).map_or(String::new(), |st| format!("|st{st:?}"))
                        + &flora_params(m).map_or(String::new(), |k| format!("|fl{k:?}"))
                        + &foliage_params(m).map_or(String::new(), |k| format!("|fo{k:?}"))
                        + &m.water_textures().map(|t| format!("|{}", t.to_ascii_lowercase())).collect::<String>(),
                    alpha_test: is_alpha_tested(&m.material_definition),
                    two_sided: m.is_two_sided(),
                    lava: m.material_definition.eq_ignore_ascii_case("Lava"),
                    leaf: is_leaf(&m.material_definition),
                    terrain: m.material_definition == "Terrain",
                    water: is_water(&m.material_definition),
                    ff: ForceField::of(m),
                    self_lit: self_lit_gain(&m.material_definition),
                    glow_bands: glow_params(m),
                    detail: m.terrain_detail.iter().map(|(t, s)| (t.to_ascii_lowercase(), *s)).collect(),
                    detail_edges: m.terrain_edges,
                    blend: m.terrain_blend.as_ref().map(|t| t.to_ascii_lowercase()),
                    blend_layers: m.terrain_layers.as_ref().map(|l| l.clone().map(|t| t.to_ascii_lowercase())),
                    blend_ecos: m.terrain_ecos.clone(),
                    detail_select: m.slot_texture(slot::DETAIL_SELECT).map(|t| t.to_ascii_lowercase()),
                    detail_cube: m
                        .bump_detail()
                        .map(|b| b.0)
                        .or(m.slot_texture(slot::DETAIL).filter(|_| !m.is_two_sided()).map(String::as_str))
                        .map(str::to_ascii_lowercase),
                    detail_repeat: m.detail_repeat,
                    detail_dose: m.bump_detail().map(|b| b.1),
                    // gris moyen : sans effet
                    overlay: m.slot_texture(slot::OVERLAY).or(m.two_sided_overlay()).filter(|t| !t.eq_ignore_ascii_case("grey.dds")).map(|t| t.to_ascii_lowercase()),
                    tint_mask: m.slot_texture(slot::TINT_MASK).map(|t| t.to_ascii_lowercase()),
                    water_bump1: water_slot(m, slot::WATER_BUMP1),
                    water_bump2: water_slot(m, slot::WATER_BUMP2),
                    water_foam_n: water_slot(m, slot::WATER_FOAM_NORMAL),
                    water_overlay: water_slot(m, slot::WATER_OVERLAY),
                    water_overlay_n: water_slot(m, slot::WATER_OVERLAY_NM),
                    swamp: m.is_swamp_water(),
                    water_tint: recent_water_tint(m).unwrap_or_else(|| water_color(m.water_tint)),
                    water_caustics: water_slot(m, slot::WATER_CAUSTICS),
                    water_caustics_nm: water_slot(m, slot::WATER_CAUSTICS_NM),
                    water_k: water_params(m),
                    water_bump3: water_slot(m, slot::WATER_BUMP3),
                    recent_water: recent_water_params(m),
                    aur_lookup: m.aur_lookup().map(|t| t.to_ascii_lowercase()),
                    aur_k: aur_params(m),
                    structure: structure_params(m),
                    flora: flora_params(m),
                    foliage: foliage_params(m),
                    tread: m.tread,
                }
            })
            .collect();
        let mut reach = crate::cull::Reach::default();
        for m in model.meshes.iter().filter(|m| !m.indices.is_empty() && !m.vertices.is_empty() && !is_hidden(m)) {
            // (nappe de brouillard : `fog_lift` du shader)
            let lift = if ForceField::of(m).is_some_and(|f| f.kind == FieldKind::GroundFog) { 1.0 } else { 0.0 };
            reach.add(&wind_vertices(m), lift);
        }
        let bind_bones = model.skeleton.bones.iter().map(|b| b.bind_world.w_axis.truncate()).collect();
        self.models
            .insert(asset.to_string(), GpuModel {
                meshes,
                glow: crate::particles::glow_of(&model.effects),
                bind_bones,
                bounds: (model.bounds_min, model.bounds_max),
                reach,
            });
    }

    pub fn forget_actor(&mut self, id: u64) {
        self.actors.remove(&id);
    }

    /// Remplace le décor. Les modèles des instances doivent avoir été envoyés par
    /// [`Self::upload_model`] ; les instances sans modèle sont ignorées au dessin.
    /// `ground` : hauteur du jeu ramenée à y = 0 dans ces matrices (voir [`Self::set_decor_ground`]).
    /// Lumières placées du décor (lampes, projecteurs).
    pub fn set_decor_sway(&mut self, sway: Option<crate::sky::Sway>) {
        self.decor_sway = sway;
    }

    /// Balancement des plantes pour le shader (voir `sway_offset`) : celui de la carte, dans la
    /// direction et à la force du vent des particules (menu Décor > Particules ; force 0 : plantes
    /// immobiles), au temps de la timeline. Nul sans décor affiché.
    fn sway_uniform(&self) -> ([f32; 4], [f32; 4]) {
        let Some(s) = self.decor_sway.filter(|_| self.decor_active()) else { return ([0.0; 4], [0.0; 4]) };
        let p = &self.particle_settings;
        // `Dir` du jeu : 180° sur toutes les cartes, qui pousse les plantes vers +X, comme le vent
        // des particules à 0° ; la direction réglée tourne les deux ensemble
        let dir = (p.wind_dir + s.dir).to_radians();
        let spacing = s.spacing.max(1.0);
        let t = self.particle_time.max(0.0) as f64;
        // bruit périodique : défilement ramené à une période
        let run = |v: f64| (v * t).rem_euclid(1.0) as f32;
        let speed = (s.speed / spacing) as f64;
        (
            [run(dir.cos() as f64 * speed), run(s.boil as f64), run(dir.sin() as f64 * speed), s.strength * p.wind.max(0.0) * SWAY_GAIN],
            [spacing, s.wavefront, dir, s.smoothing.max(0.0)],
        )
    }

    /// Lumières de la carte, et lampes approchées des bâtons lumineux (voir `decor::load`).
    pub fn set_decor_lights(&mut self, lights: &[DecorLight], sticks: &[DecorLight]) {
        self.decor_lights = lights.to_vec();
        self.stick_lights = sticks.to_vec();
    }

    /// Effets animés du décor. À appeler après [`Self::set_decor`], qui les retire, une fois les
    /// modèles envoyés.
    pub fn set_effects(&mut self, fx: &crate::fx::Effects) {
        let (textures, white) = self.effect_textures(fx);
        self.fx.set(&self.device, fx, &textures, &white);
        self.fx_lights = fx.lights.clone();
        self.fx_decor = self.build_decor(&fx.instances);
    }

    /// Textures des effets par (nom, données), et la blanche qui remplace celles qui manquent.
    fn effect_textures(&self, fx: &crate::fx::Effects) -> (HashMap<(String, bool), wgpu::TextureView>, wgpu::TextureView) {
        let textures = fx
            .textures
            .iter()
            .filter_map(|(n, data, img)| Some(((n.clone(), *data), self.gpu_texture(n, img, *data)?)))
            .collect();
        (textures, Self::make_texture(&self.device, &self.queue, 1, 1, &[vec![255; 4]], DATA_FORMAT))
    }

    /// Effets des armes de la scène (voir [`crate::gunfire::Arsenal`]).
    pub fn set_shot_effects(&mut self, fx: &crate::fx::Effects) {
        let (textures, white) = self.effect_textures(fx);
        self.shot_fx.set(&self.device, fx, &textures, &white);
    }

    /// Tirs de l'image à rendre : effets, lumières et trous de balles.
    pub fn set_shots(&mut self, fired: crate::gunfire::Fired, catalog: &crate::impacts::Catalog) {
        self.shot_fx.place(&fired.effects);
        self.shot_lights = fired.lights;
        self.shot_marks = match fired.marks.first() {
            Some(m) => crate::impacts::drawn(&fired.marks, &m.zone, catalog),
            None => Vec::new(),
        };
    }

    /// Les effets du décor sont-ils dessinés à cette image ?
    fn effects_active(&self) -> bool {
        self.effects_on && self.decor_active()
    }

    /// Les lumières du décor prêtes pour le shader : celles dont la portée touche le champ de la
    /// caméra, les plus proches d'abord (au plus [`MAX_LIGHTS`]). Une lumière compte d'après la
    /// distance de la caméra au bord de sa portée ; près de la limite de la liste, elle s'atténue
    /// en fondu ([`LIGHT_FADE`]) pour entrer et sortir sans saut quand la caméra bouge.
    /// `glows` : objets à lueur ajoutés à la scène (voir [`Self::glow_objects`]), qui éclairent aussi autour
    /// d'eux (bulbes des marais), avec l'intensité des zones émissives.
    fn light_uniform(&self, eye: Vec3, view_proj: Mat4, glows: &[(usize, Vec3, f32)]) -> (usize, [[f32; 4]; MAX_LIGHTS * 3]) {
        let mut out = [[0.0; 4]; MAX_LIGHTS * 3];
        let k_glow = LIGHT_STRENGTH * self.emissive.max(0.0);
        // décor relevé ou abaissé (« sol à ») : les lumières suivent
        let lift = Vec3::new(0.0, self.decor_base_ground - self.decor_ground, 0.0);
        // plans du champ (gauche, droite, bas, haut, devant la caméra), tirés de la projection
        let m = view_proj.transpose();
        let planes = [m.w_axis + m.x_axis, m.w_axis - m.x_axis, m.w_axis + m.y_axis, m.w_axis - m.y_axis, m.w_axis]
            .map(|p| p / p.truncate().length().max(1e-6));
        let visible = |c: Vec3, r: f32| planes.iter().all(|p| p.truncate().dot(c) + p.w > -r);
        // lumières dans le repère du studio, couleur × force
        let mut all: Vec<DecorLight> = Vec::new();
        if self.decor_lights_on && self.decor_active() && self.decor_lights_strength > 0.0 {
            let more = if self.effects_on { &self.fx_lights } else { &self.stick_lights };
            // radiances du jeu, ramenées à l'échelle du studio
            let k = PLACED_LIGHT * self.lamp_gains.map_or(1.0, |k| k[0]) * self.decor_lights_strength.max(0.0) / crate::sky::SUN_REFERENCE;
            all.extend(self.decor_lights.iter().chain(more).map(|l| DecorLight { pos: l.pos + lift, color: l.color * k, ..*l }));
        }
        // éclairs des tirs : dans le repère du studio, avec ou sans décor (pas de renfort de nuit :
        // ils brûleraient ce qui est près du canon)
        let k_shot = 1.0 / crate::sky::SUN_REFERENCE;
        all.extend(self.shot_lights.iter().filter(|_| !self.shots_hidden).map(|l| DecorLight { color: l.color * k_shot, ..*l }));
        if k_glow > 0.0 {
            all.extend(glows.iter().filter_map(|&(g, pos, scale)| {
                let l = crate::particles::GLOWS[g].light?;
                let color = Vec3::from(l.color.map(|c| crate::sky::srgb_to_linear(c as f32))) * l.intensity * k_glow;
                Some(DecorLight { pos: pos + Vec3::Y * (l.height * scale), range: l.range * scale.max(0.1), color, spot: None, game_law: None, placed: false })
            }));
        }
        let mut near: Vec<(f32, &DecorLight)> = all
            .iter()
            .filter(|l| visible(l.pos, l.range))
            .map(|l| ((l.pos - eye).length() - l.range, l))
            .collect();
        let n = near.len().min(MAX_LIGHTS);
        if n == 0 {
            return (0, out);
        }
        // seuil : la première lumière laissée de côté (aucune : pas de fondu)
        let cutoff = if near.len() > MAX_LIGHTS {
            near.select_nth_unstable_by(MAX_LIGHTS, |a, b| a.0.total_cmp(&b.0));
            near[MAX_LIGHTS].0
        } else {
            f32::INFINITY
        };
        for (i, (prio, l)) in near[..n].iter().enumerate() {
            let fade = ((cutoff - prio) / LIGHT_FADE).clamp(0.0, 1.0);
            let p = l.pos;
            let c = l.color * fade;
            let (dir, ci, co) = l.spot.unwrap_or((Vec3::NEG_Y, -2.0, -2.0));
            // portée négative : loi du jeu (voir `decor_lamps`)
            let (range, dir) = match l.game_law {
                Some(power) => (if l.placed { -l.range - 4096.0 } else { -l.range }, dir * power),
                None => (l.range, dir),
            };
            out[i * 3] = [p.x, p.y, p.z, range];
            out[i * 3 + 1] = [c.x, c.y, c.z, ci];
            out[i * 3 + 2] = [dir.x, dir.y, dir.z, co];
        }
        (n, out)
    }

    /// Lueurs des objets pour cette image : objets du décor et acteurs de la scène qui jouent un
    /// effet de [`crate::particles::GLOWS`] (`glows`, voir [`Self::glow_objects`]), dans le champ et
    /// à portée, les plus proches d'abord. Elles suivent l'intensité des zones émissives. Renvoie
    /// le nombre de particules à dessiner par effet.
    /// Objets qui jouent une lueur dans cette image : ceux du décor (s'il est affiché) et les
    /// acteurs de la scène ; effet, position (repère du studio), échelle. Vide quand les zones
    /// émissives sont éteintes.
    fn glow_objects(&self, items: &[DrawItem]) -> Vec<(usize, Vec3, f32)> {
        let mut out = Vec::new();
        if self.emissive <= 0.0 {
            return out;
        }
        if self.decor_active() {
            // décor relevé ou abaissé (« sol à ») : les lueurs suivent
            let lift = Vec3::new(0.0, self.decor_base_ground - self.decor_ground, 0.0);
            out.extend(self.decor_glows.iter().map(|&(g, pos, scale)| (g, pos + lift, scale)));
        }
        for it in items {
            let Some(g) = self.models.get(&it.asset).and_then(|m| m.glow) else { continue };
            let Some(w) = it.skin.first() else { continue };
            out.push((g, w.w_axis.truncate(), w.x_axis.truncate().length()));
        }
        out
    }

    fn update_glows(&mut self, eye: Vec3, view_proj: Mat4, glows: &[(usize, Vec3, f32)], width: u32, height: u32) -> Vec<u32> {
        use crate::particles::GLOWS;
        let strength = self.emissive.max(0.0);
        let mut found: Vec<Vec<(f32, [f32; 4])>> = vec![Vec::new(); GLOWS.len()];
        let m = view_proj.transpose();
        let planes = [m.w_axis + m.x_axis, m.w_axis - m.x_axis, m.w_axis + m.y_axis, m.w_axis - m.y_axis, m.w_axis]
            .map(|p| p / p.truncate().length().max(1e-6));
        for &(g, pos, scale) in glows {
            let d = (pos - eye).length();
            // marge : disque, orbites et montée des particules (quelques mètres)
            let r = 6.0 * scale.max(0.1);
            if d - r > GLOWS[g].distance || !planes.iter().all(|p| p.truncate().dot(pos) + p.w > -r) {
                continue;
            }
            found[g].push((d, [pos.x, pos.y, pos.z, scale]));
        }
        let mut counts = Vec::with_capacity(GLOWS.len());
        for (i, (def, mut list)) in GLOWS.iter().zip(found).enumerate() {
            if list.len() > MAX_GLOW_OBJECTS {
                list.select_nth_unstable_by(MAX_GLOW_OBJECTS, |a, b| a.0.total_cmp(&b.0));
                list.truncate(MAX_GLOW_OBJECTS);
            }
            if list.is_empty() {
                counts.push(0);
                continue;
            }
            if list.len() > self.glows[i].cap {
                self.glows[i] = GpuGlow::new(&self.device, &self.glow_bind_layout, list.len().next_power_of_two());
            }
            let anchors: Vec<[f32; 4]> = list.iter().map(|a| a.1).collect();
            let lin = |c: [f32; 4]| {
                let l = |v: f32| crate::sky::srgb_to_linear(v * 255.0);
                [l(c[0]), l(c[1]), l(c[2]), c[3]]
            };
            let u = GlowUniform {
                spawn: [def.radius, def.height, def.rise[0], def.rise[1]],
                life: [def.life[0], def.life[1], self.particle_time.max(0.0), def.count as f32],
                orbit: [def.orbit[0], def.orbit[1], def.orbit[2].to_radians(), def.glow * strength],
                size: [def.size[0], def.size[1], width as f32, height as f32],
                scale: [def.scale[0], def.scale[1], def.scale[2], def.distance],
                c0: lin(def.colors[0]),
                c1: lin(def.colors[1]),
                c2: lin(def.colors[2]),
                extra: [def.duty, def.grow[0], def.grow[1], def.grow[2]],
            };
            self.queue.write_buffer(&self.glows[i].anchors, 0, bytemuck::cast_slice(&anchors));
            self.queue.write_buffer(&self.glows[i].uniform, 0, bytemuck::bytes_of(&u));
            counts.push(anchors.len() as u32 * def.count);
        }
        counts
    }

    pub fn set_decor(&mut self, instances: &[DecorInstance], ground: f32) {
        self.decor_serial += 1;
        self.decor_base_ground = ground;
        self.decor_ground = ground;
        self.decor_glows = instances
            .iter()
            .filter_map(|i| {
                let g = self.models.get(&i.asset)?.glow?;
                Some((g, i.matrix.w_axis.truncate(), i.matrix.x_axis.truncate().length()))
            })
            .collect();
        self.decor = self.build_decor(instances);
        self.flora = None;
        self.fx_decor = None;
        self.fx_lights.clear();
        self.fx.clear();
    }

    /// Balises lumineuses du décor (voir [`crate::particles::BEACON`]) : position dans le repère de
    /// [`Self::set_decor`] et échelle (côté / [`crate::particles::BEACON_SIZE`]). À appeler après
    /// [`Self::set_decor`], qui les retire.
    pub fn add_decor_beacons(&mut self, beacons: &[(Vec3, f32)]) {
        self.decor_glows.extend(beacons.iter().map(|&(p, s)| (crate::particles::BEACON, p, s)));
    }

    /// Remplace la flore du sol (instances dans le repère de [`Self::set_decor`]) ; elle suit le
    /// relèvement du sol du décor.
    pub fn set_flora(&mut self, instances: &[DecorInstance]) {
        self.flora = self.build_decor(instances);
        let lift = self.decor_base_ground - self.decor_ground;
        if let Some(f) = self.flora.as_mut() {
            Self::lift_decor(&self.queue, f, lift);
        }
    }

    fn build_decor(&self, instances: &[DecorInstance]) -> Option<GpuDecor> {
        if instances.is_empty() {
            return None;
        }
        let mut order: Vec<usize> = (0..instances.len()).collect();
        order.sort_by(|&a, &b| {
            (&instances[a].asset, instances[a].cast_shadow).cmp(&(&instances[b].asset, instances[b].cast_shadow))
        });
        let mut mats: Vec<[[f32; 4]; 4]> = Vec::with_capacity(order.len());
        let mut batches: Vec<DecorBatch> = Vec::new();
        let mut boxes = Vec::with_capacity(order.len());
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for &i in &order {
            let it = &instances[i];
            let same = batches.last().is_some_and(|b| b.asset == it.asset && b.shadow == it.cast_shadow);
            if !same {
                let blend = self.models.get(&it.asset).is_none_or(|m| m.meshes.iter().any(|m| m.translucent() || m.water));
                batches.push(DecorBatch { asset: it.asset.clone(), first: mats.len() as u32, count: 0, shadow: it.cast_shadow, seen: 0..0, seen_blend: 0..0, blend });
            }
            batches.last_mut().unwrap().count += 1;
            let mut m = it.matrix.to_cols_array_2d();
            if let Some(t) = it.tint {
                // (une teinte noire vaudrait « aucune » : on la garde juste au-dessus de 0)
                for k in 0..3 {
                    m[k][3] = t[k].max(1e-4);
                }
            }
            mats.push(m);
            boxes.push(crate::cull::Bounds::new(self.models.get(&it.asset).map(|m| &m.reach), &it.matrix, it.tint.is_some()));
            if let Some(m) = self.models.get(&it.asset) {
                let (blo, bhi) = m.bounds;
                for k in 0..8 {
                    let c = Vec3::new(
                        if k & 1 == 0 { blo.x } else { bhi.x },
                        if k & 2 == 0 { blo.y } else { bhi.y },
                        if k & 4 == 0 { blo.z } else { bhi.z },
                    );
                    let p = it.matrix.transform_point3(c);
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("decor"),
            contents: bytemuck::cast_slice(&mats),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        // flags.y : le décor reçoit l'ombre des personnages à l'opacité « Ombre au sol »
        let u = ActorUniform { tint: [1.0; 4], flags: [0.0, 1.0, 0.0, 0.0], camo: [0.0; 4], camo_hi: [0.0; 4], camo_mid: [0.0; 4], camo_sh: [0.0; 4], decal: [0.0; 4], root: Mat4::IDENTITY.to_cols_array_2d(), motion: [0.0; 4] };
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("decor"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let seen_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("decor visible"),
            size: buf.size() * 2,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_of = |buf: &wgpu::Buffer| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("decor"),
                layout: &self.actor_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
                ],
            })
        };
        let (bind, seen_bind) = (bind_of(&buf), bind_of(&seen_buf));
        if lo.x > hi.x {
            (lo, hi) = (Vec3::ZERO, Vec3::ZERO);
        }
        Some(GpuDecor { bind, buf, _uniform: uniform, seen_bind, seen_buf, boxes, batches, bounds: (lo, hi), mats, lift: 0.0 })
    }

    /// Nappes d'eau du décor dessiné (instances des maillages d'eau), pour les sillages.
    pub fn water_planes(&self) -> Vec<crate::wake::WaterPlane> {
        let Some(d) = self.decor.as_ref().filter(|_| self.decor_active()) else { return Vec::new() };
        let mut out = Vec::new();
        for b in &d.batches {
            let Some(model) = self.models.get(&b.asset) else { continue };
            if !model.meshes.iter().any(|m| m.water) {
                continue;
            }
            let (lo, hi) = model.bounds;
            for k in b.first..b.first + b.count {
                let mut m = d.mats[k as usize];
                // (la 4e ligne des trois premières colonnes porte la teinte de l'instance)
                for c in m.iter_mut().take(3) {
                    c[3] = 0.0;
                }
                m[3][1] += d.lift;
                let matrix = Mat4::from_cols_array_2d(&m);
                out.push(crate::wake::WaterPlane { matrix, inverse: matrix.inverse(), lo, hi });
            }
        }
        out
    }

    /// Change la hauteur du jeu ramenée à y = 0 sans recharger le décor : les instances (terrain
    /// compris) sont décalées en hauteur, le brouillard suit.
    pub fn set_decor_ground(&mut self, ground: f32) {
        self.decor_ground = ground;
        let lift = self.decor_base_ground - ground;
        for d in [self.decor.as_mut(), self.flora.as_mut(), self.fx_decor.as_mut()].into_iter().flatten() {
            Self::lift_decor(&self.queue, d, lift);
        }
    }

    /// Décale en hauteur les instances d'un décor (`lift` : depuis leurs matrices chargées).
    fn lift_decor(queue: &wgpu::Queue, d: &mut GpuDecor, lift: f32) {
        if (lift - d.lift).abs() < 1e-6 {
            return;
        }
        let shifted: Vec<[[f32; 4]; 4]> = d
            .mats
            .iter()
            .map(|m| {
                let mut m = *m;
                m[3][1] += lift;
                m
            })
            .collect();
        queue.write_buffer(&d.buf, 0, bytemuck::cast_slice(&shifted));
        let dy = Vec3::Y * (lift - d.lift);
        d.bounds = (d.bounds.0 + dy, d.bounds.1 + dy);
        d.lift = lift;
    }

    pub fn clear_decor(&mut self) {
        self.decor = None;
        self.flora = None;
        self.fx_decor = None;
        self.fx_lights.clear();
        self.fx.clear();
        self.decor_terrain = false;
        self.set_sky(None);
        self.forget_prefix("terrain/");
    }

    /// Oublie les modèles et textures dont le nom commence par `prefix` (terrain d'un décor
    /// précédent).
    pub fn forget_prefix(&mut self, prefix: &str) {
        self.models.retain(|k, _| !k.starts_with(prefix));
        let n = self.textures.len();
        self.textures.retain(|k, _| !k.starts_with(prefix));
        self.layered.retain(|k| !k.starts_with(prefix));
        if n != self.textures.len() {
            self.materials.clear();
        self.leaf_binds.clear();
        }
    }

    /// Retire le décor et oublie ses modèles et ses textures (une autre version du jeu en a sous
    /// les mêmes noms). `assets` ne doit pas contenir les modèles de la scène ; une texture qu'un
    /// modèle restant utilise est gardée.
    pub fn forget_decor(&mut self, assets: &[String], textures: &[String]) {
        self.clear_decor();
        for a in assets {
            self.models.remove(a);
        }
        self.forget_preview(None, textures);
    }

    /// Le décor est-il dessiné à cette image ?
    fn decor_active(&self) -> bool {
        self.decor_visible && self.decor.is_some()
    }

    fn update_actor(&mut self, item: &DrawItem) {
        let n = item.skin.len().max(1);
        let needs_new = self.actors.get(&item.id).is_none_or(|a| a.bone_cap < n);
        if needs_new {
            let bone_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("bones"),
                size: (n * 64) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("actor"),
                size: std::mem::size_of::<ActorUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("actor"),
                layout: &self.actor_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: bone_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
                ],
            });
            self.actors.insert(item.id, GpuActor { bone_buf, bone_cap: n, uniform, bind });
        }
        let ga = &self.actors[&item.id];
        let mats: Vec<[[f32; 4]; 4]> = if item.skin.is_empty() {
            vec![Mat4::IDENTITY.to_cols_array_2d()]
        } else {
            item.skin.iter().map(|m| m.to_cols_array_2d()).collect()
        };
        self.queue.write_buffer(&ga.bone_buf, 0, bytemuck::cast_slice(&mats));
        let c = &item.camo;
        let (camo, [camo_hi, camo_mid, camo_sh]) = if c.is_active() {
            let rgb = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
            (
                [c.strength.clamp(0.0, 1.0), c.scale, c.opacity.clamp(0.0, 1.0), c.rotation.to_radians()],
                [[c.highlight[0], c.highlight[1], c.highlight[2], if c.neutral_tint() { 1.0 } else { 0.0 }], rgb(c.midtone), rgb(c.shadow)],
            )
        } else {
            ([0.0; 4], [[0.0; 4]; 3])
        };
        let decal = if item.decal.is_active() { [item.decal.opacity.clamp(0.0, 1.0), 0.0, 0.0, 0.0] } else { [0.0; 4] };
        let u = ActorUniform {
            tint: [1.0; 4],
            // z : 1 si le décor ne lui fait pas d'ombre
            flags: [if item.highlight { 1.0 } else { 0.0 }, 0.0, if self.decor_shades_actors { 0.0 } else { 1.0 }, 0.0],
            camo,
            camo_hi,
            camo_mid,
            camo_sh,
            decal,
            root: item.root.to_cols_array_2d(),
            motion: [item.tread, 0.0, 0.0, 0.0],
        };
        self.queue.write_buffer(&ga.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn ensure_lines(&mut self, n: usize) {
        if n > self.line_cap {
            self.line_cap = n.next_power_of_two();
            self.line_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lines"),
                size: (self.line_cap * std::mem::size_of::<LineVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
    }

    /// Redimensionne la cible du viewport et l'enregistre auprès d'egui.
    pub fn ensure_viewport(&mut self, rs: &egui_wgpu::RenderState, width: u32, height: u32) {
        let (mut t, mut tex) = (self.viewport.take(), self.egui_tex);
        self.ensure_registered(rs, &mut t, &mut tex, width, height);
        (self.viewport, self.egui_tex) = (t, tex);
    }

    /// Même chose pour le moniteur de la caméra de prise.
    pub fn ensure_monitor(&mut self, rs: &egui_wgpu::RenderState, width: u32, height: u32) {
        let (mut t, mut tex) = (self.monitor.take(), self.monitor_tex);
        self.ensure_registered(rs, &mut t, &mut tex, width, height);
        (self.monitor, self.monitor_tex) = (t, tex);
    }

    /// Dessine un modèle seul (sans décor, ciel, particules ni profondeur de champ) dans la cible
    /// de l'aperçu, enregistrée auprès d'egui ([`Self::preview_tex`]).
    pub fn render_preview(&mut self, rs: &egui_wgpu::RenderState, size: u32, view_proj: Mat4, eye: Vec3, item: &DrawItem) {
        let (mut t, mut tex) = (self.preview.take(), self.preview_tex);
        self.ensure_registered(rs, &mut t, &mut tex, size, size);
        let saved_ps = self.post_settings;
        let saved = (self.decor_visible, self.render_ss, std::mem::take(&mut self.particles));
        self.shots_hidden = true;
        self.decor_visible = false;
        self.render_ss = 1.0;
        self.post_settings.fx.dof = false;
        self.post_settings.fx.motion_blur = 0.0;
        self.post_settings.fx.grain = 0.0;
        self.post_settings.fx.vignette = 0.0;
        self.post_settings.fx.lens_dirt = 0.0;
        self.post_settings.fx.sun_flare = 0.0;
        self.post_settings.frame = None;
        self.post_settings.ao_guide = None;
        self.render(t.as_ref(), view_proj, eye, std::slice::from_ref(item), &Lines::default());
        self.post_settings = saved_ps;
        (self.decor_visible, self.render_ss, self.particles) = saved;
        self.shots_hidden = false;
        (self.preview, self.preview_tex) = (t, tex);
    }

    /// Libère un modèle chargé pour l'aperçu, et celles de `textures` qu'aucun autre modèle
    /// en mémoire (scène, décor) n'utilise plus.
    pub fn forget_preview(&mut self, asset: Option<&str>, textures: &[String]) {
        if let Some(a) = asset {
            self.models.remove(a);
        }
        if textures.is_empty() {
            return;
        }
        let used: std::collections::HashSet<&str> = self.models.values().flat_map(|m| &m.meshes).flat_map(|m| m.texture_refs()).collect();
        let gone: Vec<String> = textures.iter().map(|t| t.to_ascii_lowercase()).filter(|t| !used.contains(t.as_str())).collect();
        if gone.is_empty() {
            return;
        }
        for t in &gone {
            self.textures.remove(t);
            self.layered.remove(t);
        }
        self.materials.clear();
        self.leaf_binds.clear();
    }

    fn ensure_registered(
        &self,
        rs: &egui_wgpu::RenderState,
        target: &mut Option<Target>,
        tex: &mut Option<eframe::egui::TextureId>,
        width: u32,
        height: u32,
    ) {
        let (width, height) = (width.max(8), height.max(8));
        if target.as_ref().is_some_and(|t| t.width == width && t.height == height && t.samples == self.samples) {
            return;
        }
        let t = Target::new(&self.device, width, height, self.samples, &self.post);
        let mut er = rs.renderer.write();
        match *tex {
            Some(id) => er.update_egui_texture_from_wgpu_texture(&self.device, &t.resolve_view, wgpu::FilterMode::Linear, id),
            None => *tex = Some(er.register_native_texture(&self.device, &t.resolve_view, wgpu::FilterMode::Linear)),
        }
        *target = Some(t);
    }

    /// Dessine la scène dans une cible.
    pub fn render(
        &mut self,
        target: Option<&Target>,
        view_proj: Mat4,
        eye: Vec3,
        items: &[DrawItem],
        lines: &Lines,
    ) {
        let motion_on = self.post_settings.fx.motion_blur > 0.0;
        for it in items {
            self.update_actor(it);
            if motion_on {
                self.velocity.update(&self.device, &self.queue, it.id, &it.skin, &it.prev_skin);
            }
            // matériaux manquants (nouveau modèle, nouveau camouflage, ou texture arrivée depuis)
            let Some(model) = self.models.get(&it.asset) else { continue };
            let created: Vec<(String, wgpu::BindGroup)> = model
                .meshes
                .iter()
                .filter_map(|m| {
                    let (key, camo, decal) = m.resolve(it);
                    (!self.materials.contains_key(&key)).then(|| {
                        let bind = self.make_material(m, camo.as_deref(), decal.as_deref());
                        (key, bind)
                    })
                })
                .collect();
            self.materials.extend(created);
        }
        if self.decor_active() {
            let mut created: Vec<(String, wgpu::BindGroup)> = Vec::new();
            let batches = [self.decor.as_ref(), self.flora.as_ref(), self.fx_decor.as_ref()].into_iter().flatten().flat_map(|d| &d.batches);
            for b in batches {
                let Some(model) = self.models.get(&b.asset) else { continue };
                for m in &model.meshes {
                    let key = m.material_key(None, None);
                    if !self.materials.contains_key(&key) && !created.iter().any(|(k, _)| *k == key) {
                        created.push((key, self.make_material(m, None, None)));
                    }
                }
            }
            self.materials.extend(created);
        }
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let (sway, sway2) = self.sway_uniform();
        if self.decor_visible {
            for d in [self.decor.as_mut(), self.flora.as_mut(), self.fx_decor.as_mut()].into_iter().flatten() {
                d.cull(&self.queue, &view_proj, eye, sway[3]);
            }
        }
        let [char_shadow, shadow, far_shadow] = if self.shadows { self.fit_shadows(items) } else { [None, None, None] };
        for (i, s) in [&char_shadow, &shadow, &far_shadow].into_iter().enumerate() {
            if let Some(s) = s {
                self.queue.write_buffer(&self.shadow_bufs[i], 0, bytemuck::cast_slice(&s.light_vp.to_cols_array()));
                self.queue.write_buffer(&self.shadow_bufs[i], 64, bytemuck::cast_slice(&[sway, sway2]));
            }
        }
        let draw_sky = self.sky.is_some() && self.decor_active();
        let fog = self.fog.as_ref().filter(|_| draw_sky && self.fog_enabled && self.probe.is_some());
        let sky_light = self.probe.as_ref().filter(|_| draw_sky && self.sky_light);
        // lumière du ciel (comme `sh` et `env` des globales) : éclaire la saleté de l'objectif
        let dirt_sky = match (sky_light, self.env.as_ref()) {
            (Some(p), _) => Some((p.sh.map(|c| c.map(|v| v * self.env_intensity)), 0.0)),
            (None, Some(e)) => Some((e.sh.map(|c| c.map(|v| v * e.scale * self.env_intensity)), self.env_rotation_deg.to_radians())),
            (None, None) => None,
        };
        let screen = target.or(self.viewport.as_ref()).map_or((1, 1), |t| (t.width, t.height));
        let rays = if self.decor_active() { self.sun_rays.max(0.0) } else { 0.0 };
        let rays_extra = if fog.is_some() { (rays - 1.0).max(0.0) } else { rays };
        let rays_reach = shadow.as_ref().map_or(0.0, |s| ((eye - s.center).length() + self.decor_shadow_range.max(1.0) * 1.5).min(500.0));
        // la brume, elle, est suivie jusqu'au bout des ombres lointaines
        let fog_reach = far_shadow.as_ref().map_or(rays_reach, |s| (eye - s.center).length() + self.decor_shadow_far * 1.5);
        let shadow_strength = if draw_sky { self.shadow_strength } else { 1.0 };
        let g = Globals {
            view_proj: view_proj.to_cols_array_2d(),
            light_dir: self.light_dir.extend(if draw_sky { MIN_LIGHT_ELEVATION.to_radians().sin() } else { 0.0 }).to_array(),
            cam_pos: [eye.x, eye.y, eye.z, 1.0],
            // w : feuillages (0 découpe nette, sinon le nombre d'échantillons MSAA qui la lissent)
            flags: [
                flag(self.normal_maps),
                self.emissive.max(0.0),
                self.env_intensity.max(0.0),
                if self.foliage_aa && self.samples > 1 { self.samples as f32 } else { 0.0 },
            ],
            // le flou maximal des reflets s'arrête 2 mips avant le dernier (4×2 texels) pour garder une direction
            env: match &self.env {
                // 2 : la sonde du ciel de la carte, sans rotation
                _ if sky_light.is_some() => [
                    2.0,
                    0.0,
                    sky_light.map_or(0.0, |p| p.mip_count.saturating_sub(3) as f32),
                    self.env_intensity,
                ],
                Some(e) => [
                    1.0,
                    self.env_rotation_deg.to_radians(),
                    e.mip_count.saturating_sub(3) as f32,
                    e.scale * self.env_intensity,
                ],
                None => [0.0; 4],
            },
            sh: sky_light.or(self.env.as_ref()).map(|e| e.sh).unwrap_or([[0.0; 4]; 9]),
            light_vp: shadow.as_ref().map(|s| s.light_vp).unwrap_or(Mat4::IDENTITY).to_cols_array_2d(),
            // décalage normal : 1,5 texel, pour que la surface ne s'ombre pas elle-même
            shadow: [
                flag(shadow.is_some()),
                1.0 / self.shadow_size as f32,
                self.ground_shadow.clamp(0.0, 1.0),
                shadow.as_ref().map_or(0.0, |s| s.texel * 1.5),
            ],
            ground: match &char_shadow {
                Some(s) => [s.center.x, s.center.z, 100.0, 0.0],
                None => [0.0; 4],
            },
            sun: self.sun_color.extend(if draw_sky { self.sun_gain } else { 1.0 }).to_array(),
            quality: [
                self.shadow_filter as f32,
                self.brightness.max(0.0),
                // biais négatif seulement quand l'image est suréchantillonnée (sinon : scintillement)
                -self.texture_sharpness.clamp(0.0, 1.0) * self.render_ss.max(1.0).log2().min(1.0),
                flag(self.texture_hq),
            ],
            fog: match fog {
                // x : gain du soleil dans l'air (> 0), négatif sans brume (les nuages le lisent aussi)
                Some(f) => [self.air_gain.max(1e-4), f.density * self.fog_density, f.gradient, f.floor - self.decor_ground],
                None => [-self.air_gain.max(1e-4), 0.0, 0.0, 0.0],
            },
            fog2: match fog {
                Some(f) => {
                    // le décor doit avoir disparu avant le bord du terrain chargé
                    let far = f.fade[1].min(self.decor_reach - 100.0).max(200.0);
                    let near = f.fade[0].min(far - 300.0).max(0.0);
                    [(f.fade[0] + f.fade[1].max(f.fade[0] + 1.0)) * 0.5, near, far, flag(self.post_settings.fx.game_grading)]
                }
                None => [0.0, 0.0, 0.0, flag(self.post_settings.fx.game_grading)],
            },
            fog_color: match fog {
                Some(f) => [f.color[0], f.color[1], f.color[2], self.fog_sky],
                None => [0.0; 4],
            },
            char_vp: char_shadow.as_ref().map(|s| s.light_vp).unwrap_or(Mat4::IDENTITY).to_cols_array_2d(),
            char_shadow: match &char_shadow {
                Some(s) => [1.0, 0.0, 0.0, s.texel * 1.5],
                None => [0.0; 4],
            },
            far_vp: far_shadow.as_ref().map(|s| s.light_vp).unwrap_or(Mat4::IDENTITY).to_cols_array_2d(),
            far_shadow: match &far_shadow {
                Some(s) => [1.0, shadow_strength, 0.0, s.texel * 1.5],
                None => [0.0, shadow_strength, 0.0, 0.0],
            },
            quality2: [
                flag(self.specular_aa),
                self.terrain_detail.max(20.0),
                match (self.water_quality, draw_sky) {
                    (false, _) => 0.0,
                    (true, false) => 1.0,
                    (true, true) => 2.0,
                },
                self.particle_time.max(0.0),
            ],
            // rayons du soleil : seulement avec le décor et ses ombres. Le brouillard du jeu diffuse
            // déjà la lumière du soleil (voir `fog_sunlit`) : avec lui, jusqu'à une force de 1 les
            // rayons sont l'ombre du décor dans cette brume, et au-delà l'air s'éclaire en plus
            vol: [
                SUN_RAYS_DENSITY * rays_extra * if draw_sky { self.night_air } else { 1.0 },
                rays_reach,
                SUN_RAYS_ANISOTROPY,
                // pas le long du rayon (× 1,5 dans `fog_sunlit`) : moins quand l'image est
                // suréchantillonnée (la réduction moyenne le bruit du départ décalé)
                if self.render_ss >= 2.0 { 24.0 } else { 32.0 },
            ],
            skyp: [
                flag(draw_sky && self.aureole.is_some()),
                self.post_settings.white_point / crate::sky::SUN_REFERENCE,
                self.ground_saturation,
                if draw_sky { self.dome_exposure.max(1e-6) } else { 0.0 },
            ],
            glow: self.aureole.map_or([0.0; 4], |([r, g, b], _)| [r, g, b, crate::sky::GLARE[1]]),
            glow_core: self.aureole.map_or([0.0; 4], |(_, [r, g, b])| [r, g, b, crate::sky::GLARE[2]]),
            wake_n: [0.0; 4],
            wake_head: [[0.0; 4]; crate::wake::MAX_CHARS],
            wake_range: [[0.0; 4]; crate::wake::MAX_CHARS],
            wake_pt: [[0.0; 4]; crate::wake::MAX_POINTS],
            light_n: [0.0; 4],
            lights: [[0.0; 4]; MAX_LIGHTS * 3],
            sway,
            sway2,
            screen: [screen.0 as f32, screen.1 as f32, if fog.is_some() { rays.min(1.0) } else { 0.0 }, fog_reach],
            cloud_sw: [0.0; 4],
            cloud_st: [0.0; 4],
            cloud_sa: [0.0; 4],
            cloud_so: [self.decor_center[0], self.decor_ground, self.decor_center[1], 0.0],
            impact_n: [0.0; 4],
            impacts: [[0.0; 4]; crate::impacts::MAX_DRAWN * crate::impacts::GPU_VEC4],
        };
        let mut g = g;
        // ombre des nuages : avec le ciel de la carte et ses nuages, réglage « cumulus » compris
        if let Some(c) = self.clouds.as_ref().filter(|_| draw_sky) {
            let k = self.cloud_gain[0];
            g.cloud_sw = [c.weights[0] * k, c.weights[1] * k, c.weights[2] * k, c.shadow_alpha];
            g.cloud_st = [c.tiling[0], c.anim[0], c.scroll[0], c.scroll[1]];
            g.cloud_sa = [c.anim[1], c.anim[2], CUMULUS_HEIGHT, c.white_gain.unwrap_or(0.0)];
        }
        let glow_objs = self.glow_objects(items);
        let fx_active = self.effects_active();
        // les lueurs simplifiées du décor laissent la place aux effets du jeu ; leur lumière ne sert
        // qu'aux objets ajoutés à la scène : sur la carte, les bâtons lumineux éclairent déjà
        let n_decor = if self.decor_active() && self.emissive > 0.0 { self.decor_glows.len() } else { 0 };
        let (n_lights, lights) = self.light_uniform(eye, view_proj, &glow_objs[n_decor..]);
        let glow_objs = &glow_objs[if fx_active { n_decor } else { 0 }..];
        g.light_n[0] = n_lights as f32;
        g.light_n[1] = EFFECT_LIGHT_FILL * self.lamp_night;
        g.light_n[2] = self.lamp_gains.map_or(SCENERY_EMISSIVE_NO_SKY, |k| SCENERY_EMISSIVE * k[1]) / crate::sky::SUN_REFERENCE;
        g.lights = lights;
        // sillages : seulement quand le décor (et donc son eau) est dessiné
        if self.decor_active() {
            let w = &self.wakes;
            let n = w.heads.len().min(w.ranges.len()).min(crate::wake::MAX_CHARS);
            let np = w.points.len().min(crate::wake::MAX_POINTS);
            g.wake_n[0] = n as f32;
            g.wake_head[..n].copy_from_slice(&w.heads[..n]);
            g.wake_range[..n].copy_from_slice(&w.ranges[..n]);
            g.wake_pt[..np].copy_from_slice(&w.points[..np]);
        }
        // impacts posés : les plus proches, avec le décor
        if self.decor_active() && !(self.impacts.is_empty() && self.shot_marks.is_empty()) {
            let origin = Vec3::new(self.decor_center[0], self.decor_ground, self.decor_center[1]);
            let near = if self.shot_marks.is_empty() {
                crate::impacts::select(&self.impacts, eye, origin)
            } else {
                crate::impacts::select(&[&self.impacts[..], &self.shot_marks[..]].concat(), eye, origin)
            };
            g.impact_n[0] = near.len() as f32;
            for (k, d) in near.iter().enumerate() {
                let at = k * crate::impacts::GPU_VEC4;
                g.impacts[at..at + crate::impacts::GPU_VEC4].copy_from_slice(d);
            }
        }
        self.queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&g));
        if draw_sky {
            let c = self.clouds.as_ref();
            let l = self.cloud_light();
            let [cumulus, stratus, light] = self.cloud_gain;
            let mut su = SkyUniform {
                inv_view_proj: view_proj.inverse().to_cols_array_2d(),
                eye: [eye.x + self.decor_center[0], eye.y + self.decor_ground, eye.z + self.decor_center[1], 0.0],
                cloud_w: [0.0; 4],
                cloud_color: [0.0, 0.0, 0.0, 1.0],
                cloud_tiling: [1.0, 1.0, 0.0, 0.0],
                cloud_anim: [0.0; 4],
                cloud_light: [0.0, l.x, l.y, l.z],
            };
            if let Some(c) = c {
                su.eye[3] = 1.0 + c.cover;
                su.cloud_w = [c.weights[0] * cumulus, c.weights[1] * cumulus, c.weights[2] * cumulus, c.weights[3] * stratus];
                su.cloud_color = [c.color[0] * light, c.color[1] * light, c.color[2] * light, c.contrast];
                su.cloud_tiling = [c.tiling[0], c.tiling[1], c.scroll[0], c.scroll[1]];
                su.cloud_anim = [c.anim[0], c.anim[1], c.anim[2], c.silver[0]];
                su.cloud_light[0] = c.silver[1];
            }
            self.queue.write_buffer(&self.sky_buf, 0, bytemuck::bytes_of(&su));
            for s in &self.satellites {
                self.queue.write_buffer(&s.buf, 0, bytemuck::bytes_of(&self.sat_uniform(&s.sat)));
            }
        }
        let n_lines = lines.depth.len() + lines.overlay.len();
        self.ensure_lines(n_lines.max(2));
        if n_lines > 0 {
            let mut all = Vec::with_capacity(n_lines);
            all.extend_from_slice(&lines.depth);
            all.extend_from_slice(&lines.overlay);
            self.queue.write_buffer(&self.line_buf, 0, bytemuck::cast_slice(&all));
        }

        self.prepare_leaf_binds();
        let Some((tw, th)) = target.or(self.viewport.as_ref()).map(|t| (t.width, t.height)) else { return };
        let glow_counts = self.update_glows(eye, view_proj, glow_objs, tw, th);
        let (fx_draw, fx_copy) = if fx_active {
            self.fx.prepare(
                &self.queue,
                &crate::fx::gpu::View {
                    eye,
                    view_proj,
                    lift: self.decor_base_ground - self.decor_ground,
                    time: self.particle_time.max(0.0),
                    wind: self.particle_settings.wind,
                    wind_dir: self.particle_settings.wind_dir,
                    ambient: self.particle_kind.filter(|_| !self.particles.is_empty()),
                },
            )
        } else {
            (false, false)
        };
        let (shot_draw, shot_copy) = if self.shots_hidden {
            (false, false)
        } else {
            let wind = (self.particle_settings.wind, self.particle_settings.wind_dir);
            let time = self.particle_time.max(0.0);
            // (les tirs sont déjà dans le repère du studio : rien à relever avec le décor)
            let view = crate::fx::gpu::View { eye, view_proj, lift: 0.0, time, wind: wind.0, wind_dir: wind.1, ambient: None };
            self.shot_fx.prepare(&self.queue, &view)
        };
        let fx_copy = fx_copy || shot_copy;
        let target = match target.or(self.viewport.as_ref()) {
            Some(t) => t,
            None => return,
        };
        let particle_counts: Vec<u32> = (0..self.particles.len())
            .map(|i| {
                let (u, n) = self.particle_uniform(i, &self.particles[i].layer, target.width, target.height);
                self.queue.write_buffer(&self.particles[i].buf, 0, bytemuck::bytes_of(&u));
                n
            })
            .collect();
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scene") });
        // ombre : personnages seuls (couche 0), puis décor seul (couche 1)
        fn shadow_pass<'a>(enc: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            })
        }
        // (toutes les tuiles d'une image ont les mêmes ombres : la première les dessine)
        let shadows_ready = self.image_shadows == Some(true);
        if self.image_shadows.is_some() {
            self.image_shadows = Some(true);
        }
        if char_shadow.is_some() && !shadows_ready {
            let mut pass = shadow_pass(&mut enc, &self.shadow_layers[0]);
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_binds[0], &[]);
            for it in items {
                let (Some(model), Some(ga)) = (self.models.get(&it.asset), self.actors.get(&it.id)) else { continue };
                pass.set_bind_group(1, &ga.bind, &[]);
                for m in model.meshes.iter().filter(|m| !m.translucent()) {
                    pass.set_vertex_buffer(0, m.vbuf.slice(..));
                    pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..m.index_count, 0, 0..1);
                }
            }
        }
        // décor (1) à chaque image, décor lointain (2) quand il a changé
        let far_key = far_shadow.as_ref().map(|s| FarShadowKey {
            light_vp: s.light_vp,
            decor: self.decor_serial,
            lift: self.decor.as_ref().map_or(0.0, |d| d.lift),
            models: self.models.len(),
            leaves: self.leaf_binds.len(),
        });
        let far_stale = far_key.is_some() && far_key != self.far_shadow_drawn;
        for (layer, _) in [(1, shadow.is_some() && !shadows_ready), (2, far_stale)].into_iter().filter(|l| l.1) {
            let mut pass = shadow_pass(&mut enc, &self.shadow_layers[layer]);
            pass.set_bind_group(0, &self.shadow_binds[layer], &[]);
            if let Some(d) = self.decor.as_ref().filter(|_| self.decor_visible) {
                pass.set_pipeline(&self.shadow_static_pipeline);
                pass.set_bind_group(1, &d.bind, &[]);
                for b in d.batches.iter().filter(|b| b.shadow) {
                    let Some(model) = self.models.get(&b.asset) else { continue };
                    for m in model.meshes.iter().filter(|m| !m.alpha_test && !m.water && !m.translucent()) {
                        pass.set_vertex_buffer(0, m.vbuf.slice(..));
                        pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..m.index_count, 0, b.first..b.first + b.count);
                    }
                }
                // feuillages, à part : ils lisent leur texture (sans elle, pas encore d'ombre)
                pass.set_pipeline(&self.shadow_leaf_pipeline);
                for b in d.batches.iter().filter(|b| b.shadow) {
                    let Some(model) = self.models.get(&b.asset) else { continue };
                    for m in model.meshes.iter().filter(|m| m.alpha_test && !m.water && !m.translucent()) {
                        let Some(leaf) = m.diffuse.as_ref().and_then(|t| self.leaf_binds.get(t)) else { continue };
                        pass.set_bind_group(2, leaf, &[]);
                        pass.set_vertex_buffer(0, m.vbuf.slice(..));
                        pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..m.index_count, 0, b.first..b.first + b.count);
                    }
                }
            }
        }
        if far_stale {
            self.far_shadow_drawn = far_key;
        }
        // Profondeur d'abord : la scène ne calcule ensuite que les surfaces visibles. Chaque pixel coûte cher
        // (ombres, brume suivie pas à pas jusqu'à l'œil) et le décor se recouvre beaucoup.
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("profondeur préalable"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            let [actor, decor, actor_cut, decor_cut] = &self.first_depth_pipelines;
            for (cut, pipelines) in [(false, [actor, decor]), (true, [actor_cut, decor_cut])] {
                let drawn = |m: &&GpuMesh| m.cut() == cut && !m.translucent() && !m.water;
                pass.set_pipeline(pipelines[0]);
                for it in items {
                    let (Some(model), Some(ga)) = (self.models.get(&it.asset), self.actors.get(&it.id)) else { continue };
                    pass.set_bind_group(1, &ga.bind, &[]);
                    for m in model.meshes.iter().filter(drawn) {
                        let Some(mat) = self.materials.get(&m.resolve(it).0) else { continue };
                        pass.set_bind_group(2, mat, &[]);
                        pass.set_vertex_buffer(0, m.vbuf.slice(..));
                        pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..m.index_count, 0, 0..1);
                    }
                }
                pass.set_pipeline(pipelines[1]);
                let fx_decor = self.fx_decor.as_ref().filter(|_| self.effects_on);
                for d in [self.decor.as_ref(), self.flora.as_ref(), fx_decor].into_iter().flatten().filter(|_| self.decor_visible) {
                    pass.set_bind_group(1, &d.seen_bind, &[]);
                    for b in d.batches.iter().filter(|b| !b.seen.is_empty()) {
                        let Some(model) = self.models.get(&b.asset) else { continue };
                        for m in model.meshes.iter().filter(drawn) {
                            let Some(mat) = self.materials.get(&m.material_key(None, None)) else { continue };
                            pass.set_bind_group(2, mat, &[]);
                            pass.set_vertex_buffer(0, m.vbuf.slice(..));
                            pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(0..m.index_count, 0, b.seen.clone());
                        }
                    }
                }
            }
        }
        {
            let [r, g, b] = self.clear_color;
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        // avec anticrénelage, les échantillons sont gardés : le post-traitement les
                        // résout lui-même (moyenne pondérée selon la luminosité, voir post.rs)
                        view: target.msaa.as_ref().unwrap_or(&target.post.hdr_view),
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    // lumière d'ambiance, que l'occlusion ambiante atténue (nulle sur le fond, qui
                    // ne reçoit pas non plus de reflets : rugosité 1)
                    Some(wgpu::RenderPassColorAttachment {
                        view: target.msaa_amb.as_ref().unwrap_or(&target.post.amb_view),
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        // (gris : une normale nulle, qui ne penche pas celle des bords anticrénelés)
                        view: target.msaa_normal.as_ref().unwrap_or(&target.post.normal_view),
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.5, g: 0.5, b: 0.5, a: 0.0 }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    // profondeur inversée : 0 au loin (voir `camera::ViewParams::proj`)
                    view: &target.depth,
                    // gardée pour l'occlusion ambiante
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Some(sky) = self.sky.as_ref().filter(|_| draw_sky) {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, sky, &[]);
                pass.set_bind_group(1, &self.sky_empty_bind, &[]);
                pass.set_bind_group(2, &self.globals_bind, &[]);
                pass.draw(0..3, 0..1);
                // astres, du plus lointain au plus proche
                if !self.satellites.is_empty() {
                    pass.set_pipeline(&self.sat_pipeline);
                    for s in &self.satellites {
                        pass.set_bind_group(1, &s.bind, &[]);
                        pass.draw(0..6, 0..1);
                    }
                }
                // aurore
                if !self.sky_meshes.is_empty() {
                    pass.set_pipeline(&self.holo_pipeline);
                    for m in &self.sky_meshes {
                        pass.set_bind_group(1, &m.bind, &[]);
                        pass.set_vertex_buffer(0, m.vbuf.slice(..));
                        pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..m.count, 0, 0..1);
                    }
                }
            }
            pass.set_bind_group(0, &self.globals_bind, &[]);
            // (acteurs dessinés après le décor : tout l'opaque va à l'envers, voir `draw_order`)
            let fx_decor = self.fx_decor.as_ref().filter(|_| self.effects_on);
            for d in [fx_decor, self.flora.as_ref(), self.decor.as_ref()].into_iter().flatten().filter(|_| self.decor_visible) {
                pass.set_bind_group(1, &d.seen_bind, &[]);
                for b in d.batches.iter().rev().filter(|b| !b.seen.is_empty()) {
                    let Some(model) = self.models.get(&b.asset) else { continue };
                    for m in model.meshes.iter().rev().filter(|m| !m.translucent() && !m.water) {
                        let Some(mat) = self.materials.get(&m.material_key(None, None)) else { continue };
                        pass.set_pipeline(if m.cut() { &self.decor_pipeline } else { &self.solid_pipelines[1] });
                        pass.set_bind_group(2, mat, &[]);
                        pass.set_vertex_buffer(0, m.vbuf.slice(..));
                        pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..m.index_count, 0, b.seen.clone());
                    }
                }
            }
            for it in items.iter().rev() {
                let (Some(model), Some(ga)) = (self.models.get(&it.asset), self.actors.get(&it.id)) else { continue };
                pass.set_bind_group(1, &ga.bind, &[]);
                for m in model.meshes.iter().rev().filter(|m| !m.translucent() && !m.water) {
                    pass.set_pipeline(if m.cut() { &self.mesh_pipeline } else { &self.solid_pipelines[0] });
                    let (key, _, _) = m.resolve(it);
                    let Some(mat) = self.materials.get(&key) else { continue };
                    pass.set_bind_group(2, mat, &[]);
                    pass.set_vertex_buffer(0, m.vbuf.slice(..));
                    pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..m.index_count, 0, 0..1);
                }
            }
            if char_shadow.is_some() && self.ground_shadow > 0.0 && !(self.decor_terrain && self.decor_active()) {
                pass.set_pipeline(&self.ground_pipeline);
                pass.draw(0..6, 0..1);
            }
            // champs de force : après tout l'opaque, testés en profondeur sans l'écrire
            pass.set_pipeline(&self.ff_mesh_pipeline);
            for it in items {
                let (Some(model), Some(ga)) = (self.models.get(&it.asset), self.actors.get(&it.id)) else { continue };
                if !model.meshes.iter().any(|m| m.translucent() && !m.field()) {
                    continue;
                }
                pass.set_bind_group(1, &ga.bind, &[]);
                for m in model.meshes.iter().filter(|m| m.translucent() && !m.field()) {
                    let (key, _, _) = m.resolve(it);
                    let Some(mat) = self.materials.get(&key) else { continue };
                    pass.set_bind_group(2, mat, &[]);
                    pass.set_vertex_buffer(0, m.vbuf.slice(..));
                    pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..m.index_count, 0, 0..1);
                }
            }
            for d in [self.decor.as_ref(), fx_decor].into_iter().flatten().filter(|_| self.decor_visible) {
                pass.set_pipeline(&self.ff_decor_pipeline);
                pass.set_bind_group(1, &d.seen_bind, &[]);
                for b in d.batches.iter().filter(|b| !b.seen_blend.is_empty()) {
                    let Some(model) = self.models.get(&b.asset) else { continue };
                    for m in model.meshes.iter().filter(|m| m.translucent() && !m.field()) {
                        let Some(mat) = self.materials.get(&m.material_key(None, None)) else { continue };
                        pass.set_bind_group(2, mat, &[]);
                        pass.set_vertex_buffer(0, m.vbuf.slice(..));
                        pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..m.index_count, 0, b.seen_blend.clone());
                    }
                }
            }
            // boucliers du jeu et effets du décor : ils lisent la profondeur (contact ou fondu contre
            // le décor), donc dans des passes à part qui ne l'écrivent pas
            let has_field = |asset: &str| self.models.get(asset).is_some_and(|m| m.meshes.iter().any(|m| m.field()));
            let field_items: Vec<&DrawItem> = items.iter().filter(|it| has_field(&it.asset)).collect();
            let field_batches: Vec<(&GpuDecor, &DecorBatch)> = [self.decor.as_ref(), fx_decor]
                .into_iter()
                .flatten()
                .filter(|_| self.decor_visible)
                .flat_map(|d| d.batches.iter().map(move |b| (d, b)))
                .filter(|(_, b)| has_field(&b.asset))
                .collect();
            let fields = !field_items.is_empty() || !field_batches.is_empty();
            // eau : après l'opaque, mélangée au décor qu'elle recouvre
            let has_water = |asset: &str| self.models.get(asset).is_some_and(|m| m.meshes.iter().any(|m| m.water));
            let water_items: Vec<&DrawItem> = items.iter().filter(|it| has_water(&it.asset)).collect();
            let water_batches: Vec<(&GpuDecor, &DecorBatch)> = [self.decor.as_ref(), self.flora.as_ref(), fx_decor]
                .into_iter()
                .flatten()
                .filter(|_| self.decor_visible)
                .flat_map(|d| d.batches.iter().map(move |b| (d, b)))
                .filter(|(_, b)| has_water(&b.asset))
                .collect();
            let waters = !water_items.is_empty() || !water_batches.is_empty();
            let has_swamp = |asset: &str| self.models.get(asset).is_some_and(|m| m.meshes.iter().any(|m| m.swamp));
            let swamps = water_items.iter().any(|it| has_swamp(&it.asset)) || water_batches.iter().any(|(_, b)| has_swamp(&b.asset));
            if fx_draw || shot_draw || fields || waters {
                drop(pass);
                let attach = |store| {
                    [
                        Some(wgpu::RenderPassColorAttachment {
                            view: target.msaa.as_ref().unwrap_or(&target.post.hdr_view),
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store },
                        }),
                        Some(wgpu::RenderPassColorAttachment {
                            view: target.msaa_amb.as_ref().unwrap_or(&target.post.amb_view),
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store },
                        }),
                        Some(wgpu::RenderPassColorAttachment {
                            view: target.msaa_normal.as_ref().unwrap_or(&target.post.normal_view),
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store },
                        }),
                    ]
                };
                // (profondeur lue par le shader et testée, jamais écrite)
                let read_depth = |enc: &mut wgpu::CommandEncoder, label: &str| {
                    let mut p = enc
                        .begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some(label),
                            color_attachments: &attach(wgpu::StoreOp::Store),
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &target.depth,
                                depth_ops: None,
                                stencil_ops: None,
                            }),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        })
                        .forget_lifetime();
                    p.set_bind_group(0, &self.globals_bind, &[]);
                    p
                };
                // (la scène telle que dessinée jusqu'ici : ce que l'eau réfracte)
                if waters {
                    let v = target.scene_copy(&self.device);
                    target.copy_scene(&mut enc, v);
                }
                // (et le relief, la dose de reflet et l'ambiance du fond, dont l'eau des marais a besoin)
                let bed = if swamps {
                    let v = target.bed_copies(&self.device);
                    target.copy_bed(&mut enc, v);
                    v
                } else {
                    [target.scene_copy(&self.device); 2]
                };
                let depth = (fields || waters).then(|| {
                    self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("champs de force et eau : profondeur, scène"),
                        layout: &self.field_layout,
                        entries: &[
                            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&target.depth) },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(target.scene_copy(&self.device)),
                            },
                            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(bed[0]) },
                            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(bed[1]) },
                        ],
                    })
                });
                // maillages choisis par `keep`, des acteurs puis du décor, chacun avec son pipeline
                let draw = |p: &mut wgpu::RenderPass<'static>, items: &[&DrawItem], batches: &[(&GpuDecor, &DecorBatch)], [actor, decor]: [&wgpu::RenderPipeline; 2], keep: &dyn Fn(&GpuMesh) -> bool| {
                    p.set_pipeline(actor);
                    for it in items {
                        let (Some(model), Some(ga)) = (self.models.get(&it.asset), self.actors.get(&it.id)) else { continue };
                        p.set_bind_group(1, &ga.bind, &[]);
                        for m in model.meshes.iter().filter(|m| keep(m)) {
                            let Some(mat) = self.materials.get(&m.resolve(it).0) else { continue };
                            p.set_bind_group(2, mat, &[]);
                            p.set_vertex_buffer(0, m.vbuf.slice(..));
                            p.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                            p.draw_indexed(0..m.index_count, 0, 0..1);
                        }
                    }
                    p.set_pipeline(decor);
                    for (d, b) in batches {
                        let Some(model) = self.models.get(&b.asset) else { continue };
                        p.set_bind_group(1, &d.seen_bind, &[]);
                        for m in model.meshes.iter().filter(|m| keep(m)) {
                            let Some(mat) = self.materials.get(&m.material_key(None, None)) else { continue };
                            p.set_bind_group(2, mat, &[]);
                            p.set_vertex_buffer(0, m.vbuf.slice(..));
                            p.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                            p.draw_indexed(0..m.index_count, 0, b.seen_blend.clone());
                        }
                    }
                };
                if let Some(depth) = depth.as_ref().filter(|_| waters) {
                    let mut p = read_depth(&mut enc, "eau");
                    p.set_bind_group(3, depth, &[]);
                    draw(&mut p, &water_items, &water_batches, [&self.water_mesh_pipeline, &self.water_decor_pipeline], &|m| m.water && !m.swamp);
                    if swamps {
                        draw(&mut p, &water_items, &water_batches, self.swamp_pipelines.each_ref(), &|m| m.swamp);
                    }
                }
                if swamps {
                    let mut p = enc
                        .begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("eau des marais : profondeur"),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: &target.depth,
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                                stencil_ops: None,
                            }),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        })
                        .forget_lifetime();
                    p.set_bind_group(0, &self.globals_bind, &[]);
                    draw(&mut p, &water_items, &water_batches, self.swamp_depth_pipelines.each_ref(), &|m| m.swamp);
                }
                if let Some(depth) = depth.as_ref().filter(|_| fields) {
                    // (ce que les champs de force déforment, eau comprise)
                    target.copy_scene(&mut enc, target.scene_copy(&self.device));
                    let mut p = read_depth(&mut enc, "champs de force");
                    p.set_bind_group(3, depth, &[]);
                    draw(&mut p, &field_items, &field_batches, [&self.field_mesh_pipeline, &self.field_decor_pipeline], &|m| m.field());
                }
                let copy = fx_copy.then(|| {
                    let v = target.scene_copy(&self.device);
                    target.copy_scene(&mut enc, v);
                    v
                });
                if fx_draw {
                    let mut p = read_depth(&mut enc, "effets");
                    self.fx.draw(&self.device, &mut p, &target.depth, copy);
                }
                if shot_draw {
                    let mut p = read_depth(&mut enc, "tirs");
                    self.shot_fx.draw(&self.device, &mut p, &target.depth, copy);
                }
                pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("scene (suite)"),
                    color_attachments: &attach(wgpu::StoreOp::Store),
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &target.depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_bind_group(0, &self.globals_bind, &[]);
            }
            // particules d'ambiance : après l'opaque et les champs de force
            if !self.particles.is_empty() {
                pass.set_pipeline(&self.particle_pipeline);
                for (p, &n) in self.particles.iter().zip(&particle_counts) {
                    if n > 0 {
                        pass.set_bind_group(1, &p.bind, &[]);
                        pass.draw(0..6, 0..n);
                    }
                }
            }
            // lueurs des objets (bulbes des marais)
            if glow_counts.iter().any(|&n| n > 0) {
                pass.set_pipeline(&self.glow_pipeline);
                for (gl, &n) in self.glows.iter().zip(&glow_counts) {
                    if n > 0 {
                        pass.set_bind_group(1, &gl.bind, &[]);
                        pass.draw(0..6, 0..n);
                    }
                }
            }
            if n_lines > 0 {
                pass.set_vertex_buffer(0, self.line_buf.slice(..));
                if !lines.depth.is_empty() {
                    pass.set_pipeline(&self.line_depth_pipeline);
                    pass.draw(0..lines.depth.len() as u32, 0..1);
                }
                if !lines.overlay.is_empty() {
                    pass.set_pipeline(&self.line_overlay_pipeline);
                    let s = lines.depth.len() as u32;
                    pass.draw(s..s + lines.overlay.len() as u32, 0..1);
                }
            }
        }
        // flou de mouvement : vitesses des acteurs (voir `velocity.rs`), contre la profondeur de la
        // scène ; le décor, sans elles, prend celle de la caméra
        if motion_on {
            let m = target.post.motion(&self.device, &self.post, &target.depth, target.samples);
            self.velocity.set_camera(&self.queue, view_proj, self.post_settings.prev_vp.unwrap_or(view_proj));
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vitesses"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: m.msaa_vel.as_ref().unwrap_or(&m.vel_view),
                    resolve_target: m.msaa_vel.as_ref().map(|_| &m.vel_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(self.velocity.pipeline_ref());
            for it in items {
                let (Some(model), Some(ga), Some(vb)) = (self.models.get(&it.asset), self.actors.get(&it.id), self.velocity.bind(it.id))
                else {
                    continue;
                };
                pass.set_bind_group(0, vb, &[]);
                pass.set_bind_group(1, &ga.bind, &[]);
                for m in model.meshes.iter().filter(|m| !m.translucent() && !m.water) {
                    pass.set_vertex_buffer(0, m.vbuf.slice(..));
                    pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(m.vel_first..m.vel_first + m.index_count, 0, 0..1);
                }
            }
        }
        // occlusion ambiante, profondeur de champ, bloom, étalonnage, puis image finale ; le grain
        // change à chaque image de la timeline
        let mut ps = self.post_settings;
        ps.seed = (self.particle_time.max(0.0) * 1000.0).floor();
        ps.sun_dir = (-self.light_dir).normalize_or(Vec3::Y).to_array();
        ps.sun_color = self.sun_color.to_array();
        ps.sky_sh = dirt_sky;
        target.post.run(&self.post, &self.queue, &mut enc, &target.resolve_view, view_proj, eye, &ps);
        self.queue.submit(Some(enc.finish()));
    }

    /// Cadre les cartes d'ombre. Personnages : au plus près de leurs os courants (skin × position
    /// de repos), ou de leur boîte englobante pour les modèles rigides, avec une marge pour
    /// l'épaisseur des maillages. Décor : une zone large autour d'eux, puis une bien plus grande
    /// pour le lointain.
    fn fit_shadows(&self, items: &[DrawItem]) -> [Option<ShadowFit>; SHADOW_LAYERS] {
        let mut pts: Vec<Vec3> = Vec::new();
        let at = |it: &DrawItem| it.root.w_axis.truncate();
        for it in items {
            // une grenade au loin étirerait la carte des personnages, et en brouillerait les ombres
            let away = |g: &DrawItem| !items.iter().any(|o| o.id & crate::gunfire::FLYING == 0 && at(o).distance(at(g)) < THROWN_SHADOW);
            if it.id & crate::gunfire::FLYING != 0 && away(it) {
                continue;
            }
            let Some(model) = self.models.get(&it.asset) else { continue };
            if !model.bind_bones.is_empty() && model.bind_bones.len() == it.skin.len() {
                pts.extend(it.skin.iter().zip(&model.bind_bones).map(|(m, p)| m.transform_point3(*p)));
            } else if let Some(m) = it.skin.first() {
                let (lo, hi) = model.bounds;
                for i in 0..8 {
                    let c = Vec3::new(
                        if i & 1 == 0 { lo.x } else { hi.x },
                        if i & 2 == 0 { lo.y } else { hi.y },
                        if i & 4 == 0 { lo.z } else { hi.z },
                    );
                    pts.push(m.transform_point3(c));
                }
            }
        }
        let light = self.surface_light();
        let chars = shadow_fit(light, &pts, self.shadow_size, 0.0);
        // décor : carré autour des personnages (ou de l'origine), et plan proche reculé pour que les
        // bâtiments entre le soleil et la scène projettent leur ombre
        let Some(d) = self.decor.as_ref().filter(|_| self.decor_visible) else { return [chars, None, None] };
        let c = if pts.is_empty() { Vec3::ZERO } else { pts.iter().copied().sum::<Vec3>() / pts.len() as f32 };
        let r = self.decor_shadow_range.max(1.0);
        let (lo, hi) = d.bounds;
        let (x0, x1) = ((c.x - r).max(lo.x), (c.x + r).min(hi.x));
        let (z0, z1) = ((c.z - r).max(lo.z), (c.z + r).min(hi.z));
        if x0 < x1 && z0 < z1 {
            for k in 0..8 {
                pts.push(Vec3::new(
                    if k & 1 == 0 { x0 } else { x1 },
                    if k & 2 == 0 { c.y - 10.0 } else { c.y + 30.0 },
                    if k & 4 == 0 { z0 } else { z1 },
                ));
            }
        }
        let near = shadow_fit(light, &pts, self.shadow_size, DECOR_SHADOW_BACK);
        let far = if self.decor_shadow_far > r {
            shadow_fit(light, &far_shadow_box(c, self.decor_shadow_far, d.bounds), self.shadow_size, DECOR_SHADOW_BACK)
        } else {
            None
        };
        [chars, near, far]
    }

    pub fn create_target(&self, width: u32, height: u32) -> Target {
        Target::new(&self.device, width, height, self.samples, &self.post)
    }

    /// Image d'export (photo, image de vidéo) en RGBA8 sRGB, `width` × `height` : rendue
    /// `supersample` fois plus grande, réduite, puis rendue plus nette si le projet le demande.
    ///
    /// Au-delà de `EXPORT_TILE` pixels de côté, l'image suréchantillonnée est rendue par tuiles :
    /// chacune voit une part du cadre (projection décentrée) avec une marge tout autour, pour
    /// que l'occlusion, le bloom et la profondeur de champ aient leurs voisins ; seul son cœur
    /// est gardé. La taille n'est donc plus limitée par la carte graphique (photos 8K et plus,
    /// 4K suréchantillonnées 3×), et la mémoire reste celle d'une tuile. L'occlusion, dont la
    /// portée dépasse la marge sur un gros plan, lit hors de la tuile la profondeur de l'image
    /// entière rendue d'abord en réduit.
    #[allow(clippy::too_many_arguments)]
    pub fn render_image(
        &mut self,
        view_proj: Mat4,
        eye: Vec3,
        items: &[DrawItem],
        lines: &Lines,
        width: u32,
        height: u32,
        supersample: u32,
    ) -> Vec<u8> {
        let job = self.start_image(view_proj, eye, items, lines, width, height, supersample);
        self.finish_image(job)
    }

    /// [`Self::render_image`] sans attendre les dernières tuiles : une vidéo lance l'image suivante avant
    /// de reprendre celle-ci avec [`Self::finish_image`], et la carte graphique ne s'arrête pas entre deux.
    #[allow(clippy::too_many_arguments)]
    pub fn start_image(
        &mut self,
        view_proj: Mat4,
        eye: Vec3,
        items: &[DrawItem],
        lines: &Lines,
        width: u32,
        height: u32,
        supersample: u32,
    ) -> ImageJob {
        let ss = supersample.clamp(1, 4);
        let (fw, fh) = (width * ss, height * ss);
        let tiled = fw > EXPORT_TILE || fh > EXPORT_TILE;
        let margin = if tiled { EXPORT_MARGIN } else { 0 };
        // cœur des tuiles : multiple du suréchantillonnage et de 64 (les niveaux du bloom, jusqu'à
        // 1/64, tombent alors sur la même grille d'une tuile à l'autre), au plus EXPORT_TILE avec
        // ses marges
        let align = if ss == 3 { 192 } else { 64 };
        let core = |full: u32| -> (u32, u32) {
            if !tiled {
                return (full, 1);
            }
            let room = (EXPORT_TILE - 2 * margin) / align * align;
            let n = full.div_ceil(room);
            (full.div_ceil(n).div_ceil(align) * align, n)
        };
        let ((cw, nx), (ch, ny)) = (core(fw), core(fh));
        let (tw, th) = (cw + 2 * margin, ch + 2 * margin);
        let target = match self.export_target.take() {
            Some(t) if t.width == tw && t.height == th && t.samples == self.samples => t,
            _ => self.create_target(tw, th),
        };
        let saved = (self.post_settings, self.render_ss);
        self.image_shadows = Some(false);
        self.render_ss = ss as f32;
        // netteté après réduction (sur le processeur) quand l'image est suréchantillonnée
        self.post_settings.gpu_sharpen = ss == 1;
        self.post_settings.grain_cell = ss as f32;
        self.post_settings.max_coc = if tiled { margin as f32 } else { 256.0 };
        // occlusion d'une photo par tuiles : son rayon (0,3 m sur un personnage à 2 m) couvre bien
        // plus que la marge. On rend d'abord l'image entière réduite (au plus EXPORT_TILE de côté,
        // sans post-traitement) ; chaque tuile lit sa profondeur pour les points hors d'elle. Les
        // reflets d'écran y cherchent tout ce qu'ils montrent, sans quoi chaque tuile aurait les siens.
        let guide = (tiled && (self.post_settings.ao > 0.0 || self.post_settings.ssr > 0.0)).then(|| {
            let k = fw.max(fh).div_ceil(EXPORT_TILE).max(1);
            let (gw, gh) = (fw.div_ceil(k), fh.div_ceil(k));
            let g = match self.export_guide.take() {
                Some(g) if g.width == gw && g.height == gh && g.samples == self.samples => g,
                _ => self.create_target(gw, gh),
            };
            let keep = self.post_settings;
            self.post_settings.ao = 0.0;
            self.post_settings.ssr = 0.0;
            self.post_settings.bloom = 0.0;
            self.post_settings.fx.lens_dirt = 0.0;
            self.post_settings.fx.sun_flare = 0.0;
            self.post_settings.fx.dof = false;
            self.post_settings.fx.motion_blur = 0.0;
            self.render(Some(&g), view_proj, eye, items, lines);
            self.post_settings = keep;
            self.post_settings.ao_guide = Some((view_proj, [g.width, g.height]));
            g
        });
        let mut target = target;
        target.post.set_ao_guide(&self.device, &self.post, &target.depth, guide.as_ref().map(|g| (&g.depth, &g.post.hdr_view)));
        let mut out = vec![0u8; (width * height * 4) as usize];
        // la carte graphique dessine les tuiles suivantes pendant que le processeur réduit les premières
        let mut waiting: std::collections::VecDeque<TileRead> = Default::default();
        // caméra au début de la pose du flou de mouvement, vue de chaque tuile comme l'image
        let prev_vp = self.post_settings.prev_vp;
        for ty in 0..ny {
            for tx in 0..nx {
                // tuile : cœur [x0, x0 + cw) de l'image suréchantillonnée, marge comprise
                let (x0, y0) = (tx * cw, ty * ch);
                let (rx, ry) = (x0 as f32 - margin as f32, y0 as f32 - margin as f32);
                self.post_settings.frame = Some([rx, ry, fw as f32, fh as f32]);
                let proj = tile_projection(fw as f32, fh as f32, rx, ry, tw as f32, th as f32);
                self.post_settings.prev_vp = prev_vp.map(|p| proj * p);
                self.render(Some(&target), proj * view_proj, eye, items, lines);
                if waiting.len() == TILES_IN_FLIGHT {
                    self.finish_tile(waiting.pop_front(), ss, &mut out, width);
                }
                // seul le cœur est relu (la dernière rangée et la dernière colonne débordent de l'image)
                let (kw, kh) = (cw.min(fw - x0), ch.min(fh - y0));
                waiting.push_back(self.read_tile(&target, [margin, margin, kw, kh], [x0 / ss, y0 / ss]));
            }
        }
        self.image_shadows = None;
        let sharpen = if ss > 1 { self.post_settings.fx.sharpen } else { 0.0 };
        (self.post_settings, self.render_ss) = saved;
        if guide.is_some() {
            target.post.set_ao_guide(&self.device, &self.post, &target.depth, None);
            self.export_guide = guide;
        }
        self.export_target = Some(target);
        ImageJob { waiting, out, width, height, ss, sharpen }
    }

    /// Attend la fin d'une image lancée par [`Self::start_image`].
    pub fn finish_image(&mut self, mut job: ImageJob) -> Vec<u8> {
        while !job.waiting.is_empty() {
            self.finish_tile(job.waiting.pop_front(), job.ss, &mut job.out, job.width);
        }
        crate::post::sharpen(&mut job.out, job.width, job.height, job.sharpen);
        job.out
    }

    /// Demande la relecture d'une part `[x, y, largeur, hauteur]` d'une cible, sans l'attendre ; `at` : sa
    /// place dans l'image réduite.
    fn read_tile(&mut self, t: &Target, [x, y, w, h]: [u32; 4], at: [u32; 2]) -> TileRead {
        let stride = (4 * w).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = stride as u64 * h as u64;
        let buf = match self.export_buffers.iter().position(|b| b.size() >= size) {
            Some(k) => self.export_buffers.swap_remove(k),
            None => self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("relecture d'une tuile"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
        };
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &t.resolve,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let sent = self.queue.submit(Some(enc.finish()));
        buf.slice(..size).map_async(wgpu::MapMode::Read, |_| {});
        TileRead { buf, sent, size, stride, width: w, height: h, at }
    }

    /// Attend une tuile demandée par [`Self::read_tile`] et la pose, réduite `ss` fois, dans l'image `out`.
    fn finish_tile(&mut self, tile: Option<TileRead>, ss: u32, out: &mut [u8], out_width: u32) {
        let Some(t) = tile else { return };
        self.device.poll(wgpu::Maintain::WaitForSubmissionIndex(t.sent));
        {
            let data = t.buf.slice(..t.size).get_mapped_range();
            downsample_into(&data, t.stride as usize, [t.width, t.height], ss, out, out_width, t.at);
        }
        t.buf.unmap();
        self.export_buffers.push(t.buf);
    }

    /// Libère la cible des exports (après une photo, ou à la fin d'une vidéo).
    pub fn release_export_target(&mut self) {
        self.export_target = None;
        self.export_guide = None;
        self.export_buffers.clear();
    }
}

/// Densité de l'air pour les rayons du soleil, à la force 1 (par m). Avec une diffusion très
/// tournée vers l'avant ([`SUN_RAYS_ANISOTROPY`]), face au soleil, 60 m d'air éclairé ajoutent
/// environ la moitié de la lumière du soleil ; de côté ou dos au soleil, presque rien (sinon tout
/// terrain dégagé se couvre d'un voile laiteux).
const SUN_RAYS_DENSITY: f32 = 0.0006;
/// Anisotropie de Henyey-Greenstein des rayons du soleil (0 : même diffusion partout).
const SUN_RAYS_ANISOTROPY: f32 = 0.7;

/// Tuile d'une image d'export en cours de relecture.
struct TileRead {
    buf: wgpu::Buffer,
    /// à attendre avant de lire le tampon
    sent: wgpu::SubmissionIndex,
    size: u64,
    /// octets par ligne, alignement compris
    stride: u32,
    width: u32,
    height: u32,
    /// coin dans l'image réduite
    at: [u32; 2],
}

/// Image d'export dont les dernières tuiles sont encore sur la carte graphique (voir
/// [`Renderer::start_image`]).
pub struct ImageJob {
    waiting: std::collections::VecDeque<TileRead>,
    out: Vec<u8>,
    width: u32,
    height: u32,
    ss: u32,
    /// netteté à appliquer après la réduction
    sharpen: f32,
}

/// Tuiles envoyées à la carte graphique sans attendre les précédentes : au-delà, elle a déjà de quoi
/// s'occuper, et chacune garde jusqu'à 45 Mo en mémoire.
const TILES_IN_FLIGHT: usize = 3;

/// Côté maximal d'une cible d'export avant de passer aux tuiles (pixels).
const EXPORT_TILE: u32 = 4096;
/// Marge autour du cœur d'une tuile (pixels de rendu) : portée de l'occlusion, du bloom et de
/// la profondeur de champ.
const EXPORT_MARGIN: u32 = 256;

/// Matrice qui ramène le rectangle (`x`, `y`, `w`, `h`) d'une image de `full_w` × `full_h`
/// pixels (origine en haut à gauche) au cadre entier : à composer avant la projection.
fn tile_projection(full_w: f32, full_h: f32, x: f32, y: f32, w: f32, h: f32) -> Mat4 {
    let (sx, sy) = (full_w / w, full_h / h);
    // centre du rectangle en coordonnées normalisées du cadre (y vers le haut)
    let cx = (x + w * 0.5) / full_w * 2.0 - 1.0;
    let cy = 1.0 - (y + h * 0.5) / full_h * 2.0;
    Mat4::from_cols(
        glam::Vec4::new(sx, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, sy, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
        glam::Vec4::new(-sx * cx, -sy * cy, 0.0, 1.0),
    )
}

/// Projection du soleil cadrée sur une scène.
struct ShadowFit {
    light_vp: Mat4,
    /// taille d'un texel de la carte d'ombre (m)
    texel: f32,
    center: Vec3,
}

/// Hauteur minimale (degrés) de la lumière du soleil sur les surfaces, avec un ciel de carte. Sur
/// une capture du jeu à l'aube (Indar, 4,9 h), l'ombre d'un muret a la longueur que donne une
/// lumière entre 4,5° et 5°, alors que le disque est à 1° de l'horizon. Une seule vue le montre.
const MIN_LIGHT_ELEVATION: f32 = 5.0;

/// `light_dir` (vers le sol) relevée à [`MIN_LIGHT_ELEVATION`] sans changer de cap.
fn raise_light(light_dir: Vec3) -> Vec3 {
    let d = light_dir.normalize_or(Vec3::NEG_Y);
    let (s, c) = MIN_LIGHT_ELEVATION.to_radians().sin_cos();
    let flat = Vec3::new(d.x, 0.0, d.z);
    if -d.y >= s || flat.length_squared() < 1e-8 {
        return light_dir;
    }
    flat.normalize() * c - Vec3::Y * s
}

/// Contenu de la carte des ombres lointaines (voir [`Renderer::far_shadow_drawn`]).
#[derive(Clone, Copy, PartialEq)]
struct FarShadowKey {
    light_vp: Mat4,
    decor: u64,
    lift: f32,
    models: usize,
    /// feuillages dont la texture est arrivée
    leaves: usize,
}

/// Coins de la zone des ombres lointaines : `r` mètres autour de `c` (calé sur une grille, pour ne
/// pas bouger à chaque pas d'un personnage), sans dépasser le décor.
fn far_shadow_box(c: Vec3, r: f32, (lo, hi): (Vec3, Vec3)) -> Vec<Vec3> {
    let c = (c / FAR_SHADOW_STEP).round() * FAR_SHADOW_STEP;
    let (a, b) = ((c - Vec3::splat(r)).max(lo), (c + Vec3::splat(r)).min(hi));
    if a.cmpgt(b).any() {
        return Vec::new();
    }
    (0..8)
        .map(|k| {
            Vec3::new(
                if k & 1 == 0 { a.x } else { b.x },
                if k & 2 == 0 { a.y } else { b.y },
                if k & 4 == 0 { a.z } else { b.z },
            )
        })
        .collect()
}

/// Projection orthographique vue du soleil qui contient tous les points (avec une marge de
/// 40 cm pour l'épaisseur des corps autour des os). Le plan lointain va bien au-delà, pour que le
/// sol et tout ce qui est derrière reçoivent l'ombre.
fn shadow_fit(light_dir: Vec3, pts: &[Vec3], size: u32, extra_near: f32) -> Option<ShadowFit> {
    if pts.is_empty() {
        return None;
    }
    const MARGIN: f32 = 0.4;
    let d = light_dir.try_normalize()?;
    let center = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    let up = if d.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let view = Mat4::look_at_rh(center - d * 100.0, center, up);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in pts {
        let q = view.transform_point3(*p);
        lo = lo.min(q);
        hi = hi.max(q);
    }
    // carré, pour des texels isotropes
    let half = ((hi.x - lo.x).max(hi.y - lo.y) * 0.5 + MARGIN).max(0.5);
    let (cx, cy) = ((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5);
    // vue RH : on regarde vers -z ; les points sont à -z entre -hi.z et -lo.z
    // `extra_near` recule le plan proche (le décor devant le soleil projette son ombre) ; en
    // orthographique, un plan proche négatif reste valable
    let near = if extra_near > 0.0 { -hi.z - MARGIN - extra_near } else { (-hi.z - MARGIN).max(0.01) };
    let far = -lo.z + 200.0;
    let proj = Mat4::orthographic_rh(cx - half, cx + half, cy - half, cy + half, near, far);
    Some(ShadowFit { light_vp: proj * view, texel: 2.0 * half / size as f32, center })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nappe de brouillard du jeu : réglages de son matériau `GroundFog`, défauts du shader pour ceux
    /// qu'il n'a pas. `cargo test --release -p planet-studio -- --ignored ground_fog_material`
    #[test]
    #[ignore]
    fn ground_fog_material() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = forgelight::GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let model = game.load_model("Common_Props_Vol_Fog_Lod0.dme").unwrap();
        let m = &model.meshes[0];
        assert_eq!(m.material_definition, "GroundFog");
        let f = ForceField::of(m).unwrap();
        assert_eq!(f.kind, FieldKind::GroundFog);
        // (sans `DepthImpact` dans le matériau : 0,2 du shader)
        assert_eq!(f.k[0], [0.2, 0.025, 0.025, 2.0]);
        assert_eq!(f.k[1], [4.0, 0.65, 1.0, 0.0]);
    }

    /// `sample_pos` du shader : ses nombres codent les motifs MSAA normalisés (en seizièmes de pixel),
    /// ceux que la carte graphique emploie.
    #[test]
    fn msaa_sample_positions() {
        for (x, y, want) in [
            (0x4cu32, 0x4cu32, &[(4, 4), (-4, -4)][..]),
            (0xa2e6, 0xea62, &[(-2, -6), (6, -2), (-6, 2), (2, 6)]),
            (0xfb135d79, 0x1f7d39b5, &[(1, -3), (-1, 3), (5, 1), (-3, -5), (-5, 5), (-7, -1), (3, 7), (7, -7)]),
        ] {
            assert!(SHADER.contains(&format!("vec2<u32>({x:#x}u, {y:#x}u)")), "{x:#x}, {y:#x}");
            for (j, w) in want.iter().enumerate() {
                let at = |p: u32| ((p >> (4 * j)) & 15) as i32 - 8;
                assert_eq!((at(x), at(y)), *w, "{} échantillons, n° {j}", want.len());
            }
        }
    }

    /// Arbre d'Indar : son écorce suit le shader `Trunk` (couleur superposée `_TC`, relief de détail) et
    /// ses feuilles la teinte `OverlayB`. `cargo test --release -p planet-studio -- --ignored tree_materials`
    #[test]
    #[ignore]
    fn tree_materials() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = forgelight::GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        let model = game.load_model("Indar_Flora_Trees_Highlands01_Lod0.dme").unwrap();
        let bark = model.meshes.iter().find_map(structure_params).expect("écorce");
        assert_eq!((bark.kind, bark.k[0]), (5, 2.0));
        assert!((bark.detail_freq - 7.192).abs() < 1e-3, "{}", bark.detail_freq);
        assert_eq!(bark.tiling_overlay.as_deref(), Some("indar_flora_trees_highlands_bark_tc.dds"));
        let leaf = model.meshes.iter().find_map(foliage_params).expect("feuilles");
        for (a, b) in leaf.iter().zip([0.3, 0.342, 0.177]) {
            assert!((a - b).abs() < 1e-3, "{leaf:?}");
        }
    }

    /// L'eau de 2019 (rivières comprises) garde ses propres règles.
    #[test]
    fn recent_water_materials() {
        assert!(is_recent_water("Water2019") && is_recent_water("Water2022"));
        for m in ["Water", "StreamWater", "SwampWater", "StreamWater2019"] {
            assert!(!is_recent_water(m), "{m}");
        }
    }

    /// Armure Hardlight du TR : ses plaques suivent le shader `Hologram`, avec la trame d'hexagones
    /// pour texture (et non la cubemap de détail, qui les peignait en blanc) et les réglages de la
    /// palette. `cargo test --release -p planet-studio -- --ignored hologram_material`
    #[test]
    #[ignore]
    fn hologram_material() {
        let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(forgelight::app_data_dir().join("config.json")).unwrap()).unwrap();
        let game = forgelight::GameData::open(std::path::Path::new(cfg["game_path"].as_str().unwrap().trim())).unwrap();
        for (asset, tiling) in [("Armor_TR_Male_HeavyAssault_Look001Upgrade02_Holographic.adr", 9.0), ("Helmet_TR_Male_All_Look018.adr", 4.0)] {
            let model = game.load_model(asset).unwrap();
            let m = model.meshes.iter().find(|m| m.is_hologram()).expect(asset);
            assert_eq!(m.diffuse.as_deref(), Some("Hex.dds"), "{asset}");
            let f = ForceField::of(m).unwrap();
            assert_eq!(f.kind, FieldKind::Hologram);
            assert!((f.k[0][0] - 0.50196).abs() < 1e-4 && f.k[0][1] == 0.0, "{asset} : {:?}", f.k[0]);
            assert_eq!(f.k[1][2..], [tiling, tiling], "{asset}");
            assert_eq!(f.k[4][0], 2.0, "{asset} : motif sur UV1");
        }
    }

    /// La réduction moyenne en lumière linéaire : noir + blanc donne le gris moyen sRGB (188).
    #[test]
    fn tile_projection_maps_rectangle_to_frame() {
        // le quart en haut à droite d'une image 200 × 100
        let m = tile_projection(200.0, 100.0, 100.0, 0.0, 100.0, 50.0);
        // coin haut droit du cadre : reste le coin haut droit de la tuile
        let p = m * glam::Vec4::new(1.0, 1.0, 0.5, 1.0);
        assert!((p.x - 1.0).abs() < 1e-5 && (p.y - 1.0).abs() < 1e-5);
        // centre du cadre : coin bas gauche de la tuile
        let p = m * glam::Vec4::new(0.0, 0.0, 0.5, 1.0);
        assert!((p.x + 1.0).abs() < 1e-5 && (p.y + 1.0).abs() < 1e-5);
        // la profondeur et w ne changent pas (en coordonnées homogènes)
        let p = m * glam::Vec4::new(0.0, 0.0, 0.3, 2.0);
        assert!((p.z - 0.3).abs() < 1e-6 && (p.w - 2.0).abs() < 1e-6 && (p.x + 2.0).abs() < 1e-5);
    }

    #[test]
    fn downsample_is_linear() {
        let img = [0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255];
        let out = downsample(&img, 2, 2, 2);
        assert_eq!(out.len(), 4);
        assert!((out[0] as i32 - 188).abs() <= 1, "{}", out[0]);
        assert_eq!(downsample(&img, 2, 2, 1), img.to_vec());
    }

    /// Tous les points cadrés tombent dans la carte, en profondeur 0..1.
    #[test]
    fn far_shadows_stay_put_and_inside_the_scenery() {
        let bounds = (Vec3::new(-4000.0, -100.0, -300.0), Vec3::new(4000.0, 250.0, 4000.0));
        let a = far_shadow_box(Vec3::new(3.0, 1.0, -8.0), 1500.0, bounds);
        // un personnage qui marche ne déplace pas la carte
        assert_eq!(a, far_shadow_box(Vec3::new(11.0, 2.0, 6.0), 1500.0, bounds));
        assert_eq!((a[0], a[7]), (Vec3::new(-1500.0, -100.0, -300.0), Vec3::new(1500.0, 250.0, 1500.0)));
        // hors du décor : pas de carte
        assert!(far_shadow_box(Vec3::new(0.0, 0.0, -9000.0), 1500.0, bounds).is_empty());
    }

    #[test]
    fn low_sun_light_is_raised_without_turning() {
        let at = |deg: f32| {
            let (s, c) = deg.to_radians().sin_cos();
            Vec3::new(0.6 * c, -s, -0.8 * c)
        };
        assert!((raise_light(at(1.0)) - at(MIN_LIGHT_ELEVATION)).length() < 1e-4);
        assert_eq!(raise_light(at(20.0)), at(20.0));
        assert_eq!(raise_light(Vec3::NEG_Y), Vec3::NEG_Y);
    }

    #[test]
    fn shadow_fit_contains_points() {
        let pts = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.3, 1.8, 0.2), Vec3::new(-2.0, 1.0, 5.0)];
        let f = shadow_fit(Vec3::new(-0.4, -0.8, -0.45), &pts, 4096, 0.0).unwrap();
        for p in pts {
            let c = f.light_vp.project_point3(p);
            assert!(c.x.abs() < 1.0 && c.y.abs() < 1.0 && c.z > 0.0 && c.z < 1.0, "{p} -> {c}");
        }
        // un point du sol plus loin du soleil reste devant le plan lointain
        let c = f.light_vp.project_point3(Vec3::new(1.0, 0.0, 1.0));
        assert!(c.z > 0.0 && c.z < 1.0);
        assert!(shadow_fit(Vec3::ZERO, &pts, 4096, 0.0).is_none());
    }
}

/// Réduit une image RGBA8 sRGB d'un facteur entier (moyenne en lumière linéaire), pour le
/// suréchantillonnage des exports.
#[cfg(test)]
fn downsample(rgba: &[u8], width: u32, height: u32, factor: u32) -> Vec<u8> {
    let (ow, oh) = (width / factor, height / factor);
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    downsample_into(rgba, width as usize * 4, [width, height], factor, &mut out, ow, [0, 0]);
    out
}

/// Réduit une image RGBA8 sRGB d'un facteur entier (moyenne en lumière linéaire) et la pose dans une
/// autre, large de `out_width` pixels, le coin en `at`. `stride` : octets par ligne de `rgba`.
fn downsample_into(rgba: &[u8], stride: usize, [w, h]: [u32; 2], factor: u32, out: &mut [u8], out_width: u32, [ox, oy]: [u32; 2]) {
    use rayon::prelude::*;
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
    let f = factor.max(1) as usize;
    let (ow, oh) = (w as usize / f, h as usize / f);
    let (row, ox, oy) = (out_width as usize * 4, ox as usize * 4, oy as usize);
    let n = (f * f) as f32;
    out[oy * row..(oy + oh) * row].par_chunks_mut(row).enumerate().for_each(|(y, line)| {
        let line = &mut line[ox..ox + ow * 4];
        if f == 1 {
            line.copy_from_slice(&rgba[y * stride..y * stride + ow * 4]);
            return;
        }
        for (x, o) in line.chunks_exact_mut(4).enumerate() {
            let mut acc = [0.0f32; 4];
            for sy in 0..f {
                let i = (y * f + sy) * stride + x * f * 4;
                for p in rgba[i..i + f * 4].chunks_exact(4) {
                    for k in 0..3 {
                        acc[k] += lut[p[k] as usize];
                    }
                    acc[3] += p[3] as f32;
                }
            }
            for k in 0..3 {
                o[k] = enc(acc[k] / n);
            }
            o[3] = (acc[3] / n).round() as u8;
        }
    });
}

/// Texture en niveaux de gris : aucun pixel d'un petit niveau de mip (16 px de côté) n'a de
/// canaux qui s'écartent de plus de 6/255.
fn is_greyscale(img: &dds::Image) -> bool {
    let Ok((_, _, px)) = img.small_level_rgba(16) else { return false };
    !px.is_empty() && px.chunks_exact(4).all(|p| p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) <= 6)
}
