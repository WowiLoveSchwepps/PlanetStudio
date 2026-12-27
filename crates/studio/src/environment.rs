//! Ambiances : éclairage d'environnement tiré des panoramas du jeu.
//!
//! Le jeu contient, par continent, un panorama équirectangulaire du terrain lointain
//! (`<continent>_ambient_c.dds`, 256×128). Son alpha masque le ciel, laissé noir : on y place le
//! ciel du dôme `ambient_blue_dome.tga`, teinté près de l'horizon par la brume des reliefs
//! lointains (ce choix est le nôtre, le jeu ne fournit pas de ciel par continent).
//! Le panorama obtenu sert à deux choses :
//! - l'éclairage diffus, réduit à 9 harmoniques sphériques (convolution en cosinus) ;
//! - les reflets, lus dans des niveaux de mip de plus en plus flous selon la rugosité.
//!
//! Avec un décor, l'ambiance vient plutôt du ciel de la carte à l'heure choisie ([`from_sky`],
//! repris de PlanetSideLocal) ; le brouillard du jeu y prend aussi sa couleur.

use anyhow::{Context, Result};
use forgelight::{dds, GameData};
use serde::{Deserialize, Serialize};
use crate::anim::{AmbState, SunState, DEFAULT_BACKGROUND};
use glam::Vec3;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ambiance {
    /// éclairage fixe d'origine (dôme gris, lumière de remplissage)
    #[default]
    Studio,
    /// Indar : panorama des canyons, celui que la carte cite (`<Probe>` de `sky_Indar.xml`)
    Indar,
    /// Indar : panorama des hauts plateaux (savane, arbres), `indar_highlands_c.dds`
    IndarHighlands,
    Amerish,
    Esamir,
    Nexus,
    /// dôme ciel bleu / sol brun du jeu
    BlueDome,
    /// ambiance extérieure générique du jeu
    Outdoor,
}

impl Ambiance {
    pub const ALL: [Ambiance; 8] = [
        Self::Studio,
        Self::Indar,
        Self::IndarHighlands,
        Self::Amerish,
        Self::Esamir,
        Self::Nexus,
        Self::BlueDome,
        Self::Outdoor,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Studio => tr!("Studio (éclairage fixe)", "Studio (fixed lighting)"),
            Self::Indar => "Indar (canyons)",
            Self::IndarHighlands => tr!("Indar (savane)", "Indar (savanna)"),
            Self::Amerish => "Amerish",
            Self::Esamir => "Esamir",
            Self::Nexus => "Nexus",
            Self::BlueDome => tr!("Dôme ciel bleu", "Blue sky dome"),
            Self::Outdoor => tr!("Extérieur par défaut", "Default outdoor"),
        }
    }

    /// Nom court (ligne de commande).
    pub fn key(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Indar => "indar",
            Self::IndarHighlands => "indar-savane",
            Self::Amerish => "amerish",
            Self::Esamir => "esamir",
            Self::Nexus => "nexus",
            Self::BlueDome => "dome",
            Self::Outdoor => "exterieur",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key().eq_ignore_ascii_case(s))
    }

    fn terrain(self) -> Option<&'static str> {
        match self {
            // Indar n'a pas de `indar_ambient_c.dds` : son panorama porte le nom de la région
            Self::Indar => Some("indar_canyons_c.dds"),
            Self::IndarHighlands => Some("indar_highlands_c.dds"),
            Self::Amerish => Some("amerish_ambient_c.dds"),
            Self::Esamir => Some("esamir_ambient_c.dds"),
            Self::Nexus => Some("nexus_ambient_c.dds"),
            _ => None,
        }
    }
}

