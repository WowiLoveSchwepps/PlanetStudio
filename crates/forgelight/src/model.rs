//! Conversion d'un .dme en modèle prêt pour le rendu (sommets décodés, os globaux).

use crate::dme::{Dme, RawMesh};
use crate::hash::jenkins_upper;
use crate::materials::{ElemType, InputLayout, LayoutEntry, MaterialLibrary};
use crate::skeleton::Skeleton;
use anyhow::Result;
use glam::{Vec2, Vec3, Vec4};
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
    /// tangente (xyz) et sens de la binormale (w = ±1) ; w = 0 si le maillage n'a pas de repère tangent
    pub tangent: [f32; 4],
    /// 2e et 3e jeux d'UV (`Texcoord` 1 et 2) ; copies de `uv` s'ils sont absents
    pub uv1: [f32; 2],
    pub uv2: [f32; 2],
    /// couleur du sommet (`Color` 0, 0..1), gardée seulement sur les plantes, où elle porte le
    /// poids du balancement dans le vent (voir `sway_weights`) ; zéro ailleurs
    pub color: [f32; 4],
}

/// Matériaux rigides opaques dessinés par le shader `bump` du jeu (`Bump.efb`).
fn is_bump_rigid(definition: &str) -> bool {
    ["BumpRigid", "BumpRigidInstanced", "BumpRigidNoOcclusion"].iter().any(|d| definition.eq_ignore_ascii_case(d))
}

/// Emplacements de texture des matériaux de personnage : hash du paramètre dans le DMAT, identique
/// au `semanticHash` des alias de texture des `.adr`.
pub mod slot {
    pub const COLOR: u32 = -1_295_769_314i32 as u32;
    pub const NORMAL: u32 = 789_998_085;
    pub const SPECULAR: u32 = 67_211_600;
    /// choix du relief de détail (`_DS`) : la direction codée par RGB désigne une face de la
    /// cubemap [`DETAIL`], A dose l'effet
    pub const DETAIL_SELECT: u32 = 1_716_414_136;
    /// motifs de relief de détail : cubemap (`*_DN.dds`, `detail_cube.dds`) dont chaque face est
    /// un motif répété sur le 2e jeu d'UV (G et A : relief ; R : joints et arêtes)
    pub const DETAIL: u32 = -125_639_093i32 as u32;
    /// répétitions des motifs de [`DETAIL`] sur le 2e jeu d'UV (paramètre flottant : 40 sur les
    /// tenues et les véhicules, 6 sur un petit objet de décor)
    pub const DETAIL_REPEAT: u32 = -560_293_637i32 as u32;
    /// mêmes motifs pour le shader `bump` (salles des bases, mobilier) : cubemap répétée en UV0
    pub const BUMP_DETAIL: u32 = -1_856_785_929i32 as u32;
    /// dose du relief de [`BUMP_DETAIL`] (paramètre flottant : 0,6 dans les salles)
    pub const BUMP_DETAIL_DOSE: u32 = 0x5bd2_77a0;
    /// `Overlay2` : couleur superposée (`*_OC.dds`, `grey.dds` = sans effet), lue sur le 3e jeu
    /// d'UV et masquée par le canal B de la carte de relief (shader `Structure` du jeu) ; son
    /// alpha règle la rugosité
    pub const OVERLAY: u32 = -1_260_182_040i32 as u32;
    /// `TilingOverlay` : couleur superposée répétée sur le 2e jeu d'UV, masquée par le canal R
    /// de la carte de relief (structures) ; son alpha règle la rugosité
    pub const TILING_OVERLAY: u32 = 339_833_724;
    /// `StructureBlend` : couche B (couleur `DiffuseB`, `_S` `SpecB`, couleur superposée
    /// `TilingOverlayB`), posée selon l'orientation de la surface et le masque `BlendMask` (3e jeu
    /// d'UV). Réglages lus par leur nom (`Mesh::param`) : `TransitionWidth`, `ScaleB`…
    pub const DIFFUSE_B: u32 = -930_107_671i32 as u32;
    pub const SPEC_B: u32 = -117_089_512i32 as u32;
    pub const TILING_OVERLAY_B: u32 = 824_378_915;
    pub const BLEND_MASK: u32 = -1_662_952_723i32 as u32;
    /// `StructureTint` : dégradé de teinte (`TilingTint`, `_TT`), en UV0
    pub const TILING_TINT: u32 = -2_014_305_476i32 as u32;
    /// décalcomanie, lue en UV2
    pub const DECAL: u32 = -305_773_271i32 as u32;
    /// camouflage, lu en UV1 et masqué par le canal B de la carte de relief
    pub const CAMO: u32 = -1_880_953_979i32 as u32;
    /// masque de teinte de la flore du sol (`*_TM.dds`, blanc = teinté par la couleur de la
    /// plante, voir `forgelight::flora`)
    pub const TINT_MASK: u32 = 170_150_817;

