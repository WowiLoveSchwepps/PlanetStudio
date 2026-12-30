//! Mise à jour de PlanetStudio depuis les GitHub Releases du projet.
//!
//! Rien ne s'installe sans l'accord de l'utilisateur : la vérification signale seulement qu'une
//! version plus récente existe ; le téléchargement ne démarre que sur « Mettre à jour ».
//!
//! Format attendu d'une Release (voir `.github/workflows/release.yml`) :
//! - tag `vX.Y.Z` ;
//! - `PlanetStudio-windows-x64.zip`, qui contient `planet-studio.exe` ;
//! - `PlanetStudio-windows-x64.zip.sha256` : empreinte SHA-256 de l'archive ;
//! - texte : la partie de `CHANGELOG.md` sur cette version, puis celle de `CHANGELOG.fr.md` dans un
//!   bloc repliable (voir [`Notes`]).

use crate::ffmpeg::{self, DownloadProgress};
use anyhow::{bail, Context, Result};
use eframe::egui;
use serde::Deserialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Dépôt GitHub dont les Releases sont suivies.
pub const REPO: &str = "WowiLoveSchwepps/PlanetStudio";
/// Version de cet exécutable.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const ZIP_NAME: &str = "PlanetStudio-windows-x64.zip";
const EXE_NAME: &str = "planet-studio.exe";

/// Release plus récente que la version en cours.
#[derive(Clone, Debug)]
pub struct Release {
    /// version sans le « v » (ex. `0.2.0`)
    pub version: String,
    pub notes: Notes,
    /// page de la Release sur GitHub
    pub page: String,
    zip_url: String,
    /// taille de l'archive à télécharger (octets)
    pub zip_size: u64,
    sha_url: String,
}

/// Notes de version dans les deux langues de l'interface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    english: Vec<Section>,
    /// vide pour les versions publiées sans traduction
    french: Vec<Section>,
}

impl Notes {
    /// Notes dans la langue de l'interface ; en anglais s'il n'y a pas de traduction.
    pub fn current(&self) -> &[Section] {
        if crate::i18n::en() || self.french.is_empty() {
            &self.english
        } else {
            &self.french
        }
    }
}

/// Rubrique des notes de version.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub kind: SectionKind,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SectionKind {
    /// `### Features`, `### Nouveautés`
    Features,
    /// `### Bug fixes`, `### Corrections`
    Fixes,
    /// liste sans titre (versions publiées avant `CHANGELOG.md`)
    Untitled,
    /// autre titre, affiché tel quel
    Other(String),
}

#[derive(Clone, Debug)]
pub enum State {
    Idle,
    Checking { manual: bool },
    UpToDate { manual: bool },
    /// `manual` : demandée par l'utilisateur, donc montrée même s'il avait refusé cette version
    Available { release: Release, manual: bool },
    Downloading(Release),
    /// nouvelle version en place : effective au prochain démarrage
    Installed(Release),
    /// recherche ratée (les erreurs du démarrage restent silencieuses)
    CheckFailed { message: String, manual: bool },
    InstallFailed { release: Release, message: String },
}

/// Vérification et installation en arrière-plan ; l'interface lit [`Updater::state`].
pub struct Updater {
    state: Arc<Mutex<State>>,
    pub progress: Arc<DownloadProgress>,
}

