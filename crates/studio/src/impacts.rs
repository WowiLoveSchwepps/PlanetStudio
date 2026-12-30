//! Impacts posés sur le décor : les décalcomanies d'impact du jeu (`ProjDecal`, voir
//! [`forgelight::decals`]) que le jeu pose quand un tir touche une surface. Ici on les
//! pose à la main (clic droit dans la vue), et ils sont enregistrés avec le projet ; ceux des tirs de
//! la timeline ([`crate::gunfire`]) s'y ajoutent le temps de l'image et ne sont pas enregistrés.
//!
//! Comme dans le jeu, un impact est une boîte projetée : on ramène chaque point de la surface dans
//! le repère de la boîte, on y lit une image de la planche `DecalSheet`, et la couleur puis la
//! normale de la surface prennent les siennes avant l'éclairage (voir `impacts_apply` dans
//! `render.rs`). Les impacts sont gardés dans le repère du jeu et avec leur carte : ils restent
//! collés au décor quand on change la hauteur du sol ou le lieu.

use forgelight::decals::DecalDef;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Impacts envoyés au shader au plus (les plus proches de la caméra).
pub const MAX_DRAWN: usize = 256;
/// `vec4` par impact dans le shader.
pub const GPU_VEC4: usize = 5;

/// Le jeu estompe une décalcomanie au loin, jusqu'à 50 fois sa taille (au moins 50 m).
pub const FADE_PER_SIZE: f32 = 50.0;

/// Un impact posé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    /// décalcomanie du jeu (`BulletHole_Concrete_sm`…)
    pub def: String,
    /// carte où il est posé
    pub zone: String,
    /// point touché, repère du jeu (m)
    pub pos: [f32; 3],
    /// normale de la surface, vers l'extérieur
    pub normal: [f32; 3],
    /// rotation autour de la normale (radians)
    pub angle: f32,
    /// image de la planche
    pub frame: u32,
}

/// Famille d'impacts (sous-menus).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Bullets,
    Explosions,
    Blades,
    Treads,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Bullets, Group::Explosions, Group::Blades, Group::Treads];

    pub fn of(name: &str) -> Group {
        let l = name.to_ascii_lowercase();
        if l.starts_with("veh_tread") {
            Group::Treads
        } else if l.contains("knife") {
            Group::Blades
        } else if l.contains("explosion") || l.contains("flamethrower") {
            Group::Explosions
        } else {
            Group::Bullets
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Group::Bullets => tr!("Balles", "Bullets"),
            Group::Explosions => tr!("Explosions", "Explosions"),
            Group::Blades => tr!("Couteau", "Knife"),
            Group::Treads => tr!("Chenilles", "Treads"),
        }
    }
}

/// Mots des noms du jeu : traduits, ou omis (`None`) quand la famille les dit déjà.
fn word(w: &str) -> Option<&'static str> {
    Some(match w.to_ascii_lowercase().as_str() {
        "bullethole" | "knifecut" | "veh" | "tread" | "sm" | "lg" | "med" | "tiny" => return None,
        "explosion" => return None,
        "scorch" => tr!("Brûlure", "Scorch"),
        "dirt" => tr!("Terre", "Dirt"),
        "rock" => tr!("Roche", "Rock"),
        "grey" => tr!("grise", "grey"),
        "metal" => tr!("Métal", "Metal"),
        "generic" => tr!("Générique", "Generic"),
        "wood" => tr!("Bois", "Wood"),
        "glass" => tr!("Verre", "Glass"),
        "concrete" => tr!("Béton", "Concrete"),
        "grass" => tr!("Herbe", "Grass"),
        "sand" => tr!("Sable", "Sand"),
        "gravel" => tr!("Gravier", "Gravel"),
        "soil" => tr!("Terreau", "Soil"),
        "snow" => tr!("Neige", "Snow"),
        "ice" => tr!("Glace", "Ice"),
        "scratch" => tr!("rayure", "scratch"),
        "knife" => tr!("couteau", "knife"),
        "fraggrenade" => tr!("grenade à fragmentation", "frag grenade"),
        "grenade" => tr!("grenade", "grenade"),
        "claymoremine" => tr!("mine Claymore", "Claymore mine"),
        "tankmine" => tr!("mine antichar", "tank mine"),
        "flamethrower" => tr!("lance-flammes", "flamethrower"),
        "snowballgun" => tr!("boules de neige", "snowballs"),
        _ => return Some(""),
    })
}

