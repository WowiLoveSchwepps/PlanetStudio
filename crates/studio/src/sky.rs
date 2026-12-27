//! Ciel des cartes : le dôme peint par le jeu pour chaque continent, et son brouillard.
//!
//! Chaque carte a un fichier `sky_<carte>.xml` (absent de la namelist, retrouvé par son nom),
//! sauf Indar, Amerish et Hossin, qui en ont un autre (voir [`LIVE_SKIES`] et [`RECENT_SKIES`]).
//! - La section `<Dome>` liste, heure par heure, la texture du dôme :
//!   `<Texture Time="13:00" File="sky_Indar_Dome_1200.tga" EvComp="1.2"/>`.
//!   La texture (128 × 256) est équirectangulaire : le haut de l'image est le zénith, le milieu
//!   l'horizon, le bas le nadir ; les colonnes font le tour de l'horizon.
//! - La section `<Fog>` règle le brouillard : couleur (`Color`, par heure), densité qui décroît
//!   au-dessus d'une altitude plancher (`Distribution` : `Density` par mètre, `Gradient` par
//!   mètre d'altitude, `Floor` en mètres du jeu, par heure), distance où il commence (`Range`)
//!   et distance où le décor se fond entièrement dans le ciel (`FadeRange`).
//! - La section `<Post>` donne aussi un voile de l'air (`<Haze Distance Strength>`), que le shader
//!   `fog` du jeu ne lit pas : le studio ne s'en sert plus, ni du `<Range>` du brouillard.
//! - La section `<SunLight>` donne la lumière principale par heure : direction (`Heading`,
//!   `Pitch` en degrés) et couleur × `Brightness`. La nuit, c'est la lune (bleutée et faible).
//! - `<Includes>` cite deux autres fichiers (partagés entre cartes : Hossin, Oshur et le
//!   tutoriel reprennent les étoiles d'Indar) :
//!   - `<carte>_starfield.xml`, section `<Satellites>` : les astres dessinés devant le dôme. Chacun
//!     est un carré texturé (case `UVs` d'un atlas, `indar_planets.dds`…) placé dans une direction
//!     (`Orientation` : `Yaw` = cap, `Pitch` = hauteur, comme le soleil, et `Roll`), de largeur
//!     `Size` (en tangente de l'angle : 0,075 ≈ 4°), teinté par `Color` × `Brightness`. `<Sun/>`
//!     marque le disque du soleil (la lune la nuit). Les fonds d'étoiles sont des carrés immenses
//!     (`Size` 3) où la texture se répète (`UScale` 8). `Depth` donne l'ordre (le plus grand,
//!     le plus loin, d'abord) ;
//!   - `<carte>_Clouds.xml`, section `<Clouds>` : une texture de densité (`DensityTexture`) dont
//!     les canaux R, G, B sont trois formes de cumulus et A un voile de stratus, mêlés selon
//!     `TextureDensityWeights`, avec leur contraste (`CumulusContrast`), leurs répétitions
//!     (`CumulusTiling`, `StratusTiling`), leur défilement (`CumulusScroll`) et leur couleur. La
//!     nuit sur Esamir, le canal B (des rubans) teinté en vert fait une aurore.
//!
//! Esamir : ces fichiers ont changé après 2019. Ils sont lus dans le jeu installé quand son dossier
//! est donné (`GameData::set_recent`), avec l'aurore, visible aussi le jour.

use anyhow::{Context, Result};
use forgelight::{dds, GameData};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Fichier de ciel imposé à toutes les cartes (`--sky-file` des captures : ciel d'une autre
/// version du jeu, extrait de ses archives). Ses fichiers inclus sont lus à côté de lui s'ils y
/// sont, sinon dans les archives ; ses textures viennent toujours des archives.
static SKY_FILE: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Impose (ou retire, `None`) le fichier de ciel de toutes les cartes.
pub fn set_sky_file(path: Option<PathBuf>) {
    *SKY_FILE.write().unwrap_or_else(|e| e.into_inner()) = path;
}

fn sky_file() -> Option<PathBuf> {
    SKY_FILE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Fichier inclus par le ciel : à côté du fichier imposé s'il y est, sinon dans les archives.
fn read_include(game: &GameData, name: &str) -> Option<Vec<u8>> {
    let local = sky_file().and_then(|p| Some(p.parent()?.join(name))).filter(|p| p.is_file());
    match local {
        Some(p) => std::fs::read(&p).ok(),
        None => game.read(name).ok(),
    }
}

/// Heure du ciel par défaut (début d'après-midi, plein jour sur toutes les cartes).
pub const DEFAULT_HOUR: f32 = 13.0;

/// Carte dont on prend le ciel quand la carte demandée n'en a pas.
const FALLBACK_ZONE: &str = "Indar";

/// Ciels que le jeu live met sur une carte à la place de `sky_<carte>.xml` : (carte, hash du
/// fichier dans les archives, décalage horaire).
///
/// Amerish : la table des terrains (`ObjectTerrainData`) cite toujours `sky_amerish.xml`, un
/// ancien ciel (dômes d'Indar, brouillard gris-blanc dense, étalonnage neutre), mais le jeu live
/// affiche celui d'un fichier de `data_x64_0.pack2` au nom inconnu, identique à
/// `sky_searhus.xml` : dômes `sky_amerish_dome_*`, étoiles et lune de `amerish_starfield.xml`,
/// étalonnage `amerish_colorkey_*` (sarcelle la nuit), pas de brouillard le jour et un voile
/// léger. Les captures de nuit du jeu (lune bleutée, rouge écrasé) n'existent qu'avec lui. Son
/// cycle est décalé de 12 h : la lune est haute à 12 h du fichier, le soleil à 0 h ; l'heure du
/// studio (13 h = plein jour) y est donc avancée de 12 h. Tout cela vaut pour le client de 2019 ; dans
/// celui de 2026, `sky_amerish.xml` a été refait et c'est lui le bon ciel : voir [`RECENT_SKIES`].
///
/// Son ciel de nuit (dôme, nuages éclairés, lune et étoiles) sortait bien plus lumineux que sur
/// les captures du jeu live, alors que le sol éclairé par la lune leur correspondait : la couche
/// du ciel est assombrie la nuit (voir [`night_sky_scale`]).
///
/// Hossin : `sky_hossin.xml` est un ciel provisoire (dômes, sonde et étoiles d'Indar, nuages
/// d'Amerish). Le jeu live affiche celui d'un fichier sans nom de `data_x64_0.pack2` : dômes
/// `sky_Hossin_Dome_*`, étalonnage `sky_Hossin_colorkey_*`, sonde de la jungle
/// (`sky_Hossin_c.dds`), nuages et étoiles d'Hossin, brouillard bleu-vert fondu dans le ciel
/// entre 1 200 et 1 250 m. Même cycle que le studio (pas de décalage). Dans le client de 2026,
/// `sky_hossin.xml` est devenu le vrai ciel : voir [`RECENT_SKIES`].
///
/// Indar (soleil, dôme et brume : voir [`LIVE_DAY`], qui les remplace depuis le 2026-12-25 ; ce qui
/// suit en décrit l'origine) : `sky_indar.xml` est un ancien ciel. Le studio part de `Sky.xml`, dans
/// `data_x64_0.pack2` (nom absent de la namelist, retrouvé dans les archives `.pack` d'un client de
/// 2014, où le fichier est le même à l'octet près ; ce client donne pourtant à Indar son propre
/// `sky_Indar.xml`, plus rouge à l'aube) (sonde `indar_canyons`, mêmes dômes `sky_Indar_Dome_*`) : pas de `<Lens>`
/// (l'ancien a `SunStr` 0,03, cinq fois la valeur d'Amerish sur laquelle le halo est calé : à
/// l'aube, tout le ciel autour du soleil sortait blanc), étalonnage `indar_canyons_colorkey_*`
/// (violet la nuit), brouillard d'aube et de crépuscule plus dense (0,0035) posé à 200 m,
/// `FadeRange` 3 200 à 4 500 m, soleil levé dès 3 h (cap 2°, −5°) jusqu'à 13 h (92°, 60°). Dans sa
/// propre section `<Satellites>`, un « système nébuleuse » de 10 astres tirés des cases basses
/// d'`indar_planets.dds` (noyau galactique blanc, anneau violet, fumée, poussière, à l'ouest vers
/// 43° de hauteur), vu la nuit dans le jeu ; soleil, lune, étoiles et planètes viennent
/// d'`indar_starfield.xml`, inclus. Une capture du jeu à l'aube (2026-12-05, plateforme d'avions
/// d'une tour en (−790, 277), soleil juste au-dessus des collines) : disque net dans un voile
/// rose-mauve, lointain noyé dans la brume, aucun éblouissement ; l'ancien ciel y mettait un ciel
/// blanc-orangé brûlé sur 60°. Deux autres ciels live d'Indar existent (sonde
/// `indar_highlands`, brouillard mauve, avec `<Lens>` ; et un ciel d'essai, nuages
/// `TestCloudDensity`) ; l'étalonnage de nuit et la nébuleuse des canyons avaient déjà été
/// retenus d'après des captures de nuit du jeu (ajoutés à l'ancien ciel jusqu'au 2026-12-05).
const LIVE_SKIES: &[LiveSky] = &[
    LiveSky { zone: "Indar", hash: 0x2dc4_7199_4736_3e85, offset: 0.0, night_dome: 1.0, night_astres: 1.0 },
    LiveSky { zone: "Amerish", hash: 0x3490_e7b6_cf24_9cf5, offset: 12.0, night_dome: 0.1, night_astres: 0.4 },
    LiveSky { zone: "Hossin", hash: 0x846a_5e58_9613_e65f, offset: 0.0, night_dome: 1.0, night_astres: 1.0 },
];

/// Cartes dont `sky_<carte>.xml` est le bon ciel dans le client de 2026 seulement, lu là quand il est
/// ouvert à côté de celui de 2019 (avec les fichiers qu'il inclut) ; il a son propre brouillard, donc pas
/// celui de [`FOG_OVERRIDES`].
///
/// Amerish (76 captures situées, 2026-12-27) : dômes et étoiles d'Indar, tables `amerish_colorkey_*` (celle
/// de midi refaite en 2026), cycle du studio (pas de décalage de 12 h), et le même fichier de nuages qu'Hossin ; leurs trouées y tombent à leur place, de l'aube à
/// midi. L'autre ciel (voir [`LIVE_SKIES`]) reste celui du client de 2019 seul.
///
/// Hossin (seize captures, 2026-12-26) : ce fichier y met le soleil à moins de 1° de sa place sur cinq
/// vues, de 17,8 h à 20,1 h, et la planète au-dessus du bon arbre ; l'autre ciel (voir [`LIVE_SKIES`])
/// sortait vert et noyé de brume.
const RECENT_SKIES: &[&str] = &["Amerish", "Hossin"];

/// Le client de 2026, si la carte y prend son ciel (voir [`RECENT_SKIES`]).
fn recent_sky<'a>(game: &'a GameData, zone: &str) -> Option<&'a GameData> {
    game.recent().filter(|_| RECENT_SKIES.iter().any(|z| z.eq_ignore_ascii_case(zone)))
}

/// Fichier nommé qui donne l'heure par heure ([`LIVE_DAY_SECTIONS`]) d'un ciel de [`LIVE_SKIES`].
///
/// Indar : dix captures du jeu live (2026-12-25, bassin central et plateau nord-ouest, 4,9 h à 9 h)
/// suivent `sky_indar_oceans.xml` et non `Sky.xml` : aube lilas et non beige, lointain net. Le
/// client de 2026 a lui-même mis dans ce fichier l'étalonnage des canyons, coupé son `<Lens>`, et
/// passé la « nébuleuse » dans `indar_starfield.xml` ; le client de 2019 ne les a que dans
/// `Sky.xml`, d'où l'assemblage. (`sky_indar_highlands.xml` donne la même image à ces heures.)
const LIVE_DAY: &[(&str, &str)] = &[("Indar", "sky_indar_oceans.xml")];
const LIVE_DAY_SECTIONS: [&str; 5] = ["Includes", "SunLight", "Post", "Dome", "Fog"];

/// Étalonnage que le client de 2026 donne à `sky_indar_oceans.xml` (neutre dans celui de 2019).
const LIVE_DAY_GRADING: &str = r#"<ColorGrading>
    <Texture File="indar_canyons_colorkey_night.tga" Time="0:00"/>
    <Texture File="indar_canyons_colorkey_night.tga" Time="4:00"/>
    <Texture File="indar_canyons_colorkey_noon.tga" Time="7:00"/>
    <Texture File="indar_canyons_colorkey_noon.tga" Time="20:00"/>
    <Texture File="indar_canyons_colorkey_night.tga" Time="23:00"/>
</ColorGrading>"#;

/// Brouillard des cartes dont le ciel n'en a pas (ou plus) : (carte, `Density` par m,
/// `Gradient` par m, `Floor` en m, puis `FadeRange` `Near`, `Far` en m), remplace la
/// `<Distribution>` et le `<FadeRange>` du fichier, à toute heure.
///
/// Hossin : le ciel live a une densité nulle, alors que le jeu noie le continent dans une brume
/// qui flotte dans l'air (pas posée sur l'eau) : vu d'avion, les arbres à 150 m sont voilés aux
/// deux cinquièmes, à 400 m aux trois quarts, les reliefs au-delà d'un kilomètre presque
/// effacés ; sous le pont d'une base sur pilotis, les piliers à 30 m sont déjà voilés d'un
/// tiers. Densité calée sur ces images, au niveau de l'eau ; `Gradient` et `Floor` du ciel live
/// (0,012 par m depuis 0 m : deux fois moins dense à 60 m, trois fois moins à 100 m). `FadeRange` de l'ancien `sky_hossin.xml` (2 000 à 5 000 m) : avec celui du ciel
/// live (1 200 à 1 250 m), la distance du brouillard s'arrêtait à 1,2 km et, vu d'en haut, le
/// relief au-delà se découpait net sur le ciel.
const FOG_OVERRIDES: &[(&str, [f32; 5])] = &[("Hossin", [0.015, 0.012, 0.0, 2000.0, 5000.0])];

