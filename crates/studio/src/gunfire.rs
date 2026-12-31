//! Tirs des armes : flamme et fumée au canon, douilles, traçante ou roquette, impact, trou de balle
//! et recul, avec les effets du jeu.
//!
//! La timeline ne garde qu'une clé par rafale ([`Burst`] : quelle arme, à quelle image, combien de
//! coups, sur quel point). Tout le reste en est déduit à chaque image par [`fire`], sans rien
//! garder d'une image à l'autre : la vue, les photos et les vidéos montrent la même chose, on peut
//! se placer n'importe où dans le temps, et déplacer le tireur déplace son tir.
//!
//! Ce qui vient du jeu : les effets composites (`PFX_Mzl_…` au canon, `PFX_Projectile_…` en vol, et
//! la table des impacts par matière), la place du canon et de la fenêtre d'éjection
//! (`ActorSockets.xml`), les modèles des traçantes, la cadence des armes automatiques, et les
//! animations de tir. Le lien entre une arme et ses effets n'est dans aucune table lisible : il est
//! déduit du nom de l'arme ([`Weapon::of`]), comme son bruit ([`Weapon::sound`]). Les vitesses des projectiles et les dispersions sont
//! des valeurs de ce module, réglables tir par tir.
//!
//! Un lancer de grenade est un tir de la même liste ([`Burst::throw`]) : voir [`crate::grenade`].

use crate::clips::{BodyPart, DecodedClip};
use crate::dance::{Poser, Rig};
use crate::fx::defs::{FxDefs, LightDef, ParticleDef, Resolved};
use crate::fx::{self, Anchor, Effects};
use crate::grenade::{self, Blast, Gestures, Shape, Throw};
use crate::impacts::{Catalog, Impact};
use crate::render::{DecorLight, DrawItem, Renderer};
use crate::scene::Scene;
use crate::sound::{Clip, Clips, Ear, Events, Voice};
use forgelight::{dds, GameData, Model, Skeleton, Transform};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Coups au plus dans une rafale.
pub const MAX_SHOTS: u32 = 200;
/// Portée d'un tir qui ne touche rien (m).
pub const FAR: f32 = 300.0;
/// Durée (s) pendant laquelle émet un effet de tir qui n'a pas de fin à lui.
const SPAN: f32 = 0.1;
/// Une image montre le milieu de son temps de pose : une flamme ne vit que 0,03 s, et serait
/// sinon toujours vue à sa naissance. Borné pour qu'elle se voie aussi sous 30 images/s.
const MAX_HALF_FRAME: f32 = 0.015;
/// Hauteur (m) des effets d'impact au-dessus de la surface touchée.
const IMPACT_LIFT: f32 = 0.02;

/// Intensité au moins donnée à l'éclair du canon (échelle du jeu). Le jeu met 0,03 aux armes
/// d'infanterie, soit rien de visible ; 3,5 est celle de ses gros canons (`MZL_big_red`).
const FLASH_LIGHT: f32 = 3.5;

/// Un plomb sur trois laisse une traçante : tous ensemble, ils se confondraient en un seul éclat.
const PELLETS_PER_TRACER: usize = 3;

/// Écart (m) entre la main gauche et sa place dans l'animation de tir, au-delà duquel on considère
/// qu'elle ne tient pas l'arme.
const HAND_ON_GUN: f32 = 0.25;

/// Tables du jeu (build 2019) sans nom connu, lues par leur hash comme celle des décalcomanies :
/// objets (`MODEL_NAME`) et armes (`REFIRE_TIME_MS`), reliées par le numéro d'objet.
const ITEMS_HASH: u64 = 0xfcb3_c6b6_d791_dd6a;
const WEAPONS_HASH: u64 = 0xf2de_c8e7_9222_04f4;

/// Une rafale (ou un seul coup).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Burst {
    pub id: u64,
    /// arme qui tire (acteur de la scène) ; pour un lancer, le soldat lui-même
    pub weapon: u64,
    /// image du premier coup
    pub frame: i32,
    pub shots: u32,
    /// coups par minute
    pub rate: f32,
    /// point visé (repère du studio, m)
    pub target: [f32; 3],
    /// normale de la surface touchée (aucune : le tir se perd au loin)
    pub normal: Option<[f32; 3]>,
    /// matière touchée (noms du jeu, voir [`MATERIALS`])
    pub material: String,
    /// demi-angle du cône de dispersion (degrés) ; le premier coup part droit
    pub spread: f32,
    /// vitesse des projectiles (m/s)
    pub speed: f32,
    pub tracer: bool,
    /// force du recul (1 : celui de l'animation du jeu)
    pub recoil: f32,
    /// tirages au hasard (dispersion, particules)
    pub seed: u32,
    /// lancer d'une grenade au lieu d'un tir
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub throw: Option<Throw>,
}

impl Burst {
    /// Image où la grenade quitte la main : au milieu du geste, ou tout de suite sans lui.
    pub fn leaves(&self, fps: f32) -> f32 {
        self.frame as f32 + if self.recoil > 0.0 { grenade::RELEASE * fps } else { 0.0 }
    }

    /// Images entre deux coups.
    pub fn interval(&self, fps: f32) -> f32 {
        60.0 / self.rate.max(1.0) * fps.max(1.0)
    }

    /// Image (fractionnaire) du coup `k`.
    fn shot_frame(&self, k: u32, fps: f32) -> f32 {
        self.frame as f32 + k as f32 * self.interval(fps)
    }

    /// Image du dernier coup.
    pub fn last_frame(&self, fps: f32) -> f32 {
        self.shot_frame(self.shots.max(1) - 1, fps)
    }

    /// L'arme `was` laisse la place à `new` : les réglages restés aux siens prennent ceux de la
    /// nouvelle, ceux changés à la main restent.
    pub fn refit(&mut self, was: &Weapon, new: &Weapon) {
        if self.shots == was.shots {
            self.shots = new.shots;
        }
        for (value, was, new) in [(&mut self.rate, was.rate, new.rate), (&mut self.spread, was.spread, new.spread), (&mut self.speed, was.speed, new.speed)] {
            if *value == was {
                *value = new;
            }
        }
    }

    fn target(&self) -> Vec3 {
        Vec3::from(self.target)
    }
}

/// Matières que l'on peut choisir : nom du jeu et libellés.
pub const MATERIALS: [(&str, &str, &str); 19] = [
    ("METAL", "Métal", "Metal"),
    ("METAL_GRATE", "Grille métallique", "Metal grate"),
    ("DIRTLIGHTBROWN", "Terre claire", "Light dirt"),
    ("DIRTDARKBROWN", "Terre sombre", "Dark dirt"),
    ("GRASS", "Herbe", "Grass"),
    ("SANDBROWN", "Sable", "Sand"),
    ("SANDRED", "Sable rouge", "Red sand"),
    ("ROCKBROWN", "Roche brune", "Brown rock"),
    ("ROCKGREY", "Roche grise", "Grey rock"),
    ("SNOW", "Neige", "Snow"),
    ("ICE", "Glace", "Ice"),
    ("WOOD", "Bois", "Wood"),
    ("GLASS", "Verre", "Glass"),
    ("CACTUS", "Cactus", "Cactus"),
    ("BARNACLESBROWN", "Bernacles", "Barnacles"),
    ("WATER", "Eau", "Water"),
    ("WATERSHALLOW", "Eau peu profonde", "Shallow water"),
    ("FORCEFIELD", "Champ de force", "Force field"),
    ("FLESH", "Soldat", "Soldier"),
];

pub fn material_label(name: &str) -> &str {
    MATERIALS.iter().find(|m| m.0.eq_ignore_ascii_case(name)).map_or(name, |m| tr!(m.1, m.2))
}

/// Matière d'un objet dont le jeu ne précise rien. Sa table en fait deux choses : une balle y laisse
/// un trou de métal, un pas y sonne comme sur de la terre.
const DEFAULT_MATERIAL: &str = "DEFAULT";

/// Matière d'une surface du décor, au nom de la table du jeu ([`crate::fx::defs::FxDefs::impact`]).
/// Un sol sans matière connue (terrain lointain, ou que le jeu ne précise pas) prend celle de
/// [`ground_material`].
pub fn table_material(hit: &crate::relief::Hit, zone: &str) -> String {
    match hit.material.as_deref().filter(|m| !m.eq_ignore_ascii_case(DEFAULT_MATERIAL)) {
        Some(m) => m.to_ascii_uppercase(),
        None if hit.object.is_some() => DEFAULT_MATERIAL.into(),
        None => ground_material(zone).into(),
    }
}

/// La même pour un tir, au nom d'une des [`MATERIALS`] : un objet sans matière précise (beaucoup de
/// murs) vaut du métal, le jeu leur donne les mêmes impacts.
pub fn surface_material(hit: &crate::relief::Hit, zone: &str) -> String {
    let m = table_material(hit, zone);
    if m == DEFAULT_MATERIAL { MATERIALS[0].0.into() } else { m }
}

/// Matière habituelle du sol d'une carte, quand on ne sait pas mieux.
pub fn ground_material(zone: &str) -> &'static str {
    match zone.to_ascii_lowercase().as_str() {
        z if z.starts_with("amerish") => "GRASS",
        z if z.starts_with("hossin") => "DIRTDARKBROWN",
        z if z.starts_with("esamir") => "SNOW",
        _ => "DIRTLIGHTBROWN",
    }
}

/// Ce qu'on déduit du nom d'une arme (`Weapon_TR_AssaultRifle001.adr`).
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    /// effet composite au canon, du plus précis au plus général : le premier que le jeu connaît
    pub muzzle: Vec<String>,
    /// effet du projectile en vol
    pub flight: Vec<String>,
    /// modèle de la traçante
    pub tracer: Option<String>,
    /// effet d'impact (table des impacts par matière)
    pub impact: &'static str,
    pub rate: f32,
    /// tir automatique : la cadence du jeu compte
    pub auto: bool,
    /// coups proposés
    pub shots: u32,
    /// projectiles par coup (fusils à pompe)
    pub pellets: u32,
    pub spread: f32,
    pub speed: f32,
    /// animation de tir du soldat (réseau `ThirdPerson.mrn`)
    pub recoil: Option<&'static str>,
    /// événements sonores, du plus précis au plus général. Ceux des armes automatiques portent
    /// leur cadence (`WPN_Carbine_NC_Mid_100ms`) : `*` prend la plus proche, `=` la même
    pub sounds: Vec<String>,
}

// Tir debout de chaque famille d'armes. Les autres fusils (SMG, mitrailleuses, Lasher…) n'ont que
// des rechargements à eux : le jeu leur donne le tir du fusil.
const RIFLE: &str = "Male_Rifle_FireStartActive_PartialUpper";
const PISTOL: &str = "Male_Pistol_FireStartActive_PartialUpper";
const REVOLVER: &str = "Male_Revolver_FireStartActive_PartialUpper";
const SHOULDER: &str = "Male_Shoulder_FireStartActive_PartialUpper";
const CROSSBOW: &str = "Male_Crossbow_FireStartActive_PartialUpper";
const PUMP_TR: &str = "Male_ShotgunPump_TRFireStartActive_PartialUpper";
const PUMP_NC: &str = "Male_ShotgunPump_NCFireStartActive_PartialUpper";
const PUMP_VS: &str = "Male_ShotgunPump_VSFireStartActive_PartialUpper";
const PUMPS: [&str; 3] = [PUMP_TR, PUMP_NC, PUMP_VS];
// (pas de version TR ni commune des snipers à verrou)
const BOLT_NC: &str = "Male_Sniper_NCFireStartBoltActive_PartialUpper";
const BOLT_VS: &str = "Male_Sniper_VSFireStartBoltActive_PartialUpper";

/// Animations de tir à décoder.
pub fn recoil_clips() -> impl Iterator<Item = &'static str> {
    [RIFLE, PISTOL, REVOLVER, SHOULDER, CROSSBOW, BOLT_NC, BOLT_VS].into_iter().chain(PUMPS)
}