/// Réglages d'éclairage enregistrés avec le projet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lighting {
    pub ambiance: Ambiance,
    /// rotation du panorama autour de la verticale (degrés)
    pub rotation: f32,
    /// multiplicateur de l'ambiance (1 = même niveau moyen que le studio)
    pub intensity: f32,
    /// ombres portées du soleil (personnages et sol)
    pub shadows: bool,
    /// opacité de l'ombre sur le sol (0 = aucune)
    pub ground_shadow: f32,
    /// le décor (arbres, bâtiments) fait de l'ombre aux personnages ; décoché, ils restent
    /// éclairés par le soleil même sous la canopée (éclairage de cinéma)
    pub decor_shades_actors: bool,
    /// soleil : azimut (degrés, 0 = vers +Z, 90 = vers +X), hauteur au-dessus de l'horizon (degrés)
    pub sun_azimuth: f32,
    pub sun_elevation: f32,
    /// couleur du soleil (RVB 0..1, comme le sélecteur de couleur) et intensité (1 = studio)
    pub sun_color: [f32; 3],
    pub sun_intensity: f32,
    /// couleur de fond de la vue et des exports (linéaire)
    pub background: [f32; 3],
}

impl Default for Lighting {
    fn default() -> Self {
        // azimut et hauteur donnent la lumière d'origine du studio, (-0,4 ; -0,8 ; -0,45)
        Self {
            ambiance: Ambiance::Studio,
            rotation: 0.0,
            intensity: 1.0,
            shadows: true,
            ground_shadow: 0.6,
            decor_shades_actors: true,
            sun_azimuth: 41.6,
            sun_elevation: 53.0,
            sun_color: [1.0, 1.0, 1.0],
            sun_intensity: 1.0,
            background: DEFAULT_BACKGROUND,
        }
    }
}

/// Réglages de soleil prédéfinis : (nom, azimut, hauteur, couleur, intensité).
pub const SUN_PRESETS: [(&str, f32, f32, [f32; 3], f32); 5] = [
    ("Studio", 41.6, 53.0, [1.0, 1.0, 1.0], 1.0),
    ("Midi", 20.0, 75.0, [1.0, 0.97, 0.92], 1.15),
    ("Matin", 70.0, 20.0, [1.0, 0.85, 0.65], 0.9),
    ("Coucher", -60.0, 8.0, [1.0, 0.55, 0.3], 0.85),
    ("Nuit (lune)", 150.0, 35.0, [0.55, 0.65, 1.0], 0.3),
];

/// Nom affiché d'un réglage de soleil prédéfini (`SUN_PRESETS`, dont les noms servent aussi de clés).
pub fn sun_preset_label(name: &str) -> &str {
    if !crate::i18n::en() {
        return name;
    }
    match name {
        "Midi" => "Noon",
        "Matin" => "Morning",
        "Coucher" => "Sunset",
        "Nuit (lune)" => "Night (moon)",
        n => n,
    }
}

/// Heure du ciel de la carte qui va avec un réglage de soleil prédéfini (`None` : « Studio »).
pub fn preset_sky_hour(i: usize) -> Option<f32> {
    match SUN_PRESETS.get(i)?.0 {
        "Midi" => Some(13.0),
        "Matin" => Some(7.0),
        "Coucher" => Some(20.0),
        "Nuit (lune)" => Some(0.0),
        _ => None,
    }
}

impl Lighting {
    /// Direction vers laquelle le soleil éclaire (du soleil vers la scène).
    pub fn light_dir(&self) -> Vec3 {
        let (az, el) = (self.sun_azimuth.to_radians(), self.sun_elevation.clamp(1.0, 90.0).to_radians());
        -Vec3::new(el.cos() * az.sin(), el.sin(), el.cos() * az.cos())
    }

    /// Couleur × intensité du soleil, prête pour le shader (le studio éclairait à 0,95).
    pub fn sun_radiance(&self) -> Vec3 {
        Vec3::from(self.sun_color.map(|c| c.max(0.0))) * self.sun_intensity.max(0.0) * 0.95
    }

    pub fn apply_preset(&mut self, i: usize) {
        if let Some(s) = preset_state(i) {
            self.set_sun_state(s);
        }
    }

    /// Soleil fixe des réglages.
    pub fn sun_state(&self) -> SunState {
        SunState {
            azimuth: self.sun_azimuth,
            elevation: self.sun_elevation,
            color: self.sun_color,
            intensity: self.sun_intensity,
        }
    }

    pub fn set_sun_state(&mut self, s: SunState) {
        self.sun_azimuth = s.azimuth;
        self.sun_elevation = s.elevation;
        self.sun_color = s.color;
        self.sun_intensity = s.intensity;
    }