/// Taille lisible : `10 cm`, `9 m`.
fn size_label(m: f32) -> String {
    if m < 1.0 {
        format!("{:.0} cm", m * 100.0)
    } else {
        let s = format!("{m:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        format!("{} m", if crate::i18n::en() { s.to_string() } else { s.replace('.', ",") })
    }
}

/// Nom lisible d'une décalcomanie : ses mots traduits et sa taille (`Béton · 10 cm`).
pub fn label(d: &DecalDef) -> String {
    let mut parts: Vec<String> = Vec::new();
    for w in d.name.split('_').filter(|w| !w.is_empty()) {
        match word(w) {
            None => {}
            Some("") => parts.push(w.to_string()),
            Some(t) => parts.push(t.to_string()),
        }
    }
    if let Some(first) = parts.first_mut() {
        let mut c = first.chars();
        if let Some(f) = c.next() {
            *first = f.to_uppercase().chain(c).collect();
        }
    }
    if parts.is_empty() {
        size(d)
    } else {
        format!("{} · {}", parts.join(" "), size(d))
    }
}

/// Plus grand côté d'une décalcomanie (`10 cm`).
pub fn size(d: &DecalDef) -> String {
    size_label(d.scale * d.scale3d[0].max(d.scale3d[1]))
}

/// Ce qui marque une surface selon sa matière : une ligne de la table des impacts du jeu
/// (`Bullet_Light` : métal → `BulletHole_Metal_sm`, roche → `BulletHole_Rock_sm`…). Les explosions
/// laissent la même brûlure partout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Bullet,
    VanuBullet,
    Knife,
    KnifeScratch,
}

impl Cause {
    pub const ALL: [Cause; 4] = [Cause::Bullet, Cause::VanuBullet, Cause::Knife, Cause::KnifeScratch];

    /// Ligne de la table.
    pub fn row(self) -> &'static str {
        match self {
            Cause::Bullet => "Bullet_Light",
            Cause::VanuBullet => "Bullet_Light_Vanu",
            Cause::Knife => "Knife",
            Cause::KnifeScratch => "Knife_Scratch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Cause::Bullet => tr!("Balles", "Bullets"),
            Cause::VanuBullet => tr!("Balles Vanu", "Vanu bullets"),
            Cause::Knife => tr!("Couteau", "Knife"),
            Cause::KnifeScratch => tr!("Rayures", "Scratches"),
        }
    }
}

/// Nom d'une décalcomanie sans sa taille, et cette taille : `BulletHole_Metal`, `sm`.
fn split_size(name: &str) -> (&str, &str) {
    match name.rsplit_once('_') {
        Some((stem, s)) if ["tiny", "sm", "med", "lg"].iter().any(|k| k.eq_ignore_ascii_case(s)) => (stem, s),
        _ => (name, ""),
    }
}

/// Impacts que le jeu laisse sur une matière : pour chaque cause, leurs noms, du plus petit au plus
/// grand. Vide sur l'eau ou un champ de force.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks(pub Vec<(Cause, Vec<String>)>);

/// Dernier impact choisi, et sa cause s'il était celui du jeu pour sa surface. « Encore » n'y touche
/// pas : de surface en surface, il part toujours de ce choix.
#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub name: String,
    pub cause: Option<Cause>,
}

impl Marks {
    /// Cause de l'impact `name` sur cette matière, `None` si le jeu ne l'y laisse pas.
    pub fn cause(&self, name: &str) -> Option<Cause> {
        self.0.iter().find(|(_, names)| names.iter().any(|n| n.eq_ignore_ascii_case(name))).map(|m| m.0)
    }

