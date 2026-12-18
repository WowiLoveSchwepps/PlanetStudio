//! Arborescence des clips du jeu pour l'onglet Animations.
//!
//! Les noms Morpheme suivent le schéma « Male_<Arme>_<Action...>_<Variante> » : on range
//! par catégorie (armes, outils, véhicules), famille d'arme (Pistol, Pistol003...), arme,
//! puis par les mots de l'action (Crouch > Walk > North...), en ne découpant que les
//! dossiers trop longs.

use std::collections::HashMap;

/// Séparateurs ignorés au début des libellés (quelques noms du jeu contiennent une espace).
const SEP: &[char] = &['_', ' '];
/// Au-delà, un dossier est découpé selon le mot suivant du nom.
const LEAF_MAX: usize = 20;
/// Groupes plus petits : leurs clips restent dans le dossier parent.
const MIN_FOLDER: usize = 3;
/// Niveaux de découpage sous l'arme.
const MAX_DEPTH: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Group {
    Weapons,
    Tools,
    Vehicles,
    General,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Weapons => tr!("Armes", "Weapons"),
            Group::Tools => tr!("Outils", "Tools"),
            Group::Vehicles => tr!("Véhicules", "Vehicles"),
            Group::General => tr!("Général", "General"),
        }
    }
}

#[derive(Default, Debug)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub leaves: Vec<Leaf>,
}

#[derive(Debug)]
pub struct Node {
    /// identifiant stable du dossier (sans le nombre de clips), pour l'état ouvert/fermé
    pub key: String,
    label: String,
    group: Option<Group>,
    pub count: usize,
    pub tree: Tree,
}

impl Node {
    pub fn label(&self) -> &str {
        match self.group {
            Some(g) => g.label(),
            None => &self.label,
        }
    }
}

#[derive(Debug)]
pub struct Leaf {
    /// indice du clip dans la liste complète
    pub idx: usize,
    /// nom sans la partie déjà donnée par les dossiers
    pub label: String,
}

struct Item<'a> {
    idx: usize,
    name: &'a str,
    /// mots du nom (plages d'octets) : sexe, arme, puis chaque mot de l'action
    toks: Vec<(usize, usize)>,
    /// fin du sexe (« Male »), début des libellés par défaut
    base: usize,
}

impl Item<'_> {
    fn tok(&self, i: usize) -> Option<&str> {
        self.toks.get(i).map(|&(a, b)| &self.name[a..b])
    }

    fn leaf(&self, prefix: usize) -> Leaf {
        let rest = self.name[prefix.min(self.name.len())..].trim_start_matches(SEP);
        let label = if rest.is_empty() { self.name[self.base..].trim_start_matches(SEP) } else { rest };
        Leaf { idx: self.idx, label: if label.is_empty() { self.name.to_string() } else { label.to_string() } }
    }
}

/// Construit l'arborescence des clips `(indice, nom)`, déjà triés par nom.
pub fn build(clips: &[(usize, &str)]) -> Tree {
    let items: Vec<Item> = clips.iter().map(|&(idx, name)| item(idx, name)).collect();
    let refs: Vec<&Item> = items.iter().collect();

    // sexe (un seul dans ThirdPerson.mrn : le niveau disparaît alors)
    let mut tree = Tree::default();
    for (key, g) in group_by(&refs, |it| it.tok(0).filter(|_| it.toks.len() > 1).map(str::to_ascii_lowercase)) {
        match key {
            None => tree.leaves.extend(g.iter().map(|it| it.leaf(0))),
            Some(k) => {
                let label = g[0].tok(0).unwrap_or_default().to_string();
                let sub = by_group(&g, &k);
                push_folder(&mut tree, k, label, None, sub);
            }
        }
    }
    flatten(tree)
}

/// Armes / outils / véhicules / général, puis familles d'armes.
fn by_group(items: &[&Item], key: &str) -> Tree {
    let mut groups: Vec<(Group, Vec<&Item>)> = Vec::new();
    for it in items {
        let g = classify(it);
        match groups.iter_mut().find(|(k, _)| *k == g) {
            Some((_, v)) => v.push(it),
            None => groups.push((g, vec![it])),
        }
    }
    groups.sort_by_key(|(g, _)| *g);
    let mut tree = Tree::default();
    for (g, v) in groups {
        let sub = by_family(&v, &format!("{key}/{g:?}"));
        push_folder(&mut tree, format!("{key}/{g:?}"), String::new(), Some(g), sub);
    }
    flatten(tree)
}