/// Ciel du jeu live (voir [`LIVE_SKIES`]).
struct LiveSky {
    zone: &'static str,
    /// hash du nom du fichier dans les archives (nom absent de la namelist)
    hash: u64,
    /// heures ajoutées à celle du studio pour lire le fichier
    offset: f32,
    /// luminosité en pleine nuit (1 le jour) des nuages et de l'air éclairé, puis de la lune
    /// (étoiles et planètes ont leur propre loi). Calées sur des captures du jeu live, lune haute : le haut du
    /// ciel n'y est que le noir relevé en sarcelle par `amerish_colorkey_night`, les nuages
    /// restent discrets et la lune claire ; nuages (4, 44, 81) contre (5, 46, 85), lune
    /// (55, 170, 206) contre (70, 161, 194). Le dôme lui-même n'en dépend plus : l'exposant de
    /// son alpha l'assombrit la nuit (voir [`DOME_EV_REFERENCE`]).
    night_dome: f32,
    night_astres: f32,
}

/// Facteur de luminosité de la couche du ciel (dôme, nuages, astres) à une heure : `night` en
/// pleine nuit (soleil le plus faible du fichier), 1 au soleil de midi, proportionnel entre les
/// deux (aube, coucher).
fn night_sky_scale(xml: &str, hour: f32, noon_hour: f32, night: f32) -> f32 {
    if night >= 1.0 {
        return 1.0;
    }
    let (Some(now), Some(noon)) = (sun_at(xml, hour), sun_at(xml, noon_hour)) else { return 1.0 };
    let low = keyed(section(xml, "SunLight"), "Color", &["Brightness"])
        .iter()
        .map(|(_, v)| v[0] / SUN_REFERENCE)
        .fold(f32::MAX, f32::min);
    if noon.intensity <= low + 1e-3 {
        return 1.0;
    }
    let t = ((now.intensity - low) / (noon.intensity - low)).clamp(0.0, 1.0);
    night + (1.0 - night) * t
}

/// Brouillard d'une carte à une heure donnée (shader `fog` du jeu, voir `fog_terms` dans
/// `render.rs`). Le `<Range>` et le `<Haze>` du fichier ne servent pas à ce shader.
#[derive(Clone, Debug, PartialEq)]
pub struct Fog {
    /// couleur (`g_fogColor` : valeurs du fichier / 255, sans décodage sRGB)
    pub color: [f32; 3],
    /// densité par mètre au plancher et en dessous
    pub density: f32,
    /// décroissance exponentielle de la densité par mètre au-dessus du plancher
    pub gradient: f32,
    /// altitude du plancher (mètres du jeu)
    pub floor: f32,
    /// `<FadeRange>` (m) : la distance comptée par le brouillard s'arrête au milieu
    pub fade: [f32; 2],
    /// brume du ciel du jeu, rendue aussi dans la sonde du ciel (voir `environment::fog_in_probe`) ;
    /// faux pour un brouillard remplacé par [`FOG_OVERRIDES`], calé sans elle
    pub in_probe: bool,
}

/// Luminosité du soleil du jeu qui correspond à l'intensité 1 du studio (plein jour ≈ 12 à 14).
pub const SUN_REFERENCE: f32 = 12.0;

/// Lumière principale d'une carte à une heure donnée (soleil ou lune).
#[derive(Clone, Debug, PartialEq)]
pub struct Sun {
    /// cap (degrés) et hauteur au-dessus de l'horizon (degrés, négative quand il est couché)
    pub heading: f32,
    pub pitch: f32,
    /// couleur (0..1, comme le sélecteur de couleur)
    pub color: [f32; 3],
    /// luminosité ramenée à l'échelle du studio (1 = plein jour)
    pub intensity: f32,
}

impl Sun {
    /// Réglage de soleil du studio correspondant.
    pub fn state(&self) -> crate::anim::SunState {
        crate::anim::SunState {
            azimuth: (self.heading + 180.0).rem_euclid(360.0) - 180.0,
            elevation: self.pitch.clamp(1.0, 90.0),
            color: self.color,
            intensity: self.intensity,
        }
    }

    /// Intensité d'ambiance qui va avec : sombre la nuit, normale le jour.
    pub fn ambient(&self) -> f32 {
        self.intensity.clamp(0.2, 1.2)
    }
}

/// Astre (`<Satellite>`) à une heure donnée.
#[derive(Clone, Debug, PartialEq)]
pub struct Satellite {
    pub texture: String,
    /// case de la texture : décalage u, v, puis échelle u, v (plus de 1 : la texture se répète)
    pub uv: [f32; 4],
    /// ordre de dessin : le plus grand d'abord
    pub depth: f32,
    /// cap, hauteur au-dessus de l'horizon et rotation sur lui-même (degrés)
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    /// largeur du carré, en tangente de l'angle
    pub size: f32,
    /// couleur (linéaire) × luminosité, à l'échelle du dôme : disque du soleil et de la lune, sur les
    /// cartes à l'exposition du studio
    pub color: [f32; 3],
    /// `Color` (valeurs du fichier / 255) et `Brightness` des astres, pour la loi du shader
    /// `Satellite` du jeu : couleur × 2^(moyenne de la texture × `Brightness` − 8)
    pub tint: [f32; 3],
    pub brightness: f32,
    /// disque du soleil (ou de la lune) : suit la direction de la lumière du studio
    pub sun: bool,
    /// la carte suit l'exposition du jeu ([`follows_exposure`]) : le soleil et la lune ont alors la même
    /// loi que les autres astres
    pub game_law: bool,
}

impl Satellite {
    /// Fond d'étoiles (texture répétée) : ajouté à la lumière du ciel au lieu de le couvrir.
    pub fn additive(&self) -> bool {
        self.uv[2] > 1.0 || self.uv[3] > 1.0
    }
}

/// Couche de nuages (`<Clouds>`) à une heure donnée.
#[derive(Clone, Debug, PartialEq)]
pub struct Clouds {
    pub texture: String,
    /// poids des canaux : cumulus R, G, B et stratus A
    pub weights: [f32; 4],
    /// couleur (`g_color` : valeurs du fichier / 255, comme la couleur du soleil)
    pub color: [f32; 3],
    /// exposant de l'éclairage des cumulus (`g_cumulusContrast`)
    pub contrast: f32,
    /// bruit 3D qui ronge les cumulus : répétitions (`CumulusAnimationTiling`), vitesse
    /// (`CumulusAnimationSpeed`), force (`Animation Intensity`)
    pub anim: [f32; 3],
    /// liseré lumineux vers le soleil : épaisseur, luminosité (`SilverLining`)
    pub silver: [f32; 2],
    /// répétitions des cumulus et des stratus
    pub tiling: [f32; 2],
    /// défilement (répétitions par seconde)
    pub scroll: [f32; 2],
    /// opacité de l'ombre des nuages sur le sol (`ShadowAlpha`, qui devient
    /// `g_cloudShadowAlphaPower` dans le shader `globalLight` du jeu ; 1 par défaut, comme lui)
    pub shadow_alpha: f32,
    /// part (0 à 1) dans laquelle les nuages couvrent le ciel au lieu de s'y ajouter
    /// ([`cloud_cover`])
    pub cover: f32,
    /// `g_whitePoint` du shader `Cloud`, quand la carte suit l'exposition du jeu : il multiplie la
    /// lumière des stratus et divise la part de brume ; `None` : le point blanc du fichier
    pub white_gain: Option<f32>,
}

/// Sommet d'un maillage du ciel : position (m, autour de la caméra), normale, UV.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkyVtx {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
}

/// Réglages d'un matériau hologramme (`BumpRigidHologram`, shader `BumpRigidHologram.fx` et
/// `Hologram.fxh` du jeu), lus dans le `.dme`. Le shader du jeu, désassemblé :
/// - texture `t` lue aux UV × (`HoloTilingRateU`, `V`) + (`ScrollU`, `V`) × secondes ;
/// - couleur = (t.rgb × `HoloColor`)^`HoloContrast` × `HoloHottness` / `ReduceBloom`
///   × 2^(8 t.a − 4), directement en unités de l'image (× point blanc puis ÷ point blanc par
///   `ApplyExposure`, comme dans `Cloud`) ;
/// - opacité = sat(t.a + 2 (`HoloOpacity` − 0,5)) × bruit × lignes × bord × (1 − brouillard),
///   où bruit = sat((n(uv × `HoloNoiseTiling` + (0, s)) + n(uv × tiling − (0, s))) × `HoloNoise`)
///   (s = secondes × `HoloNoiseSpeed`, n = `noise.dds` ; + 1 si `HoloNoise` ≥ 1), lignes =
///   sat(fract(y du modèle × `HoloScanSpacing` + secondes × `HoloScanSpeed`)
///   + `HoloScanIntensity`) et bord = sat(|regard · normale × `HoloPow`|^`HoloEdge`) ;
/// - brouillard : couleur → celle du brouillard, opacité × (1 − brouillard) ;
/// - mélange additif (`SrcBlend` = SrcAlpha, `DestBlend` = One), sans culling ni profondeur
///   écrite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holo {
    pub color: [f32; 3],
    pub contrast: f32,
    pub hottness: f32,
    pub reduce_bloom: f32,
    pub opacity: f32,
    pub tiling: [f32; 2],
    pub scroll: [f32; 2],
    /// `HoloNoise`, `HoloNoiseTiling`, `HoloNoiseSpeed`
    pub noise: [f32; 3],
    /// `HoloPow`, `HoloEdge`
    pub edge: [f32; 2],
    /// `HoloScanIntensity`, `HoloScanSpacing`, `HoloScanSpeed`
    pub scan: [f32; 3],
}

/// Maillage du ciel (`<Mesh File>`), un par matériau. Aurore d'Esamir : trois matériaux
/// hologrammes :
/// - voiles (`Esamir_Sky_AuroraSmears_C.dds`, 6 grands carrés de 1,9 à 3 km, atlas de 8 photos
///   d'aurore) : contraste 2, `HoloHottness` 15, bord 5 (s'effacent vus de biais) ;
/// - rideaux (`Esamir_Sky_AuroraRibbon_C.dds`, 2 848 sommets, de 47 à 800 m de haut, jusqu'à
///   1,3 km) : vert en bas, rouge en haut, plis verticaux dans l'alpha, défilement
///   `ScrollU` 0,003 ;
/// - filaments (`Common_Props_Sky_Lighting_C.dds`, 72 880 sommets, de 230 à 580 m) : couleur
///   cyan (0,07, 0,79, 0,78) au contraste 7,5, une seule bande claire dans la texture qui défile
///   (`ScrollV` 0,05 : une impulsion toutes les 20 s).
///
/// `HoloNoise` 0,03 (voiles, rideaux) borne leur opacité à 6 % au plus (bruit lent : tuilage
/// 0,005, vitesse 0,01) ; sans ce facteur, leur couleur (jusqu'à ×16 par l'alpha) les rendrait
/// éblouissants.
pub struct SkyMesh {
    pub verts: Vec<SkyVtx>,
    pub idx: Vec<u32>,
    pub texture: String,
    pub holo: Holo,
}

/// Ciel d'une carte à une heure donnée.
pub struct Sky {
    /// texture du dôme
    pub file: String,
    pub image: dds::Image,
    pub fog: Option<Fog>,
    pub sun: Option<Sun>,
    /// gain de la lumière du soleil sur les surfaces (voir [`SUN_LIGHT`])
    pub sun_gain: f32,
    /// gain du soleil dans la brume et les nuages : celui des surfaces
    pub air_gain: f32,
    /// part de la lumière du ciel dans la brume (voir [`FOG_SKY`])
    pub fog_sky: f32,
    /// gain du soleil dans la brume qui voile la lumière du ciel sur le décor (voir
    /// [`HAZE_LIGHT_SUN`]) ; `None` : lumière du ciel sans brume
    pub haze_light: Option<f32>,
    /// part du soleil que retire l'ombre du décor (voir [`shadow_strength`])
    pub shadow_strength: f32,
    /// astres, du plus lointain au plus proche
    pub satellites: Vec<Satellite>,
    pub clouds: Option<Clouds>,
    /// textures des astres, des nuages et des maillages
    pub textures: Vec<(String, dds::Image)>,
    /// exposition et étalonnage du jeu à cette heure
    pub grading: Option<Grading>,
    /// occlusion ambiante de l'heure
    pub ao: Option<crate::post::SkyAo>,
    /// luminosité du dôme à cette heure (`EvComp` du jeu), hors exposant HDR de l'alpha de
    /// chaque texel, décodé à part avec [`dome_alpha_scale`] (voir [`DOME_EV_REFERENCE`])
    pub dome_exposure: f32,
    /// la même pour le ciel qui éclaire le décor, la brume et les nuages (voir [`dome_exposure_at`])
    pub probe_exposure: f32,
    /// assombrissement de l'air la nuit (1 le jour, voir [`night_sky_scale`]) : il vaut aussi pour
    /// les rayons de la lune, qui faisaient sinon une plaque claire au bord de la carte d'ombre
    pub night_air: f32,
    /// part de nuit de l'heure d'après le soleil (voir [`lamp_night`])
    pub lamp_night: f32,
    /// sonde d'ambiance du continent (`<Probe>`) : panoramas couleur et normales
    pub probe: Option<(String, Option<String>)>,
    /// maillages du ciel (aurore d'Esamir), textures dans `textures`
    pub meshes: Vec<SkyMesh>,
    /// opacité des maillages (voir [`AURORA_OPACITY`])
    pub mesh_opacity: f32,
    /// bruit des hologrammes (`noise.dds`, `g_noiseSampler`), en RGBA
    pub holo_noise: Option<dds::Image>,
    /// halo d'objectif du soleil (`<Lens>`), absent si le ciel n'en a pas
    pub lens: Option<Lens>,
    /// sondes du ciel, avec et sans brume (voir `environment::from_sky`), ajoutées par
    /// `decor::load_sky`
    pub env: Option<(crate::environment::EnvMap, crate::environment::EnvMap)>,
}