/// Habillages nommés d'après l'arme et non son genre : ce que contient le nom, et le genre.
const SKINS: [(&str, &str); 6] = [
    ("skins_ns11c", "carbine"),
    ("skins_ns11", "assaultrifle"),
    ("skins_ns15", "lmg"),
    ("skins_suppressor", "smg"),
    ("skins_decimator", "rocketlauncher"),
    ("skins_shamrock", "rocketlauncher"),
];

/// Nom du modèle d'une arme, en minuscules, avec son genre ; `None` si ce n'en est pas une.
fn weapon_name(asset: &str) -> Option<String> {
    let low = asset.to_ascii_lowercase();
    let name = low.strip_prefix("weapon_")?.trim_end_matches(".adr");
    let skin = SKINS.iter().find(|(s, _)| name.contains(s));
    Some(skin.map_or_else(|| name.to_string(), |(_, kind)| format!("{name}_{kind}")))
}

impl Weapon {
    /// Arme à feu d'après le nom du modèle ; `None` pour le reste (couteaux, mines, outils…).
    pub fn of(asset: &str) -> Option<Weapon> {
        let name = weapon_name(asset)?;
        let w = Weapon::looks(&name)?;
        Some(Weapon { sounds: sounds(&name), ..w })
    }

    /// Événement sonore du tir ; `ms` : temps entre deux coups de l'arme dans le jeu.
    pub fn sound(&self, events: &Events, ms: f32) -> Option<u32> {
        self.sounds.iter().find_map(|s| match s.split_once(['*', '=']) {
            None => events.find(s),
            Some((start, end)) => {
                let (start, end) = (start.to_ascii_lowercase(), end.to_ascii_lowercase());
                let exact = s.contains('=');
                let found = events.names().filter_map(|(n, id)| {
                    let kind = n.strip_prefix(&start)?.strip_suffix(&end)?;
                    let digits = kind.trim_start_matches(|c: char| !c.is_ascii_digit());
                    let off = (digits.parse::<f32>().ok()? - ms).abs();
                    // à cadence égale : la version moyenne, puis la légère, puis la lourde
                    let rank = ["mid_", "lt_", "hvy_"].iter().position(|k| kind.starts_with(k)).unwrap_or(3);
                    (!exact || off < 0.5).then_some((off, rank, n, id))
                });
                found.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(b.2))).map(|f| f.3)
            }
        })
    }

    fn looks(name: &str) -> Option<Weapon> {
        let has = |s: &str| name.contains(s);
        if ["attachment", "knife", "grenade_", "handgrenade", "mine", "charge", "detonator"].iter().any(|s| has(s)) {
            return None;
        }
        // empire : celui du nom, ailleurs aussi (`Common_Sniper02_TR_AE`) ; sinon arme commune
        let part = |f: &str| name.split('_').any(|p| p == f);
        let f = if part("tr") {
            "TR"
        } else if part("nc") {
            "NC"
        } else if part("vs") {
            "VS"
        } else {
            "NS"
        };
        let common = f == "NS";
        let vs = f == "VS";
        let light = if vs { "Bullet_Light_Vanu" } else { "Bullet_Light" };
        let heavy = if vs { "Bullet_Heavy_Vanu" } else { "Bullet_Heavy" };
        // effet de l'empire, ou celui des armes communes
        let mzl = |class: &str, suffix: &str, ns: &str| {
            if common {
                vec![format!("PFX_Mzl_{ns}")]
            } else {
                vec![format!("PFX_Mzl_{class}_{f}{suffix}"), format!("PFX_Mzl_{class}_{f}")]
            }
        };
        let bullet = |size: &str| vec![format!("PFX_Projectile_{f}_Tracer_Bullet{size}")];
        let tail = match f {
            "NC" => "",
            "NS" => "_NS",
            "TR" => "_TR",
            _ => "_VS",
        };
        let short = Some(format!("Bullet_Thin{tail}.adr"));
        let long = Some(format!("Bullet_Thin_Long{tail}.adr"));
        let pump = match f {
            "NC" => PUMP_NC,
            "VS" => PUMP_VS,
            _ => PUMP_TR,
        };
        let base = |muzzle: Vec<String>, rate: f32, speed: f32| Weapon {
            muzzle,
            flight: bullet("Small"),
            tracer: short.clone(),
            impact: light,
            rate,
            auto: true,
            shots: 5,
            pellets: 1,
            spread: 0.4,
            speed,
            recoil: Some(RIFLE),
            sounds: Vec::new(),
        };
        let single = |w: Weapon| Weapon { auto: false, shots: 1, spread: 0.0, ..w };
        let rocket = |muzzle: Vec<String>, flight: Vec<String>, impact: &'static str, speed: f32| Weapon {
            flight,
            tracer: None,
            impact,
            recoil: Some(SHOULDER),
            ..single(base(muzzle, 20.0, speed))
        };
        // armes d'exosquelette : d'abord, leurs noms contiennent ceux d'autres classes
        let max = has("max") || ["hacksaw", "mutilator", "onslaught", "mercy", "blueshift"].iter().any(|s| has(s));
        if max {
            let w = if has("flamethrower") {
                return None;
            } else if has("rocketlauncher") || has("antivehicle") {
                let class = if has("rocketlauncher") { "MAX_RocketLauncher" } else { "MAX_AntiVehicle" };
                let mut m = mzl(class, "_Slow", "RocketLauncher_NS_Decimator");
                m.push(format!("PFX_Mzl_RocketLauncher_{f}"));
                rocket(m, vec![format!("PFX_Projectile_{f}_Trail_Rocket_MAX"), format!("PFX_Projectile_{f}_Trail_Rocket_Infantry")], "Explosion_2m", 120.0)
            } else if has("grenadelauncher") {
                rocket(vec!["PFX_Mzl_MaxGrenadeLauncher_NS".into()], vec!["PFX_Projectile_TR_Trail_Grenade_Sm".into()], "Explosion_3m", 50.0)
            } else if has("flakcannon") {
                let m = mzl("MAX_FlakCannon", "", "MAX_FlakCannon_NC");
                Weapon { flight: bullet("Large"), impact: heavy, ..base(m, 300.0, 400.0) }
            } else {
                let w = base(mzl("MAX_AntiInfantry", "_Slow", "MAX_AntiInfantry_TR_Slow"), 400.0, 450.0);
                // les canons NC sont des fusils à pompe
                if f == "NC" { Weapon { pellets: 6, spread: 2.5, rate: 240.0, ..w } } else { w }
            };
            return Some(Weapon { recoil: None, ..w });
        }
        Some(if has("jackhammer") {
            Weapon { pellets: 6, spread: 2.5, shots: 3, ..base(vec!["PFX_Mzl_Shotgun_JackHammer_NC".into()], 260.0, 300.0) }
        } else if has("shotgunpump") {
            Weapon { pellets: 8, spread: 2.0, recoil: Some(pump), ..single(base(mzl("Shotgun", "_PumpAction", "Shotgun_NS_3rd"), 75.0, 300.0)) }
        } else if has("shotgun") {
            Weapon { pellets: 6, spread: 2.5, ..single(base(mzl("Shotgun", "_SemiAuto", "Shotgun_NS_3rd"), 240.0, 300.0)) }
        } else if has("lasher") {
            Weapon {
                flight: vec!["PFX_Projectile_VS_Trail_Lasher".into()],
                tracer: None,
                impact: "Bullet_Lasher",
                ..base(vec!["PFX_Mzl_Lasher_VS".into()], 300.0, 110.0)
            }
        } else if has("chaingun") {
            Weapon { shots: 15, spread: 1.0, ..base(mzl("ChainGun", "", "ChainGun_TR"), 900.0, 450.0) }
        } else if has("assaultrifle") || has("hybridrifle") || has("snowball") {
            base(mzl("AssaultRifle", "_Mid", "AssaultRifle_NS"), 700.0, 600.0)
        } else if has("carbine") {
            base(mzl("CarbineRifle", "_Mid", "AssaultRifle_NS_02"), 750.0, 500.0)
        } else if has("lmg") {
            Weapon { shots: 8, flight: bullet("Medium"), ..base(mzl("LMG", "_Mid", "AssaultRifle_NS"), 650.0, 570.0) }
        } else if has("smg") {
            base(mzl("SMG", "_LowDmg", "SMG_NS"), 850.0, 400.0)
        } else if has("scoutrifle") || has("battlerifle") {
            single(base(mzl("ScoutRifle", "", "SniperRifle_NS_SemiAuto_001"), 300.0, 600.0))
        } else if has("sniper") || has("railgun") {
            let bolt = has("boltaction") || !has("semiauto");
            let kind = if bolt { "_BoltAction" } else { "_SemiAuto" };
            let recoil = match (bolt, vs) {
                (false, _) => RIFLE,
                (true, true) => BOLT_VS,
                (true, false) => BOLT_NC,
            };
            let w = single(base(mzl("SniperRifle", kind, "SniperRifle_NS_SemiAuto_001"), 45.0, 700.0));
            Weapon { flight: bullet("Sniper"), tracer: long, impact: heavy, recoil: Some(recoil), ..w }
        } else if has("rocketrifle") {
            let flight = vec![format!("PFX_Projectile_NS_Trail_RocketRifle_{f}"), "PFX_Projectile_NS_Trail_RocketRifle".into()];
            rocket(vec!["PFX_Mzl_RocketLauncher_NS_Decimator".into()], flight, "Explosion_1m", 150.0)
        } else if has("rocketlauncher") || has("rpg") {
            let flight = if common { "PFX_Projectile_NS_Trail_Rocket_Decimator".into() } else { format!("PFX_Projectile_{f}_Trail_Rocket_Infantry") };
            rocket(mzl("RocketLauncher", "", "RocketLauncher_NS_Decimator"), vec![flight], "Explosion_4m", 115.0)
        } else if has("crossbow") {
            Weapon { flight: vec!["PFX_Projectile_NS_Tracer_Dart".into()], tracer: None, impact: "CrossBow", recoil: Some(CROSSBOW), ..single(base(vec!["PFX_Mzl_Crossbow_NS".into()], 60.0, 150.0)) }
        } else if has("revolver") {
            let w = single(base(vec!["PFX_Mzl_PistolRevolver_NS_44Mag_1st".into()], 170.0, 400.0));
            Weapon { impact: heavy, recoil: Some(REVOLVER), ..w }
        } else if has("pistolauto") || has("autopistol") {
            Weapon { recoil: Some(PISTOL), ..base(mzl("PistolAuto", "", "Pistol_NS"), 800.0, 375.0) }
        } else if has("pistol") {
            Weapon { recoil: Some(PISTOL), ..single(base(mzl("PistolBase", "_LowDmg", "Pistol_NS"), 300.0, 375.0)) }
        } else {
            return None;
        })
    }
}