    /// Mêmes réglages avec un autre soleil (soleil animé à une image donnée).
    pub fn with_sun(&self, s: SunState) -> Self {
        let mut l = self.clone();
        l.set_sun_state(s);
        l
    }

    /// Partie animable de l'ambiance (rotation, intensité, fond).
    pub fn amb_state(&self) -> AmbState {
        AmbState { rotation: self.rotation, intensity: self.intensity, background: self.background }
    }

    pub fn set_amb_state(&mut self, s: AmbState) {
        self.rotation = s.rotation;
        self.intensity = s.intensity;
        self.background = s.background;
    }
}

/// État d'un préréglage de soleil.
pub fn preset_state(i: usize) -> Option<SunState> {
    SUN_PRESETS
        .get(i)
        .map(|&(_, azimuth, elevation, color, intensity)| SunState { azimuth, elevation, color, intensity })
}

/// Préréglage dont le nom commence par `name` (sans tenir compte de la casse).
pub fn preset_by_name(name: &str) -> Option<usize> {
    let n = name.to_lowercase();
    SUN_PRESETS.iter().position(|p| p.0.to_lowercase().starts_with(&n))
}

/// Panorama prêt pour le GPU.
pub struct EnvMap {
    pub width: u32,
    pub height: u32,
    /// niveaux de mip (flou croissant), RGBA8 sRGB, ou RGBA16F si `float`
    pub mips: Vec<Vec<u8>>,
    /// demi-flottants (ciel de la carte) : le soleil bas y dépasse 1, et 8 bits feraient des
    /// paliers dans le brouillard, qui lit ces niveaux
    pub float: bool,
    /// éclairement diffus divisé par π (9 coefficients RGB), voir [`sh_basis`]
    pub sh: [[f32; 3]; 9],
    /// exposition commune à toutes les ambiances (le dôme du jeu y a le niveau moyen du studio)
    pub scale: f32,
}

const W: usize = 256;
const H: usize = 128;
/// éclairement moyen visé, égal à celui de l'éclairage studio (dôme de 0,22 à 0,42)
const TARGET_MEAN: f32 = 0.32;

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}

/// Image linéaire RGBA (alpha brut entre 0 et 1).
struct Pano {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Pano {
    fn from_image(img: &dds::Image) -> Self {
        let (w, h) = (img.width as usize, img.height as usize);
        let px = img.mips[0]
            .chunks_exact(4)
            .map(|p| [srgb_to_linear(p[0]), srgb_to_linear(p[1]), srgb_to_linear(p[2]), p[3] as f32 / 255.0])
            .collect();
        Self { w, h, px }
    }

    /// Lecture bilinéaire ; u boucle, v est borné.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u * self.w as f32 - 0.5;
        let y = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let xi = |x: f32| (x as i64).rem_euclid(self.w as i64) as usize;
        let (xa, xb) = (xi(x0), xi(x0 + 1.0));
        let (ya, yb) = (y0 as usize, (y0 as usize + 1).min(self.h - 1));
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        let mut out = [0.0; 4];
        for (i, o) in out.iter_mut().enumerate() {
            let top = p(xa, ya)[i] * (1.0 - fx) + p(xb, ya)[i] * fx;
            let bot = p(xa, yb)[i] * (1.0 - fx) + p(xb, yb)[i] * fx;
            *o = top * (1.0 - fy) + bot * fy;
        }
        out
    }

    fn resized(&self, w: usize, h: usize) -> Self {
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                px.push(self.sample((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32));
            }
        }
        Self { w, h, px }
    }
}

/// Direction d'un texel : u = 0,5 regarde vers +Z, v = 0 est le zénith (+Y).
/// Le shader fait l'inverse avec `atan2(x, z)` et `acos(y)`.
fn direction(u: f32, v: f32) -> [f32; 3] {
    let phi = (u - 0.5) * 2.0 * PI;
    let theta = v * PI;
    [theta.sin() * phi.sin(), theta.cos(), theta.sin() * phi.cos()]
}