/// Halo d'objectif du jeu (`<Lens Enabled="true">`). Le shader du jeu n'est pas dans les
/// archives : PlanetSideLocal en fait une approximation, calée sur une capture du jeu (voir
/// [`GLARE`]). Sur cette capture (coucher d'Amerish), le ciel est blanc-rose sur une vingtaine
/// de degrés autour du soleil et rose jusqu'au bord de l'image, mais les aiguilles rocheuses
/// devant le soleil restent nettes et sombres : la lueur est dans le ciel (auréole ajoutée au
/// dôme et à l'ambiance, donc à la brume lointaine : `sky_color`, `environment::from_sky`).
///
/// `<Haze SunStr>` : voile de lumière autour du soleil, proportionnel à sa radiance (0,006 sur
/// le ciel live d'Amerish, 0,01 sur Esamir et Nexus, 0,03 sur les anciens ciels d'Oshur et de la
/// VR ; les ciels live d'Indar et d'Hossin n'ont pas de `<Lens>`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub sun_str: f32,
}

/// Forme de l'auréole du soleil, calée sur une capture du jeu au coucher sur Amerish (ciel live,
/// `SunStr` 0,006, `<SunLight>` 255, 161, 161 × 9) : gain × lumière du soleil × `SunStr`, puis
/// largeurs en hauteur et en azimut (radians, voir [`aureole_profile`]).
pub const GLARE: [f32; 3] = [1300.0, 0.3, 1.0];

/// Part de la lueur selon la hauteur du soleil (degrés) : 1 à l'horizon, e^(−hauteur / 8°) au-dessus,
/// fondue à 0 entre −2° et −8° sous l'horizon (soleil couché : la nuit d'Esamir, −10°, n'en a pas).
///
/// La seule référence est un coucher (soleil à ~2°). Telle quelle à toute heure, la lueur
/// blanchissait tout le ciel à midi sur toutes les cartes (soleil à 30–60°, lumière plus forte),
/// ce que le jeu ne montre pas ; une lueur de soleil bas (plus d'air traversé) s'éteint quand il
/// monte : 0,29 à 10°, 0,08 à 20°, 0,02 à 30°. La lune, haute la nuit, n'en fait presque pas.
pub fn low_sun(pitch: f32) -> f32 {
    (-pitch.max(0.0) / 8.0).exp() * ((pitch + 8.0) / 6.0).clamp(0.0, 1.0)
}

impl Sky {
    /// Auréole du soleil dans le ciel (voir [`GLARE`]) : couleur de la queue, couleur du centre
    /// (radiance du jeu ÷ [`SUN_REFERENCE`] : l'échelle du studio). Intensité : celle de la lumière
    /// du soleil (`<SunLight>` couleur × `Brightness`) × `SunStr` × gain. Teinte : au centre celle
    /// du disque (`<Satellite><Sun/>`), loin celle de la lumière. Sur la capture du jeu au coucher
    /// d'Amerish, le ciel est blanc-chaud près du soleil (disque 255, 243, 209) et rose plus loin
    /// (lumière 255, 161, 161).
    pub fn aureole(&self) -> Option<([f32; 3], [f32; 3])> {
        let (l, s) = (self.lens?, self.sun.as_ref()?);
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let k = luma(s.color) * s.intensity * l.sun_str * GLARE[0] * low_sun(s.pitch);
        // (couleurs linéaires : celle du soleil est décodée ici, celle du disque l'est déjà)
        let norm = |c: [f32; 3]| c.map(|v| v / luma(c).max(1e-4) * k);
        let light = s.color.map(|v| srgb_to_linear(v * 255.0));
        let disc = self.satellites.iter().find(|x| x.sun).map_or(light, |x| x.color);
        (k > 1e-4).then(|| (norm(light), norm(disc)))
    }
}

/// Profil de l'auréole du ciel dans la direction `d` (unitaire), soleil en `s` : ellipse plus
/// large en azimut (`wa`) qu'en hauteur (`we`), 1 / (1 + x²)². Sur la capture du jeu, la lueur
/// s'étale le long de l'horizon (blanc-pêche encore à 45° du soleil) alors que le haut du ciel, à
/// 35° au-dessus, reste rose saturé. Même formule dans `sun_aureole` (`render.rs`).
pub fn aureole_profile(d: [f32; 3], s: [f32; 3], we: f32, wa: f32) -> f32 {
    let (ed, es) = (d[1].clamp(-1.0, 1.0).asin(), s[1].clamp(-1.0, 1.0).asin());
    let mut daz = d[0].atan2(d[2]) - s[0].atan2(s[2]);
    daz -= (daz / std::f32::consts::TAU).round() * std::f32::consts::TAU;
    let x = daz * ((ed + es) * 0.5).cos() / wa.max(1e-4);
    let y = (ed - es) / we.max(1e-4);
    let k = 1.0 / (1.0 + x * x + y * y);
    k * k
}

/// Section `<Lens>` d'un ciel (`None` si absente ou `Enabled="false"`).
pub fn lens_of(xml: &str) -> Option<Lens> {
    let start = xml.find("<Lens")?;
    let head = *tags(&xml[start..], "Lens").first()?;
    if attr(head, "Enabled").is_some_and(|v| v.trim().eq_ignore_ascii_case("false")) {
        return None;
    }
    let body = &xml[start..xml[start..].find("</Lens>").map_or(xml.len(), |e| start + e)];
    let sun_str = tags(body, "Haze").first().and_then(|t| attr(t, "SunStr"))?.trim().parse().ok()?;
    Some(Lens { sun_str })
}

/// Retire les commentaires `<!-- … -->` d'un fichier XML.
fn strip_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("-->").map_or("", |j| &rest[i + j + 3..]);
    }
    out.push_str(rest);
    out
}

/// Part de nuit pour les lumières d'effets, d'après la luminosité de `<SunLight>` : t = 0 au soleil
/// le plus faible du fichier (la lune), 1 à midi ; 1 − lissé(t) de 0,25 à 0,75. 0 sans soleil dans
/// le fichier.
pub fn lamp_night(xml: &str, hour: f32, noon_hour: f32) -> f32 {
    let t = night_sky_scale(xml, hour, noon_hour, 0.0);
    let x = ((t - 0.25) / 0.5).clamp(0.0, 1.0);
    1.0 - x * x * (3.0 - 2.0 * x)
}

/// Fichiers des `<Mesh File>` d'un ciel (hors commentaires).
pub fn mesh_files(xml: &str) -> Vec<String> {
    tags(&strip_comments(xml), "Mesh").into_iter().filter_map(|t| attr(t, "File").map(str::to_string)).collect()
}

/// Maillages hologrammes d'un `.dme` du ciel.
fn load_sky_meshes(game: &GameData, file: &str) -> Result<Vec<SkyMesh>> {
    let model = game.load_dme(file)?;
    let dme = forgelight::dme::Dme::parse(&game.read(file)?)?;
    let mut out = Vec::new();
    for (i, m) in model.meshes.iter().enumerate() {
        if !m.material_definition.to_ascii_lowercase().starts_with("bumprigidhologram") || m.indices.is_empty() {
            eprintln!("ciel : {file}, maillage {i} ({}) ignoré", m.material_definition);
            continue;
        }
        let Some(texture) = m.diffuse.clone() else { continue };
        // un matériau par maillage, dans l'ordre
        let params: Vec<(u32, Vec<f32>)> = dme
            .materials
            .get(i)
            .map(|mat| {
                mat.params
                    .iter()
                    .filter(|p| p.ty == 3 && matches!(p.data.len(), 4 | 8 | 12 | 16))
                    .map(|p| (p.name_hash, p.data.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()))
                    .collect()
            })
            .unwrap_or_default();
        let get = |name: &str| {
            let (a, b) = (forgelight::hash::jenkins(name.as_bytes()), forgelight::hash::jenkins(name.to_ascii_uppercase().as_bytes()));
            params.iter().find(|(h, _)| *h == a || *h == b).map(|(_, v)| v.clone())
        };
        let f = |name: &str, d: f32| get(name).and_then(|v| v.first().copied()).filter(|v| v.is_finite()).unwrap_or(d);
        let c = get("HoloColor").filter(|v| v.len() >= 3).unwrap_or(vec![1.0; 3]);
        let holo = Holo {
            color: [c[0], c[1], c[2]],
            contrast: f("HoloContrast", 1.0),
            hottness: f("HoloHottness", 1.0),
            reduce_bloom: f("ReduceBloom", 1.0).max(1e-3),
            opacity: f("HoloOpacity", 1.0),
            tiling: [f("HoloTilingRateU", 1.0), f("HoloTilingRateV", 1.0)],
            scroll: [f("ScrollU", 0.0), f("ScrollV", 0.0)],
            noise: [f("HoloNoise", 0.0), f("HoloNoiseTiling", 1.0), f("HoloNoiseSpeed", 0.0)],
            edge: [f("HoloPow", 1.0), f("HoloEdge", 0.0)],
            scan: [f("HoloScanIntensity", 1.0), f("HoloScanSpacing", 0.0), f("HoloScanSpeed", 0.0)],
        };
        let verts = m.vertices.iter().map(|v| SkyVtx { pos: v.position, nrm: v.normal, uv: v.uv }).collect();
        out.push(SkyMesh { verts, idx: m.indices.clone(), texture, holo });
    }
    Ok(out)
}

/// Luminosité du dôme dans le jeu (shader `SkyDome`) : couleur × 2^(16 a − 8 + `EvComp`), où
/// `a` est l'alpha de la texture (exposant HDR, propre à chaque texel et à chaque dôme) et
/// `EvComp` la correction de l'heure (`<Texture EvComp>`). L'exposant de l'alpha va de −5 IL
/// (dômes de nuit d'Amerish, d'Esamir) à +4,2 IL (jour d'Amerish) : c'est lui qui assombrit la
/// nuit et qui met à la même échelle les ciels d'Esamir et de Nexus, dont l'`EvComp` de midi
/// (5,5 et 4,3 IL) compense un alpha bas.
///
/// Le studio décode l'alpha de chaque texel (`sky_color` dans `render.rs`, et
/// `environment::from_sky`) ; ce facteur-ci porte le reste : 2^(`EvComp` − [`DOME_EV_REFERENCE`]
/// − [`DOME_ALPHA_REFERENCE`]).
///
/// Correction d'exposition (en IL) qui accorde le dôme au studio, réglée avant que l'alpha soit lu
/// et recalée sur douze captures d'Indar (4,9 h à 8,9 h) une fois le vignettage du jeu reproduit :
/// à 0,5, le ciel de plein jour (×1,62) tombe à 4 à 6 niveaux sur 255 de deux captures dégagées.
/// Elle valait 0,9 quand le ciel paraissait trop clair, faute de ce vignettage.
const DOME_EV_REFERENCE: f32 = 0.5;

/// Exposant de l'alpha du dôme de midi d'Indar (alpha 186 sur toute la texture) : ce dôme
/// garde la luminosité qu'il avait dans le studio avant que l'alpha soit lu.
const DOME_ALPHA_REFERENCE: f32 = 16.0 * 186.0 / 255.0 - 8.0;

/// Facteur de luminosité du dôme à une heure, hors exposant de l'alpha (voir
/// [`DOME_EV_REFERENCE`]) : `EvComp` interpolé entre les clés de `<Dome>`. Avec `game_law`, à
/// l'exposition du jeu ([`exposure_gain`]) plutôt qu'à celle du studio.
///
/// `probe` : pour le ciel que le jeu dessine dans la sonde qui éclaire la scène, `SkyDome` prend
/// `ProbeEvComp` à la place (`probe` : la carte). Les ciels d'Amerish et d'Indar en ont en 2026, la nuit :
/// à minuit sur Amerish, la sonde est dix-neuf fois plus claire que le ciel visible. À l'aube, son ciel
/// s'en rapproche des captures (brume et nuages lisent la sonde) ; le sol, déjà presque noir, y change
/// peu. Une clé qui n'en a pas garde son `EvComp`.
fn dome_exposure_at(xml: &str, hour: f32, game_law: bool, probe: Option<&str>) -> f32 {
    let dome = section(xml, "Dome");
    let mut keys = keyed(dome, "Texture", &["EvComp"]);
    if let Some(zone) = probe {
        let mut own = keyed(dome, "Texture", &["ProbeEvComp"]);
        if own.is_empty() {
            let live = LIVE_PROBE_EV.iter().find(|(z, _)| z.eq_ignore_ascii_case(zone));
            own = live.map_or(vec![], |(_, k)| k.iter().map(|&(h, v)| (h, vec![v])).collect());
        }
        for (h, v) in own {
            keys.iter_mut().filter(|k| k.0 == h).for_each(|k| k.1 = v.clone());
        }
    }
    let ev = interp(&keys, hour).map_or(0.0, |v| v[0]);
    if game_law {
        return exposure_gain(ev + SCREEN_EV, law_white_point(xml, hour));
    }
    2f32.powf(ev - DOME_EV_REFERENCE - DOME_ALPHA_REFERENCE)
}

/// Exposant HDR d'un alpha de dôme (0..1), comme le shader `SkyDome` : 2^(16 a − 8).
pub fn dome_alpha_scale(a: f32) -> f32 {
    2f32.powf(16.0 * a - 8.0)
}

/// Côté d'une table d'étalonnage du jeu (`colorkey`) : 16 tranches de 16 × 16.
pub const LUT_SIZE: usize = 16;

/// Exposition et étalonnage du jeu (`<Post>`) à une heure donnée.
#[derive(Clone, Debug, PartialEq)]
pub struct Grading {
    /// point blanc du rendu des tons (`<Exposure WhitePoint>`) : 11,3 en plein jour sur Indar,
    /// 4,8 à l'aube et au coucher, 4,5 la nuit
    pub white_point: f32,
    /// force du halo (`<Bloom Strength>`) : 0,05 à 13 h, 0,15 à minuit sur Indar
    pub bloom: Option<f32>,
    /// les deux tables qui encadrent l'heure (RGBA, 256 × 16 : x = tranche de bleu × 16 + rouge,
    /// y = vert) et la part de la seconde
    pub luts: Option<(Vec<u8>, Vec<u8>, f32)>,
}