/// Événements sonores du tir d'une arme (voir [`Weapon::sounds`] et [`weapon_name`]).
fn sounds(name: &str) -> Vec<String> {
    let has = |s: &str| name.contains(s);
    let part = |f: &str| name.split('_').any(|p| p == f);
    // les robots NSO ont leurs armes (« NSX » dans les sons)
    let nso = part("nso") || part("nsx");
    let f = ["TR", "NC", "VS"].into_iter().find(|f| part(&f.to_ascii_lowercase())).unwrap_or("NS");
    let common = f == "NS";
    let v = |names: &[&str]| names.iter().map(|n| n.replace("{f}", f)).collect::<Vec<_>>();
    let max = has("max") || ["hacksaw", "mutilator", "onslaught", "mercy", "blueshift"].iter().any(|s| has(s));
    if max {
        return if has("rocketlauncher") || has("antivehicle") {
            v(&["WPN_RocketLauncher_{f}_Shoot", "WPN_RocketLauncher_TR_Shoot"])
        } else if has("grenadelauncher") {
            v(&["WPN_Grenade_Launcher_Max"])
        } else if has("flakcannon") {
            v(&["WPN_MAX_AA_Burster_Shoot"])
        } else if f == "VS" {
            v(&["WPN_MAX_VS_AI_Shoot"])
        } else {
            v(&["WPN_MAX_50Cal_{f}_Shoot", "WPN_MAX_50Cal_TR_Shoot"])
        };
    }
    if has("pistolshotgun") {
        v(&["WPN_Pistol_Shotgun_{f}_Shoot"])
    } else if has("pistolbeamerheavy") {
        v(&["WPN_Pistol_VS_Hvy_Shoot"])
    } else if has("jackhammer") {
        v(&["WPN_Shotgun_NC_Jackhammer_Shoot"])
    } else if has("shotgunpump") {
        v(&["WPN_Pump_Shot_{f}_Shoot", "WPN_Shotgun_{f}_Shoot"])
    } else if has("shotgun") {
        v(&["WPN_Shotgun_{f}_Shoot"])
    } else if has("lasher") {
        v(&["WPN_Lasher_VS_Shoot"])
    } else if has("chaingun") {
        v(&["WPN_Chaingun_TR_Shoot_OS"])
    } else if has("assaultrifle") || has("hybridrifle") || has("snowball") {
        match (nso, common) {
            (true, _) => v(&["WPN_AssaultRifle_NSX_Yumi_Shoot"]),
            (_, true) => v(&["WPN_AssaultRifle_NS_Shoot"]),
            _ => v(&["WPN_AR_02_{f}_=ms", "WPN_AssaultRifle_{f}_*ms"]),
        }
    } else if has("carbine") {
        if nso { v(&["WPN_Carbine_NSX_*ms"]) } else { v(&["WPN_Carbine_{f}_*ms"]) }
    } else if has("lmg") {
        if nso { v(&["WPN_LMG_NSX_*ms"]) } else { v(&["WPN_LMG_{f}_*ms"]) }
    } else if has("smg") {
        if nso { v(&["WPN_SMG_NSX_*ms"]) } else { v(&["WPN_SMG_{f}_*ms"]) }
    } else if has("battlerifle") && (nso || common) {
        v(&["WPN_Battle_Rifle_NSO1_160ms"])
    } else if has("scoutrifle") || has("battlerifle") {
        v(&["WPN_ScoutRifle_{f}_Shoot", "WPN_Scout_Rifle_NSX_Tomoe_80ms"])
    } else if has("sniper") || has("railgun") {
        if nso { v(&["WPN_SniperRifle_NSO_Shoot"]) } else { v(&["WPN_SniperRifle_{f}_Shoot"]) }
    } else if has("rocketrifle") {
        v(&["WPN_Rocklet_Rifle_Shoot"])
    } else if has("rocketlauncher") || has("rpg") {
        v(&["WPN_RocketLauncher_{f}_Shoot", "WPN_RocketLauncher_NS_Swarm_Shoot"])
    } else if has("crossbow") {
        v(&["WPN_Crossbow_NS"])
    } else if has("revolver") {
        v(&["WPN_Revolver_1_NS_Shoot"])
    } else if has("pistolauto") || has("autopistol") {
        v(&["WPN_Pistol_Auto_{f}_*ms", "WPN_Pistol_Auto_NS_*ms"])
    } else {
        v(&["WPN_Pistol_{f}_Shoot", "WPN_Pistol_TR_Shoot"])
    }
}

/// Décor où tombent les balles et les grenades.
#[derive(Clone)]
pub struct Place {
    pub zone: String,
    /// origine du studio dans le repère de la carte
    pub origin: Vec3,
    pub relief: Option<Arc<crate::relief::Relief>>,
}

impl Place {
    /// Ses surfaces, toutes pentes comprises.
    pub fn floor(&self) -> Option<crate::relief::Footing> {
        Some(crate::relief::Footing { relief: self.relief.clone()?, ground: self.origin.y, max_slope: 90.0 })
    }
}

/// Ce que demande une scène : ses armes qui tirent et les matières touchées ; pour une grenade, dont
/// la chute ne se sait pas d'avance, toutes les matières (nom vide).
pub type Needs = BTreeSet<(String, String)>;

pub fn needs(scene: &Scene) -> Needs {
    scene
        .gunfire
        .iter()
        .filter_map(|b| {
            let a = scene.actor(b.weapon)?;
            if b.throw.is_some() {
                return Some((scene.grenade_thrown(b)?.to_ascii_lowercase(), String::new()));
            }
            Weapon::of(&a.asset)?;
            Some((a.asset.to_ascii_lowercase(), b.material.to_ascii_uppercase()))
        })
        .collect()
}

/// Effets d'une arme, prêts à jouer.
pub struct Kit {
    /// noms de l'arme dans `ActorSockets.xml`
    models: Vec<String>,
    /// bout du canon, dans le repère de l'arme
    pub muzzle: Mat4,
    flash: Resolved,
    flight: Resolved,
    /// modèle de la traçante et longueur (m) de sa traînée, derrière la balle
    tracer: Option<(String, f32)>,
    impacts: HashMap<String, Resolved>,
    /// bruit d'un coup, et de la fin d'une rafale
    sound: Option<(u32, Option<u32>)>,
    pellets: u32,
    /// durées (s) : au canon, en vol, à l'impact (au-delà il n'en reste rien, sinon le trou)
    flash_life: f32,
    flight_life: f32,
    impact_life: f32,
}

/// Une grenade, prête à voler et à exploser.
pub struct Bomb {
    pub model: Arc<Model>,
    /// à envoyer au rendu avec le modèle
    pub textures: Vec<(String, dds::Image)>,
    shape: Shape,
    kind: grenade::Kind,
    /// effet composite → ce qu'il joue
    blasts: HashMap<&'static str, Resolved>,
    /// vie (s) de la dernière particule, l'émission en moins
    life: f32,
    /// bruits à la place de ceux de l'effet
    sounds: Vec<u32>,
}

impl Bomb {
    fn load(game: &GameData, d: &FxDefs, asset: &str) -> anyhow::Result<Bomb> {
        let model = game.load_model(asset)?;
        let mut textures: Vec<(String, dds::Image)> = Vec::new();
        for t in model.meshes.iter().flat_map(|m| m.render_textures()) {
            if textures.iter().any(|(n, _)| n.eq_ignore_ascii_case(t)) {
                continue;
            }
            match game.load_texture_gpu(t) {
                Ok(img) => textures.push((t.clone(), img)),
                Err(e) => eprintln!("texture {t} : {e:#}"),
            }
        }
        let kind = grenade::Kind::of(asset);
        let names = MATERIALS.iter().filter_map(|m| kind.composite(m.0));
        let mut blasts: HashMap<&'static str, Resolved> = names.map(|n| (n, d.composite(None, n))).collect();
        if let Blast::Table(shot, material) = kind.blast {
            blasts.insert(shot, d.impact(shot, material));
        }
        for r in blasts.values_mut() {
            r.particles.retain(|p| !p.first_person);
        }
        let sounds = kind.sounds.iter().filter_map(|s| d.sounds.find(s)).collect();
        Ok(Bomb { shape: Shape::of(model.bounds_min, model.bounds_max), model: Arc::new(model), textures, kind, blasts, life: 0.0, sounds })
    }

    /// Effet de l'explosion sur une matière.
    fn blast(&self, material: &str) -> Option<&Resolved> {
        match self.kind.blast {
            Blast::Table(shot, _) => self.blasts.get(shot),
            _ => self.blasts.get(self.kind.composite(material)?),
        }
    }

    fn heard<'a>(&'a self, blast: Option<&'a Resolved>) -> &'a [u32] {
        if self.sounds.is_empty() { blast.map_or(&[], |b| &b.sounds) } else { &self.sounds }
    }

    /// Squelette au repos du modèle posé en `root`.
    fn skin(&self, root: Mat4) -> Vec<Mat4> {
        let sk = &self.model.skeleton;
        if sk.bones.is_empty() { vec![root] } else { sk.skin_matrices(&sk.world_matrices(&sk.rest_pose(), root)) }
    }
}

/// Matière où explose une grenade en l'air.
const AIR: &str = "METAL";

/// Bruits d'un lancer : le geste, le lâcher, les chocs forts et les petits.
const GESTURE: &str = "Foly_Grenade_Throw_Start";
const TOSS: &str = "WPN_Grenade_Toss";
const KNOCK: &str = "WPN_Grenade_Impact_Heavy";
const LANDING: &str = "WPN_Grenade_Impact_Landing";
/// Vitesse (m/s) d'un choc à plein volume, et celle qui sépare les forts des petits.
const LOUD: f32 = 8.0;
const HARD: f32 = 3.0;

/// Effets des armes de la scène.
#[derive(Default)]
pub struct Arsenal {
    pub needs: Needs,
    pub kits: HashMap<String, Kit>,
    /// grenades lancées, par modèle (minuscules)
    pub bombs: HashMap<String, Bomb>,
    /// cadence (coups/min) des armes automatiques, par modèle (minuscules)
    pub rates: HashMap<String, f32>,
    /// à envoyer au rendu ([`crate::render::Renderer::set_shot_effects`])
    pub effects: Effects,
    clips: Clips,
    defs: Option<Arc<FxDefs>>,
}

/// Cadence des armes du jeu : l'objet donne le modèle, l'arme l'intervalle entre deux coups. Le plus
/// court s'il y en a plusieurs (la même arme en a une par mode de tir).
fn refire(items: &str, weapons: &str) -> HashMap<String, f32> {
    fn table(t: &str) -> (Vec<&str>, impl Iterator<Item = Vec<&str>>) {
        let mut l = t.lines();
        let head = l.next().unwrap_or_default().trim_start_matches("#*").split('^').collect();
        (head, l.map(|r| r.split('^').collect()))
    }
    let (h, rows) = table(weapons);
    let Some(ms) = h.iter().position(|c| *c == "REFIRE_TIME_MS") else { return HashMap::new() };
    let by_item: HashMap<&str, f32> = rows.filter_map(|r| Some((*r.first()?, r.get(ms)?.parse().ok()?))).collect();
    let (h, rows) = table(items);
    let Some(model) = h.iter().position(|c| *c == "MODEL_NAME") else { return HashMap::new() };
    let mut out: HashMap<String, f32> = HashMap::new();
    for r in rows {
        let (Some(id), Some(m)) = (r.first(), r.get(model)) else { continue };
        let Some(ms) = by_item.get(id).copied().filter(|ms| *ms >= 30.0) else { continue };
        let rate = 60_000.0 / ms;
        out.entry(m.to_ascii_lowercase()).and_modify(|v| *v = v.max(rate)).or_insert(rate);
    }
    out
}

/// Durée totale d'un effet joué `span` secondes : la dernière particule née, puis sa vie.
fn lasts(fx: &Resolved, span: f32, lives: &HashMap<&str, f32>) -> f32 {
    let p = fx.particles.iter().chain(&fx.fxd).filter_map(|p| lives.get(p.file.to_ascii_lowercase().as_str())).fold(0.0f32, |a, b| a.max(*b));
    let l = fx.lights.iter().map(|l| l.duration).fold(0.0f32, f32::max);
    span + p.max(l)
}

impl Arsenal {
    /// Envoie au rendu les effets et les grenades.
    pub fn upload(&mut self, renderer: &mut Renderer) {
        renderer.set_shot_effects(&std::mem::take(&mut self.effects));
        for (asset, b) in &mut self.bombs {
            for (name, img) in std::mem::take(&mut b.textures) {
                if !renderer.has_texture(&name) {
                    renderer.upload_texture(&name, &img);
                }
            }
            if !renderer.has_model(&flying_name(asset)) {
                renderer.upload_model(&flying_name(asset), &b.model);
            }
        }
    }