impl Updater {
    pub fn new() -> Self {
        cleanup_old();
        Self { state: Arc::new(Mutex::new(State::Idle)), progress: Arc::new(DownloadProgress::default()) }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn set_idle(&self) {
        *self.state.lock().unwrap() = State::Idle;
    }

    pub fn busy(&self) -> bool {
        matches!(self.state(), State::Checking { .. } | State::Downloading(_))
    }

    /// Demande à GitHub la dernière Release. `manual` : lancée par l'utilisateur (les erreurs et
    /// « déjà à jour » s'affichent ; au démarrage, elles restent silencieuses).
    pub fn check(&self, ctx: &egui::Context, manual: bool) {
        if self.busy() {
            return;
        }
        *self.state.lock().unwrap() = State::Checking { manual };
        let state = self.state.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let next = match latest_release() {
                Ok(Some(release)) => State::Available { release, manual },
                Ok(None) => State::UpToDate { manual },
                Err(e) => State::CheckFailed { message: format!("{e:#}"), manual },
            };
            *state.lock().unwrap() = next;
            ctx.request_repaint();
        });
    }

    /// Télécharge, vérifie et met en place la nouvelle version.
    pub fn install(&self, rel: Release, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        self.progress.bytes.store(0, Ordering::Relaxed);
        self.progress.stage.store(0, Ordering::Relaxed);
        self.progress.cancel.store(false, Ordering::Relaxed);
        *self.state.lock().unwrap() = State::Downloading(rel.clone());
        let state = self.state.clone();
        let progress = self.progress.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let next = match download_and_install(&rel, &progress) {
                Ok(()) => State::Installed(rel),
                // annulée : retour au choix
                Err(_) if progress.cancel.load(Ordering::Relaxed) => State::Available { release: rel, manual: true },
                Err(e) => State::InstallFailed { release: rel, message: format!("{e:#}") },
            };
            *state.lock().unwrap() = next;
            ctx.request_repaint();
        });
    }

    pub fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}

/// Exécutable compilé depuis les sources (`cargo build`, dossier `target`) : pas de mise à jour,
/// elle remplacerait la version de développement.
pub fn is_source_build() -> bool {
    std::env::current_exe().is_ok_and(|p| p.components().any(|c| c.as_os_str().eq_ignore_ascii_case("target")))
}

/// Relance la nouvelle version (appelé à la fermeture, après l'enregistrement du projet).
pub fn relaunch() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

// ------------------------------------------------------------------ versions

/// `v1.2.3`, `1.2`, `1.2.3-beta` → (1, 2, 3).
fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>());
    let major = it.next()?.ok()?;
    let minor = it.next().unwrap_or(Ok(0)).ok()?;
    let patch = it.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

// ------------------------------------------------------------------ réseau

/// `curl.exe` de Windows, jamais un autre trouvé dans le PATH.
fn curl() -> Result<PathBuf> {
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let curl = system.join("System32").join("curl.exe");
    if !curl.is_file() {
        bail!(tr!("curl.exe introuvable (Windows 10 version 1803 ou plus récente nécessaire)", "curl.exe not found (Windows 10 version 1803 or later required)"));
    }
    Ok(curl)
}

