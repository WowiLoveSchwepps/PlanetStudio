//! Décalcomanies d'impact du jeu (matériau `ProjDecal`) : impacts de balles, traces d'explosion,
//! entailles de couteau, traces de chenilles.
//!
//! Le jeu les pose quand un tir touche une surface ; aucune carte n'en place (la dernière section
//! des `.zone` est vide). Leur table est un fichier `<Definitions>` de `data_x64_0.pack2` dont le
//! nom n'est cité nulle part : on la lit par son hash, [`DEFINITIONS_HASH`]. Chacune de ses
//! `EffectDefinition` prend une plage d'images (`frameMin` à `frameMax`, numérotées ligne par
//! ligne) d'une planche de 8 × 8 : `DecalSheet_C.dds` (couleur, forme dans l'alpha),
//! `DecalSheet_N.dds` (relief, X dans A et Y dans G) et `DecalSheet_G.dds` (son alpha : où le
//! relief s'applique).

use anyhow::{Context, Result};

/// Hash du nom de la table des décalcomanies d'impact (build 2019 du jeu).
pub const DEFINITIONS_HASH: u64 = 0x2d44_9080_5150_5317;

/// Une décalcomanie d'impact du jeu.
#[derive(Clone, Debug, PartialEq)]
pub struct DecalDef {
    pub id: u32,
    pub name: String,
    /// côté du carré projeté (m, `scale`)
    pub scale: f32,
    /// facteurs de la boîte projetée : largeur, hauteur, profondeur (`scale3d`)
    pub scale3d: [f32; 3],
    pub texture: String,
    pub normal_map: String,
    pub multi_data: String,
    pub rows: u32,
    pub cols: u32,
    /// première et dernière image de la planche (l'une d'elles au hasard)
    pub frames: (u32, u32),
    /// teinte et opacité (`color`)
    pub color: [f32; 4],
    /// tournée au hasard autour de la normale (sinon dans l'axe du tir : traces de chenilles)
    pub random_orientation: bool,
}

impl DecalDef {
    /// Coin (u, v) et taille d'une image de la planche, en UV.
    pub fn frame_rect(&self, frame: u32) -> [f32; 4] {
        let (cols, rows) = (self.cols.max(1), self.rows.max(1));
        let f = frame % (cols * rows);
        let (w, h) = (1.0 / cols as f32, 1.0 / rows as f32);
        [(f % cols) as f32 * w, (f / cols) as f32 * h, w, h]
    }
}

fn floats<const N: usize>(s: &str) -> Option<[f32; N]> {
    let v: Vec<f32> = s.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    v.try_into().ok()
}

/// Lit la table `<Definitions>` ; les entrées incomplètes sont ignorées.
pub fn parse(xml: &str) -> Result<Vec<DecalDef>> {
    let doc = roxmltree::Document::parse(xml).context("décalcomanies : XML invalide")?;
    let mut out = Vec::new();
    for e in doc.descendants().filter(|n| n.has_tag_name("EffectDefinition")) {
        let s = |k: &str| e.attribute(k);
        let f = |k: &str| s(k).and_then(|v| v.trim().parse::<f32>().ok());
        let u = |k: &str| s(k).and_then(|v| v.trim().parse::<u32>().ok());
        let (Some(name), Some(texture), Some(scale)) = (s("name"), s("texture"), f("scale")) else { continue };
        let (Some(min), Some(max)) = (u("frameMin"), u("frameMax")) else { continue };
        out.push(DecalDef {
            id: u("id").unwrap_or(0),
            name: name.to_string(),
            scale,
            scale3d: s("scale3d").and_then(floats).unwrap_or([1.0; 3]),
            texture: texture.to_string(),
            normal_map: s("normalMap").unwrap_or_default().to_string(),
            multi_data: s("multiData").unwrap_or_default().to_string(),
            rows: u("frameRows").unwrap_or(1),
            cols: u("frameColumns").unwrap_or(1),
            frames: (min.min(max), min.max(max)),
            color: s("color").and_then(floats).unwrap_or([1.0; 4]),
            random_orientation: s("randomOrientation").is_none_or(|v| v.trim() != "0"),
        });
    }
    Ok(out)
}

impl crate::GameData {
    /// Décalcomanies d'impact du jeu (vide si la table manque : autre version du jeu).
    pub fn impact_decals(&self) -> Vec<DecalDef> {
        self.index
            .read_hash(DEFINITIONS_HASH)
            .ok()
            .and_then(|d| parse(&String::from_utf8_lossy(&d)).ok())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_definitions() {
        let xml = r#"<Definitions>
    <EffectDefinition name="BulletHole_Rock_sm" id="1001" loadType="1" scale="0.075" texture="DecalSheet_C.dds" normalMap="DecalSheet_N.dds" multiData="DecalSheet_G.dds" frameRows="8" frameColumns="8" frameMin="32" frameMax="35" color="1.0 1.0 1.0 1.0" randomOrientation="1" duration="300.0" scale3d="1.0 1.0 1.0" />
    <EffectDefinition name="Veh_Tread_Sunderer" id="1044" scale="1.0" texture="DecalSheet_C.dds" frameRows="8" frameColumns="8" frameMin="30" frameMax="30" color="1.0 1.0 1.0 .85" randomOrientation="0" scale3d="1.5 2.0 1.0" />
    <EffectDefinition name="Incomplete" scale="1.0" />
</Definitions>"#;
        let d = parse(xml).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].frames, (32, 35));
        assert!(d[0].random_orientation);
        assert_eq!(d[0].normal_map, "DecalSheet_N.dds");
        assert_eq!(d[1].scale3d, [1.5, 2.0, 1.0]);
        assert_eq!(d[1].color[3], 0.85);
        assert!(!d[1].random_orientation);
        // image 35 : ligne 4, colonne 3
        assert_eq!(d[0].frame_rect(35), [0.375, 0.5, 0.125, 0.125]);
    }
}
