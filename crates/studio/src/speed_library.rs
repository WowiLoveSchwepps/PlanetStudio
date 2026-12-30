//! Courbes de vitesse enregistrées : `Documents/PlanetStudio/curves/`, un fichier `.pscurve` (JSON)
//! par courbe. Le nom du fichier est celui de la courbe ; c'est aussi le fichier qu'on envoie à
//! quelqu'un, qui l'importe chez lui.

use crate::export::clean_name;
use crate::speed_curve::SpeedCurve;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXT: &str = "pscurve";
const FORMAT: &str = "PlanetStudio speed curve";
/// Une courbe tient en quelques centaines d'octets : au-delà, le fichier est autre chose.
const MAX_BYTES: u64 = 64 * 1024;
const MAX_NAME: usize = 60;

#[derive(Serialize, Deserialize)]
struct CurveFile {
    format: String,
    /// `[temps, vitesse]`, de 0 à 1
    points: Vec<[f32; 2]>,
}

/// Courbe enregistrée.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub curve: SpeedCurve,
}

/// Fichier de la courbe `name` (déjà nettoyé) dans `dir`.
pub fn path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{EXT}"))
}

/// Nom utilisable comme nom de fichier ; `None` s'il est vide.
pub fn clean(name: &str) -> Option<String> {
    let short: String = clean_name(name, &[EXT], "").chars().take(MAX_NAME).collect();
    // la coupe peut laisser une espace ou un point au bout, que Windows enlèverait
    let short = short.trim_end_matches([' ', '.']);
    (!short.is_empty()).then(|| short.to_string())
}

pub fn read(file: &Path) -> Result<SpeedCurve> {
    let not_a_curve = || tr!("ce n'est pas une courbe de vitesse de PlanetStudio", "this is not a PlanetStudio speed curve");
    if std::fs::metadata(file)?.len() > MAX_BYTES {
        bail!(not_a_curve());
    }
    let read: CurveFile = serde_json::from_slice(&std::fs::read(file)?).with_context(not_a_curve)?;
    if !read.format.starts_with(FORMAT) || read.points.len() < 2 {
        bail!(not_a_curve());
    }
    Ok(read.points.into())
}

/// Écrit la courbe dans `dir` (créé au besoin), à la place de celle du même nom s'il y en a une.
pub fn save(dir: &Path, name: &str, curve: &SpeedCurve) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    let file = CurveFile { format: format!("{FORMAT} 1"), points: curve.clone().into() };
    let path = path(dir, name);
    std::fs::write(&path, serde_json::to_string(&file)?).with_context(|| path.display().to_string())
}

/// Copie dans `dir` la courbe d'un fichier reçu, sans toucher à ce fichier. Si une autre courbe
/// porte déjà ce nom, elle est gardée : la nouvelle devient « nom (2) »…
pub fn import(src: &Path, dir: &Path) -> Result<Saved> {
    let curve = read(src)?;
    let stem = src.file_stem().and_then(|s| clean(&s.to_string_lossy())).unwrap_or_else(|| tr!("courbe", "curve").into());
    for n in 1.. {
        let name = if n == 1 { stem.clone() } else { format!("{stem} ({n})") };
        let dest = path(dir, &name);
        let same = read(&dest).is_ok_and(|c| c == curve);
        if !same && dest.exists() {
            continue;
        }
        if !same {
            save(dir, &name, &curve)?;
        }
        return Ok(Saved { name, curve });
    }
    unreachable!()
}

/// Courbes lisibles du dossier, triées par nom.
pub fn list(dir: &Path) -> Vec<Saved> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<Saved> = files
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT)))
        .filter_map(|p| Some(Saved { name: p.file_stem()?.to_string_lossy().into_owned(), curve: read(&p).ok()? }))
        .collect();
    all.sort_by_key(|c| c.name.to_lowercase());
    all
}

/// Montre un fichier dans l'Explorateur, déjà sélectionné : il n'y a plus qu'à le glisser dans une
/// conversation.
pub fn reveal(file: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // guillemets autour du chemin seul : entre guillemets, `/select,` ne serait plus une option
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    }
    #[cfg(not(windows))]
    if let Some(dir) = file.parent() {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deux ordinateurs : celui qui envoie, celui qui reçoit.
    fn fresh(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        (root.join("a"), root.join("b"))
    }

    fn curve(v: f32) -> SpeedCurve {
        vec![[0.0, 0.0], [0.33277774, v], [1.0, 0.1]].into()
    }

    #[test]
    fn a_shared_curve_arrives_unchanged() {
        let (a, b) = fresh("planet_studio_curves_share");
        assert!(list(&a).is_empty());
        save(&a, "Élan doux", &curve(0.7)).unwrap();
        let sent = path(&a, "Élan doux");
        let got = import(&sent, &b).unwrap();
        assert_eq!(got, Saved { name: "Élan doux".into(), curve: curve(0.7) });
        assert_eq!(list(&b), std::slice::from_ref(&got));
        // le fichier reçu reste où il est ; le réimporter ne crée pas de doublon
        assert!(sent.exists());
        import(&sent, &b).unwrap();
        import(&path(&b, "Élan doux"), &b).unwrap();
        assert_eq!(list(&b), [got]);
        // enregistrer sous le même nom remplace
        save(&b, "Élan doux", &curve(0.2)).unwrap();
        assert_eq!(list(&b)[0].curve, curve(0.2));
        // une autre courbe du même nom ne l'écrase pas
        assert_eq!(import(&sent, &b).unwrap().name, "Élan doux (2)");
        assert_eq!(import(&sent, &b).unwrap().name, "Élan doux (2)");
        assert_eq!(list(&b).iter().map(|c| &c.curve).collect::<Vec<_>>(), [&curve(0.2), &curve(0.7)]);
    }

    #[test]
    fn other_files_are_refused() {
        let (a, b) = fresh("planet_studio_curves_refuse");
        std::fs::create_dir_all(&a).unwrap();
        let points = |n: usize| vec!["[0.5,0.5]"; n].join(",");
        for (k, text) in [
            "pas du json".to_string(),
            r#"{"format":"PlanetStudio 1","points":[[0,0],[1,1]]}"#.into(),
            r#"{"format":"PlanetStudio speed curve 1","points":[]}"#.into(),
            format!(r#"{{"format":"PlanetStudio speed curve 1","points":[{}]}}"#, points(20_000)),
        ]
        .iter()
        .enumerate()
        {
            let file = path(&a, &k.to_string());
            std::fs::write(&file, text).unwrap();
            assert!(import(&file, &b).is_err(), "{k}");
        }
        assert!(import(&path(&a, "absente"), &b).is_err());
        assert!(list(&a).is_empty() && !b.exists());
    }

    #[test]
    fn names_make_valid_files() {
        assert_eq!(clean(" Tour: rapide / lent? ").as_deref(), Some("Tour_ rapide _ lent_"));
        assert_eq!(clean(r"..\..\config").as_deref(), Some(".._.._config"));
        assert_eq!(clean("élan.pscurve").as_deref(), Some("élan"));
        assert_eq!([clean(""), clean("  "), clean("...")], [None, None, None]);
        let long = clean(&format!("{} suite", "é".repeat(59))).unwrap();
        assert_eq!(long, "é".repeat(59));
    }
}
