//! Armes et outils qu'un personnage peut tenir : la liste du jeu, rangée par sorte, et la façon
//! dont un soldat tient chacun.
//!
//! La liste vient de la table d'objets du jeu (voir [`forgelight::items`]) : un modèle
//! `Weapon_*.adr` y a une catégorie et un nom, souvent plusieurs (le même lance-roquettes NC sert au
//! Shrike, au Crow et au Hawk). Elle cite aussi des modèles que la namelist ne connaît pas (haches,
//! pelles, lance-flammes…) ; on les trouve par le hash de leur nom. Les modèles de la namelist sans
//! objet sont ajoutés sous leur nom de fichier quand ce nom dit de quelle sorte d'arme il s'agit.
//!
//! La tenue vient du réseau d'animation des soldats (`ThirdPerson.mrn`) : le jeu y a une attente
//! debout pour le fusil, le pistolet, le lance-roquettes, la trousse de soins, l'outil de réparation
//! et l'outil de construction. Aucune table ne relie une arme à la sienne : on la déduit de sa
//! sorte. Les couteaux et les grenades n'ont que des coups et des lancers, et se tiennent bien dans
//! la main de la trousse de soins ; l'outil de détection n'a que ses tirs, où les deux mains
//! entourent la poignée comme sur un pistolet.

use crate::clips::{BlendMode, BlendOptions, BodyPart, DecodedClip};
use crate::scene::Scene;
use forgelight::items::ItemName;
use forgelight::morpheme::Network;
use forgelight::{GameData, Skeleton, Transform};
use glam::Quat;
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::sync::{Arc, RwLock};

/// Armes et outils du jeu ouvert.
static ITEMS: RwLock<Option<Arc<Vec<Item>>>> = RwLock::new(None);

/// Sorte d'arme, dans l'ordre du menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    AssaultRifle,
    Carbine,
    MachineGun,
    Smg,
    Shotgun,
    ScoutRifle,
    SniperRifle,
    Crossbow,
    Pistol,
    Launcher,
    Heavy,
    Melee,
    Grenade,
    Explosive,
    Tool,
    /// bras gauche et droit d'un MAX
    MaxLeft,
    MaxRight,
}

impl Kind {
    pub const ALL: [Kind; 17] = [
        Kind::AssaultRifle,
        Kind::Carbine,
        Kind::MachineGun,
        Kind::Smg,
        Kind::Shotgun,
        Kind::ScoutRifle,
        Kind::SniperRifle,
        Kind::Crossbow,
        Kind::Pistol,
        Kind::Launcher,
        Kind::Heavy,
        Kind::Melee,
        Kind::Grenade,
        Kind::Explosive,
        Kind::Tool,
        Kind::MaxLeft,
        Kind::MaxRight,
    ];

    fn names(self) -> (&'static str, &'static str) {
        match self {
            Kind::AssaultRifle => ("Fusils d'assaut", "Assault rifles"),
            Kind::Carbine => ("Carabines", "Carbines"),
            Kind::MachineGun => ("Mitrailleuses légères", "Light machine guns"),
            Kind::Smg => ("Pistolets-mitrailleurs", "Submachine guns"),
            Kind::Shotgun => ("Fusils à pompe", "Shotguns"),
            Kind::ScoutRifle => ("Fusils de reconnaissance et de combat", "Scout and battle rifles"),
            Kind::SniperRifle => ("Fusils de précision", "Sniper rifles"),
            Kind::Crossbow => ("Arbalètes", "Crossbows"),
            Kind::Pistol => ("Pistolets", "Pistols"),
            Kind::Launcher => ("Lance-roquettes", "Rocket launchers"),
            Kind::Heavy => ("Armes lourdes et spéciales", "Heavy and special weapons"),
            Kind::Melee => ("Couteaux et armes blanches", "Knives and melee weapons"),
            Kind::Grenade => ("Grenades", "Grenades"),
            Kind::Explosive => ("Mines et explosifs", "Mines and explosives"),
            Kind::Tool => ("Outils", "Tools"),
            Kind::MaxLeft => ("Bras gauche du MAX", "MAX left arm"),
            Kind::MaxRight => ("Bras droit du MAX", "MAX right arm"),
        }
    }