    /// Eau (`Water2013.efb` : `SwampWater`, `StreamWater`, `Water`). Noms retrouvés par leur
    /// hash Jenkins. `BumpMap1` : rides (`water_ripple.dds`), relief DXT5nm répété et animé.
    pub const WATER_BUMP1: u32 = 1_092_061_151;
    /// `BumpMap2` : tourbillons (`water_twirl90.dds`), second relief animé
    pub const WATER_BUMP2: u32 = 1_949_429_259;
    /// `BumpMap3` : troisième relief de l'eau récente (`Water2019`, `Water2022` : `water_clouds.dds`)
    pub const WATER_BUMP3: u32 = 1_652_574_888;
    /// `Foam` : couleur de la mousse (`water_foam_algae_C.dds` : bulles des algues d'Hossin)
    pub const WATER_FOAM: u32 = 1_617_206_093;
    /// `FoamNormal` : relief des bulles (`water_foam_N.dds`)
    pub const WATER_FOAM_NORMAL: u32 = 60_282_692;
    /// `Overlay` : nappe d'algues des marais (`Hossin_Props_Water_Algae_OC.dds`) ; RGB couleur des
    /// algues, A eau libre (blanc) ou couverte (gris). Même nom, donc même emplacement, pour la
    /// couleur superposée des matériaux `TwoSided` (voir [`super::Mesh::two_sided_overlay`]) et de
    /// l'écorce des arbres (`Trunk`)
    pub const WATER_OVERLAY: u32 = -1_261_849_043i32 as u32;
    /// `OverlayNM` : relief des algues des marais (`Hossin_Props_Water_Algae_N.dds`)
    pub const WATER_OVERLAY_NM: u32 = 1_378_333_147;
    /// `AurLookup` : table de couleur des matériaux Auraxium (armures et armes
    /// `AuraxiumCharacter`, garnitures de véhicules `AuraxiumRigid`, `AuraxiumVehicle`… :
    /// `Auraxium_3.dds` TR, `Auraxium_2.dds` NC, `Auraxium_VS.dds`), lue selon le reflet de la vue. Ses réglages sont lus par leur nom
    /// (`Mesh::param`) : `Forward`, `auNoiseDriftSpeed`, `auMetallicMin`…
    pub const AUR_LOOKUP: u32 = -1_473_401_938i32 as u32;
    /// `Tint` (RGBA) : couleur de l'eau (olive sombre sur les marais)
    pub const WATER_TINT: u32 = -1_721_105_697i32 as u32;
    /// `Caustics` : caustiques sur le fond (`Caustics.dds` en mer, `water_caustic.dds` dans les
    /// rivières). Les réglages numériques de l'eau sont lus par leur nom (`Mesh::param`) :
    /// `WaterTiling`, `TexScrollU1`, `TexScrollV1`, `FoamDepthBias`, `FoamFallOff`,
    /// `FoamUVScale`, `Ambience`, `LightScattering`.
    pub const WATER_CAUSTICS: u32 = 392_516_915;
    /// `CausticsNM` : relief des caustiques (`Caustics_N.dds`), qui donne la réfraction
    pub const WATER_CAUSTICS_NM: u32 = 1_230_181_611;
    /// `HoloTexture` : motif des hologrammes (`Hex.dds`, `Common_Props_IFFDoor_hexpattern.dds`…),
    /// leur seule texture de couleur ; son alpha est un exposant de luminosité
    pub const HOLO: u32 = 668_925_675;
}

/// Paramètre de couleur (RGBA) des matériaux de champ de force : la couleur de faction d'un
/// bouclier, donnée par la palette de l'acteur (TR : rouge, NC : bleu, VS : violet).
pub const FORCEFIELD_COLOR: u32 = -1_823_134_255i32 as u32;

/// Texture de la distorsion des champs de force (`ForceFieldDistortion`) : valeur par défaut de
/// `DistortionTexture` dans l'effet du jeu (`TextureFile = noise`), absente des matériaux. C'est
/// aussi le bruit (`Noise`) de l'effet de l'eau `Water2013`, qui place les algues des marais.
pub const FORCEFIELD_DISTORTION_TEXTURE: &str = "noise.dds";
static FORCEFIELD_NOISE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| FORCEFIELD_DISTORTION_TEXTURE.to_string());

/// Hologrammes des personnages et des véhicules (voir [`Mesh::is_hologram`]).
fn is_hologram_material(definition: &str) -> bool {
    ["CharacterHologram", "VehicleHologram"].iter().any(|d| definition.eq_ignore_ascii_case(d))
}

fn is_forcefield_material(definition: &str) -> bool {
    let m = definition.to_ascii_lowercase();
    m.starts_with("forcefield") || m == "additiveglow"
}

/// Écosystème d'une tuile de terrain, pour le mélange au pixel près (réglages du `.zone`, lus par
/// le shader `Terrain5LayerLod` du jeu).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainEco {
    /// couche de la texture de détail (−1 : aucun ; numéro d'écosystème du `.zone` tant que les
    /// couches ne sont pas rangées)
    pub layer: i32,
    /// côté d'une répétition (m)
    pub size: f32,
    /// contraste du mélange avec les couches du dessous (`blendStrength`)
    pub blend_strength: f32,
    /// spéculaire min, max, brillance min, max (`specMinMax`)
    pub spec: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub material_definition: String,
    pub layout: String,
    /// textures du matériau (noms de fichiers)
    pub textures: Vec<String>,
    /// textures par emplacement du matériau : (hash du paramètre, nom). Le hash est le
    /// `semanticHash` des alias de texture des `.adr` (voir le module [`slot`]).
    pub texture_slots: Vec<(u32, String)>,
    /// texture de couleur choisie
    pub diffuse: Option<String>,
    /// carte de normales (`_N`, format DXT5nm : X dans A, Y dans G)
    pub normal_map: Option<String>,
    /// carte `_S` : R métal, G « glaze » (reflet des matières non métalliques), B émissif, A
    /// rugosité (lissé inversé), d'après la description de l'effet `Structure` du jeu
    pub specular: Option<String>,
    /// camouflage par défaut du matériau (emplacement [`slot::CAMO`]) ; `None` si le matériau
    /// n'accepte pas de camouflage
    pub camo: Option<String>,
    /// décalcomanie par défaut du matériau (emplacement [`slot::DECAL`]) ; `None` si le
    /// matériau n'en accepte pas
    pub decal: Option<String>,
    /// terrain : textures de détail répétées sur le sol (nom, côté d'une répétition en m), la
    /// première pour le sol, la seconde pour la roche des pentes
    pub terrain_detail: Vec<(String, f32)>,
    /// terrain : côtés du quart où le voisin a un autre détail (ou n'en a pas) ; le détail s'y
    /// estompe pour ne pas dessiner le bord. Bits : 1 = x min, 2 = x max, 4 = z min, 8 = z max.
    pub terrain_edges: u8,
    /// terrain : carte de mélange des écosystèmes du quart (128 px, 2 × 2 tuiles de 64 m ; R, V,
    /// B, A : présence des écosystèmes 1 à 4 de chaque tuile, peints l'un sur l'autre par-dessus
    /// l'écosystème 0)
    pub terrain_blend: Option<String>,
    /// terrain : écosystèmes de chaque tuile du quart (4 tuiles × 5 : la tuile (ligne x, colonne
    /// z) en `(ligne * 2 + colonne) * 5`)
    pub terrain_ecos: Vec<TerrainEco>,
    /// terrain : tableaux des textures de détail des écosystèmes (couleur, relief)
    pub terrain_layers: Option<[String; 2]>,
    /// couleur du matériau (paramètre [`FORCEFIELD_COLOR`]), pour les champs de force
    pub color: Option<[f32; 4]>,
    /// répétitions du détail sur le 2e jeu d'UV (paramètre [`slot::DETAIL_REPEAT`], 1 sans lui)
    pub detail_repeat: f32,
    /// eau : couleur (paramètre [`slot::WATER_TINT`])
    pub water_tint: Option<[f32; 4]>,
    /// chenilles (`TankTread`) : défilement de la texture (UV0, en u) par mètre parcouru le long
    /// de l'axe +z du modèle, voir [`tread_rate`] ; 0 pour les autres matériaux
    pub tread: f32,
    /// champs de force, hologrammes, bandes `Glow`, eau, Auraxium, brouillard au sol, structures,
    /// flore du sol et feuillages : paramètres numériques
    /// du matériau, palette de l'acteur comprise
    /// (`jenkins` du nom, valeurs ; les entiers gardent leurs bits)
    pub params: Vec<(u32, Vec<f32>)>,
}