    /// Lignes à montrer : sans les causes qui répètent les impacts d'une autre (sur une grille, la
    /// rayure du couteau est son entaille).
    pub fn rows(&self) -> impl Iterator<Item = &(Cause, Vec<String>)> {
        self.0.iter().enumerate().filter(|(k, m)| self.0[..*k].iter().all(|b| b.1 != m.1)).map(|(_, m)| m)
    }
}

/// Décalcomanies d'impact du jeu.
#[derive(Clone, Default)]
pub struct Catalog {
    pub defs: Vec<DecalDef>,
}

impl Catalog {
    pub fn load(gd: &forgelight::GameData) -> Self {
        Catalog { defs: gd.impact_decals() }
    }

    pub fn get(&self, name: &str) -> Option<&DecalDef> {
        self.defs.iter().find(|d| d.name.eq_ignore_ascii_case(name))
    }

    /// Celles d'une famille, des plus petites aux plus grandes, puis par nom.
    pub fn group(&self, g: Group) -> Vec<&DecalDef> {
        let mut v: Vec<&DecalDef> = self.defs.iter().filter(|d| Group::of(&d.name) == g).collect();
        v.sort_by(|a, b| label(a).cmp(&label(b)).then(a.scale.total_cmp(&b.scale)));
        v
    }

    /// Impacts d'une matière, d'après la table du jeu : `row` rend les décalcomanies d'une ligne pour
    /// cette matière (voir [`crate::fx::defs::FxDefs::impact`]). Le jeu n'emploie qu'une taille par arme ;
    /// les autres tailles du même impact sont proposées aussi.
    pub fn marks(&self, row: impl Fn(&str) -> Vec<String>) -> Marks {
        let mut marks = Marks::default();
        for cause in Cause::ALL {
            let used = row(cause.row());
            let mut defs: Vec<&DecalDef> = self
                .defs
                .iter()
                .filter(|d| used.iter().any(|u| split_size(u).0.eq_ignore_ascii_case(split_size(&d.name).0)))
                .collect();
            defs.sort_by(|a, b| a.scale.total_cmp(&b.scale));
            if !defs.is_empty() {
                marks.0.push((cause, defs.into_iter().map(|d| d.name.clone()).collect()));
            }
        }
        marks
    }

    /// Le dernier impact, repris sur une autre matière : un trou de balle dans le métal devient celui
    /// de la roche, de la taille la plus proche (la vraie : pour le sable, `_lg` est plus petit que
    /// `_sm`). Un impact choisi exprès contre l'avis du jeu reste tel quel ; aucun si le jeu ne laisse
    /// rien là.
    pub fn again(&self, last: &Last, marks: &Marks) -> Option<&DecalDef> {
        let chosen = self.get(&last.name)?;
        let Some(cause) = last.cause else { return Some(chosen) };
        let apart = |d: &DecalDef| (d.scale / chosen.scale).ln().abs();
        let names = &marks.0.iter().find(|m| m.0 == cause)?.1;
        names.iter().filter_map(|n| self.get(n)).min_by(|a, b| apart(a).total_cmp(&apart(b)))
    }
}

/// Planche des impacts (couleur, relief, `_G`) : celle de la première décalcomanie, toutes ont
/// la même.
pub fn load_sheet(gd: &forgelight::GameData, catalog: &Catalog) -> Option<[forgelight::dds::Image; 3]> {
    let d = catalog.defs.first()?;
    let load = |n: &str| gd.load_texture_gpu(n).map_err(|e| eprintln!("impacts : {e:#}")).ok();
    Some([load(&d.texture)?, load(&d.normal_map)?, load(&d.multi_data)?])
}

/// Tirage pseudo-aléatoire (splitmix64) : image et rotation d'un nouvel impact.
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Axe de référence de la surface (tangent), avant la rotation de l'impact.
fn base_tangent(n: Vec3) -> Vec3 {
    let r = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::Z };
    r.cross(n).normalize_or(Vec3::X)
}