    pub fn label(self) -> &'static str {
        let (fr, en) = self.names();
        tr!(fr, en)
    }

    pub fn is_max(self) -> bool {
        matches!(self, Kind::MaxLeft | Kind::MaxRight)
    }

    /// Os du personnage qui porte une arme de cette sorte.
    pub fn hand(self) -> &'static str {
        if self == Kind::MaxLeft {
            "L_WEAPON"
        } else {
            "R_WEAPON"
        }
    }

    /// D'après la table d'objets (`CATEGORY_ID`). Les bras de MAX n'y sont pas : le Frag Cannon a
    /// la gauche et la droite échangées, le nom de fichier est plus sûr.
    fn from_category(id: u32) -> Option<Kind> {
        Some(match id {
            2 => Kind::Melee,
            3 => Kind::Pistol,
            4 => Kind::Shotgun,
            5 => Kind::Smg,
            6 => Kind::MachineGun,
            7 => Kind::AssaultRifle,
            8 => Kind::Carbine,
            11 | 224 => Kind::SniperRifle,
            12 | 19 | 157 => Kind::ScoutRifle,
            13 => Kind::Launcher,
            14 | 147 => Kind::Heavy,
            17 => Kind::Grenade,
            18 => Kind::Explosive,
            24 | 219 => Kind::Crossbow,
            139 => Kind::Tool,
            _ => return None,
        })
    }

    /// D'après le nom du modèle.
    fn from_file(asset: &str) -> Option<Kind> {
        let l = stem(asset).to_ascii_lowercase();
        let l = l.strip_prefix("weapon_")?;
        if l.contains("left") {
            return Some(Kind::MaxLeft);
        }
        if l.contains("right") {
            return Some(Kind::MaxRight);
        }
        // du plus précis au plus général : `PistolShotgun` est un pistolet, `GrenadeLauncher` une arme
        const WORDS: [(&[&str], Kind); 15] = [
            (&["pistol", "revolver", "flaregun"], Kind::Pistol),
            (&["grenadelauncher", "chaingun", "lasher", "jackhammer", "flamethrower", "rocketrifle"], Kind::Heavy),
            (&["rocketlauncher", "rpg", "decimator"], Kind::Launcher),
            (&["assaultrifle", "hybridrifle"], Kind::AssaultRifle),
            (&["carbine"], Kind::Carbine),
            (&["lmg"], Kind::MachineGun),
            (&["smg"], Kind::Smg),
            (&["shotgun"], Kind::Shotgun),
            (&["scoutrifle", "battlerifle"], Kind::ScoutRifle),
            (&["sniper"], Kind::SniperRifle),
            (&["crossbow"], Kind::Crossbow),
            (&["knife", "axe", "icepick"], Kind::Melee),
            (&["grenade"], Kind::Grenade),
            (&["c4charge", "detonator", "mine", "claymore"], Kind::Explosive),
            (
                &["tool", "ammopack", "holidaypack", "applicator", "motionsensor", "shieldregen", "spawnbeacon", "revealer", "electronicskit", "uplink"],
                Kind::Tool,
            ),
        ];
        WORDS.iter().find(|(words, _)| words.iter().any(|w| l.contains(w))).map(|(_, k)| *k)
    }
}

/// Façon de tenir une arme : une attente debout du jeu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Rifle,
    Pistol,
    Shoulder,
    MedPack,
    RepairTool,
    AceTool,
}

impl Stance {
    /// Le jeu a-t-il aussi une attente l'arme baissée ?
    pub fn has_rest(self) -> bool {
        matches!(self, Stance::Rifle | Stance::Pistol | Stance::Shoulder)
    }

    /// Clip des bras et, s'il laisse les jambes à un autre clip, vrai.
    fn clip(self, aim: bool) -> (&'static str, bool) {
        match (self, aim) {
            (Stance::Rifle, true) => ("Male_Rifle_IdleActive_PartialUpper", true),
            (Stance::Rifle, false) => ("Male_Rifle_IdlePassive_PartialUpper", true),
            (Stance::Pistol, true) => ("Male_Pistol_IdleActive_PartialUpper", true),
            (Stance::Pistol, false) => ("Male_Pistol_IdlePassive_PartialUpper", true),
            (Stance::Shoulder, true) => ("Male_Shoulder_IdleActive_Full", false),
            (Stance::Shoulder, false) => ("Male_Shoulder_IdlePassive_Full", false),
            (Stance::MedPack, _) => ("Male_MedPack_IdleActive_PartialUpper", true),
            (Stance::RepairTool, _) => ("Male_RepairTool_IdleActive_PartialUpper", true),
            (Stance::AceTool, _) => ("Male_AceTool_IdleActive_PartialUpper", true),
        }
    }

    /// La tenue d'un soldat de ce squelette, os par os (`None` : l'os garde la pose du modèle).
    /// `aim` : en joue, sinon l'arme baissée. `None` si le réseau n'a pas ces clips.
    pub fn pose(self, net: &Network, sk: &Skeleton, aim: bool) -> Option<Vec<Option<Transform>>> {
        let clips = net.main_clips();
        let decode = |name: &str| {
            let c = clips.iter().find(|c| c.name.eq_ignore_ascii_case(name))?;
            DecodedClip::decode(net, c).ok()
        };
        let mut pose: Vec<Option<Transform>> = vec![None; sk.bones.len()];
        let rest = sk.rest_pose();
        let mut lay = |clip: DecodedClip, part: BodyPart| {
            let opts = BlendOptions { mode: BlendMode::Replace, weight: 1.0, mask: part.mask(sk) };
            for (p, n) in pose.iter_mut().zip(clip.blend_onto(sk, &clip.bone_mapping(sk), 0.0, &rest, &opts, 1.0)) {
                *p = n.or(*p);
            }
        };
        let (arms, legs) = self.clip(aim);
        if legs {
            lay(decode("Male_Base_IdleActive_PartialLower")?, BodyPart::Lower);
            lay(decode(arms)?, BodyPart::Upper);
        } else {
            lay(decode(arms)?, BodyPart::All);
        }
        Some(pose)
    }
}