/// Base des harmoniques sphériques réelles jusqu'à l'ordre 2 (même formule dans le shader).
pub fn sh_basis([x, y, z]: [f32; 3]) -> [f32; 9] {
    [
        0.282_095,
        0.488_603 * y,
        0.488_603 * z,
        0.488_603 * x,
        1.092_548 * x * y,
        1.092_548 * y * z,
        0.315_392 * (3.0 * z * z - 1.0),
        1.092_548 * x * z,
        0.546_274 * (x * x - y * y),
    ]
}

/// Construit le panorama d'une ambiance (`None` pour le studio).
pub fn build(gd: &GameData, ambiance: Ambiance) -> Result<Option<EnvMap>> {
    let load = |name: &str| -> Result<Pano> {
        Ok(Pano::from_image(&gd.load_texture(name).with_context(|| format!("ambiance : {name}"))?))
    };
    if ambiance == Ambiance::Studio {
        return Ok(None);
    }
    let dome = load("ambient_blue_dome.tga")?.resized(W, H);
    // une seule exposition pour toutes les ambiances, calée sur le dôme : un continent enneigé
    // éclaire plus qu'une forêt sombre
    let scale = exposure(&dome);
    let pano = match ambiance {
        Ambiance::Studio => unreachable!(),
        Ambiance::BlueDome => dome,
        Ambiance::Outdoor => load("ambient_outdoordefault.tga")?.resized(W, H),
        a => with_sky(&load(a.terrain().unwrap())?.resized(W, H), &dome),
    };
    Ok(Some(finish(&pano, scale)))
}

fn luminance(c: [f32; 4]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Complète un panorama de terrain (ciel masqué) avec le ciel du dôme.
///
/// Le bas du ciel prend la teinte de la brume d'horizon, estimée sur les reliefs lointains du
/// panorama, puis rejoint la couleur du dôme au zénith. La luminosité du dôme est conservée.
fn with_sky(terrain: &Pano, dome: &Pano) -> Pano {
    // brume : moyenne des premiers texels de terrain sous la ligne d'horizon de chaque colonne
    let (mut haze, mut n) = ([0.0f32; 4], 0.0);
    for x in 0..terrain.w {
        let Some(top) = (0..terrain.h).find(|&y| terrain.px[y * terrain.w + x][3] > 0.5) else { continue };
        for y in top..(top + 6).min(terrain.h) {
            let c = terrain.px[y * terrain.w + x];
            for k in 0..3 {
                haze[k] += c[k];
            }
            n += 1.0;
        }
    }
    let haze_lum = luminance(haze);
    let px = terrain
        .px
        .iter()
        .zip(&dome.px)
        .enumerate()
        .map(|(i, (t, s))| {
            let v = (i / terrain.w) as f32 / terrain.h as f32;
            let mut sky = *s;
            if n > 0.0 && haze_lum > 1e-5 {
                // 0 au zénith, 1 à l'horizon et en dessous
                let low = (v / 0.5).clamp(0.0, 1.0).powi(3);
                let k = luminance(*s) / haze_lum;
                for c in 0..3 {
                    sky[c] += (haze[c] * k - sky[c]) * low;
                }
            }
            let a = t[3];
            [sky[0] + (t[0] - sky[0]) * a, sky[1] + (t[1] - sky[1]) * a, sky[2] + (t[2] - sky[2]) * a, 1.0]
        })
        .collect();
    Pano { w: terrain.w, h: terrain.h, px }
}

impl EnvMap {
    /// Premier niveau en RGBA8 sRGB (contrôle visuel).
    pub fn preview(&self) -> Vec<u8> {
        if !self.float {
            return self.mips[0].clone();
        }
        let half = |p: &[u8]| half::f16::from_le_bytes([p[0], p[1]]).to_f32();
        self.mips[0]
            .chunks_exact(8)
            .flat_map(|p| [linear_to_srgb(half(p)), linear_to_srgb(half(&p[2..])), linear_to_srgb(half(&p[4..])), 255])
            .collect()
    }
}

/// Part de brume de la sonde du ciel (voir [`from_sky`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeFog {
    /// multiplicateur de la densité du brouillard
    pub density: f32,
    /// force de la brume dans la sonde (1 : comme le jeu, 0 : sans)
    pub strength: f32,
}

const SKY_W: usize = 512;
const SKY_H: usize = 256;