impl Impact {
    /// Nouvel impact au point `pos` (repère du jeu) d'une surface de normale `normal`, tiré
    /// depuis la direction `shot` : image de la plage au hasard, tourné au hasard autour de la
    /// normale, ou (traces de chenilles) allongé dans l'axe du tir.
    pub fn new(def: &DecalDef, zone: &str, pos: Vec3, normal: Vec3, shot: Vec3, seed: u64) -> Self {
        let n = normal.normalize_or(Vec3::Y);
        let r = mix(seed);
        let span = def.frames.1 - def.frames.0 + 1;
        let frame = def.frames.0 + (r % span as u64) as u32;
        let angle = if def.random_orientation {
            (mix(r) >> 40) as f32 / (1u64 << 24) as f32 * std::f32::consts::TAU
        } else {
            // V (la longueur de la planche) dans l'axe du tir, à plat sur la surface
            let t0 = base_tangent(n);
            let along = (shot - n * shot.dot(n)).normalize_or(n.cross(t0));
            // U tel que V = −n × U soit `along` : U = along × −n ; son angle autour de n depuis
            // t0 (une rotation d'angle a autour de n donne t0 cos a + (n × t0) sin a)
            let u = along.cross(-n);
            let b0 = n.cross(t0);
            u.dot(b0).atan2(u.dot(t0))
        };
        Impact { def: def.name.clone(), zone: zone.to_string(), pos: pos.to_array(), normal: n.to_array(), angle, frame }
    }

    /// Repère de la boîte : U, V (côtés de l'image) et N (sens de la projection, vers
    /// l'intérieur de la surface), avec N = U × V.
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        let n = Vec3::from(self.normal).normalize_or(Vec3::Y);
        let proj = -n;
        let u = Quat::from_axis_angle(n, self.angle) * base_tangent(n);
        (u, proj.cross(u), proj)
    }

    /// Demi-côtés de la boîte (m) : largeur, hauteur, profondeur.
    pub fn half_size(def: &DecalDef) -> Vec3 {
        Vec3::from(def.scale3d).max(Vec3::splat(0.01)) * def.scale * 0.5
    }

    /// Données du shader (centre dans le repère du jeu ; le rendu le ramène à celui du studio) :
    /// centre et hauteur d'une image en UV ; U / demi-largeur et coin u ; V / demi-hauteur et
    /// coin v ; N / demi-profondeur et largeur d'une image ; teinte et opacité.
    pub fn gpu(&self, def: &DecalDef) -> [[f32; 4]; GPU_VEC4] {
        let (u, v, n) = self.axes();
        let h = Self::half_size(def);
        let [u0, v0, fw, fh] = def.frame_rect(self.frame);
        let p = self.pos;
        let (u, v, n) = (u / h.x, v / h.y, n / h.z);
        [[p[0], p[1], p[2], fh], [u.x, u.y, u.z, u0], [v.x, v.y, v.z, v0], [n.x, n.y, n.z, fw], def.color]
    }

    /// Le point (repère du jeu) est-il sur cet impact ?
    pub fn covers(&self, def: &DecalDef, p: Vec3) -> bool {
        let (u, v, n) = self.axes();
        let h = Self::half_size(def);
        let d = p - Vec3::from(self.pos);
        d.dot(u).abs() <= h.x && d.dot(v).abs() <= h.y && d.dot(n).abs() <= h.z.max(0.05)
    }
}

/// Impact prêt à dessiner : données du shader (repère du jeu) et portée où il reste visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub data: [[f32; 4]; GPU_VEC4],
    pub reach: f32,
}