fn kind_of(asset: &str) -> Option<Kind> {
    items().iter().find(|i| i.asset.eq_ignore_ascii_case(asset)).map(|i| i.kind).or_else(|| Kind::from_file(asset))
}

/// Une grenade, ou autre chose qui se lance ?
pub fn is_grenade(asset: &str) -> bool {
    is_weapon_file(asset) && kind_of(asset) == Some(Kind::Grenade)
}

/// Façon de tenir un modèle du jeu ; `None` pour ce qui n'est pas une arme de fantassin.
pub fn stance_of(asset: &str) -> Option<Stance> {
    let kind = kind_of(asset)?;
    let l = asset.to_ascii_lowercase();
    let is = |words: &[&str]| words.iter().any(|w| l.contains(w));
    Some(match kind {
        Kind::MaxLeft | Kind::MaxRight => return None,
        Kind::Pistol => Stance::Pistol,
        Kind::Launcher => Stance::Shoulder,
        Kind::Melee | Kind::Grenade => Stance::MedPack,
        Kind::Explosive | Kind::Tool if is(&["repairtool"]) => Stance::RepairTool,
        Kind::Explosive | Kind::Tool if is(&["acetool", "detonator", "electronicskit", "uplink"]) => Stance::AceTool,
        Kind::Explosive | Kind::Tool if is(&["radarrevealer", "orbitalstriketool", "miningtool", "neutralizer"]) => Stance::Pistol,
        Kind::Explosive | Kind::Tool => Stance::MedPack,
        _ => Stance::Rifle,
    })
}

/// Les armes blanches ont la lame (ou la tête) sous la poignée, qui est à l'origine du modèle : elle
/// sortirait du bas du poing. Faux pour la lame de poing. `bottom` : bas du modèle (m).
fn blade_down(asset: &str, bottom: f32) -> bool {
    kind_of(asset) == Some(Kind::Melee) && bottom < -0.2
}

/// Met un personnage dans la tenue de l'arme qu'il a en main droite, sans toucher à ses clés, et la
/// retourne dans sa main si c'est un couteau. Faux si elle n'a pas de tenue (bras de MAX) ou si le
/// réseau n'a pas ses clips.
pub fn hold(scene: &mut Scene, who: u64, net: &Network, lowered: bool) -> bool {
    let Some(id) = scene.held(who, Some("R_WEAPON")).first().copied() else { return false };
    let Some(stance) = scene.actor(id).and_then(|w| stance_of(&w.asset)) else { return false };
    let Some(a) = scene.actor_mut(who) else { return false };
    let Some(pose) = stance.pose(net, &a.model.skeleton, !lowered) else { return false };
    a.anim.stance = pose;
    if let Some(w) = scene.actor_mut(id) {
        // (sauf si elle a déjà été placée à la main)
        let untouched = w.anim.root.is_empty() && w.anim.root_static == Transform::IDENTITY;
        if untouched && blade_down(&w.asset, w.model.bounds_min.y) {
            // autour de l'axe avant : le tranchant reste vers l'avant
            w.anim.root_static.rotation = Quat::from_rotation_z(PI);
        }
    }
    true
}

/// Une arme ou un outil du menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub asset: String,
    pub kind: Kind,
    /// `TR`, `NC`, `VS`, `NSO`, ou vide pour les armes communes
    pub faction: &'static str,
    /// nom du jeu, sinon tiré du fichier
    pub name: String,
    /// ce que c'est, quand le nom du jeu ne le dit pas : français et anglais
    gloss: Option<(&'static str, &'static str)>,
    /// le nom vient du fichier
    unnamed: bool,
    /// tout ce qu'on peut chercher, en minuscules et sans accents
    search: String,
}

impl Item {
    pub fn label(&self) -> String {
        match self.gloss {
            Some((fr, en)) if self.name.is_empty() => tr!(fr, en).to_string(),
            Some((fr, en)) => format!("{} ({})", self.name, tr!(fr, en)),
            None => self.name.clone(),
        }
    }

    /// Nom court, pour l'acteur de la scène.
    pub fn short(&self) -> String {
        if self.name.is_empty() {
            self.label()
        } else {
            self.name.split(" / ").next().unwrap_or_default().to_string()
        }
    }

    /// Tous les mots de `query` (voir [`fold`]) sont-ils dans ce qu'on peut chercher ?
    pub fn matches(&self, query: &str) -> bool {
        query.split_whitespace().all(|w| self.search.contains(w))
    }