/// Familles (Pistol : Pistol, Pistol003, PistolAuto001...) quand elles ont plusieurs armes.
fn by_family(items: &[&Item], key: &str) -> Tree {
    // même arme à la casse près (« AceTool » et « Acetool ») : même famille
    let mut fams: HashMap<String, String> = HashMap::new();
    for it in items {
        if let Some(w) = it.tok(1) {
            fams.entry(w.to_ascii_lowercase()).or_insert_with(|| family(w));
        }
    }
    let mut tree = Tree::default();
    for (fam, g) in group_by(items, |it| it.tok(1).map(|w| fams[&w.to_ascii_lowercase()].clone())) {
        let Some(fam) = fam else {
            tree.leaves.extend(g.iter().map(|it| it.leaf(it.base)));
            continue;
        };
        let weapons = group_by(&g, |it| it.tok(1).map(str::to_ascii_lowercase));
        if weapons.len() > 1 && g.len() >= MIN_FOLDER {
            let label = family_label(g[0].tok(1).unwrap_or_default()).to_string();
            let fkey = format!("{key}/{fam}");
            let mut sub = Tree::default();
            for (w, wg) in weapons {
                add_weapon(&mut sub, &fkey, w.unwrap_or_default(), wg);
            }
            sort_folders(&mut sub);
            push_folder(&mut tree, fkey, label, None, sub);
        } else {
            for (w, wg) in weapons {
                add_weapon(&mut tree, key, w.unwrap_or_default(), wg);
            }
        }
    }
    sort_folders(&mut tree);
    tree
}

fn add_weapon(tree: &mut Tree, key: &str, weapon: String, items: Vec<&Item>) {
    if items.len() < MIN_FOLDER {
        tree.leaves.extend(items.iter().map(|it| it.leaf(it.base)));
        return;
    }
    let label = items[0].tok(1).unwrap_or_default().to_string();
    let sub = if items.len() <= LEAF_MAX { leaves(&items, 2) } else { by_words(&items, 2, 0, &format!("{key}/{weapon}")) };
    push_folder(tree, format!("{key}/{weapon}"), label, None, sub);
}

/// Découpe selon le mot `d` de l'action.
fn by_words(items: &[&Item], d: usize, depth: usize, key: &str) -> Tree {
    let mut tree = Tree::default();
    for (w, g) in group_by(items, |it| it.tok(d).map(str::to_ascii_lowercase)) {
        if w.is_none() || g.len() < MIN_FOLDER {
            tree.leaves.extend(g.iter().map(|it| it.leaf(it.toks[d - 1].1)));
            continue;
        }
        // mots communs à tout le groupe : un seul dossier (« Back » + « Pedal » -> « BackPedal »)
        let mut e = d + 1;
        while let Some(t) = g[0].tok(e) {
            if g.iter().all(|it| it.tok(e).is_some_and(|u| u.eq_ignore_ascii_case(t))) {
                e += 1;
            } else {
                break;
            }
        }
        let first = g[0];
        let label = first.name[first.toks[d].0..first.toks[e - 1].1].trim_matches(SEP).to_string();
        let fkey = format!("{key}/{}", label.to_ascii_lowercase());
        let sub = if g.len() <= LEAF_MAX || depth + 1 >= MAX_DEPTH { leaves(&g, e) } else { by_words(&g, e, depth + 1, &fkey) };
        push_folder(&mut tree, fkey, label, None, sub);
    }
    tree
}

/// Feuilles dont les `n` premiers mots sont donnés par les dossiers.
fn leaves(items: &[&Item], n: usize) -> Tree {
    Tree { nodes: Vec::new(), leaves: items.iter().map(|it| it.leaf(it.toks[n - 1].1)).collect() }
}