/// Impacts de la carte `zone` à dessiner (ceux dont la décalcomanie est connue).
pub fn drawn(impacts: &[Impact], zone: &str, catalog: &Catalog) -> Vec<Drawn> {
    impacts
        .iter()
        .filter(|i| i.zone.eq_ignore_ascii_case(zone))
        .filter_map(|i| {
            let def = catalog.get(&i.def)?;
            let h = Impact::half_size(def);
            let size = h.x.max(h.y);
            Some(Drawn { data: i.gpu(def), reach: FADE_PER_SIZE * size.max(1.0) + size })
        })
        .collect()
}

/// Les `MAX_DRAWN` impacts les plus proches de `eye` (repère du studio, `origin` : origine du
/// studio dans le jeu) encore visibles, centres ramenés au repère du studio.
pub fn select(drawn: &[Drawn], eye: Vec3, origin: Vec3) -> Vec<[[f32; 4]; GPU_VEC4]> {
    let mut near: Vec<(f32, [[f32; 4]; GPU_VEC4])> = drawn
        .iter()
        .filter_map(|d| {
            let mut data = d.data;
            let c = Vec3::new(data[0][0], data[0][1], data[0][2]) - origin;
            data[0][..3].copy_from_slice(&c.to_array());
            let dist = c.distance(eye);
            (dist < d.reach).then_some((dist, data))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(MAX_DRAWN);
    near.into_iter().map(|(_, d)| d).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str, scale: f32, s3d: [f32; 3], random: bool) -> DecalDef {
        DecalDef {
            id: 1,
            name: name.into(),
            scale,
            scale3d: s3d,
            texture: "DecalSheet_C.dds".into(),
            normal_map: String::new(),
            multi_data: String::new(),
            rows: 8,
            cols: 8,
            frames: (28, 31),
            color: [1.0; 4],
            random_orientation: random,
        }
    }

    #[test]
    fn labels_and_groups() {
        assert_eq!(label(&def("BulletHole_Concrete_sm", 0.1, [1.0; 3], true)), "Béton · 10 cm");
        assert_eq!(label(&def("Scorch_Explosion_lg", 9.0, [1.0, 1.0, 0.25], true)), "Brûlure · 9 m");
        assert_eq!(label(&def("Veh_Tread_Sunderer", 1.0, [1.5, 2.0, 1.0], false)), "Sunderer · 2 m");
        assert_eq!(label(&def("Veh_Tread_Vanguard", 2.15, [0.8, 1.0, 1.0], false)), "Vanguard · 2,15 m");
        assert_eq!(label(&def("KnifeCut_Wood_Scratch", 0.15, [1.0; 3], true)), "Bois rayure · 15 cm");
        assert_eq!(Group::of("Scorch_Explosion_TankMine"), Group::Explosions);
        assert_eq!(Group::of("Scorch_Flamethrower"), Group::Explosions);
        assert_eq!(Group::of("Scorch_BulletHole_sm"), Group::Bullets);
        assert_eq!(Group::of("KnifeCut_Wood_Scratch"), Group::Blades);
        assert_eq!(Group::of("Veh_Tread_Quad"), Group::Treads);
    }

    /// Chaque matière propose ses propres trous, dans toutes les tailles, et « Encore » suit la
    /// surface, sauf pour un impact choisi contre l'avis du jeu.
    #[test]
    fn marks_follow_the_material() {
        let sizes = [
            ("BulletHole_Metal_lg", 0.12),
            ("BulletHole_Metal_sm", 0.075),
            ("BulletHole_Metal_tiny", 0.03),
            ("BulletHole_Rock_sm", 0.075),
            ("BulletHole_Rock_Grey_sm", 0.075),
            ("BulletHole_Snow_tiny", 0.025),
            ("BulletHole_Snow_sm", 0.075),
            ("BulletHole_Sand_sm", 0.1),
            ("BulletHole_Sand_lg", 0.075),
            ("Scorch_BulletHole_sm", 0.1),
            ("KnifeCut_Metal", 0.15),
            ("KnifeCut_Metal_Scratch", 0.15),
            ("Scorch_Explosion_lg", 9.0),
        ];
        let cat = Catalog { defs: sizes.iter().map(|(n, m)| def(n, *m, [1.0; 3], true)).collect() };
        let on = |material: &str| {
            cat.marks(|row| {
                let name = match (row, material) {
                    ("Bullet_Light", "METAL" | "METAL_GRATE") => "BulletHole_Metal_sm",
                    ("Bullet_Light", "ROCKGREY") => "BulletHole_Rock_Grey_sm",
                    ("Bullet_Light", "SNOW") => "BulletHole_Snow_sm",
                    ("Bullet_Light", "SANDBROWN") => "BulletHole_Sand_sm",
                    ("Bullet_Light_Vanu", "METAL" | "METAL_GRATE" | "ROCKGREY") => "Scorch_BulletHole_sm",
                    ("Knife", "METAL" | "METAL_GRATE") | ("Knife_Scratch", "METAL_GRATE") => "KnifeCut_Metal",
                    ("Knife_Scratch", "METAL") => "KnifeCut_Metal_Scratch",
                    _ => return Vec::new(),
                };
                vec![name.to_string()]
            })
        };
        let (metal, rock, grate, water) = (on("METAL"), on("ROCKGREY"), on("METAL_GRATE"), on("WATER"));
        assert_eq!(metal.0[0], (Cause::Bullet, ["tiny", "sm", "lg"].map(|s| format!("BulletHole_Metal_{s}")).to_vec()));
        assert_eq!(metal.0.iter().map(|m| m.0).collect::<Vec<_>>(), Cause::ALL);
        assert_eq!(rock.0[0].1, ["BulletHole_Rock_Grey_sm"]);
        assert_eq!(water, Marks::default());
        // la rayure d'une grille est son entaille : une seule ligne à l'écran
        assert_eq!((metal.rows().count(), grate.0.len(), grate.rows().count()), (4, 4, 3));

        let again = |name: &str, from: &Marks, to: &Marks| {
            let last = Last { name: name.into(), cause: from.cause(name) };
            cat.again(&last, to).map(|d| d.name.clone())
        };
        let some = |s: &str| Some(s.to_string());
        assert_eq!(again("BulletHole_Metal_sm", &metal, &rock), some("BulletHole_Rock_Grey_sm"));
        assert_eq!(again("BulletHole_Metal_lg", &metal, &metal), some("BulletHole_Metal_lg"));
        // la taille la plus proche, quel que soit son nom
        assert_eq!(again("BulletHole_Metal_lg", &metal, &on("SNOW")), some("BulletHole_Snow_sm"));
        assert_eq!(again("BulletHole_Metal_tiny", &metal, &on("SNOW")), some("BulletHole_Snow_tiny"));
        assert_eq!(again("BulletHole_Metal_lg", &metal, &on("SANDBROWN")), some("BulletHole_Sand_sm"));
        assert_eq!(again("BulletHole_Metal_sm", &metal, &on("SANDBROWN")), some("BulletHole_Sand_lg"));
        assert_eq!(again("KnifeCut_Metal_Scratch", &metal, &grate), some("KnifeCut_Metal"));
        assert_eq!(again("KnifeCut_Metal", &metal, &rock), None);
        // roche choisie exprès sur du métal, explosion : tels quels
        assert_eq!(again("BulletHole_Rock_sm", &metal, &metal), some("BulletHole_Rock_sm"));
        assert_eq!(again("Scorch_Explosion_lg", &metal, &water), some("Scorch_Explosion_lg"));
    }

    /// Dans la table du jeu, chaque matière de la liste a bien sa ligne de balles et ses trous ; l'eau,
    /// un champ de force et un soldat ont la leur, sans trou. Les fonds marins d'Oshur n'en ont pas :
    /// le jeu y met les impacts par défaut (jeu installé).
    #[test]
    #[ignore = "données du jeu : PS2_DIR"]
    fn game_table_has_marks_for_every_material() {
        let game = forgelight::GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let (cat, defs) = (Catalog::load(&game), crate::fx::definitions(&game));
        for (m, ..) in crate::gunfire::MATERIALS {
            let marks = cat.marks(|row| defs.impact(row, m).decals);
            println!("{m} : {:?}", marks.0);
            assert_eq!(defs.impact_materials(Cause::Bullet.row()).any(|k| k == m), m != "BARNACLESBROWN", "{m}");
            let none = matches!(m, "FLESH" | "WATER" | "WATERSHALLOW" | "FORCEFIELD");
            assert_eq!(marks.0.is_empty(), none, "{m}");
            assert_eq!(marks.0.first().is_some_and(|b| b.0 == Cause::Bullet && b.1.len() >= 2), !none, "{m}");
        }
        assert_eq!(cat.marks(|row| defs.impact(row, "METAL").decals), cat.marks(|row| defs.impact(row, "DEFAULT").decals));
    }

    /// Repère direct (N = U × V), N vers l'intérieur ; la boîte couvre son centre et pas au-delà.
    #[test]
    fn axes_and_cover() {
        let d = def("BulletHole_Rock_sm", 0.2, [1.0; 3], true);
        for (n, seed) in [(Vec3::Y, 1), (Vec3::X, 2), (Vec3::new(0.3, 0.2, -0.9).normalize(), 3)] {
            let i = Impact::new(&d, "Indar", Vec3::new(10.0, 50.0, -3.0), n, -n, seed);
            let (u, v, p) = i.axes();
            assert!(u.cross(v).distance(p) < 1e-4 && p.distance(-n) < 1e-4, "{n}");
            assert!((28..=31).contains(&i.frame));
            assert!(i.covers(&d, Vec3::new(10.0, 50.0, -3.0) + u * 0.09));
            assert!(!i.covers(&d, Vec3::new(10.0, 50.0, -3.0) + u * 0.11));
        }
    }

    /// Traces de chenilles : la longueur de l'image (V) suit l'axe du tir, à plat sur le sol.
    #[test]
    fn treads_follow_the_shot() {
        let d = def("Veh_Tread_Vanguard", 2.0, [0.8, 1.0, 1.0], false);
        let shot = Vec3::new(1.0, -1.0, 1.0);
        let i = Impact::new(&d, "Indar", Vec3::ZERO, Vec3::Y, shot, 7);
        let (_, v, _) = i.axes();
        let want = Vec3::new(1.0, 0.0, 1.0).normalize();
        assert!(v.distance(want) < 1e-4, "{v}");
    }

    /// Repère du studio et tri par distance ; trop loin : non dessiné.
    #[test]
    fn select_nearest() {
        let small = def("BulletHole_Rock_sm", 0.1, [1.0; 3], true);
        let big = def("Scorch_Explosion_lg", 9.0, [1.0, 1.0, 0.25], true);
        let cat = Catalog { defs: vec![small.clone(), big.clone()] };
        let origin = Vec3::new(1000.0, 60.0, 2000.0);
        let at = |x: f32| origin + Vec3::new(x, 0.0, 0.0);
        let list = vec![
            Impact::new(&small, "Indar", at(30.0), Vec3::Y, -Vec3::Y, 1),
            Impact::new(&small, "Indar", at(80.0), Vec3::Y, -Vec3::Y, 2),
            Impact::new(&big, "Indar", at(200.0), Vec3::Y, -Vec3::Y, 3),
            Impact::new(&small, "Amerish", at(1.0), Vec3::Y, -Vec3::Y, 4),
            Impact::new(&small, "Indar", at(5.0), Vec3::Y, -Vec3::Y, 5),
        ];
        let d = drawn(&list, "indar", &cat);
        assert_eq!(d.len(), 4);
        let s = select(&d, Vec3::ZERO, origin);
        // 80 m : au-delà des 50 m d'un petit impact ; 200 m : dans les 450 m d'une grande brûlure
        let xs: Vec<f32> = s.iter().map(|g| g[0][0]).collect();
        assert_eq!(xs, [5.0, 30.0, 200.0]);
        assert!(s[0][0][1].abs() < 1e-4);
    }
}