    /// Un soldat de cette faction s'en sert-il dans le jeu ?
    pub fn suits(&self, faction: &str) -> bool {
        self.faction.is_empty() || self.faction == faction
    }
}

/// Minuscules sans accents ni soulignés : « Épée » se trouve en tapant « epee », et le nom d'un
/// fichier en le recopiant.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            '’' => '\'',
            '_' => ' ',
            c => c,
        })
        .collect()
}

/// Ce que sont les outils et explosifs dont le nom du jeu ne parle pas, ou change d'un objet à
/// l'autre : début du fichier, français, anglais, et si le nom du jeu est à écarter.
const GLOSSES: [(&str, &str, &str, bool); 19] = [
    ("common_acetool", "Outil de construction", "Construction tool", true),
    ("common_ammopack", "munitions", "ammo", false),
    ("common_holidaypack", "munitions, version de fête", "ammo, holiday version", false),
    ("common_healtool", "outil de soin", "heal tool", false),
    ("common_medicalapplicator", "trousse de soins", "first aid", false),
    ("common_repairtool", "outil de réparation", "repair tool", false),
    ("common_motionsensor", "détecteur de mouvement", "motion sensor", false),
    ("common_radarrevealer", "lance-fléchettes de reconnaissance", "recon dart launcher", false),
    ("common_shieldregen", "recharge de bouclier", "shield recharge", false),
    ("common_spawnbeacon", "balise de réapparition", "respawn beacon", false),
    ("common_springpad", "tremplin", "jump pad", false),
    ("common_miningtool", "outil de minage", "mining tool", false),
    ("common_orbitalstriketool", "Désignateur de frappe orbitale", "Orbital strike designator", true),
    ("common_remoteelectronicskit", "Boîtier électronique", "Electronics kit", true),
    ("common_commanduplinkdevice", "boîtier de commandement", "command device", false),
    ("common_c4charge", "Charge de C-4", "C-4 charge", true),
    ("common_detonator", "Détonateur de C-4", "C-4 detonator", true),
    ("common_mineboomer_detonator", "Détonateur de mine", "Mine detonator", true),
    ("common_mineboomer", "mine antichar", "anti-tank mine", false),
];

/// Modèles `Weapon_*` qui ne se tiennent pas : accessoires, projectiles, pièces de base, doublures.
const NOT_HELD: [&str; 15] = [
    "attachment",
    "_scope",
    "proxy",
    "nullparent",
    "implant",
    "turntable",
    "_clip",
    "projectile",
    "placement",
    "staticcollision",
    "constructionmodule",
    "ctfflag",
    "energycore",
    "_sphere",
    "impactexplosion",
];

/// Fins de nom du modèle tenu en main d'un objet qui a aussi un modèle posé.
const IN_HAND: [&str; 3] = ["_held", "_closed", "_nocollision"];

fn stem(asset: &str) -> &str {
    asset.rsplit_once('.').map_or(asset, |(s, _)| s)
}

/// Un modèle d'arme, d'outil ou d'accessoire du jeu ?
pub fn is_weapon_file(asset: &str) -> bool {
    asset.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("weapon_")) && asset.to_ascii_lowercase().ends_with(".adr")
}

fn is_held(asset: &str) -> bool {
    let l = asset.to_ascii_lowercase();
    is_weapon_file(asset) && !NOT_HELD.iter().any(|w| l.contains(w))
}

/// Noms d'essais, de plans de fabrication ou d'administration.
fn provisional(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    ["placeholder", "admin", "gm weapon", "schematic", "blueprint", "basesmash", "cert fountain", "pumpking", "bro-gun", "prototype"]
        .iter()
        .any(|w| l.contains(w))
        || l.split(|c: char| !c.is_alphanumeric()).any(|w| w == "test")
        || !l.contains(|c: char| c.is_alphabetic())
}

/// `name` est-il `base` avec une ou deux lettres de plus (« Annihilator-G », « AM7B ») ?
fn is_variant(base: &str, name: &str) -> bool {
    let (b, n): (Vec<char>, Vec<char>) = (base.chars().collect(), name.chars().collect());
    if !(b.len()..=b.len() + 2).contains(&n.len()) {
        return false;
    }
    let start = b.iter().zip(&n).take_while(|(x, y)| x == y).count();
    let end = b.iter().rev().zip(n.iter().rev()).take_while(|(x, y)| x == y).count();
    start + end >= b.len()
}

/// Faction d'un modèle : le premier mot de son nom qui en désigne une.
fn faction(asset: &str) -> &'static str {
    stem(asset).split('_').find_map(|w| ["TR", "NC", "VS", "NSO"].into_iter().find(|f| w.eq_ignore_ascii_case(f))).unwrap_or("")
}

/// Fichier sans `Weapon_` ni `Common` : `Weapon_TR_LMG008.adr` → `TR LMG008`.
fn file_label(asset: &str) -> String {
    stem(asset).split('_').skip(1).filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case("common")).collect::<Vec<_>>().join(" ")
}