    /// Lit les effets des armes demandées (à faire hors du fil de l'interface : la première lecture
    /// des définitions du jeu prend une à deux secondes).
    pub fn load(game: &GameData, needs: Needs) -> Arsenal {
        let defs = fx::definitions(game);
        let text = |h: u64| game.index.read_hash(h).map(|d| String::from_utf8_lossy(&d).into_owned()).unwrap_or_default();
        let rates = refire(&text(ITEMS_HASH), &text(WEAPONS_HASH));
        let mut kits: HashMap<String, Kit> = HashMap::new();
        let mut bombs: HashMap<String, Bomb> = HashMap::new();
        for (asset, material) in &needs {
            if material.is_empty() {
                match Bomb::load(game, &defs, asset) {
                    Ok(b) => drop(bombs.insert(asset.clone(), b)),
                    Err(e) => eprintln!("grenade {asset} : {e:#}"),
                }
                continue;
            }
            let Some(w) = Weapon::of(asset) else { continue };
            let kit = kits.entry(asset.clone()).or_insert_with(|| {
                let ms = 60_000.0 / rates.get(asset).copied().unwrap_or(w.rate).max(1.0);
                Kit::new(game, &defs, asset, &w, ms)
            });
            kit.impacts.entry(material.clone()).or_insert_with(|| defs.impact(w.impact, material));
        }
        let mut files = BTreeSet::new();
        let mut tracers = BTreeSet::new();
        for k in kits.values() {
            for r in [&k.flash, &k.flight].into_iter().chain(k.impacts.values()) {
                files.extend(r.particles.iter().chain(&r.fxd).map(|p| p.file.to_ascii_lowercase()));
            }
            tracers.extend(k.tracer.iter().map(|t| t.0.clone()));
        }
        for r in bombs.values().flat_map(|b| b.blasts.values()) {
            files.extend(r.particles.iter().chain(&r.fxd).map(|p| p.file.to_ascii_lowercase()));
        }
        let effects = fx::load_files(game, files.iter().map(String::as_str), tracers.iter().map(String::as_str));
        let lives: HashMap<&str, f32> = effects
            .files
            .iter()
            .filter(|f| !tracers.contains(&f.file))
            .map(|f| (f.file.as_str(), f.emitters.iter().map(|e| e.u.life[1] * (1.0 + e.u.once[0])).fold(0.0, f32::max)))
            .collect();
        for k in kits.values_mut() {
            if let Some((file, tail)) = &mut k.tracer {
                let verts = effects.files.iter().filter(|f| f.file == *file).flat_map(|f| &f.emitters).flat_map(|e| &e.mesh_verts);
                *tail = verts.map(|v| -v[2]).fold(0.0, f32::max);
            }
            k.flash_life = lasts(&k.flash, SPAN, &lives);
            k.flight_life = lasts(&k.flight, 0.0, &lives);
            k.impact_life = k.impacts.values().map(|r| lasts(r, SPAN, &lives)).fold(0.0, f32::max);
        }
        for b in bombs.values_mut() {
            b.life = b.blasts.values().map(|r| lasts(r, 0.0, &lives)).fold(0.0, f32::max);
        }
        let shots = kits.values().filter_map(|k| k.sound).flat_map(|(shot, tail)| [Some(shot), tail]).flatten();
        let hits = kits.values().flat_map(|k| k.impacts.values()).flat_map(|r| r.sounds.iter().copied());
        let thrown = [GESTURE, TOSS, KNOCK, LANDING].iter().filter(|_| !bombs.is_empty()).filter_map(|n| defs.sounds.find(n));
        let blasts = bombs.values().flat_map(|b| b.sounds.iter().chain(b.blasts.values().flat_map(|r| &r.sounds)).copied());
        let heard = shots.chain(hits).chain(thrown).chain(blasts).collect::<BTreeSet<_>>().into_iter();
        let clips = heard
            .flat_map(|id| defs.sounds.files(id))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|f| match game.read(f).and_then(|d| forgelight::fsb::decode(&d)) {
                Ok(s) => Some((f.to_string(), Arc::new(Clip::from(s)))),
                Err(e) => {
                    eprintln!("tirs : son {f} : {e:#}");
                    None
                }
            })
            .collect();
        Arsenal { needs, kits, bombs, rates, effects, clips, defs: Some(defs) }
    }

    /// Les définitions du jeu sont-elles lues ?
    pub fn ready(&self) -> bool {
        self.defs.is_some()
    }

    /// Cadence d'une arme : celle du jeu si elle est automatique.
    pub fn rate(&self, asset: &str, w: &Weapon) -> f32 {
        let known = self.rates.get(&asset.to_ascii_lowercase()).copied().filter(|_| w.auto);
        known.unwrap_or(w.rate).round()
    }

    /// Bout du canon d'une arme, dans son repère (`None` : définitions pas encore lues).
    pub fn muzzle(&self, asset: &str) -> Option<Mat4> {
        let models = socket_names(asset);
        let names: Vec<&str> = models.iter().map(String::as_str).collect();
        self.defs.as_ref()?.find_socket(&names, "muzzle1")
    }
}

fn socket_names(asset: &str) -> Vec<String> {
    let base = asset.to_ascii_lowercase().trim_end_matches(".adr").to_string();
    // finitions (`…001_Auraxium`) : les repères de l'arme d'origine, faute des leurs
    let plain = base.splitn(4, '_').take(3).collect::<Vec<_>>().join("_");
    if plain == base { vec![base] } else { vec![base, plain] }
}

impl Kit {
    fn new(game: &GameData, d: &FxDefs, asset: &str, w: &Weapon, ms: f32) -> Kit {
        let first = |names: &[String]| names.iter().find(|n| d.has_composite(n)).map(|n| d.composite(None, n)).unwrap_or_default();
        let mut models = socket_names(asset);
        if let Ok(adr) = game.read(asset) {
            models.extend(fx::defs::socket_models(asset, &adr));
        }
        let names: Vec<&str> = models.iter().map(String::as_str).collect();
        let muzzle = d.find_socket(&names, "muzzle1").or_else(|| {
            // arme sans repère de canon : le bout de son modèle
            let m = game.load_model(asset).ok()?;
            Some(Mat4::from_translation(Vec3::new(0.0, m.bounds_min.y * 0.25 + m.bounds_max.y * 0.75, m.bounds_max.z)))
        });
        let mut flash = first(&w.muzzle);
        if flash.particles.is_empty() && flash.fxd.is_empty() {
            eprintln!("tirs : pas d'effet de canon pour {asset} ({:?})", w.muzzle);
        }
        // la flamme vue de l'extérieur ; celle de la première personne seulement s'il n'y en a pas
        let at_muzzle = |p: &ParticleDef| p.bone.as_deref().is_none_or(|b| b.starts_with("muzzle"));
        if flash.particles.iter().any(|p| !p.first_person && at_muzzle(p)) {
            flash.particles.retain(|p| !p.first_person);
        }
        Kit {
            muzzle: muzzle.unwrap_or(Mat4::IDENTITY),
            flash,
            flight: first(&w.flight),
            tracer: w.tracer.as_ref().map(|t| (t.to_ascii_lowercase(), 0.0)),
            impacts: HashMap::new(),
            sound: w.sound(&d.sounds, ms).map(|id| d.sounds.shot_and_tail(id)),
            pellets: w.pellets.max(1),
            models,
            flash_life: 0.0,
            flight_life: 0.0,
            impact_life: 0.0,
        }
    }

    /// Repère d'un os d'effet dans l'arme ; `None` s'il ne s'y trouve pas (pas de fenêtre
    /// d'éjection : pas de douille).
    fn bone(&self, d: &FxDefs, bone: Option<&str>) -> Option<Mat4> {
        match bone {
            None => Some(self.muzzle),
            Some(b) => {
                let names: Vec<&str> = self.models.iter().map(String::as_str).collect();
                d.find_socket(&names, b).or_else(|| b.starts_with("muzzle").then_some(self.muzzle))
            }
        }
    }
}

/// Ce que les tirs ajoutent à une image.
#[derive(Default)]
pub struct Fired {
    /// fichier d'effet → repères (voir [`fx::once`])
    pub effects: HashMap<String, Vec<Anchor>>,
    pub lights: Vec<DecorLight>,
    /// trous de balles et brûlures, repère du jeu
    pub marks: Vec<Impact>,
}

/// La trajectoire d'un lancer ; `None` tant que sa grenade n'est pas lue.
fn trajectory(scene: &mut Scene, arsenal: &Arsenal, b: &Burst, fps: f32, place: Option<&Place>) -> Option<(String, Arc<grenade::Thrown>)> {
    let asset = scene.grenade_thrown(b)?;
    let shape = arsenal.bombs.get(&asset.to_ascii_lowercase())?.shape;
    let t = grenade::thrown(scene, b, &asset, shape, fps, place)?;
    Some((asset, t))
}

/// Numéros des grenades en vol au rendu, à part de ceux des acteurs.
pub const FLYING: u64 = 1 << 62;

/// Nom d'un modèle de grenade au rendu, à part de celui d'un acteur : le rendu oublie les modèles
/// d'après leur nom.
fn flying_name(asset: &str) -> String {
    format!("grenade/{}", asset.to_ascii_lowercase())
}

/// Les grenades à dessiner à l'image `frame`, en plus de celles que les soldats ont en main : prises
/// à la ceinture, en vol, ou au sol.
pub fn flying(scene: &mut Scene, arsenal: &Arsenal, frame: f32, fps: f32, place: Option<&Place>) -> Vec<DrawItem> {
    let fps = fps.max(1.0);
    let throws: Vec<Burst> = scene.gunfire.iter().filter(|b| b.throw.is_some() && b.frame as f32 <= frame).cloned().collect();
    let mut out = Vec::new();
    for b in &throws {
        let (root, asset) = if frame < b.leaves(fps) {
            // prise à la ceinture, si elle n'était pas déjà dans la main
            let taken = (frame - b.frame as f32) / fps >= grenade::GRAB;
            if !taken || scene.held_grenade(b.weapon).is_some() || !scene.actor(b.weapon).is_some_and(|a| a.visible) {
                continue;
            }
            let Some(m) = grenade::in_hand(scene, b.weapon, frame) else { continue };
            (m, scene.grenade_thrown(b).unwrap_or_default())
        } else {
            let Some((asset, t)) = trajectory(scene, arsenal, b, fps, place) else { continue };
            // une arme de jet reste plantée
            if frame >= t.last_frame(fps) && t.kind.blast != Blast::Nothing {
                continue;
            }
            (t.matrix(scene, frame, fps), asset)
        };
        let Some(bomb) = arsenal.bombs.get(&asset.to_ascii_lowercase()) else { continue };
        out.push(DrawItem {
            id: FLYING | b.id,
            asset: flying_name(&asset),
            skin: bomb.skin(root),
            root,
            highlight: false,
            camo: Default::default(),
            decal: Default::default(),
            tread: 0.0,
            prev_skin: Vec::new(),
        });
    }
    out
}