/// Petite requête HTTPS dont la réponse tient en mémoire (API GitHub, fichier .sha256).
fn fetch_text(url: &str) -> Result<String> {
    let mut c = ffmpeg::command(&curl()?);
    c.args(["--location", "--fail", "--silent", "--show-error", "--max-time", "20"])
        .args(["--header", "Accept: application/vnd.github+json"])
        .args(["--header", "User-Agent: PlanetStudio-updater"])
        .arg(url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = c.output().context(tr!("lancement de curl", "starting curl"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("404") {
            bail!(tr!("aucune version publiée sur GitHub pour l'instant", "no version published on GitHub yet"));
        }
        bail!("{}", trf!("connexion à GitHub impossible : {}", "could not connect to GitHub: {}", err.trim().lines().last().unwrap_or(tr!("erreur réseau", "network error"))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// Dernière Release publiée, si elle est plus récente que [`CURRENT`].
fn latest_release() -> Result<Option<Release>> {
    let json = fetch_text(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    parse_release(&json, CURRENT)
}

fn parse_release(json: &str, current: &str) -> Result<Option<Release>> {
    let gh: GhRelease = serde_json::from_str(json).context(tr!("réponse de GitHub illisible", "unreadable response from GitHub"))?;
    if !is_newer(&gh.tag_name, current) {
        return Ok(None);
    }
    let zip = gh.assets.iter().find(|a| a.name == ZIP_NAME);
    let sha = gh.assets.iter().find(|a| a.name == format!("{ZIP_NAME}.sha256"));
    let (Some(zip), Some(sha)) = (zip, sha) else {
        bail!("{}", trf!("la version {} ne contient pas {ZIP_NAME} et son fichier .sha256", "version {} does not contain {ZIP_NAME} and its .sha256 file", gh.tag_name));
    };
    Ok(Some(Release {
        version: gh.tag_name.trim_start_matches(['v', 'V']).to_string(),
        notes: split_notes(&gh.body.unwrap_or_default()),
        page: gh.html_url,
        zip_url: zip.browser_download_url.clone(),
        zip_size: zip.size,
        sha_url: sha.browser_download_url.clone(),
    }))
}

/// Titre du bloc repliable où le workflow de publication range les notes en français.
const FRENCH_BLOCK: &str = "<summary>Français</summary>";

/// Sépare les deux langues du texte d'une Release : l'anglais, et le français dans son bloc
/// `<details>`.
fn split_notes(body: &str) -> Notes {
    let Some((before, rest)) = body.split_once(FRENCH_BLOCK) else {
        return Notes { english: parse_notes(body), french: Vec::new() };
    };
    let (french, after) = rest.split_once("</details>").unwrap_or((rest, ""));
    let before = before.trim_end().trim_end_matches("<details>");
    Notes { english: parse_notes(&format!("{before}\n{after}")), french: parse_notes(french) }
}

/// Découpe les notes d'une langue : `### Titre` ouvre une rubrique, `- ` un élément. Le lien
/// « Full changelog » est retiré (la fenêtre a le sien), comme le gras et le code du Markdown.
fn parse_notes(body: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("Full changelog") || line.starts_with("Historique complet") {
            continue;
        }
        if line.starts_with('#') {
            let title = line.trim_start_matches('#').trim();
            let kind = match title.to_lowercase().as_str() {
                "features" | "nouveautés" => SectionKind::Features,
                "bug fixes" | "corrections" => SectionKind::Fixes,
                _ => SectionKind::Other(title.to_string()),
            };
            sections.push(Section { kind, items: Vec::new() });
            continue;
        }
        let bullet = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        let text = bullet.unwrap_or(line).trim().replace("**", "").replace('`', "");
        if sections.is_empty() {
            sections.push(Section { kind: SectionKind::Untitled, items: Vec::new() });
        }
        let items = &mut sections.last_mut().unwrap().items;
        match items.last_mut() {
            // suite d'un élément écrit sur plusieurs lignes
            Some(last) if bullet.is_none() && raw.starts_with([' ', '\t']) => {
                last.push(' ');
                last.push_str(&text);
            }
            _ => items.push(text),
        }
    }
    sections.retain(|s| !s.items.is_empty());
    sections
}

// ------------------------------------------------------------------ installation

fn update_dir() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").context(tr!("dossier LOCALAPPDATA introuvable", "LOCALAPPDATA folder not found"))?;
    Ok(PathBuf::from(base).join("PlanetStudio").join("update"))
}

/// Ancien exécutable laissé par une mise à jour (Windows ne supprime pas un .exe en cours
/// d'utilisation) : supprimé au démarrage suivant.
fn old_exe(exe: &Path) -> PathBuf {
    exe.with_extension("exe.old")
}

/// Vrai une fois une mise à jour installée : l'exécutable en place n'est plus celui qui tourne.
static REPLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Exécutable de la version qui tourne, même si une mise à jour vient de prendre sa place.
pub fn running_exe() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(if REPLACED.load(Ordering::Relaxed) { old_exe(&exe) } else { exe })
}

fn cleanup_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_exe(&exe));
    }
}

fn download_and_install(rel: &Release, progress: &DownloadProgress) -> Result<()> {
    let exe = std::env::current_exe().context(tr!("emplacement de PlanetStudio introuvable", "PlanetStudio location not found"))?;
    let dir = update_dir()?;
    std::fs::create_dir_all(&dir).with_context(|| trf!("création de {}", "creating {}", dir.display()))?;
    let archive = dir.join(format!("{ZIP_NAME}.part"));
    struct Remove(PathBuf);
    impl Drop for Remove {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _guard = Remove(archive.clone());

    // 1) téléchargement
    let expected = fetch_text(&rel.sha_url)?;
    let expected = expected.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("{}", trf!("fichier .sha256 de la version {} invalide", "invalid .sha256 file for version {}", rel.version));
    }
    let mut c = ffmpeg::command(&curl()?);
    c.args(["--location", "--fail", "--silent", "--show-error", "--retry", "2", "--output"])
        .arg(&archive)
        .args(["--header", "User-Agent: PlanetStudio-updater"])
        .arg(&rel.zip_url);
    c.stderr(Stdio::piped());
    let mut child = c.spawn().context(tr!("lancement de curl", "starting curl"))?;
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if progress.cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            bail!(tr!("mise à jour annulée", "update cancelled"));
        }
        progress.bytes.store(std::fs::metadata(&archive).map(|m| m.len()).unwrap_or(0), Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(150));
    };
    let log = errors.join().unwrap_or_default();
    if !status.success() {
        bail!("{}", trf!("téléchargement impossible : {}", "download failed: {}", log.trim().lines().last().unwrap_or(tr!("erreur réseau", "network error"))));
    }

    // 2) vérification : taille annoncée par GitHub, puis empreinte SHA-256
    progress.stage.store(1, Ordering::Relaxed);
    let size = std::fs::metadata(&archive)?.len();
    progress.bytes.store(size, Ordering::Relaxed);
    if size != rel.zip_size {
        bail!("{}", trf!("fichier reçu inattendu ({size} octets au lieu de {})", "unexpected file received ({size} bytes instead of {})", rel.zip_size));
    }
    if ffmpeg::sha256_file(&archive)? != expected {
        bail!(tr!("empreinte SHA-256 incorrecte : fichier refusé", "wrong SHA-256 checksum: file rejected"));
    }

    // 3) extraction de l'exécutable à côté de l'actuel, puis échange des deux fichiers
    progress.stage.store(2, Ordering::Relaxed);
    let new_exe = exe.with_extension("exe.new");
    extract_exe(&archive, &new_exe)?;
    swap_exe(&exe, &new_exe)?;
    REPLACED.store(true, Ordering::Relaxed);
    Ok(())
}