fn push_folder(tree: &mut Tree, key: String, label: String, group: Option<Group>, sub: Tree) {
    let count = sub.count();
    if count > 0 {
        tree.nodes.push(Node { key, label, group, count, tree: sub });
    }
}

/// Un niveau qui ne contient qu'un dossier est remplacé par le contenu de ce dossier.
fn flatten(mut tree: Tree) -> Tree {
    while tree.leaves.is_empty() && tree.nodes.len() == 1 {
        tree = tree.nodes.pop().unwrap().tree;
    }
    tree
}

fn sort_folders(tree: &mut Tree) {
    tree.nodes.sort_by(|a, b| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()));
    tree.leaves.sort_by(|a, b| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()));
}

impl Tree {
    pub fn count(&self) -> usize {
        self.leaves.len() + self.nodes.iter().map(|n| n.count).sum::<usize>()
    }

    /// Le clip `idx` est-il dans cette branche ?
    pub fn contains(&self, idx: usize) -> bool {
        self.leaves.iter().any(|l| l.idx == idx) || self.nodes.iter().any(|n| n.tree.contains(idx))
    }
}

/// Regroupe en gardant l'ordre de première apparition.
fn group_by<'a, 'b, K: Eq + std::hash::Hash + Clone>(items: &[&'b Item<'a>], key: impl Fn(&Item) -> K) -> Vec<(K, Vec<&'b Item<'a>>)> {
    let mut pos: HashMap<K, usize> = HashMap::new();
    let mut out: Vec<(K, Vec<&Item>)> = Vec::new();
    for it in items {
        let k = key(it);
        match pos.get(&k) {
            Some(&i) => out[i].1.push(it),
            None => {
                pos.insert(k.clone(), out.len());
                out.push((k, vec![it]));
            }
        }
    }
    out
}

fn item(idx: usize, name: &str) -> Item<'_> {
    let mut toks = Vec::new();
    let mut pos = 0;
    for (si, seg) in name.split('_').enumerate() {
        if si < 2 {
            toks.push((pos, pos + seg.len()));
        } else {
            toks.extend(words(seg).into_iter().map(|(a, b)| (pos + a, pos + b)));
        }
        pos += seg.len() + 1;
    }
    let base = if toks.len() > 1 { toks[0].1 } else { 0 };
    Item { idx, name, toks, base }
}

/// Mots d'un identifiant CamelCase : « NCReloadLoopActive » -> NC, Reload, Loop, Active ;
/// les chiffres restent collés au mot (« TurnLeft45 »).
fn words(s: &str) -> Vec<(usize, usize)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_alphanumeric() {
            i += 1;
            continue;
        }
        let start = i;
        if b[i].is_ascii_uppercase() {
            i += 1;
            if i < b.len() && b[i].is_ascii_uppercase() {
                // sigle : jusqu'à la majuscule qui commence le mot suivant
                while i < b.len() && b[i].is_ascii_uppercase() && !(i + 1 < b.len() && b[i + 1].is_ascii_lowercase()) {
                    i += 1;
                }
            } else {
                while i < b.len() && b[i].is_ascii_lowercase() {
                    i += 1;
                }
            }
        } else if b[i].is_ascii_lowercase() {
            while i < b.len() && b[i].is_ascii_lowercase() {
                i += 1;
            }
        }
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        out.push((start, i));
    }
    out
}

/// Famille d'une arme : son premier mot (« SniperDoku » -> sniper), sauf les lanceurs.
fn family(weapon: &str) -> String {
    let l = weapon.to_ascii_lowercase();
    if l.ends_with("launcher") {
        return l;
    }
    family_label(weapon).to_ascii_lowercase()
}

fn family_label(weapon: &str) -> &str {
    if weapon.to_ascii_lowercase().ends_with("launcher") {
        return weapon;
    }
    let end = words(weapon).first().map_or(weapon.len(), |&(_, e)| e);
    weapon[..end].trim_end_matches(|c: char| c.is_ascii_digit())
}