/// Explosion d'une grenade à l'image `frame`. (La trajectoire est calculée même avant le lancer :
/// la timeline en montre la fin.)
#[allow(clippy::too_many_arguments)]
fn explode(scene: &mut Scene, arsenal: &Arsenal, b: &Burst, frame: f32, fps: f32, place: Option<&Place>, catalog: &Catalog, out: &mut Fired) {
    let Some((asset, t)) = trajectory(scene, arsenal, b, fps, place) else { return };
    let end = t.end_frame(fps);
    let Some(bomb) = arsenal.bombs.get(&asset.to_ascii_lowercase()).filter(|_| end <= frame) else { return };
    let since = (frame - end) / fps + (0.5 / fps).min(MAX_HALF_FRAME);
    let (at, n, under) = t.blast(scene, frame, fps);
    let material = under.as_ref().map_or(AIR, |u| &u.material);
    let seed = |i: u32| (hash([b.seed, 0, 0, 16 + i]) * 8_388_607.0).floor();
    let span = t.stays.max(SPAN);
    if let Some(blast) = bomb.blast(material).filter(|_| since < span + bomb.life) {
        let m = facing(at + n * IMPACT_LIFT, Vec3::Y, n);
        for (i, x) in blast.particles.iter().chain(&blast.fxd).enumerate() {
            let a = fx::once(m * x.local, seed(i as u32), since, span, 0.0);
            out.effects.entry(x.file.to_ascii_lowercase()).or_default().push(a);
        }
        // (une lumière sans durée brille tant que l'effet joue)
        let lit = blast.lights.iter().filter(|l| l.duration > 0.0 || since < span);
        out.lights.extend(lit.filter_map(|l| fx::once_light(l, m * l.local, since)));
    }
    // la brûlure reste sur le décor, pas sur un véhicule ou un soldat
    let Some((place, under)) = place.zip(under.filter(|u| u.body.is_none())) else { return };
    let there = t.leave + t.flight.steps.last().map_or(0.0, |s| s.t) * fps;
    let burn = grenade::scorch_on(&under.material).filter(|_| t.kind.scorch && frame + 1e-3 >= there.max(end));
    if let Some(def) = burn.and_then(|d| catalog.get(d)) {
        let came = under.point - t.flight.steps[0].p;
        out.marks.push(Impact::new(def, &place.zone, under.point + place.origin, under.normal, came, (b.seed as u64) << 32));
    }
}

/// Tirage (0 à 1) propre à une rafale, un coup, un projectile et un rang.
pub fn hash(parts: [u32; 4]) -> f32 {
    let mut h = 0x811c_9dc5u32;
    for p in parts {
        h = (h ^ p).wrapping_mul(0x0100_0193);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
    }
    (h >> 9) as f32 / 8_388_608.0
}

/// Point touché par le projectile `pellet` du coup `shot`, tiré depuis `from` : le point visé, ou
/// à côté dans le cône de dispersion, sur le plan de la surface touchée.
fn landing(b: &Burst, from: Vec3, shot: u32, pellet: u32) -> Vec3 {
    let to = b.target();
    if (shot == 0 && pellet == 0) || b.spread <= 0.0 {
        return to;
    }
    let dist = from.distance(to);
    let dir = (to - from).normalize_or(Vec3::Z);
    let (u, v) = dir.any_orthonormal_pair();
    let r = hash([b.seed, shot, pellet, 0]).sqrt() * b.spread.min(45.0).to_radians().tan();
    let a = hash([b.seed, shot, pellet, 1]) * std::f32::consts::TAU;
    let d = (dir + (u * a.cos() + v * a.sin()) * r).normalize();
    if let Some(n) = b.normal.map(Vec3::from) {
        let t = (to - from).dot(n) / d.dot(n);
        // surface rasante : au-delà, le plan ne dit plus rien de ce qui est touché
        if t.is_finite() && t > 0.3 * dist && t < 1.5 * dist {
            return from + d * t;
        }
        let off = (d - dir) * dist;
        return to + off - n * off.dot(n);
    }
    from + d * dist
}

/// Où finit chaque projectile du coup `shot` tiré depuis `from`, et après combien de secondes.
fn flights(b: &Burst, from: Vec3, shot: u32, pellets: u32) -> impl Iterator<Item = (Vec3, f32)> + '_ {
    (0..pellets).map(move |p| {
        let end = landing(b, from, shot, p);
        (end, (from.distance(end) / b.speed.max(1.0)).max(1e-3))
    })
}

/// Repère sans échelle posé en `p`, son axe `from` tourné vers `dir`.
fn facing(p: Vec3, axis: Vec3, dir: Vec3) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_arc(axis, dir.normalize_or(axis)), p)
}

/// Les tirs de la scène à l'image `frame`. `place` : carte affichée, pour les trous de balles et les
/// rebonds des grenades. La pose courante des acteurs n'est pas touchée.
pub fn fire(scene: &mut Scene, arsenal: &Arsenal, frame: f32, fps: f32, place: Option<&Place>, catalog: &Catalog) -> Fired {
    let mut out = Fired::default();
    if scene.gunfire.is_empty() {
        return out;
    }
    let Some(defs) = &arsenal.defs else { return out };
    let fps = fps.max(1.0);
    scene.flights.recheck();
    let half = (0.5 / fps).min(MAX_HALF_FRAME);
    let bursts = scene.gunfire.clone();
    for b in &bursts {
        if b.throw.is_some() {
            explode(scene, arsenal, b, frame, fps, place, catalog, &mut out);
            continue;
        }
        if (b.frame as f32) > frame {
            continue;
        }
        let Some(actor) = scene.actor(b.weapon) else { continue };
        let visible = actor.visible;
        let Some(kit) = arsenal.kits.get(&actor.asset.to_ascii_lowercase()) else { continue };
        let Some(start) = scene.world_at(b.weapon, b.frame as f32) else { continue };
        let start = start * kit.muzzle;
        let start = start.w_axis.truncate();
        let nothing = Resolved::default();
        let hit = kit.impacts.get(&b.material.to_ascii_uppercase()).unwrap_or(&nothing);
        for k in 0..b.shots.clamp(1, MAX_SHOTS) {
            let at = b.shot_frame(k, fps);
            if at > frame {
                break;
            }
            let age = (frame - at) / fps + half;
            let seed = |pellet: u32, i: u32| (hash([b.seed, k, pellet, 16 + i]) * 8_388_607.0).floor();
            // --- au canon, où il était au départ du coup
            let flights: Vec<(Vec3, f32)> = flights(b, start, k, kit.pellets).collect();
            let longest = flights.iter().map(|f| f.1).fold(0.0, f32::max);
            if visible && age < kit.flash_life.max(longest + kit.flight_life) {
                let Some(gun) = scene.world_at(b.weapon, at) else { continue };
                if age < kit.flash_life {
                    for (i, p) in kit.flash.particles.iter().chain(&kit.flash.fxd).enumerate() {
                        let Some(bone) = kit.bone(defs, p.bone.as_deref()) else { continue };
                        let a = fx::once(gun * bone * p.local, seed(0, i as u32), age, SPAN, 0.0);
                        out.effects.entry(p.file.to_ascii_lowercase()).or_default().push(a);
                    }
                    for l in &kit.flash.lights {
                        let Some(bone) = kit.bone(defs, l.bone.as_deref()) else { continue };
                        let l = LightDef { intensity: l.intensity.max(FLASH_LIGHT), ..l.clone() };
                        out.lights.extend(fx::once_light(&l, gun * bone * l.local, age));
                    }
                }
                // --- en vol : du canon au point touché, dans le temps du premier coup (l'impact
                // ne dépend ainsi que de la rafale, pas de la pose à chaque coup)
                let muzzle = (gun * kit.muzzle).w_axis.truncate();
                for (p, &(end, time)) in flights.iter().enumerate() {
                    let path = end - muzzle;
                    let v = path.length() / time;
                    let m = facing(muzzle, Vec3::Z, path);
                    if age < time {
                        if let Some((file, tail)) = kit.tracer.as_ref().filter(|_| b.tracer && p % PELLETS_PER_TRACER == 0) {
                            // la traînée (jusqu'à 32 m) ne dépasse pas derrière le canon
                            let grown = (v * age / tail.max(1e-3)).min(1.0);
                            let a = fx::once(m * Mat4::from_scale(Vec3::new(1.0, 1.0, grown)), 0.0, age, time, v);
                            out.effects.entry(file.clone()).or_default().push(a);
                        }
                        let here = Mat4::from_translation(path.normalize_or_zero() * v * age) * m;
                        out.lights.extend(kit.flight.lights.iter().filter_map(|l| fx::once_light(l, here * l.local, 0.0)));
                    }
                    if age < time + kit.flight_life {
                        for (i, x) in kit.flight.particles.iter().chain(&kit.flight.fxd).enumerate() {
                            let a = fx::once(m * x.local, seed(p as u32, 32 + i as u32), age, time, v);
                            out.effects.entry(x.file.to_ascii_lowercase()).or_default().push(a);
                        }
                    }
                }
            }
            // --- à l'impact
            let Some(n) = b.normal.map(|n| Vec3::from(n).normalize_or(Vec3::Y)) else { continue };
            for (p, &(end, time)) in flights.iter().enumerate() {
                let since = age - time;
                if since < 0.0 {
                    continue;
                }
                if since < kit.impact_life {
                    let m = facing(end + n * IMPACT_LIFT, Vec3::Y, n);
                    for (i, x) in hit.particles.iter().chain(&hit.fxd).enumerate() {
                        let a = fx::once(m * x.local, seed(p as u32, 64 + i as u32), since, SPAN, 0.0);
                        out.effects.entry(x.file.to_ascii_lowercase()).or_default().push(a);
                    }
                    out.lights.extend(hit.lights.iter().filter_map(|l| fx::once_light(l, m * l.local, since)));
                }
                if let Some(Place { zone, origin, .. }) = place {
                    let pick = seed(p as u32, 96) as usize;
                    let def = hit.decals.get(pick % hit.decals.len().max(1)).and_then(|d| catalog.get(d));
                    if let Some(def) = def {
                        let s = (b.seed as u64) << 32 | (k as u64) << 8 | p as u64;
                        out.marks.push(Impact::new(def, zone, end + *origin, n, end - start, s));
                    }
                }
            }
        }
    }
    out
}

/// Durée (s) au-delà de laquelle un bruit de tir ou d'impact est fini.
const RING: f32 = 8.0;

/// Bruits d'un lancer commencés de l'image `from` à l'image `to` : le geste, le lâcher, les rebonds et
/// l'explosion.
#[allow(clippy::too_many_arguments)]
fn throw_sounds(
    scene: &mut Scene,
    arsenal: &Arsenal,
    defs: &FxDefs,
    b: &Burst,
    (from, to): (f32, f32),
    fps: f32,
    place: Option<&Place>,
    ear: &impl Fn(&mut Scene, f32) -> Ear,
    out: &mut Vec<Voice>,
) {
    let Some((asset, t)) = trajectory(scene, arsenal, b, fps, place) else { return };
    let Some(bomb) = arsenal.bombs.get(&asset.to_ascii_lowercase()) else { return };
    let mut play = |scene: &mut Scene, id: u32, at: f32, pos: Vec3, rank: u64, volume: f32| {
        if at < from || at >= to {
            return;
        }
        let ear = ear(scene, at);
        let first = out.len();
        defs.sounds.play(&arsenal.clips, id, at as f64 / fps as f64, pos, &ear, (b.seed as u64) << 32 | rank, out);
        let new: Vec<Voice> = out.drain(first..).map(|v| v.scaled(volume)).collect();
        out.extend(new);
    };
    let start = t.flight.steps[0].p;
    if scene.actor(b.weapon).is_some_and(|a| a.visible) {
        let gesture = [(GESTURE, b.frame as f32), (TOSS, t.leave)];
        for (i, (name, at)) in gesture.into_iter().enumerate().skip((b.recoil <= 0.0) as usize) {
            if let Some(id) = defs.sounds.find(name) {
                play(scene, id, at, start, i as u64, 1.0);
            }
        }
    }
    let end = t.end_frame(fps);
    // (l'explosion couvre le choc qui la déclenche ; une arme de jet n'a que lui)
    let heard = |k: &grenade::Bounce| k.t != t.flight.end || t.kind.blast == Blast::Nothing;
    for (i, k) in t.flight.bounces.iter().enumerate().filter(|(_, k)| heard(k)) {
        let name = if k.speed > HARD { KNOCK } else { LANDING };
        if let Some(id) = defs.sounds.find(name) {
            play(scene, id, t.leave + k.t * fps, k.p, 16 + i as u64, (k.speed / LOUD).clamp(0.1, 1.0));
        }
    }
    let (at, _, under) = t.blast(scene, end, fps);
    let blast = bomb.blast(under.as_ref().map_or(AIR, |u| &u.material));
    for (i, &id) in bomb.heard(blast).iter().enumerate() {
        // le bourdonnement d'un champ reprend tant qu'il dure
        let step = defs.sounds.lasts(&arsenal.clips, id).max(0.1);
        let times = if t.stays > step { (t.stays / step).ceil() as u32 } else { 1 };
        let times = if defs.sounds.is_loop(id) { times } else { 1 };
        for k in 0..times {
            // (un champ se déplace avec ce qui le porte)
            let f = end + k as f32 * step * fps;
            let at = if k == 0 || f < from || f >= to { at } else { t.blast(scene, f, fps).0 };
            play(scene, id, f, at, 1 << 20 | (i as u64) << 12 | k as u64, 1.0);
        }
    }
}