/// Point blanc de `<Post><Exposure>` à une heure donnée.
pub fn white_point_at(xml: &str, hour: f32) -> Option<f32> {
    interp(&keyed(section(xml, "Post"), "Exposure", &["WhitePoint"]), hour).map(|v| v[0].max(0.1))
}

/// Force du halo de `<Post><Bloom>` à une heure donnée.
pub fn bloom_at(xml: &str, hour: f32) -> Option<f32> {
    interp(&keyed(section(xml, "Post"), "Bloom", &["Strength"]), hour).map(|v| v[0].clamp(0.0, 1.0))
}

/// Table de nuit d'Esamir : (fichier, heure écrite dans `sky_esamir.xml`, heure supposée où elle
/// joue en entier). Mesuré sur huit captures du jeu actuel, de 20 h 28 à 21 h 42 : la part de cette
/// table y monte d'environ un tiers par heure depuis 20 h (0,30 à 0,38 selon la façon de mesurer),
/// dans les ombres comme dans les clairs, au lieu de la moitié qu'annonce le fichier. L'heure est
/// calée sur le soleil et la planète dans deux captures, et suit l'heure d'envoi pour les autres. La
/// cause est inconnue ; aucune capture ne montre la suite, et 23 h prolonge simplement la montée.
/// Les tables d'Hossin suivent leur fichier à 10 % près. Vaut aussi pour un fichier imposé
/// (`--sky-file`) qui écrit cette table à 22 h ; une autre heure est suivie telle quelle.
const ESAMIR_NIGHT: (&str, f32, f32) = ("esamir_colorkey_night.tga", 22.0, 23.0);

/// Tables de `<ColorGrading>` qui encadrent l'heure : (avant, après, part de « après »).
/// Une seule table : elle vaut pour toute la journée.
pub fn color_grading_at(xml: &str, hour: f32) -> Option<(String, String, f32)> {
    let mut keys: Vec<(f32, String)> = tags(section(xml, "ColorGrading"), "Texture")
        .into_iter()
        .filter_map(|t| Some((attr(t, "Time").map_or(Some(0.0), parse_hour)?, attr(t, "File")?.to_string())))
        .collect();
    let (night, written, full) = ESAMIR_NIGHT;
    for k in keys.iter_mut().filter(|k| k.0 == written && k.1.eq_ignore_ascii_case(night)) {
        k.0 = full;
    }
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, last) = (keys.first()?, keys.last()?);
    let hour = hour.rem_euclid(24.0);
    let (a, b, ha, hb) = match keys.iter().position(|k| k.0 > hour) {
        Some(0) => (last, first, last.0 - 24.0, first.0),
        Some(i) => (&keys[i - 1], &keys[i], keys[i - 1].0, keys[i].0),
        None => (last, first, last.0, first.0 + 24.0),
    };
    let t = if hb > ha { ((hour - ha) / (hb - ha)).clamp(0.0, 1.0) } else { 0.0 };
    Some((a.1.clone(), b.1.clone(), t))
}

/// Table d'étalonnage du jeu en RGBA (256 × 16), `None` si elle n'a pas ce format.
fn load_lut(game: &GameData, name: &str) -> Option<Vec<u8>> {
    let img = game.load_texture(name).map_err(|e| eprintln!("étalonnage : {e:#}")).ok()?;
    let n = LUT_SIZE * LUT_SIZE;
    (img.width as usize == n && img.height as usize == LUT_SIZE && img.mips[0].len() == n * LUT_SIZE * 4)
        .then(|| img.mips[0].clone())
}

/// Exposition et étalonnage d'une carte à une heure (`None` si la carte n'en donne pas).
fn grading_at(game: &GameData, xml: &str, hour: f32) -> Option<Grading> {
    let white_point = white_point_at(xml, hour)?;
    let luts = color_grading_at(xml, hour).and_then(|(a, b, t)| {
        let la = load_lut(game, &a)?;
        let lb = if b.eq_ignore_ascii_case(&a) { la.clone() } else { load_lut(game, &b)? };
        Some((la, lb, t))
    });
    Some(Grading { white_point, bloom: bloom_at(xml, hour), luts })
}

/// Occlusion ambiante de `<Post>` à une heure donnée.
pub fn ambient_occlusion_at(xml: &str, hour: f32) -> Option<crate::post::SkyAo> {
    let v = interp(&keyed(section(xml, "Post"), "AmbientOcclusion", &["Sharpness", "Size", "Strength"]), hour)?;
    Some(crate::post::SkyAo { sharpness: v[0].max(0.0), size: v[1].max(0.0), strength: v[2].max(0.0) })
}

/// Contenu de la section `<nom>…</nom>` (vide si absente).
fn section<'a>(xml: &'a str, name: &str) -> &'a str {
    let Some(start) = xml.find(&format!("<{name}>")) else { return "" };
    let end = xml[start..].find(&format!("</{name}>")).map(|e| start + e).unwrap_or(xml.len());
    &xml[start..end]
}

/// Balises `<tag …>` d'un extrait (le texte de chaque balise, sans le nom).
fn tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    xml.split(open.as_str())
        .skip(1)
        // `<Color` ne doit pas prendre `<ColorGrading`
        .filter(|t| t.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>'))
        .map(|t| &t[..t.find('>').unwrap_or(t.len())])
        .collect()
}

/// Valeur d'un attribut `nom="valeur"` dans une balise.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pat = format!("{name}=\"");
    let mut from = 0;
    while let Some(k) = tag[from..].find(&pat) {
        let i = from + k;
        // nom entier : `R` ne doit pas être la fin de `Floor`
        if tag[..i].ends_with(char::is_whitespace) {
            let v = i + pat.len();
            let j = tag[v..].find('"')?;
            return Some(&tag[v..v + j]);
        }
        from = i + pat.len();
    }
    None
}

/// « 13:00 » → 13,0 ; « 22:30 » → 22,5.
fn parse_hour(s: &str) -> Option<f32> {
    let (h, m) = s.split_once(':').unwrap_or((s, "0"));
    Some(h.trim().parse::<f32>().ok()? + m.trim().parse::<f32>().ok()? / 60.0)
}

