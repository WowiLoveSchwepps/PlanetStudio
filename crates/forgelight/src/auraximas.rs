//! Décoration d'Auraximas (le Noël du jeu) dans les Biolabs. Le jeu de 2019 date du 13 janvier
//! 2020 et l'a gardée, sur toutes les cartes : dôme enneigé à nervures en or, et à l'intérieur sol,
//! arbres, rochers et bacs sous la neige d'Esamir. On remet les matériaux du jeu actuel, qui ne l'a
//! pas ; ses modèles ont les mêmes sommets, et leurs textures sont déjà dans le jeu de 2019.

use crate::dme::{Dme, DmatMaterial, MaterialParam};
use crate::hash::{jenkins, jenkins_upper};
use crate::GameData;

/// Acteur du dôme, un par Biolab, posé en son centre.
pub const DOME: &str = "Common_Structures_FacilityBioLab_Shield.adr";

const MATERIALS: &str = include_str!("../data/biolab.txt");

/// Vrai pour une texture de la décoration (neige et arbres d'Esamir, or du dôme).
fn is_decoration(texture: &str) -> bool {
    let t = texture.to_ascii_lowercase();
    t.starts_with("esamir_") || t.contains("snow") || t == "gold.dds"
}

/// Vrai si l'acteur (`.adr`) a une version décorée.
pub fn is_decorated(actor: &str) -> bool {
    let a = actor.to_ascii_lowercase();
    a.strip_suffix(".adr").is_some_and(|stem| MATERIALS.lines().filter_map(|l| l.strip_prefix('[')).any(|l| l.starts_with(stem)))
}

/// Vrai si ce jeu a encore la décoration.
pub fn available(game: &GameData) -> bool {
    let palette = game.read(DOME).and_then(|d| crate::adr::Adr::parse(&d)).ok().and_then(|a| a.palette);
    palette.and_then(|p| game.read(&p).ok()).is_some_and(|d| d.windows(7).any(|w| w.eq_ignore_ascii_case(b"esamir_")))
}

/// Lignes de la table pour un modèle (nom de fichier `.dme`, tous niveaux de détail).
fn section(model: &str) -> Option<Vec<&'static str>> {
    let model = model.to_ascii_lowercase();
    let stem = &model[..model.find("_lod")?];
    let mut lines = MATERIALS.lines().skip_while(|l| l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) != Some(stem));
    lines.next()?;
    Some(lines.take_while(|l| !l.is_empty()).collect())
}

/// Matériau d'une ligne de la table, et ses textures.
fn material(line: &str, name_hash: u32) -> Option<(DmatMaterial, Vec<String>)> {
    let mut words = line.split(' ');
    let definition_hash = jenkins(words.next()?.as_bytes());
    let mut textures = Vec::new();
    let mut params = Vec::new();
    for w in words {
        let (key, value) = w.split_once('=')?;
        let (hash, class, ty, data) = match key.split_once(':') {
            Some((hash, ty)) => {
                let v = value.split(',').map(|x| x.parse().ok()).collect::<Option<Vec<f32>>>()?;
                (hash, (v.len() > 1) as u32, ty.parse().ok()?, v.iter().flat_map(|x| x.to_le_bytes()).collect())
            }
            None => {
                let t = format!("{value}.dds");
                let data = jenkins_upper(&t).to_le_bytes().to_vec();
                textures.push(t);
                (key, 4, 5, data)
            }
        };
        params.push(MaterialParam { name_hash: hash.parse::<i32>().ok()? as u32, class, ty, data });
    }
    Some((DmatMaterial { name_hash, definition_hash, params }, textures))
}

/// Retire la décoration du modèle `name`, s'il est d'un Biolab et la porte.
pub fn remove(name: &str, dme: &mut Dme) {
    let Some(lines) = section(name).filter(|l| l.len() == dme.materials.len()) else { return };
    let decoration: Vec<u32> = dme.texture_names.iter().filter(|t| is_decoration(t)).map(|t| jenkins_upper(t)).collect();
    let (invisible, trunk) = (jenkins(b"Invisible"), jenkins(b"Trunk"));
    for (i, line) in lines.into_iter().enumerate() {
        let old = &dme.materials[i];
        // (un maillage invisible n'a pas les sommets qu'il faut pour être montré)
        if old.definition_hash == invisible || !old.texture_hashes().iter().any(|(_, t)| decoration.contains(t)) {
            continue;
        }
        let Some((new, textures)) = material(line, old.name_hash) else { continue };
        // écorce : le poids du vent y remplace la troisième coordonnée de texture
        if new.definition_hash == trunk && old.definition_hash != trunk {
            if let Some(s) = dme.meshes.get_mut(i).and_then(|m| m.streams.get_mut(1)).filter(|s| s.stride == 20) {
                s.data.chunks_exact_mut(20).for_each(|v| v[16..].fill(0));
            }
        }
        dme.materials[i] = new;
        for t in textures {
            if !dme.texture_names.iter().any(|n| n.eq_ignore_ascii_case(&t)) {
                dme.texture_names.push(t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn dome(texture: &str) -> Dme {
        let slot = MaterialParam { name_hash: 789998085, class: 4, ty: 5, data: jenkins_upper(texture).to_le_bytes().to_vec() };
        Dme {
            version: 4,
            texture_names: vec![texture.into()],
            materials: vec![DmatMaterial { name_hash: 1, definition_hash: 2, params: vec![slot] }; 3],
            bounds_min: Vec3::ZERO,
            bounds_max: Vec3::ONE,
            meshes: Vec::new(),
            draw_calls: Vec::new(),
            bone_map: Vec::new(),
            bones: Vec::new(),
        }
    }

    #[test]
    fn table_is_readable_and_clean() {
        let lines: Vec<&str> = MATERIALS.lines().filter(|l| !l.is_empty() && !l.starts_with(['#', '['])).collect();
        assert_eq!(MATERIALS.lines().filter(|l| l.starts_with('[')).count(), 14);
        for l in lines {
            let (_, textures) = material(l, 0).unwrap_or_else(|| panic!("{l}"));
            assert!(!textures.is_empty() && !textures.iter().any(|t| is_decoration(t)), "{l}");
        }
    }

    #[test]
    fn decorated_actors() {
        assert!(is_decorated(DOME));
        assert!(is_decorated("Common_Props_Biolab_GroundMound.adr"));
        assert!(!is_decorated("Common_Structures_FacilityBioLab_Leg.adr"));
    }

    #[test]
    fn only_decorated_biolab_models_change() {
        const DOME: &str = "Common_Structures_FacilityBioLab_Shield2_LOD0.dme";
        let changed = |name: &str, texture: &str| {
            let mut d = dome(texture);
            remove(name, &mut d);
            d.materials.iter().all(|m| m.definition_hash == jenkins(b"Structure"))
        };
        assert!(changed(DOME, "Esamir_Props_Rock_Atlas_N.dds"));
        assert!(changed(DOME, "gold.dds"));
        // le jeu actuel, et les autres modèles, restent tels quels
        assert!(!changed(DOME, "Common_Structures_FacilityBioLab_ForceField_N.dds"));
        assert!(!changed("Esamir_Props_Rocks_LOD0.dme", "Esamir_Props_Rock_Atlas_N.dds"));
    }
}
