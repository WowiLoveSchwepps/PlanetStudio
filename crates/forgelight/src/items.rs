//! Noms des objets tels que le jeu les affiche.
//!
//! `ClientItemDefinitions.txt` (dans les archives, hors namelist) liste les objets du jeu :
//! première ligne `#*ID^CODE_FACTORY_NAME^NAME_ID^…^MODEL_NAME^…`, puis un objet par ligne,
//! champs séparés par `^`. `MODEL_NAME` est l'acteur (`Helmet_TR_<gender>_All_PS001.adr`, où
//! `<gender>` vaut `Male` ou `Female`) et `NAME_ID` le numéro de son nom.
//!
//! Les textes sont dans `Locale/<langue>_data.dat`, à côté de `Resources` : `clé⇥type⇥texte`. La
//! clé est le hash `lookup2` de `Global.Text.<NAME_ID>`. Relu sur la version 2019 : les 1 073
//! objets dont le modèle est une armure ou un casque ont tous leur texte.
//!
//! `CATEGORY_ID` range les objets (3 : pistolets, 7 : fusils d'assaut…) et `CONTENT_ID` dit d'où ils
//! viennent : 1 pour le jeu lui-même, 99 pour ce qui n'est jamais sorti (essais, « Bro-Gun »).

use crate::hash::lookup2;
use crate::GameData;
use anyhow::{Context, Result};
use std::collections::HashMap;

/// Acteur d'un objet du jeu et son nom affiché.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemName {
    pub model: String,
    pub name: String,
    /// `CATEGORY_ID` et `CONTENT_ID` (0 si la table ne les donne pas)
    pub category: u32,
    pub content: u32,
}

/// Croise les définitions d'objets et les textes, dans l'ordre des définitions. Un modèle peut
/// revenir plusieurs fois : plusieurs objets partagent souvent le même.
pub fn parse(definitions: &str, locale: &str, keep: impl Fn(&str) -> bool) -> Result<Vec<ItemName>> {
    let mut lines = definitions.lines();
    let head = lines.next().unwrap_or("").trim_start_matches("#*");
    let column = |n: &str| head.split('^').position(|c| c == n).with_context(|| format!("colonne {n} absente"));
    let (name_id, model) = (column("NAME_ID")?, column("MODEL_NAME")?);
    let (category, content) = (column("CATEGORY_ID").ok(), column("CONTENT_ID").ok());
    let texts: HashMap<u32, &str> = locale
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let key = f.next()?.parse().ok()?;
            Some((key, f.nth(1)?.trim()))
        })
        .collect();
    let mut out = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split('^').collect();
        let (Some(id), Some(model)) = (f.get(name_id), f.get(model)) else { continue };
        if !keep(model) {
            continue;
        }
        let Some(name) = texts.get(&lookup2(format!("Global.Text.{id}").as_bytes())).filter(|t| !t.is_empty()) else { continue };
        let number = |c: Option<usize>| c.and_then(|c| f.get(c)?.parse().ok()).unwrap_or(0);
        let item = ItemName { model: model.to_string(), name: name.to_string(), category: number(category), content: number(content) };
        if model.contains("<gender>") {
            out.extend(["Male", "Female"].map(|s| ItemName { model: model.replace("<gender>", s), ..item.clone() }));
        } else {
            out.push(item);
        }
    }
    Ok(out)
}

impl GameData {
    /// Noms anglais des objets dont le modèle passe `keep`.
    pub fn item_names(&self, keep: impl Fn(&str) -> bool) -> Result<Vec<ItemName>> {
        let definitions = self.read("ClientItemDefinitions.txt")?;
        // `root` est le dossier du jeu, ou directement celui des archives (`Resources/Assets`)
        let locale = [Some(self.root.as_path()), self.root.ancestors().nth(2)]
            .into_iter()
            .flatten()
            .map(|d| d.join("Locale").join("en_us_data.dat"))
            .find(|p| p.is_file())
            .context("Locale/en_us_data.dat introuvable")?;
        let locale = std::fs::read(&locale).with_context(|| format!("lecture de {}", locale.display()))?;
        parse(&String::from_utf8_lossy(&definitions), &String::from_utf8_lossy(&locale), keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_models_and_texts() {
        let defs = "#*ID^CODE_FACTORY_NAME^NAME_ID^MODEL_NAME^\n\
                    66^InfantryCosmetic^273^Helmet_TR_<gender>_CombatMedic_Look001.adr^\n\
                    1^Weapon^45^Weapon_NC_Knife.adr^\n\
                    67^InfantryCosmetic^999^Helmet_TR_Male_Sans_Texte.adr^\n";
        let locale = format!("{}\tucdt\tTR-M001 Standard Helmet \r\n", lookup2(b"Global.Text.273"));
        let got = parse(defs, &locale, |m| m.starts_with("Helmet_")).unwrap();
        let item = |s: &str| ItemName {
            model: format!("Helmet_TR_{s}_CombatMedic_Look001.adr"),
            name: "TR-M001 Standard Helmet".into(),
            ..Default::default()
        };
        assert_eq!(got, [item("Male"), item("Female")]);
        let defs = "#*NAME_ID^CATEGORY_ID^MODEL_NAME^CONTENT_ID^\n273^3^Weapon_TR_Pistol001.adr^99^\n";
        let got = parse(defs, &locale, |_| true).unwrap();
        assert_eq!((got[0].category, got[0].content), (3, 99));
        assert!(parse("#*ID^NAME_ID^", "", |_| true).is_err());
    }
}
