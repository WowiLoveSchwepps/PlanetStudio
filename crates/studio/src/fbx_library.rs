//! Bibliothèque des animations FBX importées : `Documents/PlanetStudio/animations/`.
//!
//! Un FBX importé d'ailleurs (Téléchargements…) y est déplacé, et le dossier est relu au démarrage.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Déplace `src` dans `dir` (créé au besoin) et rend son nouveau chemin.
///
/// - un fichier déjà dans `dir` ne bouge pas ;
/// - si `dir` contient déjà un fichier identique du même nom (ou « nom (N) »), il est réutilisé
///   et `src`, doublon exact, est supprimé ;
/// - sinon un nom libre est choisi : « Walk.fbx », puis « Walk (2).fbx »…
/// - d'un disque à l'autre (ou vers un dossier OneDrive), le fichier est copié puis l'original
///   supprimé, seulement une fois la copie vérifiée.
pub fn store(src: &Path, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("création de {}", dir.display()))?;
    let dir_c = std::fs::canonicalize(dir)?;
    let src_c = std::fs::canonicalize(src).with_context(|| format!("{} introuvable", src.display()))?;
    if src_c.parent() == Some(dir_c.as_path()) {
        return Ok(src.to_path_buf());
    }
    let data = std::fs::read(src)?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "animation".into());
    let ext = src.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "fbx".into());
    for n in 1.. {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") };
        let dest = dir.join(name);
        if !dest.exists() {
            move_file(src, &dest, &data)?;
            return Ok(dest);
        }
        if std::fs::read(&dest).is_ok_and(|d| d == data) {
            std::fs::remove_file(src).with_context(|| format!("suppression de {}", src.display()))?;
            return Ok(dest);
        }
    }
    unreachable!()
}

fn move_file(src: &Path, dest: &Path, data: &[u8]) -> Result<()> {
    if std::fs::rename(src, dest).is_ok() {
        return Ok(());
    }
    std::fs::write(dest, data).with_context(|| format!("copie vers {}", dest.display()))?;
    if std::fs::read(dest)? != data {
        let _ = std::fs::remove_file(dest);
        anyhow::bail!("copie vers {} incomplète", dest.display());
    }
    std::fs::remove_file(src).with_context(|| format!("suppression de {}", src.display()))
}

/// Fichiers `.fbx` du dossier, triés par nom.
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("fbx")))
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        let dl = root.join("Downloads");
        std::fs::create_dir_all(&dl).unwrap();
        (dl, root.join("animations"))
    }

    #[test]
    fn moves_into_created_folder() {
        let (dl, lib) = fresh("planet_studio_fbx_move");
        let src = dl.join("Walk.fbx");
        std::fs::write(&src, b"walk").unwrap();
        let dest = store(&src, &lib).unwrap();
        assert_eq!(dest, lib.join("Walk.fbx"));
        assert!(!src.exists());
        assert_eq!(std::fs::read(&dest).unwrap(), b"walk");
        assert_eq!(list(&lib), vec![dest.clone()]);
        // déjà rangé : ne bouge pas
        assert_eq!(store(&dest, &lib).unwrap(), dest);
        assert!(dest.exists());
    }

    #[test]
    fn same_name_different_content_gets_a_number() {
        let (dl, lib) = fresh("planet_studio_fbx_rename");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("Walk.fbx"), b"old").unwrap();
        let src = dl.join("Walk.fbx");
        std::fs::write(&src, b"new").unwrap();
        let dest = store(&src, &lib).unwrap();
        assert_eq!(dest, lib.join("Walk (2).fbx"));
        assert_eq!(std::fs::read(lib.join("Walk.fbx")).unwrap(), b"old");
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
    }

    #[test]
    fn identical_file_is_reused() {
        let (dl, lib) = fresh("planet_studio_fbx_dedupe");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("Walk.fbx"), b"same").unwrap();
        let src = dl.join("Walk.fbx");
        std::fs::write(&src, b"same").unwrap();
        assert_eq!(store(&src, &lib).unwrap(), lib.join("Walk.fbx"));
        assert!(!src.exists());
        assert_eq!(list(&lib).len(), 1);
    }
}