/// Direction d'un cap et d'une hauteur (degrés).
fn heading_dir(heading: f32, pitch: f32) -> [f32; 3] {
    let (h, p) = (heading.to_radians(), pitch.to_radians());
    [p.cos() * h.sin(), p.sin(), p.cos() * h.cos()]
}

/// Ciel `dome` vu à travers la part de brume `f`, de luminance `lum`, éclairée par le soleil diffusé
/// `sun` et par la part `back` de la sonde qui la contient (voir [`fog_in_probe`]).
fn hazed(dome: f32, f: f32, lum: f32, sun: f32, back: f32) -> f32 {
    ((1.0 - f) * dome + f * lum * sun) / (1.0 - f * lum * back).max(1e-3)
}

/// Brume rendue dans la sonde du ciel, comme le jeu : en mode sonde (`g_skyRenderMode` ≠ 0),
/// `Cloud.fx` dessine ses nuages sans test de profondeur et `fog.fx` met la profondeur à celle
/// du ciel. La sonde (`g_skyLightSampler`) contient donc sa propre brume, que le brouillard
/// relit ensuite (et l'éclairage d'ambiance, `globalLight.fx`). Rendue à chaque image, elle
/// converge vers le point fixe de `fog.fx` appliqué au ciel, par canal :
/// P = ((1 − f) D + f · lum · phase · soleil) / (1 − f · lum · part),
/// où D est le dôme, f la part de brume d'un rayon du ciel (distance (`FadeRange` proche +
/// lointain) / 2, densité selon l'altitude, œil au plancher) et lum la luminance de la couleur
/// du brouillard. Le soleil diffusé (orange au lever et au coucher) s'y accumule : sans elle,
/// la brume d'Indar à 19 h 30 sortait deux fois trop sombre et gris-bleu.
///
/// « part » est celle de la lumière du ciel dans la brume (`Sky::fog_sky`), comme dans la vue directe :
/// à 1, la brume blanche et presque opaque d'Hossin à 0 h 30 s'éclairait elle-même sans fin et
/// sortait deux fois trop claire (écart de 44 sur 255 avec le jeu, 9 à 0,3).
///
/// `sun_gain` : gain du soleil diffusé, par rapport à sa luminosité dans le studio.
fn fog_in_probe(pano: &mut Pano, sky: &crate::sky::Sky, pf: ProbeFog, sun_gain: f32) {
    let (Some(f), Some(s)) = (&sky.fog, &sky.sun) else { return };
    let density = f.density * pf.density.max(0.0);
    let kb = pf.strength.clamp(0.0, 1.0);
    if density <= 0.0 || !f.in_probe || kb <= 0.0 {
        return;
    }
    let fc = f.color;
    let lum = 0.299 * fc[0] + 0.587 * fc[1] + 0.114 * fc[2];
    let mn = fc[0].min(fc[1]).min(fc[2]);
    let chroma = fc.map(|c| c - mn);
    let sd = heading_dir(s.heading, s.pitch);
    let sun = s.color.map(|c| c * s.intensity * sun_gain);
    let dist = (f.fade[0] + f.fade[1].max(f.fade[0] + 1.0)) * 0.5;
    let (w, h) = (pano.w, pano.h);
    for y in 0..h {
        for x in 0..w {
            let d = dome_direction((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            // œil au plancher : e0 = 1
            let kk = d[1].max(0.0) * dist * f.gradient;
            let avg = if kk > 0.01 { (1.0 - (-kk).exp()) / kk } else { 1.0 };
            let fs = (1.0 - (-density * dist * avg).exp()) * kb;
            let ca = d[0] * sd[0] + d[1] * sd[1] + d[2] * sd[2];
            let a8 = (ca * 0.5 + 0.5).powi(8);
            let mie = 0.809_524 * (a8 * a8 + 0.25);
            let mie2 = 0.409_091 * (a8 + 0.5);
            let ray = 0.1875 * (ca * ca + 1.0);
            let px = &mut pano.px[y * w + x];
            for c in 0..3 {
                let k = (chroma[c] * 2.0 - 1.0).powi(2);
                let phase = mie2 + k * (mie + chroma[c] * (ray - mie) - mie2);
                px[c] = hazed(px[c], fs, lum, phase * sun[c], sky.fog_sky);
            }
        }
    }
}

/// Direction d'un texel du dôme du ciel et de la sonde : colonne u = cap / 360° (voir
/// `sky_color` dans `render.rs`), une demi-image plus loin que [`direction`].
fn dome_direction(u: f32, v: f32) -> [f32; 3] {
    direction(u + 0.5, v)
}

/// Ambiance d'une carte, d'après son ciel à l'heure choisie (repris de PlanetSideLocal) : le dôme
/// et son auréole, le relief lointain du continent (`<Probe>` du ciel) éclairé par le soleil et
/// ce dôme, et la brume. Dans les unités du studio (1 = plein soleil), avec le dôme tel que le
/// studio l'affiche (exposant HDR de son alpha compris), sauf la nuit sur les cartes où le jeu éclaire
/// plus cette sonde que le ciel visible (`Sky::probe_exposure`). Même repère que les autres
/// panoramas (u = 0,5 vers +Z).
///
/// Rend deux sondes : celle que relit le brouillard, avec la brume, et celle qui éclaire la scène.
/// Les ciels à l'exposition du jeu y gardent la brume, avec une part du soleil (voir
/// `sky::HAZE_LIGHT_SUN`). Les autres s'en passent : avec tout le soleil, elle rendait à l'aube des
/// ombres et des salles trop claires et trop roses.
pub fn from_sky(game: &GameData, sky: &crate::sky::Sky, fog: ProbeFog) -> (EnvMap, EnvMap) {
    let (w, h) = (SKY_W, SKY_H);
    let mut pano = match sky.image.to_rgba() {
        Ok(i) => Pano::from_image(&i).resized(w, h),
        // (alpha du dôme de midi d'Indar : exposant de référence)
        Err(_) => Pano { w, h, px: vec![[0.5, 0.6, 0.8, 186.0 / 255.0]; w * h] },
    };
    let aureole = sky.aureole().zip(sky.sun.as_ref());
    for y in 0..h {
        for x in 0..w {
            let d = dome_direction((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            // comme `sky_color` de `render.rs` : exposant HDR de l'alpha, puis `EvComp` (ou `ProbeEvComp`)
            let px = &mut pano.px[y * w + x];
            let k = crate::sky::dome_alpha_scale(px[3]) * sky.probe_exposure;
            for c in px.iter_mut().take(3) {
                *c *= k;
            }
            if let Some(((tail, core), s)) = &aureole {
                // (hauteur bornée à 1°, comme le disque)
                let sd = heading_dir(s.heading, s.pitch.clamp(1.0, 90.0));
                let k = crate::sky::aureole_profile(d, sd, crate::sky::GLARE[1], crate::sky::GLARE[2]);
                for c in 0..3 {
                    px[c] += (tail[c] + (core[c] - tail[c]) * k) * k;
                }
            }
        }
    }
    // sonde du continent : relief lointain, éclairé par le soleil d'après ses normales et par le ciel
    let load = |n: &str| game.load_texture(n).ok().and_then(|i| i.to_rgba().ok());
    if let Some((cn, nn)) = &sky.probe {
        if let Some(ci) = load(cn) {
            let color = Pano::from_image(&ci).resized(w, h);
            let normal = nn.as_deref().and_then(load).map(|n| {
                let raw = n.mips[0].chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]].map(|v| v as f32 / 255.0)).collect();
                Pano { w: n.width as usize, h: n.height as usize, px: raw }.resized(w, h)
            });
            let (sun_dir, sun) = match &sky.sun {
                Some(s) => (heading_dir(s.heading, s.pitch), s.color.map(|c| c * s.intensity)),
                None => ([0.0, 1.0, 0.0], [0.0; 3]),
            };
            // éclairement du ciel seul (moyenne de l'hémisphère haut)
            let mut sky_irr = [0.0f32; 3];
            for p in &pano.px[..w * h / 2] {
                for k in 0..3 {
                    sky_irr[k] += p[k] / (w * h / 2) as f32;
                }
            }
            for (i, p) in pano.px.iter_mut().enumerate() {
                let c = color.px[i];
                if c[3] < 0.01 {
                    continue;
                }
                let ndl = match &normal {
                    Some(n) => {
                        let d = [0, 1, 2].map(|k| n.px[i][k] * 2.0 - 1.0);
                        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-4);
                        ((d[0] * sun_dir[0] + d[1] * sun_dir[1] + d[2] * sun_dir[2]) / len).max(0.0)
                    }
                    None => sun_dir[1].max(0.0),
                };
                // convention du jeu (`globalLight`) : radiance = couleur × (soleil × N·L + ciel
                // moyen), sans division par π
                for k in 0..3 {
                    let lit = c[k] * (sun[k] * ndl + sky_irr[k]);
                    p[k] += (lit - p[k]) * c[3];
                }
            }
        }
    }
    let mut light = Pano { w, h, px: pano.px.clone() };
    if let Some(gain) = sky.haze_light {
        fog_in_probe(&mut light, sky, fog, gain);
    }
    fog_in_probe(&mut pano, sky, fog, 1.0);
    // du repère du dôme à celui des panoramas du studio : une demi-image
    for p in [&mut pano, &mut light] {
        for row in p.px.chunks_exact_mut(w) {
            row.rotate_left(w / 2);
        }
    }
    (finish_as(&pano, 1.0, true), finish_as(&light, 1.0, true))
}