/// Bruits des tirs et de leurs impacts (à l'arrivée de la balle) commencés de l'image `from` à l'image `to` (exclue), instants comptés depuis
/// l'image 0. `ear` : la caméra qui écoute, à une image donnée. Aux bornes d'une lecture ou d'un
/// export, ceux d'avant résonnent encore : voir [`ringing`].
pub fn sounds_between(
    scene: &mut Scene,
    arsenal: &Arsenal,
    (from, to): (f32, f32),
    fps: f32,
    place: Option<&Place>,
    ear: impl Fn(&mut Scene, f32) -> Ear,
) -> Vec<Voice> {
    let mut out = Vec::new();
    let Some(defs) = &arsenal.defs else { return out };
    let fps = fps.max(1.0);
    scene.flights.recheck();
    for b in scene.gunfire.clone() {
        if b.frame as f32 >= to {
            continue;
        }
        if b.throw.is_some() {
            throw_sounds(scene, arsenal, defs, &b, (from, to), fps, place, &ear, &mut out);
            continue;
        }
        let Some(actor) = scene.actor(b.weapon) else { continue };
        let visible = actor.visible;
        let Some(kit) = arsenal.kits.get(&actor.asset.to_ascii_lowercase()) else { continue };
        let shots = b.shots.clamp(1, MAX_SHOTS);
        // --- à l'impact, même si l'arme est cachée (comme à l'image)
        let hit = kit.impacts.get(&b.material.to_ascii_uppercase()).filter(|r| b.normal.is_some() && !r.sounds.is_empty());
        if let Some((hit, start)) = hit.zip(scene.world_at(b.weapon, b.frame as f32)) {
            let start = (start * kit.muzzle).w_axis.truncate();
            for k in 0..shots {
                // une décharge de plombs : quelques bruits suffisent
                for (p, (end, time)) in flights(&b, start, k, kit.pellets).enumerate().step_by(PELLETS_PER_TRACER) {
                    let at = b.shot_frame(k, fps) + time * fps;
                    if at < from || at >= to {
                        continue;
                    }
                    let ear = ear(scene, at);
                    for (i, &id) in hit.sounds.iter().enumerate() {
                        // graines à part de celles des coups (le bit 31)
                        let seed = (b.seed as u64) << 32 | 1 << 31 | (k as u64) << 16 | (p as u64) << 8 | i as u64;
                        defs.sounds.play(&arsenal.clips, id, at as f64 / fps as f64, end, &ear, seed, &mut out);
                    }
                }
            }
        }
        // --- au canon
        let Some((shot, tail)) = kit.sound.filter(|_| visible) else { continue };
        for k in 0..shots {
            let at = b.shot_frame(k, fps);
            if at < from || at >= to {
                continue;
            }
            let Some(gun) = scene.world_at(b.weapon, at) else { continue };
            let pos = (gun * kit.muzzle).w_axis.truncate();
            let ear = ear(scene, at);
            let secs = at as f64 / fps as f64;
            let seed = (b.seed as u64) << 32 | (k as u64) << 1;
            defs.sounds.play(&arsenal.clips, shot, secs, pos, &ear, seed, &mut out);
            if let Some(tail) = tail.filter(|_| k + 1 == shots) {
                defs.sounds.play(&arsenal.clips, tail, secs, pos, &ear, seed | 1, &mut out);
            }
        }
    }
    out
}

/// Image d'où prendre les bruits qui résonnent encore à l'image `frame`.
pub fn ringing(frame: f32, fps: f32) -> f32 {
    frame - RING * fps.max(1.0)
}

/// Animations de tir et de lancer du soldat, jouées par la scène au moment des coups.
#[derive(Clone)]
pub struct Kicks {
    pub clips: Arc<HashMap<&'static str, DecodedClip>>,
    pub throws: Arc<Gestures>,
    pub fps: f32,
}

impl Kicks {
    pub fn new(net: &forgelight::morpheme::Network, fps: f32) -> Kicks {
        Kicks { clips: Arc::new(Kicks::load(net)), throws: Arc::new(Gestures::load(net)), fps }
    }