impl Mesh {
    /// Textures utilisées par le rendu (couleur, relief, spéculaire, camouflage et
    /// décalcomanie par défaut).
    pub fn render_textures(&self) -> impl Iterator<Item = &String> {
        [&self.diffuse, &self.normal_map, &self.specular, &self.camo, &self.decal]
            .into_iter()
            .flatten()
            .chain(self.terrain_detail.iter().map(|d| &d.0))
            .chain([slot::DETAIL_SELECT, slot::DETAIL, slot::OVERLAY, slot::TINT_MASK].into_iter().filter_map(|s| self.slot_texture(s)))
            .chain(self.slot_texture(slot::BUMP_DETAIL).filter(|_| self.bump_detail().is_some()))
            .chain(self.two_sided_overlay())
            .chain(self.water_textures())
            .chain(self.aur_lookup())
            .chain(self.structure_textures())
            .chain(self.glow_textures().into_iter().flatten())
            .chain((self.is_hologram() || self.is_forcefield() && !self.material_definition.eq_ignore_ascii_case("AdditiveGlow") || self.is_swamp_water()).then(|| &*FORCEFIELD_NOISE))
    }

    /// Eau des marais (`SwampWater`, technique `Swamp` de l'effet `Water2013`).
    pub fn is_swamp_water(&self) -> bool {
        self.material_definition.eq_ignore_ascii_case("SwampWater")
    }

    /// Shader de structure du jeu que suit ce matériau : 1 pour `Structure` (`structure.efb` :
    /// `Structure`, `StructureNoOcclusion`, `StructureInstanced`), 2 pour `StructureBlend`
    /// (`structureblend.efb`, et sa version instanciée), 3 pour `StructureTint`, 4 pour
    /// `StructureSnow`, 5 pour l'écorce des arbres (`Trunk`, `trunk.efb` : même relief de détail et
    /// même couleur superposée que `Structure`), 0 sinon.
    pub fn structure_kind(&self) -> u8 {
        match self.material_definition.to_ascii_lowercase().as_str() {
            "structure" | "structurenoocclusion" | "structureinstanced" => 1,
            "structureblend" | "structureblendinstanced" => 2,
            "structuretint" => 3,
            "structuresnow" => 4,
            "trunk" | "trunkinstanced" => 5,
            _ => 0,
        }
    }

    /// Structures : couleurs superposées et couche B de `StructureBlend` (voir [`slot`]).
    pub fn structure_textures(&self) -> impl Iterator<Item = &String> {
        let slots: &[u32] = match self.structure_kind() {
            1 | 4 => &[slot::TILING_OVERLAY],
            2 => &[slot::TILING_OVERLAY, slot::DIFFUSE_B, slot::SPEC_B, slot::BLEND_MASK],
            3 => &[slot::TILING_OVERLAY, slot::TILING_TINT],
            5 => &[slot::WATER_OVERLAY],
            _ => &[],
        };
        slots.iter().filter_map(|s| self.slot_texture(*s))
    }

    /// Armure Auraxium : sa table de couleur (`AurLookup`), sur les matériaux `Auraxium*`.
    pub fn aur_lookup(&self) -> Option<&String> {
        self.is_auraxium().then(|| self.slot_texture(slot::AUR_LOOKUP)).flatten()
    }

    /// Matériau Auraxium : armures et armes (`AuraxiumCharacter`, `AuraxiumCharacterRigid`, effet
    /// `Character.efb`), garnitures de véhicules (`AuraxiumRigid`, `AuraxiumSkinned` : effet
    /// `Auraxium.efb` ; `AuraxiumVehicle`, `AuraxiumVehicleRigid` : `Vehicle.efb`).
    pub fn is_auraxium(&self) -> bool {
        self.material_definition.to_ascii_lowercase().starts_with("auraxium")
    }

    /// Eau : textures de ses emplacements (rides, tourbillons, mousse, algues), sans les
    /// remplissages (`grey.dds`, couleurs unies).
    pub fn water_textures(&self) -> impl Iterator<Item = &String> {
        let water = self.material_definition.to_ascii_lowercase().contains("water");
        [slot::WATER_BUMP1, slot::WATER_BUMP2, slot::WATER_BUMP3, slot::WATER_FOAM, slot::WATER_FOAM_NORMAL, slot::WATER_OVERLAY, slot::WATER_OVERLAY_NM, slot::WATER_CAUSTICS, slot::WATER_CAUSTICS_NM]
            .into_iter()
            .filter(move |_| water)
            .filter_map(|s| self.water_slot(s))
    }

    /// Texture d'un emplacement de l'eau, sauf remplissage (`grey.dds`, `medium_slate_blue.dds`…).
    pub fn water_slot(&self, slot: u32) -> Option<&String> {
        self.slot_texture(slot).filter(|t| {
            let t = t.to_ascii_lowercase();
            t != "grey.dds" && !t.contains("slate_blue") && !t.contains("_bark_")
        })
    }

    /// Relief de détail d'un matériau rigide du shader `bump` du jeu (salles des bases, mobilier) :
    /// sa cubemap de motifs et sa dose. `None` pour les autres matériaux, ou sans relief de détail.
    pub fn bump_detail(&self) -> Option<(&str, f32)> {
        let cube = self.slot_texture(slot::BUMP_DETAIL).filter(|_| is_bump_rigid(&self.material_definition))?;
        let (_, dose) = self.params.iter().find(|(k, _)| *k == slot::BUMP_DETAIL_DOSE)?;
        let dose = dose.first().copied().filter(|k| (0.0..=16.0).contains(k))?;
        Some((cube, dose))
    }

    /// Tôle ajourée et marquages (`TwoSided` et ses variantes) : caillebotis des passerelles, bandes
    /// des pistes. Le shader du jeu les découpe par l'alpha de leur couleur ; aucun de ces matériaux
    /// ne règle de relief de détail, que le shader laisse alors à zéro.
    pub fn is_two_sided(&self) -> bool {
        self.material_definition.get(..8).is_some_and(|d| d.eq_ignore_ascii_case("TwoSided"))
    }