/// Facteur qui ramène l'éclairement moyen d'un panorama au niveau du studio.
fn exposure(p: &Pano) -> f32 {
    let (mut sum, mut wsum) = (0.0f32, 0.0f32);
    for y in 0..p.h {
        let w = (((y as f32 + 0.5) / p.h as f32) * PI).sin();
        for x in 0..p.w {
            sum += luminance(p.px[y * p.w + x]) * w;
            wsum += w;
        }
    }
    let mean = sum / wsum.max(1e-6);
    if mean > 1e-4 {
        TARGET_MEAN / mean
    } else {
        1.0
    }
}

fn finish(p: &Pano, scale: f32) -> EnvMap {
    finish_as(p, scale, false)
}

fn finish_as(p: &Pano, scale: f32, float: bool) -> EnvMap {
    // projection sur les harmoniques sphériques
    let mut l = [[0.0f32; 3]; 9];
    let d_omega = (2.0 * PI / p.w as f32) * (PI / p.h as f32);
    for y in 0..p.h {
        let v = (y as f32 + 0.5) / p.h as f32;
        let w = d_omega * (v * PI).sin();
        for x in 0..p.w {
            let u = (x as f32 + 0.5) / p.w as f32;
            let basis = sh_basis(direction(u, v));
            let c = p.px[y * p.w + x];
            for (li, b) in l.iter_mut().zip(basis) {
                for k in 0..3 {
                    li[k] += c[k] * b * w;
                }
            }
        }
    }
    // convolution en cosinus (Ramamoorthi et Hanrahan), divisée par π
    let band = [1.0, 2.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 0.25, 0.25, 0.25, 0.25, 0.25];
    for (li, f) in l.iter_mut().zip(band) {
        for c in li.iter_mut() {
            *c *= f;
        }
    }
    // niveaux de mip moyennés en linéaire
    let mut levels = vec![(p.w, p.h, p.px.clone())];
    while let Some((w, h, px)) = levels.last().filter(|(w, h, _)| *w > 1 || *h > 1) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut out = vec![[0.0f32; 4]; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let mut acc = [0.0; 4];
                let mut n = 0.0;
                for sy in (y * 2)..((y * 2 + 2).min(*h)) {
                    for sx in (x * 2)..((x * 2 + 2).min(*w)) {
                        let c = px[sy * w + sx];
                        for k in 0..4 {
                            acc[k] += c[k];
                        }
                        n += 1.0;
                    }
                }
                out[y * nw + x] = acc.map(|c| c / n);
            }
        }
        levels.push((nw, nh, out));
    }
    let mips = levels
        .iter()
        .map(|(_, _, px)| {
            if float {
                return px.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).flat_map(|f| half::f16::from_f32(f).to_le_bytes()).collect();
            }
            px.iter()
                .flat_map(|c| [linear_to_srgb(c[0]), linear_to_srgb(c[1]), linear_to_srgb(c[2]), 255])
                .collect()
        })
        .collect();
    EnvMap { width: p.w as u32, height: p.h as u32, mips, float, sh: l, scale }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un environnement uniforme doit donner un éclairement égal à sa couleur, quelle que soit la normale.
    #[test]
    fn uniform_environment() {
        let p = Pano { w: 64, h: 32, px: vec![[0.5, 0.25, 0.1, 1.0]; 64 * 32] };
        let env = finish(&p, 1.0);
        // l'exposition ramène cet environnement au niveau moyen du studio
        let lum = luminance([0.5, 0.25, 0.1, 1.0]);
        assert!((exposure(&p) * lum - TARGET_MEAN).abs() < 1e-3);
        for n in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
            let b = sh_basis(n);
            let e: Vec<f32> = (0..3).map(|k| (0..9).map(|i| env.sh[i][k] * b[i]).sum()).collect();
            assert!((e[0] - 0.5).abs() < 0.01 && (e[1] - 0.25).abs() < 0.01 && (e[2] - 0.1).abs() < 0.01, "{e:?}");
        }
    }

    /// Les réglages se relisent, et un projet ancien (champ absent ou partiel) garde des valeurs sûres.
    #[test]
    fn lighting_serde() {
        let l = Lighting {
            ambiance: Ambiance::Esamir,
            rotation: 45.0,
            intensity: 1.5,
            shadows: false,
            ground_shadow: 0.3,
            decor_shades_actors: false,
            sun_azimuth: -60.0,
            sun_elevation: 8.0,
            sun_color: [1.0, 0.5, 0.3],
            sun_intensity: 0.8,
            background: [0.0, 0.0, 0.05],
        };
        let back: Lighting = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(back, l);
        let partial: Lighting = serde_json::from_str(r#"{"ambiance":"nexus"}"#).unwrap();
        assert_eq!(partial, Lighting { ambiance: Ambiance::Nexus, ..Default::default() });
        assert_eq!(Ambiance::from_key("Amerish"), Some(Ambiance::Amerish));
        assert_eq!(Ambiance::from_key("indar-savane"), Some(Ambiance::IndarHighlands));
        let indar: Lighting = serde_json::from_str(r#"{"ambiance":"indar_highlands"}"#).unwrap();
        assert_eq!(indar.ambiance, Ambiance::IndarHighlands);
    }

    /// Le soleil par défaut reproduit la lumière d'origine du studio.
    #[test]
    fn default_sun_matches_studio() {
        let l = Lighting::default();
        let old = Vec3::new(-0.4, -0.8, -0.45).normalize();
        assert!(l.light_dir().angle_between(old).to_degrees() < 0.5, "{}", l.light_dir());
        assert!((l.sun_radiance() - Vec3::splat(0.95)).length() < 1e-5);
        let mut p = l.clone();
        p.apply_preset(0);
        assert_eq!(p, l);
        // hauteur bornée : jamais sous l'horizon
        p.sun_elevation = -30.0;
        assert!(p.light_dir().y < 0.0);
    }

    /// Ciel blanc et sol noir : une normale vers le haut reçoit plus qu'une normale vers le bas.
    #[test]
    fn opaque_white_haze_does_not_light_itself_forever() {
        // brume d'Hossin à 0 h 30 : blanche, presque opaque
        assert!((hazed(0.2, 1.0, 1.0, 0.1, 0.3) - 0.1 / 0.7).abs() < 1e-6);
        // sans brume, le dôme passe tel quel
        assert_eq!(hazed(0.2, 0.0, 1.0, 0.1, 0.3), 0.2);
    }

    #[test]
    fn sky_lights_from_above() {
        let (w, h) = (64, 32);
        let px = (0..w * h).map(|i| if i / w < h / 2 { [1.0; 4] } else { [0.0, 0.0, 0.0, 1.0] }).collect();
        let env = finish(&Pano { w, h, px }, 1.0);
        let e = |n| {
            let b = sh_basis(n);
            (0..9).map(|i| env.sh[i][0] * b[i]).sum::<f32>()
        };
        let (up, side, down) = (e([0.0, 1.0, 0.0]), e([1.0, 0.0, 0.0]), e([0.0, -1.0, 0.0]));
        assert!(up > 0.9 && (side - 0.5).abs() < 0.05 && down < 0.1, "{up} {side} {down}");
    }
}
