//! Construction de la liste des noms de fichiers.
//!
//! Les .pack2 ne stockent que le CRC64 des noms. On retrouve les noms en
//! cherchant, dans le contenu de tous les assets, des chaînes du type
//! `Quelque_Chose.ext`, puis on garde celles dont le hash existe.
//!
//! D'autres noms demandent de connaître le format ou les conventions du jeu : ceux que les sons,
//! les effets et les interfaces portent en eux ([`find_internal_names`]) et ceux qui se
//! construisent (terrain des cartes, variantes : [`derived_names`]). Pistes reprises de Mandible
//! (<https://github.com/PS2Sanctuary/Mandible>).

use crate::pack::AssetIndex;
use anyhow::Result;
use rayon::prelude::*;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const EXTS: &[&str] = &[
    "dme", "dma", "adr", "agr", "dds", "mrn", "xml", "txt", "fxo", "gfx", "zone", "lst", "apx",
    "efb", "fsb", "bnk", "wem", "ttf", "png", "jpg", "tga", "ini", "json", "def", "prsb", "cnk0",
    "cnk1", "cnk2", "cnk3", "cnk4", "cnk5", "gcnk", "tome", "mat", "fxd", "ini", "lua", "dat",
    "playerstudio", "swf", "ogg", "wav", "mp3", "bin", "crc", "csv", "nsa", "ani", "skel", "pss",
];

fn is_name_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.' || c == b' '
}

/// Extrait des candidats de noms de fichiers d'un bloc binaire.
pub fn scrape(data: &[u8], out: &mut HashSet<String>) {
    let n = data.len();
    let mut i = 0;
    while i < n {
        if data[i] != b'.' {
            i += 1;
            continue;
        }
        // extension : lettres/chiffres après le point
        let mut j = i + 1;
        while j < n && data[j].is_ascii_alphanumeric() && j - i <= 13 {
            j += 1;
        }
        let ext = &data[i + 1..j];
        if ext.is_empty() || ext.len() > 12 {
            i += 1;
            continue;
        }
        let ext_l = String::from_utf8_lossy(ext).to_ascii_lowercase();
        if !EXTS.contains(&ext_l.as_str()) {
            i = j;
            continue;
        }
        // remonter le nom
        let mut s = i;
        while s > 0 && is_name_char(data[s - 1]) && i - s < 200 {
            s -= 1;
        }
        // retirer espaces de tête
        while s < i && data[s] == b' ' {
            s += 1;
        }
        if i > s {
            let name = String::from_utf8_lossy(&data[s..j]).to_string();
            out.insert(name.clone());
            // un préfixe avec des espaces peut contenir du texte parasite
            if let Some(p) = name.rfind(' ') {
                out.insert(name[p + 1..].to_string());
            }
        }
        i = j;
    }
}

/// Parcourt tous les assets (en parallèle) et retourne les noms trouvés.
pub fn build(index: &AssetIndex, progress: &AtomicUsize) -> HashSet<String> {
    let entries: Vec<_> = index.entries.values().copied().collect();
    entries
        .par_iter()
        .fold(HashSet::new, |mut acc, e| {
            progress.fetch_add(1, Ordering::Relaxed);
            if e.length < 256 * 1024 * 1024 {
                if let Ok(data) = index.read_entry(e) {
                    // les DDS ne contiennent pas de noms, et celui d'un son est sans extension
                    // (voir `internal_names`) : on évite de les scanner
                    let skip = data.starts_with(b"DDS ")
                        || data.starts_with(b"FSB5")
                        || data.starts_with(b"RIFF")
                        || data.starts_with(b"OggS");
                    if !skip {
                        scrape(&data, &mut acc);
                    }
                }
            }
            acc
        })
        .reduce(HashSet::new, |mut a, b| {
            a.extend(b);
            a
        })
}

/// Variantes dérivées (LOD, etc.) pour trouver plus de fichiers.
pub fn derive_variants(names: &HashSet<String>) -> HashSet<String> {
    let mut out = HashSet::new();
    for n in names {
        let lower = n.to_ascii_lowercase();
        if let Some(stem) = lower.strip_suffix(".dme").map(|_| &n[..n.len() - 4]) {
            for lod in 0..4 {
                let base = stem.trim_end_matches(|c: char| c.is_ascii_digit());
                let base = base
                    .strip_suffix("_LOD")
                    .or_else(|| base.strip_suffix("_lod"))
                    .or_else(|| base.strip_suffix("_Lod"))
                    .unwrap_or(stem);
                out.insert(format!("{base}_LOD{lod}.dme"));
                out.insert(format!("{base}_LOD{lod}.dma"));
            }
            out.insert(format!("{stem}.adr"));
        }
        if let Some(stem) = lower.strip_suffix(".adr").map(|_| &n[..n.len() - 4]) {
            out.insert(format!("{stem}_LOD0.dme"));
            out.insert(format!("{stem}.agr"));
        }
    }
    out
}