/// Noms d'un modèle et sa sorte, d'après les objets qui l'utilisent. Les objets jamais sortis
/// (`CONTENT_ID` 99) ne comptent que s'il n'y en a pas d'autre.
fn official(asset: &str, items: &[&ItemName]) -> Option<(Kind, Vec<String>)> {
    let released = |i: &ItemName| i.content != 99;
    let real: Vec<&ItemName> = items.iter().copied().filter(|i| !provisional(&i.name)).collect();
    let any = real.iter().any(|i| released(i));
    let kept = || real.iter().copied().filter(|i| !any || released(i));
    // un même modèle peut servir à deux sortes d'objets (un couteau et sa version à lancer) : celle
    // que dit le fichier d'abord
    let by_file = Kind::from_file(asset);
    let kinds: Vec<Kind> = kept().filter_map(|i| Kind::from_category(i.category)).collect();
    let kind = by_file.filter(|k| k.is_max() || kinds.contains(k)).or(kinds.first().copied()).or(by_file)?;
    let mut names: Vec<String> = Vec::new();
    let first = kept().filter(|i| Kind::from_category(i.category) == Some(kind));
    let others = kept().filter(|i| Kind::from_category(i.category) != Some(kind));
    for i in first.chain(others) {
        let mut n = i.name.as_str();
        // rangs d'un outil : « Medical Applicator 1 » à « 6 »
        if matches!(kind, Kind::Tool | Kind::Explosive) {
            n = n.strip_suffix(|c: char| c.is_ascii_digit()).and_then(|s| s.strip_suffix(' ')).unwrap_or(n);
        }
        if !names.iter().any(|k| k == n) {
            names.push(n.to_string());
        }
    }
    (!names.is_empty()).then_some((kind, names))
}

/// Noms montrés dans une même entrée.
const SHOWN_NAMES: usize = 3;

/// Range les armes : `items` (table d'objets) et `actors` (acteurs connus par leur nom), pour les
/// modèles que `exists` trouve dans les archives.
fn catalog(items: &[ItemName], actors: &[String], exists: impl Fn(&str) -> bool) -> Vec<Item> {
    let mut by_model: HashMap<String, Vec<&ItemName>> = HashMap::new();
    let mut models: Vec<&str> = Vec::new();
    for i in items.iter().filter(|i| is_held(&i.model)) {
        let l = by_model.entry(i.model.to_ascii_lowercase()).or_default();
        if l.is_empty() && exists(&i.model) {
            models.push(&i.model);
        }
        l.push(i);
    }
    let known: HashSet<String> = models.iter().map(|m| m.to_ascii_lowercase()).collect();
    models.extend(actors.iter().filter(|a| is_held(a) && !known.contains(&a.to_ascii_lowercase())).map(String::as_str));

    let named = |asset: &str| official(asset, by_model.get(&asset.to_ascii_lowercase())?);
    // (0 : objet sorti, 1 : essai, 2 : sans objet)
    let rank = |asset: &str| match by_model.get(&asset.to_ascii_lowercase()) {
        Some(l) if l.iter().any(|i| i.content != 99 && !provisional(&i.name)) => 0,
        Some(_) => 1,
        None => 2,
    };
    // d'un objet posé et de sa version tenue en main, une seule reste : celle dont le jeu se sert
    let all: HashMap<String, &str> = models.iter().map(|m| (stem(m).to_ascii_lowercase(), *m)).collect();
    let mut doubles: HashSet<&str> = HashSet::new();
    for (file, held) in &all {
        let Some(placed) = IN_HAND.iter().find_map(|s| all.get(file.strip_suffix(s)?)) else { continue };
        doubles.insert(if rank(held) <= rank(placed) { placed } else { held });
    }

    let mut out: Vec<Item> = Vec::new();
    for asset in models.into_iter().filter(|m| !doubles.contains(m)) {
        let file = stem(asset);
        // sans objet à elle, une variante prend le nom de son modèle d'origine : « Repeater (Auraxium) »
        let variant = || {
            let (base, suffix) = file.rsplit_once('_')?;
            let (kind, names) = named(all.get(&base.to_ascii_lowercase())?)?;
            Some((kind, vec![format!("{} ({suffix})", names[0])]))
        };
        let (kind, names, unnamed) = match named(asset).or_else(variant) {
            Some((k, n)) => (k, n, false),
            None => match Kind::from_file(asset) {
                Some(k) => (k, vec![file_label(asset)], true),
                None => continue,
            },
        };
        let low = file.to_ascii_lowercase();
        let gloss = GLOSSES.iter().find(|g| low["weapon_".len()..].starts_with(g.0));
        let mut shown: Vec<&str> = Vec::new();
        for n in &names {
            if shown.len() < SHOWN_NAMES && !shown.iter().any(|s| is_variant(s, n)) {
                shown.push(n);
            }
        }
        let name = if gloss.is_some_and(|g| g.3) { String::new() } else { shown.join(" / ") };
        let (fr, en) = kind.names();
        let (gfr, gen) = gloss.map_or(("", ""), |g| (g.1, g.2));
        out.push(Item {
            search: fold(&format!("{} {} {fr} {en} {gfr} {gen}", names.join(" "), asset)),
            asset: asset.to_string(),
            kind,
            faction: faction(asset),
            name,
            gloss: gloss.map(|g| (g.1, g.2)),
            unnamed,
        });
    }
    // plusieurs modèles du même nom : le fichier les distingue, sauf celui dont les autres sont des
    // variantes (`C4Charge` pour `C4Charge03` et `C4Charge_Auraxium`)
    let mut same: HashMap<_, Vec<usize>> = HashMap::new();
    for (k, i) in out.iter().enumerate() {
        same.entry((i.kind, i.name.clone(), i.gloss)).or_default().push(k);
    }
    for group in same.values().filter(|g| g.len() > 1) {
        let files: Vec<String> = group.iter().map(|&k| stem(&out[k].asset).to_ascii_lowercase()).collect();
        for (&k, file) in group.iter().zip(&files) {
            if files.iter().all(|f| f.starts_with(file.as_str())) {
                continue;
            }
            let i = &mut out[k];
            let file = file_label(&i.asset);
            i.name = if i.name.is_empty() { file } else { format!("{} [{file}]", i.name) };
        }
    }
    out.sort_by_cached_key(|i| (i.kind, i.unnamed, fold(&i.name), i.asset.to_ascii_lowercase()));
    out
}