/// Valeurs numériques d'une balise répétée par heure : (heure, valeurs), triées par heure.
/// Une balise sans `Time` vaut pour toute la journée.
fn keyed(xml: &str, tag: &str, names: &[&str]) -> Vec<(f32, Vec<f32>)> {
    let mut out: Vec<(f32, Vec<f32>)> = tags(xml, tag)
        .into_iter()
        .filter_map(|t| {
            let hour = attr(t, "Time").map_or(Some(0.0), parse_hour)?;
            let v = names.iter().map(|n| attr(t, n)?.trim().parse().ok()).collect::<Option<Vec<f32>>>()?;
            Some((hour, v))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Interpolation linéaire entre les clés qui encadrent l'heure, en bouclant sur 24 h.
fn interp(keys: &[(f32, Vec<f32>)], hour: f32) -> Option<Vec<f32>> {
    interp_with(keys, hour, false)
}

/// `angle` : le premier nombre est un angle en degrés, interpolé par le plus court chemin.
fn interp_with(keys: &[(f32, Vec<f32>)], hour: f32, angle: bool) -> Option<Vec<f32>> {
    let hour = hour.rem_euclid(24.0);
    let (first, last) = (keys.first()?, keys.last()?);
    let next = keys.iter().position(|k| k.0 > hour);
    let (a, b, ha, hb) = match next {
        Some(0) => (last, first, last.0 - 24.0, first.0),
        Some(i) => (&keys[i - 1], &keys[i], keys[i - 1].0, keys[i].0),
        None => (last, first, last.0, first.0 + 24.0),
    };
    let t = if hb > ha { ((hour - ha) / (hb - ha)).clamp(0.0, 1.0) } else { 0.0 };
    Some(
        a.1.iter()
            .zip(&b.1)
            .enumerate()
            .map(|(i, (x, y))| {
                let d = if angle && i == 0 { (y - x + 180.0).rem_euclid(360.0) - 180.0 } else { y - x };
                x + d * t
            })
            .collect(),
    )
}

/// Composante sRGB de 0 à 255 → linéaire de 0 à 1.
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = (c / 255.0).clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Brouillard de la section `<Fog>` à une heure donnée (`None` sans densité).
pub fn fog_at(xml: &str, hour: f32) -> Option<Fog> {
    let fog = section(xml, "Fog");
    let dist = interp(&keyed(fog, "Distribution", &["Density", "Gradient", "Floor"]), hour)?;
    let color = interp(&keyed(fog, "Color", &["R", "G", "B"]), hour).unwrap_or(vec![200.0, 200.0, 200.0]);
    let fade = interp(&keyed(fog, "FadeRange", &["Near", "Far"]), hour).unwrap_or(vec![2000.0, 3000.0]);
    Some(Fog {
        // `g_fogColor` : la couleur du fichier, sur 0..1
        color: [color[0], color[1], color[2]].map(|v| (v / 255.0).clamp(0.0, 1.0)),
        density: dist[0].max(0.0),
        gradient: dist[1].max(0.0),
        floor: dist[2],
        fade: [fade[0].min(fade[1]), fade[1]],
        in_probe: true,
    })
}

/// Applique [`FOG_OVERRIDES`] au brouillard d'une carte.
fn fog_override(zone: &str, mut f: Fog) -> Fog {
    if let Some((_, [density, gradient, floor, near, far])) = FOG_OVERRIDES.iter().find(|(z, _)| z.eq_ignore_ascii_case(zone)) {
        (f.density, f.gradient, f.floor, f.fade, f.in_probe) = (*density, *gradient, *floor, [*near, *far], false);
    }
    f
}

/// Soleil de la section `<SunLight>` à une heure donnée.
pub fn sun_at(xml: &str, hour: f32) -> Option<Sun> {
    let sl = section(xml, "SunLight");
    let dir = interp_angles(&keyed(sl, "Direction", &["Heading", "Pitch"]), hour)?;
    let c = interp(&keyed(sl, "Color", &["R", "G", "B", "Brightness"]), hour)?;
    Some(Sun {
        heading: dir[0],
        pitch: dir[1],
        color: [c[0], c[1], c[2]].map(|v| (v / 255.0).clamp(0.0, 1.0)),
        intensity: (c[3] / SUN_REFERENCE).max(0.0),
    })
}

/// Comme [`interp`] pour une direction (cap, hauteur, puis d'autres angles comme le roulis, en
/// degrés) : le jeu va d'une clé à l'autre par l'arc le plus court, à vitesse constante. Cap et
/// hauteur interpolés chacun de leur côté plaçaient le soleil d'Indar 5° trop bas et 11° trop loin
/// à 9 h (mesuré sur des captures du jeu live, 2026-12-25 : 33,0° / 33,8° à 7,8 h). Les autres
/// angles prennent le chemin le plus court (de 350° à 10° en passant par 0°).
fn interp_angles(keys: &[(f32, Vec<f32>)], hour: f32) -> Option<Vec<f32>> {
    let mut out = interp_with(keys, hour, true)?;
    if out.len() < 2 {
        return Some(out);
    }
    let (first, last) = (keys.first()?, keys.last()?);
    let hour = hour.rem_euclid(24.0);
    let (a, b, ha, hb) = match keys.iter().position(|k| k.0 > hour) {
        Some(0) => (last, first, last.0 - 24.0, first.0),
        Some(i) => (&keys[i - 1], &keys[i], keys[i - 1].0, keys[i].0),
        None => (last, first, last.0, first.0 + 24.0),
    };
    let t = if hb > ha { ((hour - ha) / (hb - ha)).clamp(0.0, 1.0) } else { 0.0 };
    if t <= 0.0 {
        return Some(out);
    }
    let dir = |v: &[f32]| {
        let (h, p) = (v[0].to_radians(), v[1].to_radians());
        glam::Vec3::new(p.cos() * h.sin(), p.sin(), p.cos() * h.cos())
    };
    let (da, db) = (dir(&a.1), dir(&b.1));
    let angle = da.dot(db).clamp(-1.0, 1.0).acos();
    // (clés confondues, ou opposées : l'arc n'est pas défini)
    if !(1e-3..std::f32::consts::PI - 1e-3).contains(&angle) {
        return Some(out);
    }
    let d = (da * ((1.0 - t) * angle).sin() + db * (t * angle).sin()) / angle.sin();
    // cap ramené au tour de celui de l'interpolation simple (182° et non −178°)
    let h = d.x.atan2(d.z).to_degrees();
    out[0] = h + ((out[0] - h) / 360.0).round() * 360.0;
    out[1] = d.y.clamp(-1.0, 1.0).asin().to_degrees();
    Some(out)
}

/// Luminosité du soleil ou de la lune qui correspond à la couleur telle quelle sur le dôme (ils
/// valent 14 à 24).
const SATELLITE_REFERENCE: f32 = 12.0;

/// Fichiers cités par `<Includes>`.
pub fn includes(xml: &str) -> Vec<String> {
    tags(section(xml, "Includes"), "Include").into_iter().filter_map(|t| attr(t, "File").map(str::to_string)).collect()
}

/// Case `uv` d'un astre rendue carrée en pixels dans une texture `w` × `h`.
///
/// `amerish_starfield.xml` (et ses variantes sans nom) a repris les cases de
/// `indar_starfield.xml`, faites pour `indar_planets.dds` (1 024 × 2 048 : 2 colonnes, 4 rangées,
/// `VScale` 0,25), mais sur `esamir_planets.dds` (1 024 × 1 024 : 2 × 2). Lues telles quelles, le
/// soleil était la moitié basse de la planète bleue, étirée en « U », bien plus sombre. Sur une
/// capture du jeu au coucher, le soleil d'Amerish est un disque rond et blanc : la lune blanche
/// (case 0,5 / 0,5 de 0,5 × 0,5). Les cases d'un astre non carrées en pixels sont donc
/// recalées en hauteur (décalage et échelle `V` ×2 ici) ; Indar et Esamir ne changent pas. Les
/// fonds d'étoiles (texture répétée) ne sont pas touchés.
fn square_cell(uv: [f32; 4], w: u32, h: u32) -> [f32; 4] {
    let [u0, v0, su, sv] = uv;
    if su > 1.0 || sv > 1.0 || su <= 0.0 || sv <= 0.0 || w == 0 || h == 0 {
        return uv;
    }
    let k = (su * w as f32) / (sv * h as f32);
    if (k - 1.0).abs() < 0.01 || v0 * k + sv * k > 1.0 + 1e-4 {
        return uv;
    }
    [u0, v0 * k, su, sv * k]
}

/// Astres de la section `<Satellites>` à une heure donnée, du plus lointain au plus proche.
pub fn satellites_at(xml: &str, hour: f32) -> Vec<Satellite> {
    let mut out: Vec<Satellite> = section(xml, "Satellites")
        .split("<Satellite>")
        .skip(1)
        .filter_map(|block| {
            let block = &block[..block.find("</Satellite>").unwrap_or(block.len())];
            let texture = tags(block, "Texture").first().and_then(|t| attr(t, "File"))?.to_string();
            let uvs = tags(block, "UVs")
                .first()
                .map(|t| ["UOffset", "VOffset", "UScale", "VScale"].map(|n| attr(t, n).and_then(|v| v.trim().parse().ok())));
            let uv = match uvs {
                Some([Some(a), Some(b), Some(c), Some(d)]) => [a, b, c, d],
                _ => [0.0, 0.0, 1.0, 1.0],
            };
            let one = |tag: &str, name: &str| interp(&keyed(block, tag, &[name]), hour).map(|v| v[0]);
            let o = interp_angles(&keyed(block, "Orientation", &["Yaw", "Pitch", "Roll"]), hour).unwrap_or(vec![0.0; 3]);
            let c = interp(&keyed(block, "Color", &["Red", "Green", "Blue"]), hour).unwrap_or(vec![255.0; 3]);
            let brightness = one("Brightness", "Value").unwrap_or(SATELLITE_REFERENCE).max(0.0);
            Some(Satellite {
                texture,
                uv,
                depth: one("Depth", "Value").unwrap_or(0.0),
                heading: o[0],
                pitch: o[1],
                roll: o[2],
                size: one("Size", "Value").unwrap_or(0.1).max(0.0),
                color: [c[0], c[1], c[2]].map(|v| srgb_to_linear(v) * brightness / SATELLITE_REFERENCE),
                tint: [c[0], c[1], c[2]].map(|v| v / 255.0),
                brightness,
                sun: block.contains("<Sun/>") || block.contains("<Sun />"),
                game_law: false,
            })
        })
        .collect();
    // fonds d'étoiles toujours derrière les autres astres : Amerish et Nexus leur donnent
    // `Depth` −2 (5 sur Indar et Esamir), ce qui les aurait dessinés par-dessus la lune
    out.sort_by(|a, b| b.additive().cmp(&a.additive()).then(b.depth.total_cmp(&a.depth)));
    out
}

/// Poids des trois cumulus (R, G, B) dans la densité des nuages. En 2019, le shader `CloudBlend`
/// du jeu les additionne tels quels. Celui de 2026 (`live`) superpose les couches : G recouvre B à
/// hauteur de son poids, puis R recouvre le tout. La densité reste une somme pondérée, avec
/// d'autres poids : à 13 h sur Esamir (R 0,9, G 0,5), G ne compte plus que pour 0,05. Additionnés,
/// ils épaississaient les nuages de midi et leur ombre au sol. Le stratus (A) ne change pas.
fn layer_weights([r, g, b, stratus]: [f32; 4], live: bool) -> [f32; 4] {
    if !live {
        return [r, g, b, stratus].map(|v| v.max(0.0));
    }
    let (r, g) = (r.clamp(0.0, 1.0), g.clamp(0.0, 1.0));
    [r, (1.0 - r) * g, (1.0 - r) * (1.0 - g) * b.max(0.0), stratus.max(0.0)]
}

/// Couche de nuages de la section `<Clouds>` à une heure donnée (`None` sans texture ou sans
/// nuage à cette heure). `live` : mélange des couches du jeu actuel (voir [`layer_weights`]).
pub fn clouds_at(xml: &str, hour: f32, live: bool) -> Option<Clouds> {
    let c = section(xml, "Clouds");
    let texture = tags(c, "DensityTexture").first().and_then(|t| attr(t, "File"))?.to_string();
    let w = interp(&keyed(c, "TextureDensityWeights", &["R-Cumulus1", "G-Cumulus2", "B-Cumulus3", "A-Stratus"]), hour)?;
    if w.iter().all(|v| *v <= 0.0) {
        return None;
    }
    let one = |tag: &str, name: &str, d: f32| interp(&keyed(c, tag, &[name]), hour).map_or(d, |v| v[0]);
    let col = interp(&keyed(c, "Color", &["R", "G", "B"]), hour).unwrap_or(vec![160.0; 3]);
    let scroll = interp(&keyed(c, "CumulusScroll", &["U", "V"]), hour).unwrap_or(vec![0.0, 0.0]);
    Some(Clouds {
        texture,
        weights: layer_weights([w[0], w[1], w[2], w[3]], live),
        color: [col[0], col[1], col[2]].map(|v| v / 255.0),
        contrast: one("CumulusContrast", "Power", 2.5).clamp(0.1, 9.9),
        anim: [one("CumulusAnimationTiling", "Frequency", 1.0), one("CumulusAnimationSpeed", "Speed", 0.0), one("Animation", "Intensity", 0.0)],
        silver: [one("SilverLining", "Thickness", 1.0), one("SilverLining", "Brightness", 1.0)],
        tiling: [one("CumulusTiling", "Frequency", 3.0), one("StratusTiling", "Frequency", 1.0)],
        scroll: [scroll[0], scroll[1]],
        shadow_alpha: one("ShadowAlpha", "Value", 1.0).max(0.0),
        cover: 0.0,
        white_gain: None,
    })
}

/// Côté du volume de [`noise_volume`].
pub const NOISE_SIZE: u32 = 64;

/// Bruit 3D du jeu (`perlinNoise3D_Equalized.dds`) : volume 64³ en niveaux de gris (8 bits) et ses
/// 7 mips, à la suite (64³, 32³ … 1). Les nuages (`g_PerlinNoise3DTexture`) et le vent des plantes
/// (`FoliageNoiseTexture`) lisent le même.
pub fn noise_volume(game: &GameData) -> Option<Vec<u8>> {
    let d = game.read("perlinNoise3D_Equalized.dds").ok()?;
    let total: usize = (0..7).map(|l| (64usize >> l).pow(3)).sum();
    if d.len() < 128 + total {
        return None;
    }
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    (&d[..4] == b"DDS " && (u(12), u(16), u(24), u(88)) == (64, 64, 64, 8)).then(|| d[128..128 + total].to_vec())
}

/// Textures du dôme d'une carte : (heure, fichier), triées par heure.
pub fn dome_schedule(xml: &str) -> Vec<(f32, String)> {
    let mut out: Vec<(f32, String)> = tags(section(xml, "Dome"), "Texture")
        .into_iter()
        .filter_map(|t| Some((parse_hour(attr(t, "Time")?)?, attr(t, "File")?.to_string())))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Fondu du dôme comme le shader `SkyDome` du jeu (`skyLerp`) : texture commencée, suivante et
/// part de la suivante (0 à l'heure de la première, 1 à celle de la seconde).
pub fn dome_lerp(schedule: &[(f32, String)], hour: f32) -> Option<(&str, &str, f32)> {
    let hour = hour.rem_euclid(24.0);
    let (first, last) = (schedule.first()?, schedule.last()?);
    let (a, b, ha, hb) = match schedule.iter().position(|k| k.0 > hour) {
        Some(0) => (last, first, last.0 - 24.0, first.0),
        Some(i) => (&schedule[i - 1], &schedule[i], schedule[i - 1].0, schedule[i].0),
        None => (last, first, last.0, first.0 + 24.0),
    };
    let t = if hb > ha { ((hour - ha) / (hb - ha)).clamp(0.0, 1.0) } else { 0.0 };
    Some((a.1.as_str(), b.1.as_str(), t))
}

/// Mélange de deux dômes comme `SkyDome` : couleur (lue en sRGB, donc linéaire) et alpha (exposant
/// HDR) interpolés avant le décodage 2^(16 a − 8). L'`EvComp` de chaque texture, ajouté à son
/// alpha (÷ 16) dans le shader, s'interpole de même : il reste dans `dome_exposure`.
fn blend_domes(a: &dds::Image, b: &dds::Image, t: f32) -> Result<dds::Image> {
    let (a, b) = (a.to_rgba()?, b.to_rgba()?);
    let (w, h) = (a.width as usize, a.height as usize);
    let (bw, bh) = (b.width as usize, b.height as usize);
    let enc = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0).round() as u8
    };
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let pa = &a.mips[0][(y * w + x) * 4..][..4];
            let pb = &b.mips[0][((y * bh / h) * bw + x * bw / w) * 4..][..4];
            let o = &mut px[(y * w + x) * 4..][..4];
            for k in 0..3 {
                o[k] = enc(srgb_to_linear(pa[k] as f32) * (1.0 - t) + srgb_to_linear(pb[k] as f32) * t);
            }
            o[3] = (pa[3] as f32 * (1.0 - t) + pb[3] as f32 * t).round() as u8;
        }
    }
    Ok(dds::Image::rgba(w as u32, h as u32, vec![px]))
}

/// Part dans laquelle les nuages couvrent le ciel, au lieu de s'y ajouter, sur les cartes qui suivent
/// l'exposition du jeu. Sur Amerish, Esamir et Hossin les captures les montrent opaques, plus sombres
/// que le ciel qu'ils cachent ; ceux d'Indar, minces, ne font que l'éclaircir. Les états de rendu du
/// jeu sont pourtant les mêmes partout : cette différence est mesurée, pas expliquée.
fn cloud_cover(zone: &str) -> f32 {
    if zone.eq_ignore_ascii_case("Indar") { 0.0 } else { 1.0 }
}

/// Teinte des nuages : la `Color` du fichier s'applique adoucie, comme une valeur sRGB remise en
/// lumière à l'envers. Telle quelle, elle rendait trop bleus ceux d'Amerish à midi ; sans elle, ils
/// sortaient trop jaunes (essayés : exposants 0 à 1, plateau de 0,3 à 0,45).
fn cloud_tint(v: f32) -> f32 {
    v.max(0.0).powf(1.0 / 2.2)
}

/// Force de l'aurore, calée de jour sur les mêmes captures, où elle reste visible mais pâle.
const AURORA_OPACITY: f32 = 0.3;

/// Lit le ciel d'une carte à une heure donnée (ciel d'Indar si la carte n'a pas le sien).
pub fn load(game: &GameData, zone: &str, hour: f32) -> Result<Sky> {
    let (xml, offset, [night_dome, night_astres]) = sky_xml(game, zone).with_context(|| format!("pas de ciel pour {zone}"))?;
    let hour = (hour + offset).rem_euclid(24.0);
    let noon = (DEFAULT_HOUR + offset).rem_euclid(24.0);
    let schedule = dome_schedule(&xml);
    let (file, next, t) = dome_lerp(&schedule, hour).with_context(|| format!("pas de dôme pour {zone}"))?;
    let file = file.to_string();
    let mut image = game.load_texture(&file).with_context(|| format!("ciel de {zone}"))?;
    // fondu vers la texture suivante (`skyLerp` du jeu)
    if t > 1e-3 && !next.eq_ignore_ascii_case(&file) {
        match game.load_texture(next).and_then(|b| blend_domes(&image, &b, t)) {
            Ok(m) => image = m,
            Err(e) => eprintln!("ciel de {zone} : {next} : {e:#}"),
        }
    }
    let game_law = follows_exposure(zone, game.recent().is_some());
    let white_point = law_white_point(&xml, hour);
    // astres et nuages : dans les fichiers inclus
    let extra: String = includes(&xml)
        .iter()
        .filter_map(|f| read_include(recent_sky(game, zone).unwrap_or(game), f))
        .map(|d| String::from_utf8_lossy(&d).into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    // astres des fichiers inclus, puis ceux du ciel lui-même (« nébuleuse » du ciel live d'Indar) :
    // une seule section `<Satellites>` est lue, les deux y sont fusionnées
    let own = section(&xml, "Satellites");
    let mut satellites = if own.is_empty() {
        satellites_at(&extra, hour)
    } else {
        satellites_at(&format!("<Satellites>{}\n{own}</Satellites>", section(&extra, "Satellites")), hour)
    };
    let clouds = clouds_at(&extra, hour, game.recent().is_some());
    let mut meshes: Vec<SkyMesh> = Vec::new();
    for f in mesh_files(&xml) {
        match load_sky_meshes(game, &f) {
            Ok(m) => meshes.extend(m),
            Err(e) => eprintln!("ciel de {zone} : {f} : {e:#}"),
        }
    }
    let holo_noise = if meshes.is_empty() {
        None
    } else {
        game.load_texture("noise.dds").and_then(|i| i.to_rgba()).map_err(|e| eprintln!("ciel de {zone} : noise.dds : {e:#}")).ok()
    };
    let mut textures: Vec<(String, dds::Image)> = Vec::new();
    let names: Vec<String> = satellites
        .iter()
        .map(|s| s.texture.clone())
        .chain(clouds.iter().map(|c| c.texture.clone()))
        .chain(meshes.iter().map(|m| m.texture.clone()))
        .collect();
    for name in names {
        if textures.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            continue;
        }
        match game.load_texture_gpu(&name) {
            Ok(img) => textures.push((name, img)),
            Err(e) => eprintln!("ciel de {zone} : {e:#}"),
        }
    }
    let loaded = |t: &str| textures.iter().any(|(n, _)| n.eq_ignore_ascii_case(t));
    satellites.retain(|s| loaded(&s.texture));
    for s in &mut satellites {
        if let Some((_, img)) = textures.iter().find(|(n, _)| n.eq_ignore_ascii_case(&s.texture)) {
            s.uv = square_cell(s.uv, img.width, img.height);
        }
    }
    meshes.retain(|m| loaded(&m.texture));
    let mut clouds = clouds.filter(|c| loaded(&c.texture));
    let grading = grading_at(recent_sky(game, zone).unwrap_or(game), &xml, hour);
    // ciel de nuit assombri : nuages et air éclairé ; astres à part (le dôme, par son alpha)
    let k = night_sky_scale(&xml, hour, noon, night_dome);
    let ks = night_sky_scale(&xml, hour, noon, night_astres);
    for s in &mut satellites {
        s.color = s.color.map(|c| c * ks);
        s.game_law = game_law;
    }
    if let Some(c) = &mut clouds {
        c.color = c.color.map(|v| v * k);
        if game_law {
            c.color = c.color.map(cloud_tint);
            c.cover = cloud_cover(zone);
            c.white_gain = Some(2f32.powf(white_point - SCREEN_EV));
        }
    }
    let dome_exposure = dome_exposure_at(&xml, hour, game_law, None);
    let probe_exposure = dome_exposure_at(&xml, hour, game_law, game_law.then_some(zone));
    let sun = sun_at(&xml, hour);
    let sun_gain = if game_law { sun_gain(sun.as_ref(), white_point) } else { 1.0 };
    let probe_s = section(&xml, "Probe");
    let probe = tags(probe_s, "ColorMap")
        .first()
        .and_then(|t| attr(t, "File"))
        .map(|c| (c.to_string(), tags(probe_s, "NormalMap").first().and_then(|t| attr(t, "File")).map(str::to_string)));
    Ok(Sky {
        file,
        image,
        fog: fog_at(&xml, hour).map(|f| if recent_sky(game, zone).is_some() { f } else { fog_override(zone, f) }),
        sun,
        sun_gain,
        air_gain: sun_gain,
        fog_sky: if game_law { FOG_SKY } else { 1.0 },
        haze_light: game_law.then_some(HAZE_LIGHT_SUN * sun_gain),
        shadow_strength: shadow_strength(&xml, zone, hour),
        satellites,
        clouds,
        textures,
        grading,
        ao: ambient_occlusion_at(&xml, hour),
        dome_exposure,
        probe_exposure,
        night_air: k,
        lamp_night: lamp_night(&xml, hour, noon),
        probe,
        meshes,
        mesh_opacity: AURORA_OPACITY,
        holo_noise,
        lens: lens_of(&xml),
        env: None,
    })
}