pub fn save(index: &AssetIndex, path: &Path) -> Result<()> {
    let mut names: Vec<&String> = index.names.values().collect();
    names.sort_by_key(|s| s.to_ascii_lowercase());
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    for n in names {
        writeln!(f, "{n}")?;
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Vec<String>> {
    let s = std::fs::read_to_string(path)?;
    Ok(s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
}

/// Charge la namelist depuis le cache ou la reconstruit.
pub fn load_or_build(index: &mut AssetIndex, cache: &Path, progress: &AtomicUsize) -> Result<()> {
    // client d'août 2014 : les archives .pack donnent déjà tous les noms
    if index.is_2014() {
        return Ok(());
    }
    let loaded = load(cache).map(|names| index.add_names(names)).unwrap_or(0) > 0;
    if !loaded {
        let mut found = build(index, progress);
        let variants = derive_variants(&found);
        found.extend(variants);
        index.add_names(found);
        if let Some(parent) = cache.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        save(index, cache)?;
    }
    // caches à part : une namelist déjà en cache est complétée sans être reconstruite
    load_or_find(index, &cache.with_file_name("namelist_internes.txt"), find_internal_names);
    load_or_find(index, &cache.with_file_name("namelist_acteurs.txt"), guess_actor_names);
    // immédiat, et propre aux archives ouvertes : pas de cache
    let derived = derived_names(index);
    index.add_names(derived);
    Ok(())
}

/// Ajoute les noms donnés par `find`, depuis leur cache ou en les cherchant (une seule fois).
fn load_or_find(index: &mut AssetIndex, path: &Path, find: fn(&AssetIndex) -> Vec<String>) {
    if let Ok(names) = load(path) {
        index.add_names(names);
        return;
    }
    let names = find(index);
    index.add_names(names.iter().cloned());
    let mut f = match std::fs::File::create(path) {
        Ok(f) => std::io::BufWriter::new(f),
        Err(_) => return,
    };
    for n in &names {
        let _ = writeln!(f, "{n}");
    }
}

/// Signatures des effets DX11 compilés (`.dx11efb`), selon la version du client.
const DX11_EFFECT_MAGICS: [[u8; 4]; 3] = [[0, 0, 3, 1], [1, 0, 4, 1], [1, 0, 5, 1]];
/// Place du nom d'un effet DX11 (terminé par un zéro).
const DX11_EFFECT_NAME_AT: usize = 0x78;

/// Interface Scaleform (`.gfx`), compressée ou non.
fn is_gfx(data: &[u8]) -> bool {
    data.starts_with(b"CFX") || data.starts_with(b"GFX")
}

/// Le début d'un asset annonce un format qui porte des noms (voir [`internal_names`]).
fn has_internal_names(head: &[u8]) -> bool {
    head.starts_with(b"FSB5") || is_gfx(head) || DX11_EFFECT_MAGICS.iter().any(|m| head.starts_with(m))
}

/// Chaîne terminée par un zéro, si elle peut être un nom de fichier.
fn name_at(data: &[u8], at: usize) -> Option<String> {
    let rest = data.get(at..)?;
    let name = &rest[..rest.iter().position(|&b| b == 0)?];
    (!name.is_empty() && name.iter().all(|&c| is_name_char(c))).then(|| String::from_utf8_lossy(name).into_owned())
}

/// Candidats tirés du contenu d'un asset : le nom d'un son ou d'un effet, qui est aussi celui de
/// son fichier, et les fichiers cités par une interface (compressée : [`scrape`] n'y voit rien).
fn internal_names(data: &[u8]) -> Vec<String> {
    if data.starts_with(b"FSB5") {
        return crate::fsb::name(data).map(|n| format!("{n}.fsb")).into_iter().collect();
    }
    if DX11_EFFECT_MAGICS.iter().any(|m| data.starts_with(m)) {
        return name_at(data, DX11_EFFECT_NAME_AT).map(|n| format!("{n}.dx11efb")).into_iter().collect();
    }
    let mut found = HashSet::new();
    if is_gfx(data) {
        // 8 octets d'en-tête, puis un flux zlib pour `CFX`
        let mut body = Vec::new();
        match data.get(8..) {
            // une fin de flux abîmée laisse lisible ce qui la précède
            Some(z) if data[0] == b'C' => drop(flate2::read::ZlibDecoder::new(z).read_to_end(&mut body)),
            Some(b) => body.extend_from_slice(b),
            None => {}
        }
        scrape(&body, &mut found);
        with_gfx_of_swf(&mut found);
    }
    found.into_iter().collect()
}

/// Les interfaces se citent sous leur nom de source (`.swf`) ; les archives ont le `.gfx`.
fn with_gfx_of_swf(names: &mut HashSet<String>) {
    let gfx: Vec<String> = names
        .iter()
        .filter_map(|n| n.rsplit_once('.'))
        .filter(|(_, ext)| ext.eq_ignore_ascii_case("swf"))
        .map(|(stem, _)| format!("{stem}.gfx"))
        .collect();
    names.extend(gfx);
}

/// Listes des écrans du jeu, citées par les interfaces : elles nomment les `.gfx`.
const WIDGET_LISTS: [&str; 2] = ["PCWidgetDefinitions.xml", "PS4WidgetDefinitions.xml"];

/// Noms que les assets anonymes portent en eux (sons, effets, interfaces), vérifiés par le hash
/// de l'index.
pub fn find_internal_names(index: &AssetIndex) -> Vec<String> {
    let mut found: HashSet<String> =
        scan_unnamed(index, 256 << 20, has_internal_names, |_, data| internal_names(data)).into_iter().collect();
    for list in WIDGET_LISTS {
        if let Ok(data) = index.read(list) {
            scrape(&data, &mut found);
        }
    }
    with_gfx_of_swf(&mut found);
    new_names(index, found)
}

/// Garde les noms présents dans l'index et encore inconnus, une fois chacun, triés.
fn new_names(index: &AssetIndex, found: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut found: Vec<String> = found.into_iter().collect();
    found.sort_unstable();
    let mut seen = HashSet::new();
    found.retain(|n| {
        let h = crate::hash::name_hash(n);
        index.entries.contains_key(&h) && !index.names.contains_key(&h) && seen.insert(h)
    });
    found.sort_by_key(|s| s.to_ascii_lowercase());
    found
}

/// Cartes absentes de la table des terrains, ou citées sous un autre nom (`VR_Training`).
const EXTRA_WORLDS: [&str; 3] = ["VR", "Desolation", "OutfitWars"];

/// Noms qui se construisent à partir d'autres : fichiers de terrain des cartes, collisions des
/// acteurs (`.cdt`) et réseaux d'animation du client 64 bits (`…X64.mrn`).
pub fn derived_names(index: &AssetIndex) -> Vec<String> {
    let mut out = Vec::new();
    for n in index.names.values() {
        match n.rsplit_once('.') {
            Some((stem, ext)) if ext.eq_ignore_ascii_case("adr") => out.push(format!("{stem}.cdt")),
            Some((stem, ext)) if ext.eq_ignore_ascii_case("mrn") => out.push(format!("{stem}X64.mrn")),
            _ => {}
        }
    }
    let table = index.read("ObjectTerrainData.xml").unwrap_or_default();
    let table = String::from_utf8_lossy(&table);
    let mut worlds: Vec<&str> = table.split("DataName=\"").skip(1).filter_map(|s| s.split('"').next()).collect();
    worlds.extend(EXTRA_WORLDS);
    worlds.sort_unstable();
    worlds.dedup();
    for w in worlds {
        // la table cite aussi des salles et des cartes retirées
        if index.contains(&format!("{w}.zone")) {
            world_files(w, &mut out);
        }
    }
    new_names(index, out)
}

/// Fichiers d'une carte : zones, tuiles de la vue d'ensemble, chunks et `.tome`. Les coordonnées
/// des chunks sont en tuiles de 64 m et avancent de la largeur du chunk (voir [`crate::terrain`]).
fn world_files(world: &str, out: &mut Vec<String>) {
    out.extend(["Areas.xml", ".zone", ".vnfo"].map(|s| format!("{world}{s}")));
    out.extend((0..4).map(|lod| format!("{world}_TileInfo_LOD{lod}.txt")));
    for (level, step) in [4, 4, 8, 16, 32, 64].into_iter().enumerate() {
        for a in (-64..64).step_by(step) {
            out.extend((-64..64).step_by(step).map(|b| format!("{world}_{a}_{b}.cnk{level}")));
        }
    }
    for a in -4..4 {
        out.extend((-4..4).map(|b| format!("{world}_{a}_{b}.tome")));
    }
}

/// Suffixes essayés après un préfixe du nom d'un modèle ou d'une texture de l'acteur : variantes
/// de faction (`_TR`, `_NC`, `_VS`…), d'état et de numéro.
const ACTOR_SUFFIXES: &[&str] = &[
    "", "_TR", "_NC", "_VS", "_NS", "_Neutral", "_Orange", "_Destroyed", "_Grey", "_Gray", "_Red", "_Blue",
    "_Purple", "_Yellow", "_Green", "_Off", "_On", "_Small", "_Large", "_Big", "_01", "_02", "_03", "_001",
    "_002", "_A", "_B",
];

/// Suffixes des textures (`_C`, `_N`…) retirés pour retrouver le nom de l'objet.
const TEXTURE_SUFFIXES: &[&str] = &["c", "n", "s", "ds", "dn", "dnm", "bm", "oc", "d", "tc"];

/// Radicaux des fichiers cités par un acteur : modèle, palette, textures, réseau d'animation,
/// sans extension ni suffixe de LOD ou de texture.
fn actor_stems(xml: &str) -> Vec<String> {
    let mut stems: Vec<String> = Vec::new();
    for attr in ["fileName=\"", "paletteName=\"", "textureName=\""] {
        for (i, _) in xml.match_indices(attr) {
            let rest = &xml[i + attr.len()..];
            let Some(end) = rest.find('"') else { continue };
            let Some((stem, ext)) = rest[..end].rsplit_once('.') else { continue };
            let lower = stem.to_ascii_lowercase();
            // `_LOD0`, `_Lod1`, `_LOD0_LODAuto`… : on coupe au premier `_lod<chiffre>`
            let cut = lower
                .match_indices("_lod")
                .find(|(j, _)| lower.as_bytes().get(j + 4).is_some_and(|c| c.is_ascii_digit()))
                .map(|(j, _)| j);
            let mut s = &stem[..cut.unwrap_or(stem.len())];
            if ext.eq_ignore_ascii_case("dds") {
                if let Some((head, suf)) = s.rsplit_once('_') {
                    if TEXTURE_SUFFIXES.contains(&suf.to_ascii_lowercase().as_str()) {
                        s = head;
                    }
                }
            }
            if s.contains('_') && !stems.iter().any(|t| t == s) {
                stems.push(s.to_string());
            }
        }
    }
    stems.sort_by_key(|s| std::cmp::Reverse(s.len()));
    stems
}

/// Devine le nom d'un acteur dont on connaît le hash, d'après les fichiers qu'il cite : un
/// préfixe d'un de leurs noms (découpé aux `_`), suivi d'un suffixe de [`ACTOR_SUFFIXES`].
pub fn guess_actor_name(hash: u64, xml: &str) -> Option<String> {
    for stem in actor_stems(xml) {
        let parts: Vec<&str> = stem.split('_').collect();
        for k in (2..=parts.len()).rev() {
            let prefix = parts[..k].join("_");
            for suf in ACTOR_SUFFIXES {
                let cand = format!("{prefix}{suf}.adr");
                if crate::hash::name_hash(&cand) == hash {
                    return Some(cand);
                }
            }
        }
    }
    None
}

/// Octets bruts lus pour reconnaître un asset : les tables de Huffman en tête d'un flux zlib en
/// prennent jusqu'à 300 environ, et rien ne se décompresse sans elles.
const HEAD_LEN: usize = 512;

/// Premiers octets décompressés d'un asset, lus à partir d'un début de son bloc brut.
fn head_bytes(raw_head: &[u8], n: usize) -> Vec<u8> {
    if raw_head.len() >= 8 && raw_head[0..4] == [0xA1, 0xB2, 0xC3, 0xD4] {
        let mut out = Vec::with_capacity(n);
        let mut dec = flate2::read::ZlibDecoder::new(&raw_head[8..]);
        let mut buf = [0u8; 64];
        while out.len() < n {
            match dec.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => out.extend_from_slice(&buf[..k]),
            }
        }
        out
    } else {
        raw_head[..raw_head.len().min(n)].to_vec()
    }
}

/// Retrouve le nom des acteurs (`.adr`) que rien ne cite dans les fichiers du client : ceux que
/// le serveur fait apparaître (boucliers des bases aux couleurs des factions, portes IFF, tubes
/// de gravité, points de capture…). Leur nom se déduit des fichiers qu'ils citent eux-mêmes,
/// vérifié par le hash de l'index.
pub fn guess_actor_names(index: &AssetIndex) -> Vec<String> {
    // un acteur est un petit XML
    let mut names = scan_unnamed(
        index,
        1 << 20,
        |head| head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head).starts_with(b"<ActorRuntime"),
        |hash, data| guess_actor_name(hash, &String::from_utf8_lossy(data)),
    );
    names.sort_by_key(|s| s.to_ascii_lowercase());
    names
}

/// Lit les assets sans nom de moins de `max_len` octets dont le début (16 octets décompressés)
/// plaît à `accept`, et rassemble ce que `extract` tire de leur hash et de leur contenu.
fn scan_unnamed<I: IntoIterator<Item = String>>(
    index: &AssetIndex,
    max_len: u64,
    accept: impl Fn(&[u8]) -> bool + Sync,
    extract: impl Fn(u64, &[u8]) -> I + Sync,
) -> Vec<String> {
    use std::io::{Seek, SeekFrom};
    let mut by_pack: Vec<Vec<crate::pack::AssetEntry>> = vec![Vec::new(); index.packs.len()];
    for (h, e) in &index.entries {
        if !index.names.contains_key(h) && e.length < max_len {
            by_pack[e.pack as usize].push(*e);
        }
    }
    by_pack
        .into_par_iter()
        .enumerate()
        .flat_map_iter(|(p, mut entries)| {
            entries.sort_by_key(|e| e.offset);
            let mut out = Vec::new();
            let Ok(mut f) = std::fs::File::open(&index.packs[p]) else { return out };
            for e in entries {
                let mut head = vec![0u8; (e.length as usize).min(HEAD_LEN)];
                if f.seek(SeekFrom::Start(e.offset)).is_err() || f.read_exact(&mut head).is_err() {
                    continue;
                }
                if !accept(&head_bytes(&head, 16)) {
                    continue;
                }
                if let Ok(data) = index.read_entry(&e) {
                    out.extend(extract(e.name_hash, &data));
                }
            }
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une interface compressée cite ses images et d'autres interfaces (`.swf` → `.gfx`).
    #[test]
    fn names_inside_assets() {
        let mut gfx = b"CFX\x0c\0\0\0\0".to_vec();
        let mut z = flate2::write::ZlibEncoder::new(&mut gfx, flate2::Compression::fast());
        z.write_all(b"\x01HUD_Map.swf\0\x02img123.dds\0").unwrap();
        z.finish().unwrap();
        let mut names = internal_names(&gfx);
        names.sort();
        assert_eq!(names, ["HUD_Map.gfx", "HUD_Map.swf", "img123.dds"]);

        let mut effect = vec![0u8; DX11_EFFECT_NAME_AT];
        effect[..4].copy_from_slice(&DX11_EFFECT_MAGICS[0]);
        effect.extend_from_slice(b"SkyDome\0reste");
        assert_eq!(internal_names(&effect), ["SkyDome.dx11efb"]);
        assert!(internal_names(&effect[..DX11_EFFECT_NAME_AT]).is_empty());
        assert!(internal_names(b"CFX").is_empty());
    }

    #[test]
    fn world_file_names() {
        let mut out = Vec::new();
        world_files("Indar", &mut out);
        for n in ["Indar.zone", "Indar_-64_-64.cnk0", "Indar_4_-8.cnk1", "Indar_-32_32.cnk4", "Indar_-4_3.tome"] {
            assert!(out.iter().any(|o| o == n), "{n}");
        }
    }

    /// Le nom d'une variante de faction se retrouve à partir de son modèle et de sa palette.
    #[test]
    fn guess_faction_actor() {
        let xml = r#"<ActorRuntime>
    <Base fileName="Common_Props_IFFDoor_SpawnRoomShield_OneWay_LOD0.dme" paletteName="Common_Props_IFFDoor_SpawnRoomShield_OneWay_TR_Lod0.dma" />
    <Alias aliasName="Default0" textureName="grey_reducespec25_OC.dds" />
</ActorRuntime>"#;
        let want = "Common_Props_IFFDoor_SpawnRoomShield_OneWay_TR.adr";
        assert_eq!(guess_actor_name(crate::hash::name_hash(want), xml).as_deref(), Some(want));
        assert_eq!(guess_actor_name(crate::hash::name_hash("Autre_Chose.adr"), xml), None);
    }
}