    /// Couleur superposée d'un matériau [`Self::is_two_sided`], sur le 2e jeu d'UV et sans masque.
    pub fn two_sided_overlay(&self) -> Option<&String> {
        self.slot_texture(slot::WATER_OVERLAY).filter(|_| self.is_two_sided())
    }

    /// Paramètre numérique du matériau (voir [`Self::params`]).
    pub fn param(&self, name: &str) -> Option<&[f32]> {
        let h = crate::hash::jenkins(name.as_bytes());
        self.params.iter().find(|(k, _)| *k == h).map(|(_, v)| v.as_slice())
    }

    /// Texture d'un emplacement du matériau.
    pub fn slot_texture(&self, slot: u32) -> Option<&String> {
        self.texture_slots.iter().find(|(k, _)| *k == slot).map(|(_, t)| t)
    }

    /// Champ de force (boucliers, portes IFF) : surface translucide et lumineuse. Le bouclier du
    /// stand de tir de la VR (`AdditiveGlow`, couleur `blue.dds` unie et motifs de balayage) en
    /// est un aussi : peint de sa couleur, il couvrait le stand d'un voile bleu opaque.
    pub fn is_forcefield(&self) -> bool {
        is_forcefield_material(&self.material_definition)
    }

    /// Hologramme (`CharacterHologram`, `VehicleHologram`) : plaques des armures « Hardlight » et
    /// « Holographic », visières, lames des couteaux holographiques… Surface sans éclairage dont le
    /// motif [`slot::HOLO`] luit et voile ce qui est derrière. Les écrans du décor (`BumpRigidHologram*`) suivent
    /// un shader voisin, mais n'en sont pas ici.
    pub fn is_hologram(&self) -> bool {
        is_hologram_material(&self.material_definition)
    }

    /// Bandes lumineuses `Glow` (portails de distorsion, arbres corrompus d'Esamir) : surface opaque
    /// à trois textures défilantes.
    pub fn is_glow(&self) -> bool {
        self.material_definition.eq_ignore_ascii_case("Glow")
    }

    /// Textures `Color1` à `Color3` des matériaux `AdditiveGlow` (celle du maillage à défaut) et
    /// `Glow`.
    pub fn glow_textures(&self) -> [Option<&String>; 3] {
        let additive = self.material_definition.eq_ignore_ascii_case("AdditiveGlow");
        ["Color1", "Color2", "Color3"].map(|n| {
            self.slot_texture(crate::hash::jenkins(n.as_bytes()))
                .or(self.diffuse.as_ref().filter(|_| additive))
                .filter(|_| additive || self.is_glow())
        })
    }

    pub fn accepts_decal(&self) -> bool {
        self.decal.is_some()
    }

    /// Le camouflage a besoin de son emplacement et de la carte de relief, dont le canal B
    /// sert de masque. Un emplacement qui ne contient que `norm.dds` (relief plat, texture de
    /// remplissage) ne prend pas de camouflage : c'est le cas des combinaisons d'infiltrateur
    /// TR, VS et NSO, dont le canal B ne suit pas les pièces de la tenue (le motif tomberait en
    /// taches découpées au hasard).
    pub fn accepts_camo(&self) -> bool {
        self.camo.as_deref().is_some_and(|c| !is_placeholder_texture(c)) && self.normal_map.is_some()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub name: String,
    pub meshes: Vec<Mesh>,
    pub skeleton: Skeleton,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub warnings: Vec<String>,
    /// emplacement d'équipement de l'acteur (.adr `EquipType`), ex. `CustomizationHead` pour une tête
    pub equip_slot: Option<String>,
    /// emplacements qu'il masque quand il est porté (.adr `CoveredSlots`)
    pub covered_slots: Vec<String>,
    /// effets composites de l'acteur (.adr `EffectList`), ex. `EFX_PlantBulbs_1`
    pub effects: Vec<String>,
    /// matière de l'objet (.adr `MaterialType`), ex. `ROCKGREY`
    pub material: Option<String>,
}

/// Tangente ou binormale d'un sommet : octets de 0 à 1, à ramener entre −1 et 1, ou nombres décimaux
/// déjà signés (`Float3` : flore du sol, `BumpSkin`).
fn frame_vector(ty: ElemType, v: Vec4) -> Vec3 {
    if ty == ElemType::Float3 { v.truncate() } else { v.truncate() * 2.0 - 1.0 }
}

fn read_elem(ty: ElemType, b: &[u8]) -> Vec4 {
    let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let h = |o: usize| half::f16::from_le_bytes([b[o], b[o + 1]]).to_f32();
    let s = |o: usize| i16::from_le_bytes([b[o], b[o + 1]]) as f32;
    match ty {
        ElemType::Float1 => Vec4::new(f(0), 0.0, 0.0, 1.0),
        ElemType::Float2 => Vec4::new(f(0), f(4), 0.0, 1.0),
        ElemType::Float3 => Vec4::new(f(0), f(4), f(8), 1.0),
        ElemType::Float4 => Vec4::new(f(0), f(4), f(8), f(12)),
        ElemType::Half2 => Vec4::new(h(0), h(2), 0.0, 1.0),
        ElemType::Half4 => Vec4::new(h(0), h(2), h(4), h(6)),
        ElemType::UByte4N => Vec4::new(b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32) / 255.0,
        ElemType::UByte4 | ElemType::D3dColor => Vec4::new(b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32),
        ElemType::Short2 => Vec4::new(s(0) / 32767.0, s(2) / 32767.0, 0.0, 1.0),
        ElemType::Short4 => Vec4::new(s(0), s(2), s(4), s(6)) / 32767.0,
        ElemType::Unknown => Vec4::ZERO,
    }
}

/// Devine une disposition si la définition de matériau est inconnue.
fn guess_layout(mesh: &RawMesh) -> InputLayout {
    let e = |stream, ty, usage: &str, ui| LayoutEntry { stream, ty, usage: usage.into(), usage_index: ui };
    let strides: Vec<usize> = mesh.streams.iter().map(|s| s.stride).collect();
    let mut entries = vec![e(0, ElemType::Float3, "Position", 0)];
    if strides.first() == Some(&20) {
        entries.push(e(0, ElemType::UByte4N, "BlendWeight", 0));
        entries.push(e(0, ElemType::D3dColor, "BlendIndices", 0));
    }
    if strides.len() > 1 {
        entries.push(e(1, ElemType::UByte4N, "Tangent", 0));
        entries.push(e(1, ElemType::UByte4N, "Binormal", 0));
        entries.push(e(1, ElemType::Half2, "Texcoord", 0));
    }
    InputLayout { name: "(devinée)".into(), entries }
}

/// Texture de remplissage mise dans un emplacement inutilisé (`norm.dds` : relief plat, 32 px).
pub fn is_placeholder_texture(name: &str) -> bool {
    name.eq_ignore_ascii_case("norm.dds")
}

/// Choisit la texture de couleur parmi les textures d'un matériau. Les textures de remplissage
/// ne sont jamais la couleur : l'écran de `Common_Props_CommunicationsRoom_Monitor`
/// (`BumpRigidHologram2SidedBlend`) liste `norm.dds` avant son atlas d'écrans, et s'affichait
/// en aplat blanc.
fn pick_diffuse(textures: &[String]) -> Option<String> {
    let lower: Vec<String> = textures.iter().map(|t| t.to_ascii_lowercase()).collect();
    for suf in ["_c.dds", "_d.dds", "_diffuse.dds", "_color.dds"] {
        if let Some(i) = lower.iter().position(|t| t.ends_with(suf)) {
            return Some(textures[i].clone());
        }
    }
    let bad = ["_n.dds", "_s.dds", "_ds.dds", "_nrm.dds", "tint_", "_m.dds", "_e.dds"];
    textures
        .iter()
        .zip(&lower)
        .find(|(t, l)| !is_placeholder_texture(t) && !bad.iter().any(|b| l.contains(b)))
        .map(|(t, _)| t.clone())
}

/// Donne une normale aux sommets qui n'en ont pas (nulle ou invalide dans le fichier) : celle des
/// triangles qui les utilisent, ou la verticale. Un triangle de `Hossin_Props_BlueBulbTrees_Large01`
/// a ses trois normales à zéro : normalisées dans le shader, elles donnaient un pixel NaN que le
/// bloom étalait en grand carré noir.
fn repair_normals(vertices: &mut [Vertex], indices: &[u32]) {
    let bad = |v: &Vertex| {
        let n = Vec3::from(v.normal);
        !n.is_finite() || n.length_squared() < 1e-8
    };
    if !vertices.iter().any(bad) {
        return;
    }
    let mut sum = vec![Vec3::ZERO; vertices.len()];
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
        let (Some(pa), Some(pb), Some(pc)) = (vertices.get(a), vertices.get(b), vertices.get(c)) else { continue };
        let [pa, pb, pc] = [pa, pb, pc].map(|v| Vec3::from(v.position));
        // (aire comprise : les grands triangles comptent plus)
        let f = (pb - pa).cross(pc - pa);
        if f.is_finite() {
            for i in [a, b, c] {
                sum[i] += f;
            }
        }
    }
    for (v, s) in vertices.iter_mut().zip(sum) {
        if bad(v) {
            v.normal = s.try_normalize().unwrap_or(Vec3::Y).to_array();
            // la tangente, orthogonalisée contre l'ancienne normale nulle, n'a plus de sens
            v.tangent = [0.0; 4];
        }
    }
}

