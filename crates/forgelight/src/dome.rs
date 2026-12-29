//! Dôme des Biolabs. Le jeu de 2019 n'en a qu'un modèle pour toutes les cartes, et l'habille
//! partout avec la neige et la roche gelée d'Esamir (`StructureBlend` et `Esamir_Props_Snow_*`),
//! nervures en or. Le jeu actuel a la même géométrie, au sommet près, avec des matériaux
//! `Structure` en métal : on les remet hors d'Esamir. Leurs textures sont déjà dans le jeu de 2019.

use crate::dme::{Dme, DmatMaterial, MaterialParam};
use crate::hash::{jenkins, jenkins_upper};

/// Vrai pour l'acteur ou les modèles du dôme.
pub fn is_biolab_dome(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("common_structures_facilitybiolab_shield")
}

/// Emplacements de texture de `Structure`, dans l'ordre de [`TEXTURES`] : relief de détail,
/// deux couches de salissure, brillance, teinte de détail, relief, couleur.
const SLOTS: [i32; 7] = [-125639093, 339833724, -1260182040, 67211600, 1716414136, 789998085, -1295769314];

/// Textures de chaque maillage du modèle proche : nervures, panneaux du bas, coupole.
const TEXTURES: [[&str; 7]; 3] = [
    [
        "Shared_Metals_DN.dds",
        "Shared_WornSurface02_OC.dds",
        "Shared_SuperStructure_PaintGrime_OC.dds",
        "Common_Structures_FacilityBuildings_S.dds",
        "Common_Structures_FacilityBuildings_DM.dds",
        "Common_Structures_FacilityBuildings_N.dds",
        "Common_Structures_FacilityBuildings_C.dds",
    ],
    [
        "Shared_Armor_Metals_DN.dds",
        "Shared_SuperStructure_PaintGrime_OC.dds",
        "Shared_Stains_SuperStructures_OC.dds",
        "Common_Structures_FacilityBioLab_ForceField_S.dds",
        "medium_slate_blue.dds",
        "Common_Structures_FacilityBioLab_ForceField_N.dds",
        "Common_Structures_FacilityBioLab_ForceField_C.dds",
    ],
    [
        "Shared_Armor_Metals_DN.dds",
        "Shared_MetalGrime_Slot6_OC.dds",
        "Shared_MetalGrime_Slot6_OC.dds",
        "Common_Structures_FacilityBioLab_ForceField_S.dds",
        "medium_slate_blue.dds",
        "Common_Structures_FacilityBioLab_ForceField_N.dds",
        "White.dds",
    ],
];

/// Réglages communs aux trois matériaux (les autres sont à zéro).
const VALUES: [(i32, &[f32]); 6] = [
    (1491511224, &[0.4, 0.0, 0.0, 1.0]),
    (1540519840, &[1.0]),
    (-560293637, &[60.0]),
    (-863126723, &[0.1, 0.1, 0.1, 0.0]),
    (-403506437, &[0.5, 0.5, 0.5, 0.0]),
    (-682404967, &[0.5, 0.5, 0.5, 0.0]),
];

/// Remet le dôme en métal s'il porte les textures d'Esamir (sinon, un jeu plus récent : rien).
pub fn remove_snow(dme: &mut Dme) {
    let snow: Vec<u32> = dme.texture_names.iter().filter(|t| t.to_ascii_lowercase().starts_with("esamir_")).map(|t| jenkins_upper(t)).collect();
    let snowy = dme.materials.iter().any(|m| m.texture_hashes().iter().any(|(_, t)| snow.contains(t)));
    if !snowy || dme.materials.len() != TEXTURES.len() {
        return;
    }
    for (m, textures) in dme.materials.iter_mut().zip(TEXTURES) {
        *m = DmatMaterial { name_hash: m.name_hash, definition_hash: jenkins(b"Structure"), params: params(textures) };
        for t in textures {
            if !dme.texture_names.iter().any(|n| n.eq_ignore_ascii_case(t)) {
                dme.texture_names.push(t.into());
            }
        }
    }
}

fn params(textures: [&str; 7]) -> Vec<MaterialParam> {
    let values = VALUES.iter().map(|(h, v)| MaterialParam {
        name_hash: *h as u32,
        class: (v.len() > 1) as u32,
        ty: 3,
        data: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
    });
    let slots = SLOTS.iter().zip(textures).map(|(h, t)| MaterialParam {
        name_hash: *h as u32,
        class: 4,
        ty: 5,
        data: jenkins_upper(t).to_le_bytes().to_vec(),
    });
    values.chain(slots).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn dome(texture: &str) -> Dme {
        let slot = MaterialParam { name_hash: 789998085, class: 4, ty: 5, data: jenkins_upper(texture).to_le_bytes().to_vec() };
        let m = DmatMaterial { name_hash: 1, definition_hash: 2, params: vec![slot] };
        Dme {
            version: 4,
            texture_names: vec![texture.into()],
            materials: vec![m; 3],
            bounds_min: Vec3::ZERO,
            bounds_max: Vec3::ONE,
            meshes: Vec::new(),
            draw_calls: Vec::new(),
            bone_map: Vec::new(),
            bones: Vec::new(),
        }
    }

    #[test]
    fn only_the_snowy_dome_changes() {
        let mut d = dome("Esamir_Props_Rock_Atlas_N.dds");
        remove_snow(&mut d);
        assert!(d.materials.iter().all(|m| m.definition_hash == 0xde64055d));
        let snow = jenkins_upper("Esamir_Props_Rock_Atlas_N.dds");
        assert!(d.materials.iter().flat_map(|m| m.texture_hashes()).all(|(_, t)| t != snow));
        // le dôme du jeu actuel est gardé tel quel
        let mut d = dome("Common_Structures_FacilityBioLab_ForceField_N.dds");
        remove_snow(&mut d);
        assert_eq!(d.materials[0].definition_hash, 2);
    }

    #[test]
    fn names() {
        assert!(is_biolab_dome("Common_Structures_FacilityBioLab_Shield.adr"));
        assert!(!is_biolab_dome("Common_Structures_FacilityBioLab_Leg.adr"));
    }
}