fn extract_exe(archive: &Path, target: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?).context(tr!("archive illisible", "unreadable archive"))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name().replace('\\', "/");
        if name.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(EXE_NAME)) {
            let mut out = std::fs::File::create(target).with_context(|| {
                trf!("écriture impossible dans {} (dossier protégé ?)", "cannot write to {} (protected folder?)", target.parent().unwrap_or(target).display())
            })?;
            std::io::copy(&mut entry, &mut out)?;
            return Ok(());
        }
    }
    bail!("{}", trf!("{EXE_NAME} absent de l'archive", "{EXE_NAME} missing from the archive"))
}

/// Windows permet de renommer un .exe en cours d'exécution (pas de le supprimer) : l'actuel
/// devient `.exe.old`, le nouveau prend sa place.
fn swap_exe(exe: &Path, new_exe: &Path) -> Result<()> {
    let old = old_exe(exe);
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(new_exe);
        return Err(e).context(tr!("remplacement de l'exécutable impossible", "could not replace the executable"));
    }
    if let Err(e) = std::fs::rename(new_exe, exe) {
        // remet l'ancienne version en place
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(new_exe);
        return Err(e).context(tr!("remplacement de l'exécutable impossible", "could not replace the executable"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
        assert_eq!(parse_version("v1.2.3-beta.1"), Some((1, 2, 3)));
    }

    #[test]
    fn release_json() {
        let json = r#"{
            "tag_name": "v0.2.0", "body": "Nouveautés", "html_url": "https://github.com/x/y/releases/tag/v0.2.0",
            "assets": [
                {"name": "PlanetStudio-windows-x64.zip", "size": 1234, "browser_download_url": "https://e/zip"},
                {"name": "PlanetStudio-windows-x64.zip.sha256", "size": 90, "browser_download_url": "https://e/sha"}
            ]}"#;
        let r = parse_release(json, "0.1.0").unwrap().unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.zip_size, 1234);
        assert_eq!(r.sha_url, "https://e/sha");
        assert_eq!(r.notes.english, [Section { kind: SectionKind::Untitled, items: vec!["Nouveautés".into()] }]);
        assert!(parse_release(json, "0.2.0").unwrap().is_none());
        let no_assets = r#"{"tag_name": "v9.0.0", "html_url": "u", "assets": []}"#;
        assert!(parse_release(no_assets, "0.1.0").is_err());
    }

    #[test]
    fn notes() {
        let body = "### Features\r\n\r\n- Camera: **eased** speed\r\n- Export: a window asks\r\n  before `replacing`\r\n\r\n\
                    ### Bug fixes\r\n\r\n* Terrain: open shafts\r\n\r\n### Known issues\r\n- One\r\n### Empty\r\n\r\n\
                    Full changelog: https://github.com/x/y/compare/v1...v2";
        let section = |kind, items: &[&str]| Section { kind, items: items.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse_notes(body),
            [
                section(SectionKind::Features, &["Camera: eased speed", "Export: a window asks before replacing"]),
                section(SectionKind::Fixes, &["Terrain: open shafts"]),
                section(SectionKind::Other("Known issues".into()), &["One"]),
            ]
        );
        // Release sans rubriques, comme celles d'avant CHANGELOG.md
        assert_eq!(parse_notes("- A\n- B\n\nFull changelog: u"), [section(SectionKind::Untitled, &["A", "B"])]);
        assert!(parse_notes("").is_empty());
    }

    #[test]
    fn notes_in_two_languages() {
        let section = |kind, item: &str| Section { kind, items: vec![item.into()] };
        let body = format!(
            "### Features\r\n\r\n- New\r\n\r\n<details>\r\n{FRENCH_BLOCK}\r\n\r\n### Nouveautés\r\n\r\n- Neuf\r\n\r\n\
             ### Corrections\r\n\r\n- Réparé\r\n\r\n</details>\r\n\r\nFull changelog: u"
        );
        let notes = split_notes(&body);
        assert_eq!(notes.english, [section(SectionKind::Features, "New")]);
        assert_eq!(notes.french, [section(SectionKind::Features, "Neuf"), section(SectionKind::Fixes, "Réparé")]);
        // les tests tournent en français
        assert_eq!(notes.current(), notes.french);
        // version publiée sans traduction : l'anglais
        let notes = split_notes("- New");
        assert_eq!(notes.current(), [section(SectionKind::Untitled, "New")]);
        // le workflow de publication écrit le bloc que l'application cherche (`n : retour à la ligne
        // de PowerShell)
        assert!(include_str!("../../../.github/workflows/release.yml").contains(&format!("<details>`n{FRENCH_BLOCK}`n`n$french")));
    }

    /// `CHANGELOG.md` et `CHANGELOG.fr.md` ont les mêmes versions, les mêmes rubriques (que la
    /// fenêtre reconnaît) et autant de lignes dans chacune.
    #[test]
    fn changelogs_match() {
        let outline = |text: &str| -> Vec<(String, Vec<(SectionKind, usize)>)> {
            let text = text.replace("\r\n", "\n");
            text.split("\n## ")
                .skip(1)
                .map(|version| {
                    let (name, body) = version.split_once('\n').unwrap_or((version, ""));
                    let name = if name.trim() == "Non publié" { "Unreleased" } else { name.trim() };
                    (name.to_string(), parse_notes(body).into_iter().map(|s| (s.kind, s.items.len())).collect())
                })
                .collect()
        };
        let english = outline(include_str!("../../../CHANGELOG.md"));
        assert_eq!(english, outline(include_str!("../../../CHANGELOG.fr.md")));
        assert!(!english.is_empty());
        for (version, sections) in &english {
            for (kind, _) in sections {
                assert!(matches!(kind, SectionKind::Features | SectionKind::Fixes), "{version} : {kind:?}");
            }
        }
    }

    #[test]
    fn swap() {
        let dir = std::env::temp_dir().join("planet_studio_swap_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("planet-studio.exe");
        let new = exe.with_extension("exe.new");
        std::fs::write(&exe, b"ancien").unwrap();
        std::fs::write(&new, b"nouveau").unwrap();
        swap_exe(&exe, &new).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"nouveau");
        assert_eq!(std::fs::read(old_exe(&exe)).unwrap(), b"ancien");
        assert!(!new.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