    pub fn load(net: &forgelight::morpheme::Network) -> HashMap<&'static str, DecodedClip> {
        let clips = net.main_clips();
        recoil_clips()
            .filter_map(|name| {
                let c = clips.iter().find(|c| c.name.eq_ignore_ascii_case(name))?;
                Some((name, DecodedClip::decode(net, c).ok()?))
            })
            .collect()
    }

    /// Ajoute le recul à une pose : le mouvement du clip au temps `t`, à la force `w`.
    ///
    /// Le clip écarte la main gauche de l'arme (jusqu'à 14 cm, même dans sa propre visée : le jeu
    /// la recolle à l'exécution). Elle est donc remise où elle tenait l'arme ; celle d'un fusil à
    /// pompe suit la course de la pompe.
    pub fn apply(clip: &DecodedClip, sk: &Skeleton, pose: &mut Vec<Transform>, t: f32, w: f32) {
        let pump = PUMPS.iter().any(|p| p.eq_ignore_ascii_case(&clip.name));
        let mask = BodyPart::Upper.mask(sk);
        let hold = Rig::find(sk).zip(sk.bones.iter().position(|b| b.name.eq_ignore_ascii_case("R_WEAPON"))).and_then(|(rig, gun)| {
            let hand = rig.wrist[0];
            let grip = |pose: &[Transform]| {
                let m = sk.world_matrices(pose, Mat4::IDENTITY);
                m[gun].inverse() * m[hand]
            };
            let at = |time: f32| {
                let mut p = sk.rest_pose();
                clip.add_pose(sk, time, &mut p);
                grip(&p)
            };
            let (now, from, to) = (grip(pose), at(0.0), at(t));
            // une main qui ne tient pas l'arme garde simplement son mouvement
            (now.w_axis.distance(from.w_axis) < HAND_ON_GUN).then(|| {
                // (le long du canon : ailleurs, c'est la main qui s'écarte)
                let slide = if pump { Vec3::Z * (to.w_axis.z - from.w_axis.z) * w } else { Vec3::ZERO };
                (rig, gun, Mat4::from_translation(slide) * now)
            })
        });
        clip.add_motion(sk, mask.as_deref(), t, pose, w);
        let Some((rig, gun, grip)) = hold else { return };
        let world = sk.world_matrices(pose, Mat4::IDENTITY);
        let mut p = Poser { sk, pose: std::mem::take(pose), world };
        let (shoulder, elbow, hand) = (rig.shoulder[0], rig.elbow[0], rig.wrist[0]);
        let (_, q, target) = (p.world[gun] * grip).to_scale_rotation_translation();
        let pole = (p.pos(elbow) - (p.pos(shoulder) + p.pos(hand)) * 0.5).normalize_or(Vec3::NEG_Y);
        p.two_bone(shoulder, elbow, hand, target, pole);
        p.pose[hand].rotation = (p.parent_rot(hand).inverse() * q).normalize();
        *pose = p.pose;
    }

    /// Recul d'une rafale à l'image `frame` : temps dans l'animation du dernier coup parti, et
    /// force (fondue sur la fin : l'animation ne revient pas tout à fait à son départ).
    pub fn at(&self, b: &Burst, clip: &DecodedClip, frame: f32) -> Option<(f32, f32)> {
        let since = frame - b.frame as f32;
        if since < 0.0 || b.recoil <= 0.0 {
            return None;
        }
        let step = b.interval(self.fps);
        let k = (since / step).floor().min((b.shots.max(1) - 1) as f32);
        let t = (since - k * step) / self.fps.max(1.0);
        let d = clip.duration();
        if t >= d {
            return None;
        }
        let out = ((d - t) / (0.4 * d).max(1e-3)).min(1.0);
        Some((t, b.recoil * out * out * (3.0 - 2.0 * out)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst() -> Burst {
        Burst {
            id: 1,
            weapon: 1,
            frame: 10,
            shots: 3,
            rate: 600.0,
            target: [0.0, 1.0, 50.0],
            normal: Some([0.0, 0.0, -1.0]),
            material: "METAL".into(),
            spread: 1.0,
            speed: 500.0,
            tracer: true,
            recoil: 1.0,
            seed: 7,
            throw: None,
        }
    }

    #[test]
    fn weapons_from_names() {
        let w = |n: &str| Weapon::of(n);
        assert_eq!(w("Weapon_TR_AssaultRifle001.adr").unwrap().muzzle[0], "PFX_Mzl_AssaultRifle_TR_Mid");
        assert_eq!(w("Weapon_VS_LMG004.adr").unwrap().impact, "Bullet_Light_Vanu");
        assert_eq!(w("Weapon_NC_ShotgunPump001.adr").unwrap().recoil, Some(PUMP_NC));
        assert_eq!(w("Weapon_VS_ShotgunPump001.adr").unwrap().recoil, Some(PUMP_VS));
        assert_eq!(w("Weapon_Common_Revolver001.adr").unwrap().recoil, Some(REVOLVER));
        assert_eq!(w("Weapon_VS_LMG004.adr").unwrap().recoil, Some(RIFLE));
        // les armes d'exosquelette ne prennent pas les effets du lance-roquettes d'infanterie
        let m = w("Weapon_TR_MaxRocketLauncherLeft001.adr").unwrap();
        assert!(m.muzzle[0].contains("MAX") && m.recoil.is_none());
        assert_eq!(w("Weapon_Common_Sniper02_TR_AE.adr").unwrap().muzzle[0], "PFX_Mzl_SniperRifle_TR_BoltAction");
        assert_eq!(w("Weapon_Common_Revolver001.adr").unwrap().shots, 1);
        // habillages : leur nom ne dit pas le genre de l'arme
        for (skin, muzzle, sound) in [
            ("Weapon_Common_Skins_NS11_Flames.adr", "PFX_Mzl_AssaultRifle_NS", "WPN_AssaultRifle_NS_Shoot"),
            ("Weapon_Common_Skins_NS11C_Snowblind001.adr", "PFX_Mzl_AssaultRifle_NS_02", "WPN_Carbine_NS_*ms"),
            ("Weapon_Common_Skins_NS15_Snowblind001.adr", "PFX_Mzl_AssaultRifle_NS", "WPN_LMG_NS_*ms"),
            ("Weapon_Common_Skins_Suppressor001.adr", "PFX_Mzl_SMG_NS", "WPN_SMG_NS_*ms"),
            ("Weapon_Common_Skins_Decimator001_Flames.adr", "PFX_Mzl_RocketLauncher_NS_Decimator", "WPN_RocketLauncher_NS_Shoot"),
            ("Weapon_Common_Skins_Shamrock.adr", "PFX_Mzl_RocketLauncher_NS_Decimator", "WPN_RocketLauncher_NS_Shoot"),
            ("Weapon_Common_Skins_MaxHeavyMachineGunLeft001_Flames.adr", "PFX_Mzl_MAX_AntiInfantry_TR_Slow", "WPN_MAX_50Cal_NS_Shoot"),
        ] {
            let w = w(skin).unwrap_or_else(|| panic!("{skin}"));
            assert_eq!((w.muzzle[0].as_str(), w.sounds[0].as_str()), (muzzle, sound), "{skin}");
        }
        for no in ["Weapon_TR_Knife001.adr", "Weapon_Common_MineBoomer.adr", "Weapon_NSO_Attachment_ForwardGrip01.adr", "Armor_TR_Male.adr"] {
            assert!(w(no).is_none(), "{no}");
        }
    }

    /// Une rafale passe à un lance-roquettes : une seule roquette, sauf si on en voulait plusieurs.
    #[test]
    fn a_burst_takes_the_settings_of_the_new_weapon() {
        let of = |n: &str| Weapon::of(n).unwrap();
        let (rifle, rocket) = (of("Weapon_TR_AssaultRifle001.adr"), of("Weapon_Common_Skins_Shamrock.adr"));
        let mut b = Burst { shots: rifle.shots, rate: rifle.rate, spread: rifle.spread, speed: rifle.speed, ..burst() };
        b.refit(&rifle, &rocket);
        assert_eq!((b.shots, b.rate, b.spread, b.speed), (1, rocket.rate, rocket.spread, rocket.speed));
        b.shots = 3;
        b.refit(&rocket, &rifle);
        assert_eq!((b.shots, b.rate), (3, rifle.rate));
    }

    #[test]
    fn sounds_follow_the_fire_rate() {
        let table = |names: &[&str]| {
            let defs: String = names.iter().enumerate().map(|(i, n)| format!("<EffectDefinition name=\"{n}\" id=\"{i}\"><SubDef_Default/></EffectDefinition>")).collect();
            let xml = format!("<Definitions>{defs}</Definitions>");
            let mut e = Events::default();
            e.add_table(roxmltree::Document::parse(&xml).unwrap().root_element());
            e
        };
        let names = [
            "WPN_AssaultRifle_NC_Hvy_100ms",
            "WPN_AssaultRifle_NC_Mid_100ms",
            "WPN_AssaultRifle_NC_Hvy_120ms",
            "WPN_AR_02_NC_Hvy_128ms",
            "WPN_Pistol_TR_Shoot",
        ];
        let e = table(&names);
        let pick = |asset: &str, ms: f32| Weapon::of(asset).unwrap().sound(&e, ms).map(|i| names[i as usize]);
        let ar = "Weapon_NC_AssaultRifle001.adr";
        assert_eq!(pick(ar, 98.0), Some("WPN_AssaultRifle_NC_Mid_100ms"));
        assert_eq!(pick(ar, 126.0), Some("WPN_AssaultRifle_NC_Hvy_120ms"));
        assert_eq!(pick(ar, 128.0), Some("WPN_AR_02_NC_Hvy_128ms"));
        assert_eq!(pick("Weapon_Common_Pistol001.adr", 200.0), Some("WPN_Pistol_TR_Shoot"));
        assert_eq!(pick("Weapon_VS_LMG004.adr", 80.0), None);
    }

    /// Toutes les armes du jeu ont un bruit, et ses fichiers se lisent (jeu installé).
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn every_weapon_is_heard() {
        let mut game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        game.load_namelist(&forgelight::default_namelist_path(), &Default::default()).unwrap();
        let defs = fx::definitions(&game);
        let text = |h: u64| String::from_utf8_lossy(&game.index.read_hash(h).unwrap()).into_owned();
        let rates = refire(&text(ITEMS_HASH), &text(WEAPONS_HASH));
        let mut names = game.index.names_with_ext("adr");
        names.sort();
        let (mut mute, mut files) = (Vec::new(), BTreeSet::new());
        for n in names {
            let Some(w) = Weapon::of(&n) else { continue };
            let known = rates.get(&n.to_ascii_lowercase()).copied();
            let ms = 60_000.0 / known.unwrap_or(w.rate);
            match w.sound(&defs.sounds, ms) {
                Some(id) => {
                    let f = defs.sounds.files(id);
                    println!("{n} | {ms:.0} ms{} | {} | {} fichiers", if known.is_some() { "" } else { " ?" }, defs.sounds.name(id).unwrap(), f.len());
                    if f.is_empty() {
                        mute.push(n);
                    }
                    files.extend(f.into_iter().map(str::to_string));
                }
                None => mute.push(n),
            }
        }
        let broken: Vec<_> = files.iter().filter(|f| !game.read(f).and_then(|d| forgelight::fsb::decode(&d)).is_ok()).collect();
        println!("{} fichiers, illisibles : {broken:?}", files.len());
        assert!(files.len() > 100 && broken.is_empty());
        assert!(mute.is_empty(), "muettes : {mute:?}");
    }

    /// Ce que touche une arme fait du bruit, sur chaque matière (jeu installé).
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn every_impact_is_heard() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let defs = fx::definitions(&game);
        let kinds = [
            "Bullet_Light", "Bullet_Light_Vanu", "Bullet_Heavy", "Bullet_Heavy_Vanu", "Bullet_Lasher", "CrossBow",
            "Explosion_1m", "Explosion_2m", "Explosion_3m", "Explosion_4m",
        ];
        let (mut mute, mut files) = (Vec::new(), BTreeSet::new());
        for kind in kinds {
            for (m, ..) in MATERIALS {
                let r = defs.impact(kind, m);
                let names: Vec<_> = r.sounds.iter().map(|&i| (defs.sounds.name(i).unwrap_or("?"), defs.sounds.files(i).len())).collect();
                println!("{kind} | {m} | {names:?}");
                let f: Vec<_> = r.sounds.iter().flat_map(|&i| defs.sounds.files(i)).collect();
                if f.is_empty() {
                    mute.push(format!("{kind} {m}"));
                }
                files.extend(f.into_iter().map(str::to_string));
            }
        }
        let broken: Vec<_> = files.iter().filter(|f| !game.read(f).and_then(|d| forgelight::fsb::decode(&d)).is_ok()).collect();
        println!("{} fichiers, illisibles : {broken:?}", files.len());
        println!("muets : {mute:?}");
        assert!(files.len() > 20 && broken.is_empty());
    }

    /// L'arrivée d'une balle : la distance sur la vitesse, le point visé pour le premier coup.
    #[test]
    fn flights_take_the_distance_over_the_speed() {
        let b = Burst { target: [0.0, 0.0, 60.0], speed: 200.0, spread: 0.0, ..burst() };
        let f: Vec<_> = flights(&b, Vec3::ZERO, 0, 2).collect();
        assert_eq!(f.len(), 2);
        assert!(f.iter().all(|(end, t)| *end == Vec3::Z * 60.0 && (t - 0.3).abs() < 1e-6));
    }

    /// Le mur garde la matière que le jeu lui donne ; sans elle, du métal ; un sol inconnu prend
    /// celle de la carte.
    #[test]
    fn surfaces_have_a_material() {
        let on = |object: Option<&str>, material: Option<&str>| {
            let hit = crate::relief::Hit { point: Vec3::ZERO, normal: Vec3::Y, object: object.map(String::from), material: material.map(String::from) };
            assert!(object.is_none() || table_material(&hit, "Esamir") == material.unwrap_or("DEFAULT"));
            surface_material(&hit, "Esamir")
        };
        assert_eq!(on(Some("Rock.adr"), Some("ROCKGREY")), "ROCKGREY");
        assert_eq!(on(Some("Wall.adr"), Some("DEFAULT")), "METAL");
        assert_eq!(on(Some("Wall.adr"), None), "METAL");
        assert_eq!(on(None, Some("dirtdarkbrown")), "DIRTDARKBROWN");
        assert_eq!(on(None, None), "SNOW");
    }

    #[test]
    fn game_fire_rates() {
        let items = "#*ID^MODEL_NAME^\n10^Weapon_TR_A.adr^\n11^Weapon_TR_A.adr^\n12^Weapon_TR_B.adr^\n";
        let weapons = "#*ITEM_ID^REFIRE_TIME_MS^\n10^100^\n11^80^\n12^0^\n";
        let r = refire(items, weapons);
        assert_eq!(r.get("weapon_tr_a.adr"), Some(&750.0));
        assert!(!r.contains_key("weapon_tr_b.adr"));
    }

    /// Le premier coup touche le point visé ; les autres restent dans le cône, sur la surface.
    #[test]
    fn spread_lands_on_the_surface() {
        let b = burst();
        let from = Vec3::new(0.0, 1.5, 0.0);
        assert_eq!(landing(&b, from, 0, 0), b.target());
        let axis = (b.target() - from).normalize();
        let mut apart = 0.0f32;
        for k in 1..50 {
            let p = landing(&b, from, k, 0);
            assert!((p.z - 50.0).abs() < 1e-2, "{p}");
            assert!((p - from).normalize().angle_between(axis).to_degrees() <= 1.01);
            assert_eq!(p, landing(&b, from, k, 0));
            apart = apart.max(p.distance(b.target()));
        }
        assert!(apart > 0.3);
    }

    /// Pendant le recul, la main gauche reste à sa place sur l'arme (jeu installé).
    #[test]
    #[ignore = "lit les fichiers du jeu (PS2_DIR)"]
    fn left_hand_stays_on_the_gun() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let m = game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap();
        let sk = &m.skeleton;
        let kicks = Kicks::load(&net);
        assert_eq!(kicks.len(), recoil_clips().count());
        let bone = |n: &str| sk.bones.iter().position(|b| b.name == n).unwrap();
        let (gun, hand) = (bone("R_WEAPON"), bone("L_WRIST"));
        let grip = |p: &[Transform]| {
            let w = sk.world_matrices(p, Mat4::IDENTITY);
            ((w[gun].inverse() * w[hand]).w_axis.truncate(), w[gun])
        };
        for name in recoil_clips() {
            // la visée de sa famille d'armes
            let idle = match name {
                PISTOL | REVOLVER => "Male_Pistol_IdleActive_PartialUpper",
                SHOULDER => "Male_Shoulder_IdleActive_Full",
                _ => "Male_Rifle_IdleActive_PartialUpper",
            };
            let idle = DecodedClip::decode(&net, net.main_clips().into_iter().find(|c| c.name == idle).unwrap()).unwrap();
            let mut aim = sk.rest_pose();
            idle.add_pose(sk, 0.0, &mut aim);
            let (rest, gun0) = grip(&aim);
            let clip = &kicks[name];
            let (mut turned, mut slid) = (0.0f32, 0.0f32);
            for k in 0..=20 {
                let mut p = aim.clone();
                Kicks::apply(clip, sk, &mut p, clip.duration() * k as f32 / 20.0, 1.0);
                let (g, w) = grip(&p);
                let off = g - rest;
                // celle d'un fusil à pompe suit la pompe, le long du canon seulement
                let off = if PUMPS.contains(&name) { slid = slid.max(off.z.abs()); off.with_z(0.0) } else { off };
                assert!(off.length() < 0.03, "{name} : main à {:.3} m de sa prise", off.length());
                turned = turned.max(w.transform_vector3(Vec3::Z).angle_between(gun0.transform_vector3(Vec3::Z)).to_degrees());
            }
            println!("{name} : le canon tourne de {turned:.0}°, la pompe glisse de {:.0} cm", slid * 100.0);
            assert!((2.0..50.0).contains(&turned), "{name} : {turned}°");
            assert_eq!(PUMPS.contains(&name), slid > 0.03, "{name}");
        }
    }

    /// La marche automatique écrit tout le corps : le recul et le lancer passent par-dessus.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn one_shoots_and_throws_while_walking() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let mut scene = Scene::default();
        let mut add = |n: &str| scene.add(n, std::sync::Arc::new(game.load_model(n).unwrap()));
        let (who, gun) = (add("Armor_TR_Male_HeavyAssault_Base.adr"), add("Weapon_TR_AssaultRifle001.adr"));
        scene.actor_mut(gun).unwrap().attachment = Some(crate::scene::Attachment::Bone { parent: who, bone: "R_WEAPON".into() });
        for (frame, z) in [(0, 0.0), (90, 5.0)] {
            let at = Transform { translation: Vec3::Z * z, rotation: Quat::IDENTITY, scale: Vec3::ONE };
            scene.actor_mut(who).unwrap().key_root(frame, at, crate::anim::Interp::Linear, true);
        }
        let gaits = std::sync::Arc::new(crate::walk::Gaits::load(&net, "Rifle").unwrap());
        scene.walking = Some(crate::walk::Walking { gaits, fps: 30.0 });
        scene.kicks = Some(Kicks::new(&net, 30.0));
        // le fusil, la main droite et le pied gauche
        let at = |scene: &mut Scene, frame: f32| {
            let bone = |a: &crate::scene::Actor, n: &str| a.world[a.bone_index(n).unwrap()].w_axis.truncate();
            let gun = scene.world_at(gun, frame).unwrap();
            let (hand, foot) = scene.pose_at(who, frame, |a| (bone(a, "R_WRIST"), bone(a, "L_ANKLE"))).unwrap();
            (gun, hand, foot)
        };
        let shot = Burst { weapon: gun, ..burst() };
        // (2 images après le coup, et juste avant que la grenade quitte la main)
        let when = shot.frame as f32 + 2.0;
        let (gun0, hand0, foot0) = at(&mut scene, when);
        scene.gunfire = vec![shot.clone()];
        let (gun1, _, foot1) = at(&mut scene, when);
        assert!(gun1.w_axis.distance(gun0.w_axis) > 0.01, "aucun recul en marchant");
        assert!(foot1.distance(foot0) < 1e-4, "le recul déplace le pied");
        let throw = Some(crate::grenade::Throw::new("Weapon_TR_HandGrenade001.adr"));
        scene.gunfire = vec![Burst { weapon: who, frame: shot.frame + 2 - 13, throw, ..shot }];
        let (_, hand1, foot1) = at(&mut scene, when);
        assert!(hand1.distance(hand0) > 0.2, "aucun geste de lancer en marchant : {}", hand1.distance(hand0));
        assert!(foot1.distance(foot0) < 1e-4, "le lancer déplace le pied");
    }

    /// Deux rafales de la même arme en même temps ne tordent pas le tireur deux fois.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn overlapping_bursts_share_one_recoil() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let mut scene = Scene::default();
        let mut add = |n: &str| scene.add(n, std::sync::Arc::new(game.load_model(n).unwrap()));
        let (who, gun) = (add("Armor_TR_Male_HeavyAssault_Base.adr"), add("Weapon_TR_AssaultRifle001.adr"));
        scene.actor_mut(gun).unwrap().attachment = Some(crate::scene::Attachment::Bone { parent: who, bone: "R_WEAPON".into() });
        scene.kicks = Some(Kicks::new(&net, 30.0));
        let rest = scene.world_at(gun, 12.0).unwrap();
        let one = Burst { weapon: gun, ..burst() };
        scene.gunfire = vec![one.clone()];
        let single = scene.world_at(gun, 12.0).unwrap();
        assert!(single.w_axis.distance(rest.w_axis) > 0.01);
        scene.gunfire = vec![one.clone(), Burst { id: 2, ..one.clone() }, Burst { id: 3, frame: 5, ..one }];
        let several = scene.world_at(gun, 12.0).unwrap();
        assert!(single.abs_diff_eq(several, 1e-5), "{single} puis {several}");
    }

    /// La lecture demande les bruits par tranches, l'export d'un bloc : les mêmes, une seule fois.
    /// L'impact s'entend à l'arrivée de la roquette, même tirée d'une arme cachée.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn slices_and_whole_sound_the_same() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let mut scene = Scene::default();
        let mut add = |n: &str| scene.add(n, std::sync::Arc::new(game.load_model(n).unwrap()));
        let (rifle, rocket) = (add("Weapon_TR_Carbine011.adr"), add("Weapon_TR_RocketLauncher001.adr"));
        let hit = Burst { normal: Some([0.0, 0.0, -1.0]), material: "METAL".into(), target: [0.0, 1.0, 100.0], ..burst() };
        scene.gunfire = vec![
            Burst { weapon: rifle, spread: 2.0, speed: 500.0, shots: 12, ..hit.clone() },
            Burst { id: 2, weapon: rocket, shots: 1, speed: 100.0, frame: 5, ..hit },
        ];
        let arsenal = Arsenal::load(&game, needs(&scene));
        let ear = Ear::of(&crate::camera::ViewParams::new(Vec3::new(3.0, 1.0, 50.0), Vec3::Z * 50.0, 50.0));
        let heard = |scene: &mut Scene, from: f32, to: f32| {
            let v = sounds_between(scene, &arsenal, (from, to), 30.0, None, |_, _| ear);
            v.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>()
        };
        let mut whole = heard(&mut scene, 0.0, 90.0);
        let mut slices: Vec<String> = (0..120).flat_map(|i| heard(&mut scene, i as f32 * 0.75, (i + 1) as f32 * 0.75)).collect();
        whole.sort();
        slices.sort();
        assert!(whole.len() > 25, "{}", whole.len());
        assert_eq!(whole, slices);
        // 100 m à 100 m/s : 30 images après le coup
        scene.gunfire.remove(0);
        scene.actor_mut(rocket).unwrap().visible = false;
        assert!(heard(&mut scene, 0.0, 34.5).is_empty());
        assert!(!heard(&mut scene, 34.5, 35.5).is_empty());
    }

    #[test]
    fn shot_times() {
        let b = burst();
        // 600 coups/min à 30 images/s : un coup toutes les 3 images
        assert!((b.interval(30.0) - 3.0).abs() < 1e-4);
        assert!((b.last_frame(30.0) - 16.0).abs() < 1e-4);
    }

    /// Toutes les grenades du jeu se chargent ; chacune se voit et s'entend en partant (jeu installé).
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn every_grenade_goes_off() {
        let mut game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        game.load_namelist(&forgelight::default_namelist_path(), &Default::default()).unwrap();
        let mut names = game.index.names_with_ext("adr");
        names.retain(|n| crate::loadout::is_grenade(n));
        names.sort();
        let needs: Needs = names.iter().map(|n| (n.to_ascii_lowercase(), String::new())).collect();
        let a = Arsenal::load(&game, needs);
        let defs = a.defs.as_ref().unwrap();
        assert!(names.len() > 25, "{names:?}");
        let mut wrong = Vec::new();
        for n in &names {
            let Some(b) = a.bombs.get(&n.to_ascii_lowercase()) else {
                wrong.push(n);
                continue;
            };
            let seen = |m: &str| b.blast(m).map_or(0, |r| r.particles.len() + r.fxd.len());
            let blast = b.blast("METAL");
            let heard: Vec<_> = b.heard(blast).iter().map(|&i| format!("{} ({} fichiers{})", defs.sounds.name(i).unwrap_or("?"), defs.sounds.files(i).len(), if defs.sounds.is_loop(i) { ", en boucle" } else { "" })).collect();
            let size = b.shape;
            println!("{n} | {:?} | {} effets, {} lumières, {:.1} s | {heard:?} | {:.3}", b.kind.blast, seen("METAL"), blast.map_or(0, |r| r.lights.len()), b.life, size.half);
            let mute = b.heard(blast).iter().all(|&i| defs.sounds.files(i).is_empty());
            let decoy = n.contains("Thin");
            if b.kind.blast != Blast::Nothing && (mute || (seen("METAL") == 0 && !decoy)) || size.half.max_element() > 0.3 {
                wrong.push(n);
            }
        }
        for s in [GESTURE, TOSS, KNOCK, LANDING] {
            assert!(defs.sounds.find(s).is_some_and(|i| !defs.sounds.files(i).is_empty()), "{s}");
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    /// Un lancer s'entend pareil par tranches et d'un bloc : geste, lâcher, rebonds, explosion.
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn a_throw_sounds_the_same_in_slices() {
        let game = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let mut scene = Scene::default();
        let who = scene.add("Armor_TR_Male_HeavyAssault_Base.adr", Arc::new(game.load_model("Armor_TR_Male_HeavyAssault_Base.adr").unwrap()));
        scene.kicks = Some(Kicks::new(&game.load_network(crate::walk::NETWORK).unwrap(), 30.0));
        let throw = |id, frame, g: &str| Burst { id, weapon: who, frame, target: [0.0, 0.0, 9.0], normal: Some([0.0, 1.0, 0.0]), throw: Some(Throw::new(g)), ..burst() };
        scene.gunfire = vec![throw(1, 0, "Weapon_TR_HandGrenade001.adr"), throw(2, 60, "Weapon_Common_HealGrenade.adr")];
        let arsenal = Arsenal::load(&game, needs(&scene));
        let ear = Ear::of(&crate::camera::ViewParams::new(Vec3::new(3.0, 1.0, 5.0), Vec3::Z * 5.0, 50.0));
        let heard = |scene: &mut Scene, from: f32, to: f32| {
            let v = sounds_between(scene, &arsenal, (from, to), 30.0, None, |_, _| ear);
            v.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>()
        };
        let mut whole = heard(&mut scene, 0.0, 900.0);
        let mut slices: Vec<String> = (0..1200).flat_map(|i| heard(&mut scene, i as f32 * 0.75, (i + 1) as f32 * 0.75)).collect();
        whole.sort();
        slices.sort();
        assert!(whole.len() > 12, "{whole:#?}");
        assert_eq!(whole, slices);
        // quatre secondes après le lâcher
        let boom = scene.flights.get(1).unwrap().end_frame(30.0);
        assert!((boom - 135.0).abs() < 0.01, "{boom}");
        scene.gunfire.pop();
        assert!(heard(&mut scene, 100.0, 134.9).is_empty() && !heard(&mut scene, 134.9, 136.0).is_empty());
        // une arme de jet n'explose pas : son choc s'entend
        const KNIFE: &str = "Weapon_Common_ThrowingStars01.adr";
        let boom = std::mem::replace(&mut scene.gunfire, vec![throw(3, 0, KNIFE)]);
        let arsenal_knife = Arsenal::load(&game, needs(&scene));
        let t = trajectory(&mut scene, &arsenal_knife, &throw(3, 0, KNIFE), 30.0, None).unwrap().1;
        assert_eq!((t.kind.blast, t.flight.bounces.len()), (Blast::Nothing, 1));
        let hit = t.leave + t.flight.end * 30.0;
        let knock = sounds_between(&mut scene, &arsenal_knife, (hit - 0.5, hit + 0.5), 30.0, None, |_, _| ear);
        assert!(!knock.is_empty());
        scene.gunfire = boom;
        // une lumière et des effets juste après, une brûlure seulement sur un décor
        let catalog = Catalog::load(&game);
        assert!(fire(&mut scene, &arsenal, 130.0, 30.0, None, &catalog).effects.is_empty());
        let f = fire(&mut scene, &arsenal, 136.0, 30.0, None, &catalog);
        assert!(!f.effects.is_empty() && f.marks.is_empty());
        assert_eq!(flying(&mut scene, &arsenal, 100.0, 30.0, None).len(), 1);
        assert!(flying(&mut scene, &arsenal, 136.0, 30.0, None).is_empty());
        // sur un décor (une dalle à y = 0), elle laisse sa marque, dans le repère de la carte
        let p = |x: f32, z: f32| Vec3::new(x, 0.0, z) * 90.0;
        let slab = vec![[p(-1.0, -1.0), p(1.0, -1.0), p(-1.0, 1.0)], [p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)]];
        let relief = crate::relief::Relief::new(Vec::new(), slab).map(Arc::new);
        let place = Place { zone: "Indar".into(), origin: Vec3::X * 1000.0, relief };
        assert!(fire(&mut scene, &arsenal, 130.0, 30.0, Some(&place), &catalog).marks.is_empty());
        let marks = fire(&mut scene, &arsenal, 5000.0, 30.0, Some(&place), &catalog).marks;
        let rest = scene.flights.get(1).unwrap().flight.under.as_ref().unwrap().point;
        assert_eq!((marks.len(), marks[0].def.as_str()), (1, "Scorch_Explosion_Grenade"));
        assert!(Vec3::from(marks[0].pos).distance(rest + place.origin) < 0.01, "{:?} au lieu de {rest}", marks[0].pos);
        for m in MATERIALS.iter().filter_map(|m| grenade::scorch_on(m.0)) {
            assert!(catalog.get(m).is_some(), "{m}");
        }
    }
}