/// Lit les armes du jeu : `items`, les objets déjà lus dans sa table (rien si elle est illisible),
/// et ceux du second jeu, plus récent, dont les modèles manquent au premier.
pub fn load(gd: &GameData, items: &[ItemName], actors: &[String]) {
    let mut items: Vec<ItemName> = items.to_vec();
    if let Some(recent) = gd.recent() {
        match recent.item_names(is_held) {
            Ok(l) => items.extend(l.into_iter().filter(|i| !gd.index.contains(&i.model))),
            Err(e) => eprintln!("armes du jeu récent : {e:#}"),
        }
    }
    let exists = |m: &str| gd.index.contains(m) || gd.recent().is_some_and(|r| r.index.contains(m));
    *ITEMS.write().unwrap() = Some(Arc::new(catalog(&items, actors, exists)));
}

/// Armes et outils du jeu ouvert, triés par sorte puis par nom.
pub fn items() -> Arc<Vec<Item>> {
    ITEMS.read().unwrap().clone().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(model: &str, name: &str, category: u32, content: u32) -> ItemName {
        ItemName { model: format!("Weapon_{model}.adr"), name: name.into(), category, content }
    }

    fn list(items: &[ItemName], actors: &[&str]) -> Vec<Item> {
        let actors: Vec<String> = actors.iter().map(|a| format!("Weapon_{a}.adr")).collect();
        catalog(items, &actors, |m| !m.contains("Missing"))
    }

    fn get<'a>(l: &'a [Item], file: &str) -> Option<&'a Item> {
        l.iter().find(|i| i.asset == format!("Weapon_{file}.adr"))
    }

    #[test]
    fn names_and_kinds_come_from_the_item_table() {
        let l = list(
            &[
                item("NC_RocketLauncher001", "Vulture", 13, 99),
                item("NC_RocketLauncher001", "Shrike", 13, 1),
                item("NC_RocketLauncher001", "Hawk GD-68", 13, 1),
                item("NC_RocketLauncher001", "Phoenix - Laser Guided", 0, 99),
                item("Common_RocketLauncher_Annihilator", "NS Annihilator", 13, 1),
                item("Common_RocketLauncher_Annihilator", "NS Annihilator-G", 13, 1),
                item("Common_Sniper02", "NS-AM7 Archer", 224, 1),
                item("Common_Sniper02", "NS-AM7B Archer", 224, 1),
                // un fusil à pompe malgré son nom de fichier
                item("VS_AssaultRifle001", "Nova", 4, 1),
                item("VS_AssaultRifle001", "kmoyer - test gun", 0, 99),
                item("Common_Knife", "NSX Fujin", 17, 1),
                item("Common_Knife", "NS AutoBlade", 2, 1),
                item("Common_Missing", "Ghost", 7, 1),
                item("Common_Attachment_Reflex", "Reflex", 143, 1),
            ],
            &["VS_AssaultRifle001", "TR_LMG008", "Common_ProxyLMG", "Common_ArmorStation"],
        );
        let of = |f: &str| get(&l, f).map(|i| (i.kind, i.label()));
        assert_eq!(of("NC_RocketLauncher001"), Some((Kind::Launcher, "Shrike / Hawk GD-68".into())));
        assert_eq!(of("Common_RocketLauncher_Annihilator"), Some((Kind::Launcher, "NS Annihilator".into())));
        assert_eq!(of("Common_Sniper02"), Some((Kind::SniperRifle, "NS-AM7 Archer".into())));
        assert_eq!(of("VS_AssaultRifle001"), Some((Kind::Shotgun, "Nova".into())));
        assert_eq!(of("Common_Knife"), Some((Kind::Melee, "NS AutoBlade / NSX Fujin".into())));
        assert_eq!(of("TR_LMG008"), Some((Kind::MachineGun, "TR LMG008".into())));
        assert_eq!(l.len(), 6, "ni modèle absent, ni accessoire, ni doublure, ni fichier inconnu : {l:#?}");
        // rangées par sorte, les noms de fichiers en dernier
        assert!(l.windows(2).all(|w| w[0].kind <= w[1].kind));
        // on cherche par tous les noms, le fichier et la sorte, dans les deux langues
        let shrike = get(&l, "NC_RocketLauncher001").unwrap();
        for q in ["hawk", "nc rocketlauncher", "roquettes shrike", "rocket launchers"] {
            assert!(shrike.matches(&fold(q)), "{q}");
        }
        assert!(!shrike.matches("vulture") && !shrike.matches("hawk decimator"));
        assert_eq!(shrike.short(), "Shrike");
        assert!(shrike.suits("NC") && !shrike.suits("TR") && get(&l, "Common_Knife").unwrap().suits("TR"));
        assert_eq!(fold("Pistolets à Mèche"), "pistolets a meche");
    }

    #[test]
    fn one_entry_per_object_held_in_hand() {
        let l = list(
            &[
                item("Common_HealTool", "Medical Applicator 1", 139, 1),
                item("Common_HealTool", "Medical Applicator 2", 139, 1),
                item("Common_HealTool", "Test Heal Tool", 139, 99),
                item("Common_AceTool_Held", "Spitfire Auto-Turret", 139, 1),
                item("TR_HandGrenade001", "Frag Grenade", 17, 1),
                item("TR_HandGrenade001_Held", "Weighted Frag Grenade", 17, 99),
                item("NC_AF41HacksawLeft", "AF-41 Hacksaw", 10, 1),
                item("NC_AF41HacksawRight", "AF-41 Hacksaw", 22, 1),
                item("Common_IcePick01", "NS Icebreaker", 2, 1),
                item("Common_IcePick01_NC", "NS Icebreaker", 2, 1),
                item("TR_SMG001", "Armistice", 5, 1),
            ],
            &["Common_AceTool", "Common_HealTool", "TR_SMG001_Auraxium", "Common_C4Charge", "Common_C4Charge03"],
        );
        let label = |f: &str| get(&l, f).map(Item::label);
        assert_eq!(label("Common_HealTool").as_deref(), Some("Medical Applicator (outil de soin)"));
        // le modèle posé au sol cède la place à celui qu'on tient…
        assert_eq!((label("Common_AceTool"), label("Common_AceTool_Held").as_deref()), (None, Some("Outil de construction")));
        // … sauf quand c'est l'autre que le jeu met en main
        assert_eq!((label("TR_HandGrenade001").as_deref(), label("TR_HandGrenade001_Held")), (Some("Frag Grenade"), None));
        assert_eq!(get(&l, "NC_AF41HacksawLeft").map(|i| (i.kind, i.kind.hand())), Some((Kind::MaxLeft, "L_WEAPON")));
        assert_eq!(label("NC_AF41HacksawRight").as_deref(), Some("AF-41 Hacksaw"), "un bras de chaque côté : pas un doublon");
        assert_eq!(label("Common_IcePick01_NC").as_deref(), Some("NS Icebreaker [IcePick01 NC]"));
        assert_eq!(label("Common_IcePick01").as_deref(), Some("NS Icebreaker"));
        assert_eq!(get(&l, "Common_IcePick01_NC").map(|i| i.faction), Some("NC"));
        assert_eq!(label("TR_SMG001_Auraxium").as_deref(), Some("Armistice (Auraxium)"));
        assert_eq!(label("Common_C4Charge03").as_deref(), Some("C4Charge03 (Charge de C-4)"));
        assert_eq!(label("Common_C4Charge").as_deref(), Some("Charge de C-4"));
    }

    #[test]
    fn stances() {
        let of = |f: &str| stance_of(&format!("Weapon_{f}.adr"));
        assert_eq!(of("TR_AssaultRifle001"), Some(Stance::Rifle));
        assert_eq!(of("NC_PistolShotgun001"), Some(Stance::Pistol));
        assert_eq!(of("Common_RocketLauncher_Decimator"), Some(Stance::Shoulder));
        assert_eq!(of("TR_Knife"), Some(Stance::MedPack));
        assert_eq!(of("Common_RepairTool_003"), Some(Stance::RepairTool));
        assert_eq!(of("Common_AceTool_Held"), Some(Stance::AceTool));
        assert_eq!(of("Common_RadarRevealer"), Some(Stance::Pistol));
        assert_eq!(of("TR_MaxAntiInfantryLeft001"), None);
        assert_eq!(of("Common_ArmorStation"), None);
        assert_eq!(stance_of("Head_Male_Caucasian.adr"), None);
    }

    /// La lame sort du haut du poing ; une lame de poing et une grenade restent telles quelles.
    #[test]
    fn knives_point_up() {
        let down = |f: &str, bottom: f32| blade_down(&format!("Weapon_{f}.adr"), bottom);
        assert!(down("TR_Knife", -0.34) && down("TR_Axe01", -0.56));
        assert!(!down("Common_Knife_Fist", -0.09));
        assert!(!down("TR_HandGrenade001", -0.3) && !down("TR_AssaultRifle001", -0.3));
    }

    /// Toutes les armes du jeu installé, pour les relire (PS2_DIR, et PS2_RECENT pour le second jeu).
    /// `cargo test --release -- --ignored list_game_weapons --nocapture`
    #[test]
    #[ignore = "lit les fichiers du jeu (PS2_DIR)"]
    fn list_game_weapons() {
        let mut gd = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        gd.set_recent(std::env::var("PS2_RECENT").ok().as_ref().map(std::path::Path::new)).unwrap();
        gd.load_namelist(&forgelight::default_namelist_path(), &Default::default()).unwrap();
        load(&gd, &gd.item_names(is_weapon_file).unwrap(), &gd.index.names_with_ext("adr"));
        let l = items();
        assert!(l.len() > 200, "{}", l.len());
        let (body, max) = ("Armor_TR_Male_HeavyAssault_Base.adr", "Armor_TR_Male_Max_Look001.adr");
        let bones = |m: &str| gd.load_model(m).unwrap().skeleton.bones.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        let (body, max) = (bones(body), bones(max));
        let mut unreadable = Vec::new();
        for a in gd.index.names_with_ext("adr").iter().filter(|a| is_held(a) && !l.iter().any(|i| i.asset.eq_ignore_ascii_case(a))) {
            println!("écarté\t{a}");
        }
        for i in l.iter() {
            let fires = crate::gunfire::Weapon::of(&i.asset).is_some();
            println!("{:?}\t{}\t{}\t{}\t{:?}\t{}", i.kind, i.faction, i.label(), i.asset, stance_of(&i.asset), if fires { "tire" } else { "" });
            // (les pistolets et armes lourdes comptent des jouets et des lance-flammes)
            let gun = !matches!(i.kind, Kind::Pistol | Kind::Heavy | Kind::Melee | Kind::Grenade | Kind::Explosive | Kind::Tool) && !i.kind.is_max();
            assert!(fires || !gun, "{} ne tire pas", i.asset);
            assert!(if i.kind.is_max() { &max } else { &body }.iter().any(|b| b == i.kind.hand()));
            if let Err(e) = gd.load_model(&i.asset) {
                unreadable.push(format!("{} : {e:#}", i.asset));
            }
        }
        assert!(unreadable.is_empty(), "{unreadable:#?}");
    }

    /// Chaque tenue du jeu met l'arme devant le soldat et la main gauche dessus quand il la tient à
    /// deux mains.
    #[test]
    #[ignore = "lit les fichiers du jeu (PS2_DIR)"]
    fn stances_hold_the_weapon() {
        let gd = GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let net = gd.load_network(crate::walk::NETWORK).unwrap();
        for body in ["Armor_TR_Male_HeavyAssault_Base.adr", "Armor_VS_Female_HeavyAssault_Base.adr", "Armor_Common_Male_Skins_Base.adr"] {
            let m = gd.load_model(body).unwrap();
            let sk = &m.skeleton;
            let bone = |n: &str| sk.bones.iter().position(|b| b.name.eq_ignore_ascii_case(n)).unwrap();
            for s in [Stance::Rifle, Stance::Pistol, Stance::Shoulder, Stance::MedPack, Stance::RepairTool, Stance::AceTool] {
                for aim in [true, false] {
                    let pose = s.pose(&net, sk, aim).unwrap();
                    let pose: Vec<Transform> = pose.iter().zip(sk.rest_pose()).map(|(p, r)| p.unwrap_or(r)).collect();
                    let w = sk.world_matrices(&pose, glam::Mat4::IDENTITY);
                    let at = |n: &str| w[bone(n)].w_axis.truncate();
                    let (gun, left, feet) = (at("R_WEAPON"), at("L_WRIST"), at("L_ANKLE").y.min(at("R_ANKLE").y));
                    println!("{body} {s:?} en joue {aim} : arme {gun:.2}, main gauche à {:.2} m, chevilles {feet:.2}", gun.distance(left));
                    assert!(gun.z > 0.1 && (0.9..1.8).contains(&gun.y), "{body} {s:?} : {gun}");
                    assert!((0.0..0.2).contains(&feet), "{body} {s:?} : chevilles à {feet}");
                    if s.has_rest() {
                        assert!(gun.distance(left) < 0.6, "{body} {s:?} : main gauche à {}", gun.distance(left));
                    }
                }
            }
        }
    }
}