/// Balancement des plantes de la carte : `<Wind><Sway …/>` de son ciel (« Flora Wind » ; le
/// `<Wind X Y Z Scale>` qui l'entoure est le vent des particules). Réglages des shaders de
/// plantes du jeu (`floraModelInstanced`, `FoliageInstanced`, `TrunkInstanced`, désassemblés ;
/// voir `sway_offset` dans `render.rs`) : un bruit 3D (`perlinNoise3D_Equalized.dds`) lu
/// aux coordonnées monde du sommet / `spacing` (étirées selon `wavefront` et la direction
/// `dir`, en degrés), défilant à `speed` m/s dans la direction du vent et de `boil` par
/// seconde en hauteur, adouci par le niveau de mip `smoothing` ; `strength` règle l'amplitude.
/// Indar, Amerish, Hossin : 90 m, front ×4, 14 m/s, 180°, force 1,09 ; Esamir : 150 m, front
/// ×1,2, 30 m/s, force 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub spacing: f32,
    pub wavefront: f32,
    pub speed: f32,
    pub boil: f32,
    pub smoothing: f32,
    pub strength: f32,
    pub dir: f32,
}

impl Default for Sway {
    /// valeurs d'Indar, d'Amerish et d'Hossin
    fn default() -> Self {
        Self { spacing: 90.0, wavefront: 4.0, speed: 14.0, boil: 0.049, smoothing: 1.481, strength: 1.091, dir: 180.0 }
    }
}

/// Lit `<Sway>` dans le texte d'un ciel.
fn parse_sway(xml: &str) -> Option<Sway> {
    let tag = *tags(xml, "Sway").first()?;
    // (`Speed ="16"` dans le ciel de la VR : espace avant le signe égal)
    let tag = tag.replace(" =", "=");
    let f = |n: &str, d: f32| attr(&tag, n).and_then(|v| v.trim().parse().ok()).unwrap_or(d);
    let d = Sway::default();
    Some(Sway {
        spacing: f("Spacing", d.spacing),
        wavefront: f("WavefrontScale", d.wavefront),
        speed: f("Speed", d.speed),
        boil: f("Boil", d.boil),
        smoothing: f("Smoothing", d.smoothing),
        strength: f("Strength", d.strength),
        dir: f("Dir", d.dir),
    })
}

/// Balancement des plantes d'une carte (celui d'Indar si son ciel n'en donne pas).
pub fn sway(game: &GameData, zone: &str) -> Sway {
    sky_xml(game, zone).and_then(|(xml, ..)| parse_sway(&xml)).unwrap_or_default()
}

/// Vent des particules de la carte (m/s) : `<Wind X Y Z Scale>` de son ciel ; celui d'Indar s'il n'en
/// donne pas.
pub fn particle_wind(game: &GameData, zone: &str) -> [f32; 3] {
    sky_xml(game, zone).and_then(|(xml, ..)| parse_wind(&xml)).unwrap_or([2.099, 0.0, 0.0])
}

fn parse_wind(xml: &str) -> Option<[f32; 3]> {
    let tag = tags(xml, "Wind").first()?.replace(" =", "=");
    let f = |n: &str| attr(&tag, n).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
    let k = f("Scale")?;
    Some([f("X").unwrap_or(1.0) * k, f("Y").unwrap_or(0.0) * k, f("Z").unwrap_or(0.0) * k])
}

/// Fichier de ciel d'une carte, son décalage horaire et sa luminosité de nuit (voir
/// [`LIVE_SKIES`]) ; ciel d'Indar si la carte n'a pas le sien. Un fichier imposé
/// ([`set_sky_file`]) passe avant, lu tel quel (sans décalage).
fn sky_xml(game: &GameData, zone: &str) -> Option<(String, f32, [f32; 2])> {
    let text = |d: Vec<u8>| String::from_utf8_lossy(&d).into_owned();
    let valid = |x: &String| !dome_schedule(x).is_empty();
    if let Some(p) = sky_file() {
        match read_sky_file(&p) {
            Ok(x) if valid(&x) => return Some((x, 0.0, [1.0; 2])),
            Ok(_) => eprintln!("{} : pas de <Dome>, ciel de la carte gardé", p.display()),
            Err(e) => eprintln!("{} : {e:#}", p.display()),
        }
    }
    if let Some(x) = recent_sky(game, zone).and_then(|g| g.read(&format!("sky_{zone}.xml")).ok()).map(text).filter(valid) {
        return Some((x, 0.0, [1.0; 2]));
    }
    let live = LIVE_SKIES.iter().filter(|l| l.zone.eq_ignore_ascii_case(zone)).find_map(|l| {
        let e = game.index.entries.get(&l.hash)?;
        Some((text(game.index.read_entry(e).ok()?), l.offset, [l.night_dome, l.night_astres])).filter(|(x, ..)| valid(x))
    });
    let named = |z: &str| game.read(&format!("sky_{z}.xml")).ok().map(text).filter(valid).map(|x| (x, 0.0, [1.0; 2]));
    let live = live.map(|(x, offset, night)| {
        let day = LIVE_DAY.iter().find(|(z, _)| z.eq_ignore_ascii_case(zone)).and_then(|(_, f)| game.read(f).ok()).map(text);
        let x = match day.filter(valid) {
            Some(d) => with_sections(&with_sections(&x, &d, &LIVE_DAY_SECTIONS), LIVE_DAY_GRADING, &["ColorGrading"]),
            None => x,
        };
        (x, offset, night)
    });
    live.or_else(|| named(zone)).or_else(|| named(FALLBACK_ZONE))
}

/// `<Shadows Time Opacity>` des `sky_<carte>.xml` du client de 2026 (heure, valeur) : ceux de 2019
/// n'en ont pas. Seulement les cartes dont le studio suit les heures de soleil de ce fichier (avec le
/// client de 2019 seul, Amerish prend un autre ciel ; celui de 2026 a ses propres `<Shadows>`).
const LIVE_SHADOWS: &[(&str, &[(f32, f32)])] = &[
    ("Indar", &[(0.0, 0.2), (2.0, 0.4), (4.0, 0.3), (6.0, 0.475), (18.0, 0.475), (23.0, 0.3)]),
    ("Esamir", &[(0.0, 0.35), (2.0, 0.5), (4.0, 0.5), (20.0, 0.5), (23.0, 0.35)]),
    ("Hossin", &[(0.0, 0.4), (1.0, 0.5), (2.0, 0.5), (17.0, 0.3), (22.0, 0.4)]),
];

/// `ProbeEvComp` du dôme dans le `sky_indar_oceans.xml` du client de 2026 (heure du dôme, valeur) : celui de
/// 2019, que lit le studio (voir [`LIVE_DAY`]), a les mêmes heures mais pas ces valeurs.
const LIVE_PROBE_EV: &[(&str, &[(f32, f32)])] = &[("Indar", &[(0.0, 2.75), (3.5, 2.75), (22.0, 2.75), (22.5, 3.25)])];

/// Part du soleil que retire l'ombre du décor (1 = toute) : le shader `ShadowProjector` du jeu
/// l'écrit comme 2 × `Opacity`. Vérifié sur trois captures d'Indar : 0,76 à 4,9 h (la piste luit
/// jusque dans l'ombre du muret), 0,84 à 5,4 h, 0,95 à 8,7 h (ombre d'un arbre presque noire).
fn shadow_strength(xml: &str, zone: &str, hour: f32) -> f32 {
    let mut keys = keyed(section(xml, "SunLight"), "Shadows", &["Opacity"]);
    if keys.is_empty() {
        let live = LIVE_SHADOWS.iter().find(|(z, _)| z.eq_ignore_ascii_case(zone));
        keys = live.map_or(vec![], |(_, k)| k.iter().map(|&(h, v)| (h, vec![v])).collect());
    }
    interp(&keys, hour).map_or(1.0, |v| (2.0 * v[0]).clamp(0.0, 1.0))
}

/// Exposition du jeu : une lumière de luminosité L (en IL) sort à l'écran à 2^(L + `SCREEN_EV` −
/// `WhitePoint`). Le `WhitePoint` et la `Brightness` du fichier se lisent comme des indices de pose, pas
/// comme des facteurs : un point blanc plus haut de 1 assombrit de moitié. Le dôme (`EvComp`), le soleil,
/// les lampes et les nuages suivent tous cette règle.
///
/// Elle remplace une dizaine de corrections calées à l'œil par carte et par heure (aube d'Indar +5,5 IL,
/// soir d'Esamir +2 IL sans décodage sRGB, matin d'Esamir…), qui valaient à peu près ce qu'elle prédit.
/// Réglée avec [`SUN_LIGHT`] et [`FOG_SKY`] sur 41 captures d'Indar et d'Esamir (essayés : 6,8 à 7,25).
/// Hossin, où rien n'a été réglé, la confirme sur 16 captures, du soir à la nuit ; Amerish aussi, de
/// l'aube à midi.
const SCREEN_EV: f32 = 7.1;

/// Lumière du soleil à l'écran, sur les surfaces et dans l'air, quand `Brightness` = `WhitePoint`
/// (essayés : 0,5 à 0,65).
const SUN_LIGHT: f32 = 0.55;

/// Part de la lumière du ciel dans la brume, celle du soleil étant entière (essayés : 0,1 à 1). Sans
/// cette réduction, la brume reste claire à l'ombre et les rayons du soleil s'y perdent.
const FOG_SKY: f32 = 0.3;

/// Part du soleil dans la brume qui voile la lumière du ciel sur le décor (`environment::from_sky`).
/// La brume du jeu couvre aussi le ciel qui éclaire les ombres : elle retient une partie de son bleu et
/// lui rend du soleil diffusé. Sans elle, les ombres du couchant d'Esamir sortaient trois fois trop
/// claires et trop bleues. Essayés : 0 à 1, sur 39 captures ; avec tout le soleil, les ombres sortent
/// trop claires et trop roses.
const HAZE_LIGHT_SUN: f32 = 0.25;

/// La carte suit l'exposition du jeu ([`SCREEN_EV`]) : celles qui ont été comparées à des captures de
/// 2026. Amerish, Esamir et Hossin n'ont leur ciel de 2026 que si ce client est ouvert (`recent`). Les autres
/// gardent l'exposition du studio tant qu'aucune capture ne permet d'en juger.
fn follows_exposure(zone: &str, recent: bool) -> bool {
    let is = |z: &str| z.eq_ignore_ascii_case(zone);
    is("Indar") || (recent && (is("Amerish") || is("Esamir") || is("Hossin")))
}

/// Point blanc de l'heure ; celui de midi sur Indar si le ciel n'en a pas.
fn law_white_point(xml: &str, hour: f32) -> f32 {
    white_point_at(xml, hour).unwrap_or(11.3)
}

/// Facteur qui met une lumière de `ev` IL à l'exposition du jeu, une fois celle du studio comptée
/// (÷ point blanc, ramenée à [`SUN_REFERENCE`]).
fn exposure_gain(ev: f32, white_point: f32) -> f32 {
    2f32.powf(ev - white_point) * white_point / SUN_REFERENCE
}

/// Gain du soleil sur les surfaces et dans l'air (voir [`SUN_LIGHT`]), par rapport à sa luminosité dans
/// le studio (`Brightness` / [`SUN_REFERENCE`]).
fn sun_gain(sun: Option<&Sun>, white_point: f32) -> f32 {
    let Some(s) = sun.filter(|s| s.intensity > 0.0) else { return 1.0 };
    SUN_LIGHT * exposure_gain(s.intensity * SUN_REFERENCE, white_point) / s.intensity
}

/// Point blanc le plus haut où les lampes ont été mesurées (Indar, 8,9 h).
const LAMP_WHITE_POINT_MAX: f32 = 8.75;