/// Défilement des chenilles (`TankTread`) : de combien la texture glisse en u (UV0) quand le
/// véhicule avance d'un mètre le long de l'axe +z du modèle.
///
/// Le shader du jeu (`TankTread.efb`) décale u de `dot(UVsPerMeter0..3 × g_MetersPerSecond,
/// couleur du sommet)` : la couleur (la même sur toute la chenille) choisit les canaux, le moteur
/// remplit `g_MetersPerSecond` en jeu (le matériau ne donne que (1, 1, 1, 1)) et ce qu'il y met
/// n'est pas connu : `UVsPerMeter` vaut 0,2 sur le Prowler, le Lightning et le Colossus et 0,75 sur
/// le Vanguard, alors que leurs chenilles déroulent 0,29, 0,76, 0,44 et 0,35 UV par mètre. Pour
/// qu'elles ne patinent pas, le taux est mesuré sur le brin du bas (celui qui touche le sol) : le
/// rapport médian du/dz de ses arêtes, positif quand u croît vers l'avant (+z). Une chenille sans
/// brin du bas lisible garde la formule du jeu avec `g_MetersPerSecond` à 1.
pub fn tread_rate(vertices: &[Vertex], indices: &[u32], mat: Option<&crate::dme::DmatMaterial>) -> f32 {
    let (lo, hi) = vertices.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v.position[1]), hi.max(v.position[1])));
    let band = lo + (hi - lo) * 0.12;
    let mut r: Vec<f32> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
        .filter_map(|(a, b)| {
            let (a, b) = (vertices.get(a as usize)?, vertices.get(b as usize)?);
            let dz = b.position[2] - a.position[2];
            let du = b.uv[0] - a.uv[0];
            // arêtes du brin du bas, le long de la chenille, sans la couture de la texture
            (a.position[1] <= band && b.position[1] <= band && dz.abs() > 0.05 && du.abs() < 0.5).then_some(du / dz)
        })
        .collect();
    if r.len() >= 4 {
        r.sort_by(f32::total_cmp);
        return r[r.len() / 2];
    }
    let param = |n: &str| {
        let h = crate::hash::jenkins(n.as_bytes());
        mat.and_then(|m| m.params.iter().find(|p| p.name_hash == h && p.data.len() == 4)).map_or(0.0, |p| f32::from_le_bytes(p.data[..4].try_into().unwrap()))
    };
    let n = vertices.len().max(1) as f32;
    (0..4).map(|k| param(&format!("UVsPerMeter{k}")) * vertices.iter().map(|v| v.color[k]).sum::<f32>() / n).sum()
}