fn classify(it: &Item) -> Group {
    let w = it.tok(1).unwrap_or_default().to_ascii_lowercase();
    const VEHICLES: &[&str] = &[
        "buggy", "quad", "harasser", "valkyrie", "galaxy", "liberator", "mosquito", "reaver", "scythe", "sunderer", "flash", "lightning",
        "magrider", "prowler", "vanguard", "javelin", "ant", "colossus", "dervish", "corsair", "chimera", "bastion",
    ];
    const TOOLS: &[&str] = &["tool", "pack", "beacon", "turret", "revealer"];
    if VEHICLES.contains(&w.as_str()) {
        Group::Vehicles
    } else if it.toks.len() < 3 {
        Group::General
    } else if TOOLS.iter().any(|t| w.contains(t)) || w == "rek" || w == "c4" {
        Group::Tools
    } else if w == "base" || w.starts_with("emote") {
        Group::General
    } else {
        Group::Weapons
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mots() {
        let s = "NCReloadLoopActive";
        let w: Vec<&str> = words(s).into_iter().map(|(a, b)| &s[a..b]).collect();
        assert_eq!(w, ["NC", "Reload", "Loop", "Active"]);
        let s = "RunNorthPassive";
        let w: Vec<&str> = words(s).into_iter().map(|(a, b)| &s[a..b]).collect();
        assert_eq!(w, ["Run", "North", "Passive"]);
        let s = "TurnLeft45";
        let w: Vec<&str> = words(s).into_iter().map(|(a, b)| &s[a..b]).collect();
        assert_eq!(w, ["Turn", "Left45"]);
        assert_eq!(family_label("SniperDoku"), "Sniper");
        assert_eq!(family_label("Pistol003"), "Pistol");
        assert_eq!(family_label("SMG02"), "SMG");
        assert_eq!(family("GrenadeLauncher"), "grenadelauncher");
    }

    #[test]
    fn arbre() {
        let mut names: Vec<String> = Vec::new();
        for dir in ["North", "South", "East", "West"] {
            for s in ["Passive", "Active", "PassiveSLOW"] {
                names.push(format!("Male_Rifle_Run{dir}{s}_Full"));
                names.push(format!("Male_Rifle_CrouchWalk{dir}{s}_Full"));
                names.push(format!("Male_Rifle_CrouchBackPedal{dir}{s}_Full"));
            }
        }
        names.extend(["Male_Pistol_IdleActive_Full", "Male_Pistol_IdlePassive_Full", "Male_Pistol_RunNorth_Full"].map(String::from));
        names.extend(["Male_Pistol003_IdleActive_Full", "Male_Pistol003_IdlePassive_Full", "Male_Pistol003_RunNorth_Full"].map(String::from));
        names.push("Male_Galaxy_SeatedPose_Full".into());
        names.sort();
        let clips: Vec<(usize, &str)> = names.iter().enumerate().map(|(i, n)| (i, n.as_str())).collect();
        let t = build(&clips);
        assert_eq!(t.count(), names.len());
        let labels: Vec<&str> = t.nodes.iter().map(|n| n.label()).collect();
        assert_eq!(labels, [Group::Weapons.label(), Group::Vehicles.label()]);
        let weapons = &t.nodes[0].tree;
        let labels: Vec<&str> = weapons.nodes.iter().map(|n| n.label()).collect();
        assert_eq!(labels, ["Pistol", "Rifle"]);
        // Pistol : famille de deux armes
        assert_eq!(weapons.nodes[0].tree.nodes.len(), 2);
        // Rifle (36 clips) : Crouch (24) découpé en BackPedal / Walk, Run (12) en feuilles
        let rifle = &weapons.nodes[1].tree;
        let labels: Vec<&str> = rifle.nodes.iter().map(|n| n.label()).collect();
        assert_eq!(labels, ["Crouch", "Run"]);
        let crouch: Vec<&str> = rifle.nodes[0].tree.nodes.iter().map(|n| n.label()).collect();
        assert_eq!(crouch, ["BackPedal", "Walk"]);
        assert_eq!(rifle.nodes[1].tree.leaves[0].label, "EastActive_Full");
        // véhicule seul : une feuille sous Véhicules
        assert_eq!(t.nodes[1].tree.leaves[0].label, "Galaxy_SeatedPose_Full");
    }
}