/// Point blanc de l'aube d'Indar (4,75 h), où les lampes du décor ont leur force de référence.
const LAMP_WHITE_POINT: f32 = 4.65;

/// Ce que perdent les lampes peintes du décor à l'écran (en IL) quand le point blanc monte de 1 :
/// une même lampe le demande sur sept heures (Indar 4,75 h à 8,9 h, Esamir 9,6 h à 17,6 h), à
/// 0,33 IL près. L'écart à 1 viendrait de `g_emissiveCorrectionScale`, réglé par le programme du jeu.
const PAINTED_LAMP_EV: f32 = 0.74;

/// Force des lampes du décor à un point blanc, par rapport à celle de l'aube, une fois l'exposition
/// du studio (÷ point blanc) comptée : lampes posées sur la carte, puis lampes peintes.
///
/// Les lampes posées suivent l'exposition du jeu, comme le ciel et le soleil (voir [`SCREEN_EV`]) :
/// elles collent mieux aux captures ainsi qu'avec la pente des lampes peintes.
///
/// Hors des points blancs mesurés, l'éclat à l'écran ne change plus : aucune capture ne montre
/// midi sur Indar (11,3).
pub fn lamp_gains(white_point: f32) -> [f32; 2] {
    let up = white_point.clamp(4.25, LAMP_WHITE_POINT_MAX) - LAMP_WHITE_POINT;
    [1.0, PAINTED_LAMP_EV].map(|ev| 2f32.powf(-ev * up) * white_point / LAMP_WHITE_POINT)
}

/// `xml` avec les sections `names` de `from` à la place des siennes (gardées si `from` ne les a pas).
fn with_sections(xml: &str, from: &str, names: &[&str]) -> String {
    let mut out = xml.to_string();
    for n in names {
        let (old, new) = (section(xml, n), section(from, n));
        if !old.is_empty() && !new.is_empty() {
            out = out.replacen(old, new, 1);
        }
    }
    out
}