/// Poids du balancement dans le vent (`Vertex::color`), réservés aux plantes. Les feuillages
/// (`Foliage*`) et les troncs (`Trunk*`, dont les ombres passent par `sway_depth.efb` dans le jeu)
/// le portent dans la couleur des sommets, la même valeur en R, V et B : 0 au pied d'un tronc,
/// jusqu'à 0,2 en haut, 0,2 à 0,4 dans la couronne d'un arbre, 0 à 0,13 vers le bord d'un buisson.
/// Les herbes de la flore du sol (`FloraModel`) n'ont pas de couleur : leur poids suit la
/// hauteur (nul au pied, [`FLORA_SWAY`] au sommet, en carré pour que la tige plie vers le haut).
/// Les autres matériaux n'en ont pas (la couleur de leurs sommets sert à autre chose).
fn sway_weights(vertices: &mut [Vertex], material: &str) {
    let m = material.to_ascii_lowercase();
    if m.starts_with("foliage") || m.starts_with("trunk") {
        return;
    }
    if m.starts_with("floramodel") {
        let top = vertices.iter().map(|v| v.position[1]).fold(0.0f32, f32::max);
        for v in vertices.iter_mut() {
            let h = (v.position[1] / top.max(1e-3)).clamp(0.0, 1.0);
            v.color = [FLORA_SWAY * h * h; 4];
        }
        return;
    }
    for v in vertices.iter_mut() {
        v.color = [0.0; 4];
    }
}

/// Poids du balancement au sommet d'une herbe de la flore du sol (celui du bord des buissons).
const FLORA_SWAY: f32 = 0.12;

fn pick_normal(textures: &[String]) -> Option<String> {
    textures.iter().find(|t| t.to_ascii_lowercase().ends_with("_n.dds")).cloned()
}

fn pick_specular(textures: &[String]) -> Option<String> {
    textures.iter().find(|t| t.to_ascii_lowercase().ends_with("_s.dds")).cloned()
}