fn read_sky_file(p: &Path) -> Result<String> {
    Ok(String::from_utf8_lossy(&std::fs::read(p).context("lecture du ciel")?).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<Sky><Post><Texture File="colorkey.tga" Time="0:00"/>
		<Haze Distance="1075" Strength="0.500000"/>
		<ColorGrading><Texture File="x.tga" Time="0:00"/></ColorGrading></Post>
	<Lens Enabled="true"><Haze SunStr=".03" SkyStr="0.008"/></Lens>
	<Dome>
		<Texture Time="0:00" File="sky_Indar_Dome_00.tga" EvComp="-0.500000"/>
		<Texture Time="4:00" File="sky_Indar_Dome_600.tga" EvComp="-0.000000"/>
		<Texture Time="7:00" File="sky_Indar_Dome_1200.tga" EvComp="-2.000000"/>
		<Texture Time="21:00" File="sky_Indar_Dome_1600.tga" EvComp="2.000000"/>
		<Texture Time="22:30" File="sky_Indar_Dome_00.tga" EvComp="-0.500000"/>
	</Dome>
	<Fog>
	    <Color Time="13:00" R="240" G="120" B="50" />
	    <Distribution Time="0:00" Density="0.0015" Gradient="0.004" Floor="200" />
	    <Distribution Time="7:00" Density="0.00085" Gradient="0.004" Floor="50" />
	    <Distribution Time="19:00" Density="0.00085" Gradient="0.004" Floor="50" />
	    <Distribution Time="23:00" Density="0.0015" Gradient="0.004" Floor="200" />
	    <Range Near="100" Far="900" />
	    <FadeRange Near="2200" Far="2500" />
	</Fog></Sky>"#;

    #[test]
    fn schedule() {
        let s = dome_schedule(XML);
        assert_eq!(s.len(), 5, "les textures hors <Dome> sont ignorées");
        assert_eq!(s[4], (22.5, "sky_Indar_Dome_00.tga".into()));
        // fondu `skyLerp` : vers la suivante, la veille avant la première
        assert_eq!(dome_lerp(&s, 13.0), Some(("sky_Indar_Dome_1200.tga", "sky_Indar_Dome_1600.tga", 6.0 / 14.0)));
        assert_eq!(dome_lerp(&s, 2.0), Some(("sky_Indar_Dome_00.tga", "sky_Indar_Dome_600.tga", 0.5)));
        let (a, b, t) = dome_lerp(&s, 23.25).unwrap();
        assert_eq!((a, b), ("sky_Indar_Dome_00.tga", "sky_Indar_Dome_00.tga"));
        assert!((t - 0.75 / 1.5).abs() < 1e-5);
        assert_eq!(dome_lerp(&s, 24.0 + 13.0), dome_lerp(&s, 13.0));
        assert_eq!(dome_lerp(&[], 12.0), None);
        // EvComp interpolé : 21 h → +2 IL ; 14 h (entre 7 h, −2, et 21 h, +2) → 0 IL
        let base = -DOME_EV_REFERENCE - DOME_ALPHA_REFERENCE;
        assert!((dome_exposure_at(XML, 21.0, false, None) - 2f32.powf(2.0 + base)).abs() < 1e-4);
        assert!((dome_exposure_at(XML, 14.0, false, None) - 2f32.powf(base)).abs() < 1e-4);
        assert!((dome_exposure_at("<Sky/>", 12.0, false, None) - 2f32.powf(base)).abs() < 1e-6);
        // le dôme de midi d'Indar (alpha 186, EvComp 1,2) vaut ×1,62 = 2^(1,2 − 0,5)
        let noon = dome_alpha_scale(186.0 / 255.0) * 2f32.powf(1.2 + base);
        assert!((noon - 2f32.powf(1.2 - DOME_EV_REFERENCE)).abs() < 1e-4, "{noon}");
        assert!((dome_alpha_scale(0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn schedule_unsorted_starts_late() {
        // la première texture commence après minuit : avant elle, c'est celle de la veille
        let s = dome_schedule(r#"<Dome><Texture Time="6:00" File="a.tga"/><Texture Time="20:00" File="b.tga"/></Dome>"#);
        assert_eq!(dome_lerp(&s, 1.0), Some(("b.tga", "a.tga", 0.5)));
        assert_eq!(dome_lerp(&s, 6.0), Some(("a.tga", "b.tga", 0.0)));
    }

    #[test]
    fn exposure_and_grading() {
        let xml = r#"<Post>
            <Exposure Time="0:00" WhitePoint="4.5"/>
            <Exposure Time="13:00" WhitePoint="11.3"/>
            <Exposure Time="19:00" WhitePoint="11.3"/>
            <Exposure Time="21:00" WhitePoint="4.8"/>
            <ColorGrading>
                <Texture File="colorkey_identity.tga" Time="4:00"/>
                <Texture File="colorkey_mildcontrast.tga" Time="8:00"/>
                <Texture File="colorkey_mildcontrast.tga" Time="19:30"/>
                <Texture File="colorkey_identity.tga" Time="20:00"/>
            </ColorGrading></Post>"#;
        assert_eq!(white_point_at(xml, 13.0), Some(11.3));
        let halo = r#"<Post><Bloom Time="5:00" Strength="0.1"/><Bloom Time="13:00" Strength="0.3"/></Post>"#;
        assert!((bloom_at(halo, 9.0).unwrap() - 0.2).abs() < 1e-4);
        assert_eq!(bloom_at(xml, 13.0), None);
        assert!((white_point_at(xml, 20.0).unwrap() - 8.05).abs() < 1e-4);
        assert_eq!(white_point_at("<Sky/>", 12.0), None);
        // 19 h 45 : à mi-chemin entre le contraste léger et l'identité
        let (a, b, t) = color_grading_at(xml, 19.75).unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("colorkey_mildcontrast.tga", "colorkey_identity.tga"));
        assert!((t - 0.5).abs() < 1e-4);
        // minuit : entre 20 h (veille) et 4 h, identité des deux côtés
        let (a, b, _) = color_grading_at(xml, 0.0).unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("colorkey_identity.tga", "colorkey_identity.tga"));
        assert_eq!(color_grading_at(xml, 12.0).unwrap().0, "colorkey_mildcontrast.tga");
        // la table de nuit d'Esamir monte sur trois heures (voir `ESAMIR_NIGHT`), les autres clés ne bougent pas
        let xml = r#"<Post><ColorGrading>
            <Texture File="esamir_colorkey_night.tga" Time="0:00" />
            <Texture File="esamir_colorkey_dawn.tga" Time="2:00" />
            <Texture File="esamir_colorkey_dusk.tga" Time="20:00" />
            <Texture File="esamir_colorkey_night.tga" Time="22:00" />
            <Texture File="esamir_colorkey_night.tga" Time="23:59" />
            </ColorGrading></Post>"#;
        for (h, share) in [(20.0, 0.0), (21.5, 0.5), (22.0, 0.6667), (22.99, 0.9967)] {
            let (a, b, t) = color_grading_at(xml, h).unwrap();
            assert_eq!((a.as_str(), b.as_str()), ("esamir_colorkey_dusk.tga", "esamir_colorkey_night.tga"), "{h} h");
            assert!((t - share).abs() < 1e-3, "{h} h : {t}");
        }
        assert_eq!(color_grading_at(xml, 23.5).unwrap().0, "esamir_colorkey_night.tga");
        let (a, b, t) = color_grading_at(xml, 1.0).unwrap();
        assert_eq!((a.as_str(), b.as_str(), t), ("esamir_colorkey_night.tga", "esamir_colorkey_dawn.tga", 0.5));
    }

    #[test]
    fn fog() {
        let f = fog_at(XML, 13.0).unwrap();
        assert!((f.density - 0.00085).abs() < 1e-7 && f.floor == 50.0 && f.gradient == 0.004);
        assert_eq!(f.fade, [2200.0, 2500.0]);
        // couleur du fichier / 255, sans décodage sRGB
        assert!((f.color[0] - 240.0 / 255.0).abs() < 1e-5 && (f.color[2] - 50.0 / 255.0).abs() < 1e-5, "{:?}", f.color);
        // Hossin : densité et fondu remplacés, hors de la sonde ; les autres cartes inchangées
        let h = fog_override("hossin", f.clone());
        assert_eq!((h.density, h.gradient, h.floor, h.fade, h.in_probe), (0.015, 0.012, 0.0, [2000.0, 5000.0], false));
        assert_eq!(fog_override("Indar", f.clone()), f);
        // 21 h : à mi-chemin entre 19 h et 23 h
        let f = fog_at(XML, 21.0).unwrap();
        assert!((f.density - 0.001175).abs() < 1e-7 && (f.floor - 125.0).abs() < 1e-4, "{f:?}");
        // 3 h : entre 23 h (veille) et 7 h, en passant minuit
        let f = fog_at(XML, 3.0).unwrap();
        assert!((f.floor - (200.0 - 150.0 * 3.0 / 7.0)).abs() < 1e-3, "{f:?}");
        assert_eq!(fog_at("<Sky/>", 12.0), None);
    }

    #[test]
    fn night_sky() {
        let xml = r#"<SunLight>
		<Direction Time="0:00" Heading="52" Pitch="52"/>
		<Color Time="0:00" R="255" G="255" B="255" Brightness="14"/>
		<Color Time="6:00" R="255" G="200" B="150" Brightness="9"/>
		<Color Time="12:00" R="102" G="179" B="255" Brightness="4"/>
		</SunLight>"#;
        assert_eq!(night_sky_scale(xml, 12.0, 0.0, 0.1), 0.1);
        assert_eq!(night_sky_scale(xml, 0.0, 0.0, 0.1), 1.0);
        let dusk = night_sky_scale(xml, 6.0, 0.0, 0.1);
        assert!((dusk - (0.1 + 0.9 * 0.5)).abs() < 1e-4, "{dusk}");
        assert_eq!(night_sky_scale(xml, 12.0, 0.0, 1.0), 1.0);
    }

    #[test]
    fn sections_replaced() {
        let a = "<Sky><Post>p</Post><Fog>a</Fog><Dome>b</Dome></Sky>";
        let b = "<Sky><Fog>x</Fog><Lens>l</Lens></Sky>";
        assert_eq!(with_sections(a, b, &["Fog", "Dome", "Lens"]), "<Sky><Post>p</Post><Fog>x</Fog><Dome>b</Dome></Sky>");
    }

    #[test]
    fn shadows_let_some_sun_through() {
        let at = |z: &str, h: f32| shadow_strength("<SunLight></SunLight>", z, h);
        assert!((at("indar", 4.0) - 0.6).abs() < 1e-4);
        assert!((at("Indar", 12.0) - 0.95).abs() < 1e-4);
        // carte sans valeur connue : ombre pleine, comme avant
        assert_eq!(at("Amerish", 4.0), 1.0);
        // le fichier de la carte passe avant la table
        let xml = r#"<SunLight><Shadows Time="0:00" Enabled="true" Opacity="0.25"/></SunLight>"#;
        assert_eq!(shadow_strength(xml, "Indar", 12.0), 0.5);
    }

    #[test]
    fn lamps_fade_as_white_point_rises() {
        // éclat à l'écran : la force, divisée par le point blanc comme le fait l'exposition
        let seen = |w: f32, k: usize| lamp_gains(w)[k] / w;
        assert!(lamp_gains(4.65).iter().all(|k| (k - 1.0).abs() < 1e-5));
        // un point blanc de plus : moitié moins de lumière d'une lampe posée, un peu plus d'une peinte
        assert!((seen(6.65, 0) / seen(5.65, 0) - 0.5).abs() < 1e-4);
        assert!((seen(6.65, 1) / seen(5.65, 1) - 0.5f32.powf(0.74)).abs() < 1e-4);
        // hors des mesures, l'éclat ne bouge plus
        assert!((seen(11.3, 0) - seen(8.75, 0)).abs() < 1e-5);
    }

    /// À l'écran (÷ point blanc du studio), tout suit 2^(luminosité − point blanc).
    #[test]
    fn exposure_follows_the_game() {
        let post = |wp: f32| format!(r#"<Post><Exposure Time="0:00" WhitePoint="{wp}"/></Post><Dome><Texture Time="0:00" File="a.tga" EvComp="1"/></Dome>"#);
        let dome = |wp: f32| dome_exposure_at(&post(wp), 12.0, true, None) * SUN_REFERENCE / wp;
        assert!((dome(8.0) - 2f32.powf(1.0 + SCREEN_EV - 8.0)).abs() < 1e-4);
        assert!((dome(7.0) / dome(8.0) - 2.0).abs() < 1e-4);
        let sun = |b: f32| Sun { heading: 0.0, pitch: 40.0, color: [1.0; 3], intensity: b / SUN_REFERENCE };
        let lit = |b: f32, wp: f32| sun_gain(Some(&sun(b)), wp) * b / wp;
        assert!((lit(8.0, 8.0) - SUN_LIGHT).abs() < 1e-4 && (lit(10.0, 7.0) - SUN_LIGHT * 8.0).abs() < 1e-3);
        assert_eq!((sun_gain(None, 8.0), sun_gain(Some(&sun(0.0)), 8.0)), (1.0, 1.0));
    }

    #[test]
    fn exposure_only_where_compared() {
        assert!(follows_exposure("indar", false) && follows_exposure("Esamir", true) && follows_exposure("Hossin", true));
        assert!(follows_exposure("Amerish", true) && !follows_exposure("Koltyr", true));
        assert!(!follows_exposure("Esamir", false) && !follows_exposure("Hossin", false) && !follows_exposure("Amerish", false));
    }

    /// La sonde prend `ProbeEvComp` à la place d'`EvComp`, clé par clé.
    #[test]
    fn probe_has_its_own_exposure() {
        let xml = r#"<Dome><Texture Time="0:00" File="a" EvComp="-0.5" ProbeEvComp="3.75"/><Texture Time="12:00" File="b" EvComp="1"/></Dome>"#;
        let ratio = |h: f32| dome_exposure_at(xml, h, true, Some("Amerish")) / dome_exposure_at(xml, h, true, None);
        assert!((ratio(0.0) - 2f32.powf(4.25)).abs() < 1e-3 && (ratio(6.0) - 2f32.powf(2.125)).abs() < 1e-3);
        assert!((ratio(12.0) - 1.0).abs() < 1e-6);
        // Indar : son fichier de 2019 n'en a pas, la table du studio les donne
        let indar = |z: &str| dome_exposure_at(XML, 0.0, true, Some(z)) / dome_exposure_at(XML, 0.0, true, None);
        assert!((indar("Indar") - 2f32.powf(3.25)).abs() < 1e-3 && (indar("Esamir") - 1.0).abs() < 1e-6);
    }

    #[test]
    fn clouds_cover_the_sky_except_on_indar() {
        assert_eq!((cloud_cover("indar"), cloud_cover("Amerish"), cloud_cover("Hossin")), (0.0, 1.0, 1.0));
        assert!(cloud_tint(0.2) > 0.4 && cloud_tint(1.0) == 1.0 && cloud_tint(-1.0) == 0.0);
    }

    #[test]
    fn ambient_occlusion_comes_from_the_sky() {
        let xml = r#"<Post><AmbientOcclusion Time="6:00" Sharpness="2" Size="0.1" Strength="5"/>
            <AmbientOcclusion Time="12:00" Sharpness="2" Size="0.1" Strength="3"/></Post>"#;
        let ao = ambient_occlusion_at(xml, 9.0).unwrap();
        assert!((ao.strength - 4.0).abs() < 1e-3 && (ao.size - 0.1).abs() < 1e-5 && ao.sharpness == 2.0);
        assert!(ambient_occlusion_at("<Post></Post>", 9.0).is_none());
    }

    #[test]
    fn sun_follows_the_arc() {
        // captures du jeu live : soleil vers 41° / 41,5° sur la vue de 8,9 h
        let xml = r#"<SunLight>
            <Direction Time="6:00" Heading="22" Pitch="21"/><Direction Time="13:00" Heading="92" Pitch="60"/>
            <Color Time="6:00" R="255" G="255" B="255" Brightness="13"/></SunLight>"#;
        let s = sun_at(xml, 8.93).unwrap();
        assert!((s.heading - 40.2).abs() < 0.5 && (s.pitch - 41.9).abs() < 0.5, "{} {}", s.heading, s.pitch);
        let (a, b) = (sun_at(xml, 6.0).unwrap(), sun_at(xml, 13.0).unwrap());
        assert!((a.heading - 22.0).abs() < 0.01 && (a.pitch - 21.0).abs() < 0.01 && (b.heading - 92.0).abs() < 0.01 && (b.pitch - 60.0).abs() < 0.01);
    }

    #[test]
    fn sun() {
        let xml = r#"<SunLight>
		<Direction Time="0:00" Heading="140" Pitch="50"/>
		<Direction Time="13:00" Heading="92" Pitch="60"/>
		<Direction Time="20:00" Heading="170" Pitch="21"/>
		<Direction Time="22:00" Heading="182" Pitch="-15"/>
		<Color Time="0:00" R="53" G="151" B="255" Brightness="2.4"/>
		<Color Time="13:00" R="255" G="243" B="206" Brightness="12"/>
		</SunLight>"#;
        let s = sun_at(xml, 13.0).unwrap();
        assert_eq!((s.heading, s.pitch, s.intensity), (92.0, 60.0, 1.0));
        assert!((s.color[0] - 1.0).abs() < 1e-6);
        // la nuit : lune faible et bleutée, ambiance réduite
        let n = sun_at(xml, 0.0).unwrap();
        assert!(n.intensity < 0.25 && n.color[2] > n.color[0] && n.ambient() <= 0.25, "{n:?}");
        // couché : la hauteur du studio reste au-dessus de l'horizon
        assert_eq!(sun_at(xml, 22.0).unwrap().state().elevation, 1.0);
        // 23 h : entre 182° (22 h) et 140° (minuit), sans faire le tour, au milieu de l'arc
        let m = sun_at(xml, 23.0).unwrap();
        assert!(m.heading > 160.0 && m.heading < 182.0 && m.pitch > 17.5 && m.pitch < 21.0, "{m:?}");
        // cap ramené à -180..180
        let st = Sun { heading: 250.0, pitch: 10.0, color: [1.0; 3], intensity: 1.0 }.state();
        assert_eq!(st.azimuth, -110.0);
    }

    #[test]
    fn satellites() {
        let xml = r#"<Sky><Satellites>
        <Satellite><Texture File="stars.dds" /><UVs UOffset="0" VOffset="0" UScale="8" VScale="8" />
            <Depth Value="5" /><Orientation Time="0:00" Yaw="1" Pitch="45" Roll="0" />
            <Brightness Time="0:00" Value="12" /><Brightness Time="6:00" Value="2" />
            <Brightness Time="20:00" Value="2" /><Size Time="0:00" Value="3" /></Satellite>
        <Satellite><Texture File="planets.dds" /><UVs UOffset="0.5" VOffset="0.25" UScale="0.5" VScale="0.25" />
            <Depth Value="4" /><Orientation Time="0:00" Yaw="250" Pitch="2" Roll="0" />
            <Orientation Time="5:00" Yaw="-40" Pitch="10" Roll="0" />
            <Color Time="0:00" Red="255" Green="255" Blue="255" /><Size Time="0:00" Value="0.075" /><Sun/></Satellite>
        </Satellites></Sky>"#;
        let s = satellites_at(xml, 12.0);
        assert_eq!(s.len(), 2);
        // le plus lointain d'abord
        assert_eq!(s[0].texture, "stars.dds");
        assert!(s[0].additive() && !s[0].sun && s[0].brightness == 2.0 && s[0].tint == [1.0; 3]);
        assert!(s[1].sun && !s[1].additive() && s[1].uv == [0.5, 0.25, 0.5, 0.25] && s[1].size == 0.075);
        // 2 h 30 : à mi-chemin entre 250° et -40° (320°) par le plus court chemin
        let h = satellites_at(xml, 2.5)[1].heading;
        assert!((h.rem_euclid(360.0) - 285.0).abs() < 0.5, "{h}");
        let inc = includes(r#"<Includes><Include File="a.xml" /><Include File="b.xml" /></Includes>"#);
        assert_eq!(inc, ["a.xml", "b.xml"]);
    }

    #[test]
    fn clouds() {
        let xml = r#"<Sky><Clouds><DensityTexture Time="12:00" File="c.dds" />
            <TextureDensityWeights Time="0:00" R-Cumulus1="0.0" G-Cumulus2="0.0" B-Cumulus3="0.85" A-Stratus="0.0" />
            <TextureDensityWeights Time="12:00" R-Cumulus1="0.1" G-Cumulus2="0.2" B-Cumulus3="0.0" A-Stratus="0.1" />
            <CumulusContrast Time="12:00" Power="2.0" /><Color Time="12:00" R="255" G="0" B="0" /></Clouds></Sky>"#;
        let c = clouds_at(xml, 12.0, false).unwrap();
        assert_eq!(c.weights, [0.1, 0.2, 0.0, 0.1]);
        // jeu actuel : les couches se recouvrent au lieu de s'additionner
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
        assert!(near(clouds_at(xml, 12.0, true).unwrap().weights, [0.1, 0.18, 0.0, 0.1]));
        assert!(near(layer_weights([0.9, 0.5, 0.2, 0.5], true), [0.9, 0.05, 0.01, 0.5]));
        assert!(near(layer_weights([0.0, 0.0, 0.85, 0.6], true), [0.0, 0.0, 0.85, 0.6]));
        assert_eq!((c.contrast, c.color), (2.0, [1.0, 0.0, 0.0]));
        assert_eq!((c.anim, c.silver), ([1.0, 0.0, 0.0], [1.0, 1.0]));
        // sans `ShadowAlpha` : 1, la valeur par défaut du shader du jeu
        assert_eq!(c.shadow_alpha, 1.0);
        // Esamir (PlanetSideLocal) : pas d'ombre la nuit, ombre pleine à 21 h
        let esamir = xml.replace(
            "</Clouds>",
            r#"<ShadowAlpha Time="0:00" Value="0" /><ShadowAlpha Time="2:00" Value="0" /><ShadowAlpha Time="3:00" Value=".35" /><ShadowAlpha Time="21:00" Value="1" /></Clouds>"#,
        );
        assert_eq!(clouds_at(&esamir, 1.0, true).unwrap().shadow_alpha, 0.0);
        assert_eq!(clouds_at(&esamir, 21.0, true).unwrap().shadow_alpha, 1.0);
        assert_eq!(clouds_at("<Sky/>", 12.0, true), None);
    }

    #[test]
    fn sway_of_sky() {
        let xml = r#"<Sky><Wind X="1.0" Y="0.0" Z="0.0" Scale="2.5"> <!-- Particle Wind -->
		<Sway Spacing="90" WavefrontScale="4" Speed ="16" Boil="0.2" Dir="180" Smoothing="1" Strength="1.3"/> <!-- Flora Wind -->
	</Wind></Sky>"#;
        assert_eq!(parse_sway(xml), Some(Sway { spacing: 90.0, wavefront: 4.0, speed: 16.0, boil: 0.2, smoothing: 1.0, strength: 1.3, dir: 180.0 }));
        assert_eq!(parse_sway("<Sky></Sky>"), None);
    }

    #[test]
    fn square_cells() {
        // cases d'Indar (atlas 1:2) sur l'atlas carré d'Esamir : recalées
        assert_eq!(square_cell([0.5, 0.25, 0.5, 0.25], 1024, 1024), [0.5, 0.5, 0.5, 0.5]);
        assert_eq!(square_cell([0.5, 0.0, 0.5, 0.25], 1024, 1024), [0.5, 0.0, 0.5, 0.5]);
        // déjà carrées, ou fond d'étoiles répété : inchangées
        assert_eq!(square_cell([0.5, 0.25, 0.5, 0.25], 1024, 2048), [0.5, 0.25, 0.5, 0.25]);
        assert_eq!(square_cell([0.5, 0.5, 0.5, 0.5], 1024, 1024), [0.5, 0.5, 0.5, 0.5]);
        assert_eq!(square_cell([0.0, 0.0, 8.0, 8.0], 512, 512), [0.0, 0.0, 8.0, 8.0]);
    }

    #[test]
    fn sky_meshes() {
        let xml = r#"<Sky><Transition Time="0.14" />
	<Mesh File="Objects_Esamir_Sky_Aurora_LOD0.dme"/>
    <!-- <Mesh File="Objects_Esamir_Sky_Storm_LOD0.dme"/>	 --></Sky>"#;
        assert_eq!(mesh_files(xml), ["Objects_Esamir_Sky_Aurora_LOD0.dme"]);
        assert!(mesh_files("<Sky/>").is_empty());
    }

    /// Auréole : soleil bas seulement, la plus forte vers le soleil, étalée en azimut.
    #[test]
    fn aureole() {
        assert_eq!(lens_of(XML), Some(Lens { sun_str: 0.03 }));
        assert_eq!(lens_of(r#"<Lens Enabled="false"><Haze SunStr=".03"/></Lens>"#), None);
        assert_eq!(lens_of("<Sky><Post/></Sky>"), None);
        assert!(low_sun(0.0) == 1.0 && low_sun(30.0) < 0.03 && low_sun(-8.0) == 0.0);
        let dir = |az: f32, el: f32| {
            let (a, e) = (az.to_radians(), el.to_radians());
            [e.cos() * a.sin(), e.sin(), e.cos() * a.cos()]
        };
        let p = |az, el| aureole_profile(dir(az, el), dir(170.0, 5.0), GLARE[1], GLARE[2]);
        assert!((p(170.0, 5.0) - 1.0).abs() < 1e-4);
        assert!(p(-160.0, 5.0) > p(170.0, 35.0), "plus large en azimut qu'en hauteur");
    }

    #[test]
    fn attributes() {
        assert_eq!(attr(r#" Floor="50" R="7""#, "R"), Some("7"));
        assert_eq!(attr(r#" Floor="50""#, "R"), None);
        assert_eq!(tags("<ColorGrading><Color R=\"1\"/>", "Color").len(), 1);
    }
}