impl Model {
    pub fn from_dme(name: &str, dme: &Dme, lib: &MaterialLibrary) -> Result<Self> {
        let mut warnings = Vec::new();
        let skeleton = Skeleton::from_dme(dme);
        let tex_by_hash: HashMap<u32, &String> =
            dme.texture_names.iter().map(|t| (jenkins_upper(t), t)).collect();

        let mut meshes = Vec::new();
        for (mi, raw) in dme.meshes.iter().enumerate() {
            let mat = dme.materials.get(mi);
            let def_hash = mat.map(|m| m.definition_hash).unwrap_or(0);
            let def_name = lib.defs.get(&def_hash).map(|d| d.name.clone()).unwrap_or_else(|| format!("{def_hash:08X}"));
            let mut layout = lib.layout_for(def_hash).cloned();
            // vérifie la cohérence des tailles de flux
            if let Some(l) = &layout {
                // certaines données ont des octets en plus en fin de sommet : on tolère
                let ok = raw.streams.iter().enumerate().all(|(s, st)| l.stream_stride(s) <= st.stride);
                if !ok {
                    warnings.push(format!(
                        "mesh {mi}: disposition {} incohérente avec les flux {:?}",
                        l.name,
                        raw.streams.iter().map(|s| s.stride).collect::<Vec<_>>()
                    ));
                    layout = None;
                }
            }
            let layout = layout.unwrap_or_else(|| guess_layout(raw));

            // offsets de chaque élément dans son flux
            let mut offs = vec![0usize; raw.streams.len().max(1)];
            let mut elems = Vec::new();
            for e in &layout.entries {
                if e.stream < raw.streams.len() {
                    elems.push((e, offs[e.stream]));
                    offs[e.stream] += e.ty.size();
                }
            }

            // table palette -> os global, par draw call
            let draws: Vec<_> = dme
                .draw_calls
                .iter()
                .skip(raw.draw_offset as usize)
                .take(raw.draw_count as usize)
                .collect();

            let mut vertices: Vec<Vertex> = Vec::with_capacity(raw.vertex_count);
            let mut raw_idx: Vec<Option<[u32; 4]>> = Vec::with_capacity(raw.vertex_count);
            let mut has_weights = false;
            for v in 0..raw.vertex_count {
                let mut pos = Vec3::ZERO;
                let mut normal: Option<Vec3> = None;
                let mut tangent: Option<Vec3> = None;
                // sens du repère (W de la tangente, −1 ou 1) : textures posées en miroir
                let mut mirror = -1.0;
                let mut binormal: Option<Vec3> = None;
                let mut uv = Vec2::ZERO;
                let mut uv1: Option<Vec2> = None;
                let mut uv2: Option<Vec2> = None;
                let mut color = Vec4::ZERO;
                let mut weights = Vec4::new(1.0, 0.0, 0.0, 0.0);
                let mut idx = [0u32; 4];
                let mut got_idx = false;
                for (e, off) in &elems {
                    let st = &raw.streams[e.stream];
                    let b = &st.data[v * st.stride + off..];
                    let val = read_elem(e.ty, b);
                    match (e.usage.as_str(), e.usage_index) {
                        ("Position", 0) => pos = val.truncate(),
                        ("Normal", 0) => {
                            normal = Some(if e.ty == ElemType::UByte4N { val.truncate() * 2.0 - 1.0 } else { val.truncate() })
                        }
                        ("Tangent", 0) => {
                            tangent = Some(frame_vector(e.ty, val));
                            mirror = if val.w < 0.5 { -1.0 } else { 1.0 };
                        }
                        ("Binormal", 0) => binormal = Some(frame_vector(e.ty, val)),
                        ("Texcoord", 0) => uv = Vec2::new(val.x, val.y),
                        ("Texcoord", 1) => uv1 = Some(Vec2::new(val.x, val.y)),
                        ("Texcoord", 2) => uv2 = Some(Vec2::new(val.x, val.y)),
                        ("Color", 0) => color = if e.ty == ElemType::D3dColor { val / 255.0 } else { val },
                        ("BlendWeight", 0) => {
                            weights = val;
                            has_weights = true;
                        }
                        ("BlendIndices", 0) => {
                            idx = [val.x as u32, val.y as u32, val.z as u32, val.w as u32];
                            got_idx = true;
                        }
                        _ => {}
                    }
                }
                // normale absente : tangente × binormale × ce sens, comme les shaders du jeu. Sans lui, une
                // face en miroir a sa normale à l'envers (la neige de `StructureBlend` se pose dessous).
                let n = normal
                    .unwrap_or_else(|| tangent.unwrap_or(Vec3::X).cross(binormal.unwrap_or(Vec3::Y)) * mirror)
                    .normalize_or_zero();
                // repère tangent : tangente orthogonalisée + sens de la binormale
                let tangent4 = match (tangent, binormal) {
                    (Some(t), Some(b)) => {
                        let t = (t - n * n.dot(t)).normalize_or_zero();
                        let w = if n.cross(t).dot(b) < 0.0 { -1.0 } else { 1.0 };
                        if t == Vec3::ZERO { [0.0; 4] } else { [t.x, t.y, t.z, w] }
                    }
                    _ => [0.0; 4],
                };

                let wsum = weights.x + weights.y + weights.z + weights.w;
                if !has_weights || wsum <= 0.0 {
                    weights = Vec4::new(1.0, 0.0, 0.0, 0.0);
                } else {
                    weights /= wsum;
                }
                raw_idx.push(got_idx.then_some(idx));
                vertices.push(Vertex {
                    position: pos.to_array(),
                    normal: n.to_array(),
                    uv: uv.to_array(),
                    joints: [0; 4],
                    weights: weights.to_array(),
                    tangent: tangent4,
                    uv1: uv1.unwrap_or(uv).to_array(),
                    uv2: uv2.unwrap_or(uv).to_array(),
                    color: color.to_array(),
                });
            }

            repair_normals(&mut vertices, &raw.indices);
            // avant `sway_weights`, qui efface la couleur des sommets dont les chenilles se servent
            let tread = if def_name.eq_ignore_ascii_case("TankTread") { tread_rate(&vertices, &raw.indices, mat) } else { 0.0 };
            sway_weights(&mut vertices, &def_name);

            // indices de palette -> indices d'os globaux, draw call par draw call
            if !skeleton.bones.is_empty() {
                for d in &draws {
                    let map = &dme.bone_map[(d.bone_start as usize).min(dme.bone_map.len())
                        ..((d.bone_start + d.bone_count) as usize).min(dme.bone_map.len())];
                    let range = (d.vertex_offset as usize).min(vertices.len())
                        ..((d.vertex_offset + d.vertex_count) as usize).min(vertices.len());
                    let by_palette = palette_indexed(map, range.clone().filter_map(|v| raw_idx[v].map(|i| (i, vertices[v].weights))));
                    for v in range {
                        vertices[v].joints = match raw_idx[v] {
                            Some(idx) => idx.map(|i| {
                                let e = if by_palette { map.iter().find(|m| m.palette as u32 == i) } else { map.get(i as usize) };
                                e.map(|m| m.global as u32).unwrap_or(0)
                            }),
                            // mesh rigide : attaché au premier os du draw call
                            None => [map.first().map(|m| m.global as u32).unwrap_or(0), 0, 0, 0],
                        };
                    }
                }
            }

            let texture_slots: Vec<(u32, String)> = mat
                .map(|m| {
                    m.texture_hashes()
                        .iter()
                        .filter_map(|(slot, h)| tex_by_hash.get(h).map(|s| (*slot, s.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            let textures: Vec<String> = texture_slots.iter().map(|(_, t)| t.clone()).collect();
            let textures = if textures.is_empty() { dme.texture_names.clone() } else { textures };
            // l'emplacement du matériau prime : sur les décors, la liste contient aussi des
            // textures de détail (`Shared_*_C.dds`) qui ne sont pas la couleur de base
            let in_slot = |s: u32| texture_slots.iter().find(|(k, _)| *k == s).map(|(_, t)| t.clone());
            let forcefield = is_forcefield_material(&def_name);
            let def_holo = is_hologram_material(&def_name);
            let def_glow = def_name.eq_ignore_ascii_case("Glow");
            let def_water = def_name.to_ascii_lowercase().contains("water");
            let def_aur = def_name.to_ascii_lowercase().starts_with("auraxium");
            let def_fog = def_name.eq_ignore_ascii_case("GroundFog");
            let def_structure = ["structure", "trunk"].iter().any(|d| def_name.to_ascii_lowercase().starts_with(d));
            let def_bump = is_bump_rigid(&def_name);
            let def_flora = def_name.to_ascii_lowercase().starts_with("floramodel");
            let def_foliage = def_name.to_ascii_lowercase().starts_with("foliage");
            meshes.push(Mesh {
                vertices,
                indices: raw.indices.clone(),
                material_definition: def_name,
                layout: layout.name.clone(),
                // (un hologramme n'a pas de `_C` : sans son emplacement, le relief de détail en tenait
                // lieu, et les plaques sortaient blanches)
                diffuse: in_slot(slot::COLOR).or_else(|| in_slot(slot::HOLO)).or_else(|| pick_diffuse(&textures)),
                normal_map: in_slot(slot::NORMAL).or_else(|| pick_normal(&textures)),
                specular: in_slot(slot::SPECULAR).or_else(|| pick_specular(&textures)),
                camo: texture_slots.iter().find(|(s, _)| *s == slot::CAMO).map(|(_, t)| t.clone()),
                decal: texture_slots.iter().find(|(s, _)| *s == slot::DECAL).map(|(_, t)| t.clone()),
                textures,
                texture_slots,
                terrain_detail: Vec::new(),
                terrain_edges: 0,
                terrain_blend: None,
                terrain_ecos: Vec::new(),
                terrain_layers: None,
                color: mat
                    .and_then(|m| m.params.iter().find(|p| p.name_hash == FORCEFIELD_COLOR && p.data.len() == 16))
                    .map(|p| std::array::from_fn(|k| f32::from_le_bytes(p.data[k * 4..k * 4 + 4].try_into().unwrap()))),
                detail_repeat: mat
                    .and_then(|m| m.params.iter().find(|p| p.name_hash == slot::DETAIL_REPEAT && p.data.len() == 4))
                    .map(|p| f32::from_le_bytes(p.data[..4].try_into().unwrap()))
                    .filter(|r| r.is_finite() && *r > 0.0)
                    .unwrap_or(1.0),
                water_tint: mat
                    .and_then(|m| m.params.iter().find(|p| p.name_hash == slot::WATER_TINT && p.data.len() == 16))
                    .map(|p| std::array::from_fn(|k| f32::from_le_bytes(p.data[k * 4..k * 4 + 4].try_into().unwrap()))),
                tread,
                params: mat.filter(|_| forcefield || def_holo || def_glow || def_water || def_aur || def_fog || def_structure || def_bump || def_flora || def_foliage).map_or(Vec::new(), |m| {
                    m.params
                        .iter()
                        .filter(|p| (matches!(p.ty, 2 | 3) || def_structure) && matches!(p.data.len(), 4 | 8 | 12 | 16))
                        .map(|p| (p.name_hash, p.data.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<f32>>()))
                        .filter(|(_, v)| v.iter().all(|x| x.is_finite()))
                        .collect()
                }),
            });
        }
        Ok(Self {
            name: name.to_string(),
            meshes,
            skeleton,
            bounds_min: dme.bounds_min,
            bounds_max: dme.bounds_max,
            warnings,
            equip_slot: None,
            covered_slots: Vec::new(),
            effects: Vec::new(),
            material: None,
        })
    }
}

/// Les indices d'os d'un sommet désignent-ils l'entrée de la table dont le champ `palette` est
/// égal, plutôt que sa position dans la tranche du draw call ?
///
/// Les deux sont d'habitude identiques (palette 0, 1, 2…). Mais environ 490 modèles (pièces
/// « Hardlight », Aurax, lunettes, casques à visière, armes, véhicules…) ont un maillage dont la
/// palette continue celle du précédent : le 2e maillage de
/// `Armor_TR_Skins_Male_HeavyAssault_Hardlight01` numérote la sienne 42..52, et ses sommets
/// emploient ces valeurs-là. Lus comme des positions, ils tombaient hors de la table, donc sur
/// WORLDROOT : la pièce restait debout quand le corps bougeait. Dans tous ces modèles, les indices
/// employés sont des valeurs de la palette (même quand ils pourraient passer pour des positions :
/// palette 11..31 de `Common_Structures_TempestTower`, dont les positions 0..10 ne serviraient
/// jamais). On garde la lecture par position si un indice n'est pas une valeur de la palette.
fn palette_indexed(map: &[crate::dme::BoneMapEntry], used: impl Iterator<Item = ([u32; 4], [f32; 4])>) -> bool {
    if map.iter().enumerate().all(|(k, m)| m.palette as usize == k) {
        return false;
    }
    let mut used = used.peekable();
    used.peek().is_some()
        && used.all(|(idx, w)| (0..4).all(|k| (k > 0 && w[k] <= 0.0) || map.iter().any(|m| m.palette as u32 == idx[k])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_vectors_by_type() {
        // flore du sol : déjà entre −1 et 1, à ne pas ramener une seconde fois
        assert_eq!(frame_vector(ElemType::Float3, Vec4::new(-1.0, 0.0, 0.5, 1.0)), Vec3::new(-1.0, 0.0, 0.5));
        assert_eq!(frame_vector(ElemType::UByte4N, Vec4::new(0.0, 0.5, 1.0, 1.0)), Vec3::new(-1.0, 0.0, 1.0));
    }

    /// Boucle de chenille : brin du bas (y = 0) où u croît de 0,25 par mètre vers +z, brin du
    /// haut (y = 1) où il décroît, deux sommets de large.
    #[test]
    fn tread_rate_reads_the_bottom_run() {
        let mut v = Vec::new();
        let mut idx = Vec::new();
        for (y, sign) in [(0.0, 1.0), (1.0, -1.0)] {
            let base = v.len() as u32;
            for k in 0..=8 {
                let z = -2.0 + k as f32 * 0.5;
                for x in [0.0, 0.4] {
                    let mut p = vert([x, y, z], [0.0, 1.0, 0.0]);
                    p.uv = [2.0 + sign * 0.25 * z, x];
                    v.push(p);
                }
            }
            for k in 0..8u32 {
                let a = base + k * 2;
                idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
        assert!((tread_rate(&v, &idx, None) - 0.25).abs() < 1e-4);
        // sans brin du bas lisible : la formule du jeu, `g_MetersPerSecond` à 1
        let flat: Vec<Vertex> = v[..2].iter().map(|p| Vertex { color: [0.0, 0.0, 0.0, 1.0], ..*p }).collect();
        let param = |n: &str, x: f32| crate::dme::MaterialParam { name_hash: crate::hash::jenkins(n.as_bytes()), class: 0, ty: 3, data: x.to_le_bytes().to_vec() };
        let mat = crate::dme::DmatMaterial { name_hash: 0, definition_hash: 0, params: vec![param("UVsPerMeter0", 0.2), param("UVsPerMeter3", 0.75)] };
        assert!((tread_rate(&flat, &[0, 1, 0], Some(&mat)) - 0.75).abs() < 1e-5);
    }

    fn vert(p: [f32; 3], n: [f32; 3]) -> Vertex {
        Vertex { position: p, normal: n, uv: [0.0; 2], joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], tangent: [1.0, 0.0, 0.0, 1.0], uv1: [0.0; 2], uv2: [0.0; 2], color: [0.0; 4] }
    }

    /// Relief de détail des salles : cubemap et dose lues à leurs emplacements, textures à charger
    /// comprises, et pour les matériaux rigides du shader `bump` seulement.
    #[test]
    fn bump_detail_reads_rooms_only() {
        let mesh = |definition: &str| Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            material_definition: definition.into(),
            layout: String::new(),
            textures: Vec::new(),
            texture_slots: vec![(slot::BUMP_DETAIL, "Shared_Building_Interior_DN.dds".into())],
            diffuse: None,
            normal_map: None,
            specular: None,
            camo: None,
            decal: None,
            terrain_detail: Vec::new(),
            terrain_edges: 0,
            terrain_blend: None,
            terrain_ecos: Vec::new(),
            terrain_layers: None,
            color: None,
            detail_repeat: 17.0,
            water_tint: None,
            tread: 0.0,
            params: vec![(slot::BUMP_DETAIL_DOSE, vec![0.6])],
        };
        let room = mesh("BumpRigid");
        assert_eq!(room.bump_detail(), Some(("Shared_Building_Interior_DN.dds", 0.6)));
        assert!(room.render_textures().any(|t| t == "Shared_Building_Interior_DN.dds"));
        assert_eq!(mesh("Vehicle").bump_detail(), None);
        assert_eq!(Mesh { params: Vec::new(), ..room }.bump_detail(), None);
    }

    #[test]
    fn null_normals_take_the_face() {
        // triangle couché dans le plan XZ, sens direct vu d'en haut : normale +Y ; le 4e sommet
        // (isolé, sans triangle) prend la verticale ; une normale valide ne change pas
        let mut v = vec![
            vert([0.0, 0.0, 0.0], [0.0; 3]),
            vert([0.0, 0.0, 1.0], [f32::NAN, 0.0, 0.0]),
            vert([1.0, 0.0, 0.0], [0.0; 3]),
            vert([5.0, 0.0, 0.0], [0.0; 3]),
            vert([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        repair_normals(&mut v, &[0, 1, 2]);
        for x in &v[..4] {
            assert_eq!(x.normal, [0.0, 1.0, 0.0]);
            assert_eq!(x.tangent, [0.0; 4]);
        }
        assert_eq!(v[4].normal, [1.0, 0.0, 0.0]);
        assert_eq!(v[4].tangent, [1.0, 0.0, 0.0, 1.0]);
    }
}
