//! Transfert d'une animation FBX (squelette Mixamo) sur le squelette des soldats de PlanetSide 2.
//!
//! Les deux squelettes n'ont ni les mêmes axes locaux ni la même pose de repos : Mixamo est en
//! T-pose, les soldats en A-pose. On ne copie donc pas les rotations locales. Pour chaque os
//! associé :
//! 1. on calcule une « pose d'alignement » du soldat, où chaque os pointe dans la même direction
//!    que son équivalent Mixamo au repos (et, pour les mains et les doigts, avec la paume tournée
//!    pareil) ;
//! 2. à chaque image, la rotation monde de l'os Mixamo par rapport à son repos est appliquée à
//!    l'os du soldat dans cette pose d'alignement ;
//! 3. on repasse en rotations locales en descendant la hiérarchie du soldat. Les longueurs d'os
//!    restent celles du soldat.
//!
//! Le bassin (Hips → COG) garde en plus son déplacement, mis à l'échelle de la longueur des
//! jambes. Le résultat est un `DecodedClip` ordinaire : mélange, masques et cuisson en clés
//! fonctionnent comme pour les clips du jeu.
//!
//! Trois conventions de noms sont reconnues : Mixamo, Unreal et Motifect (voir `src_find`).

use crate::clips::DecodedClip;
use anyhow::{bail, Result};
use forgelight::fbx::FbxAnimation;
use forgelight::Skeleton;
use glam::{Mat3, Mat4, Quat, Vec3};

/// Os Mixamo (sans préfixe) → os du soldat. Les os « _END » ne servent qu'à donner une direction.
const BONE_MAP: &[(&str, &str)] = &[
    ("Hips", "COG"),
    ("Spine", "SPINELOWER"),
    ("Spine1", "SPINEMIDDLE"),
    ("Spine2", "SPINEUPPER"),
    ("Neck", "NECK"),
    ("Head", "HEAD"),
    ("HeadTop_End", "HEAD_END"),
    ("LeftShoulder", "L_CLAVICLE"),
    ("LeftArm", "L_SHOULDER"),
    ("LeftForeArm", "L_ELBOW"),
    ("LeftHand", "L_WRIST"),
    ("RightShoulder", "R_CLAVICLE"),
    ("RightArm", "R_SHOULDER"),
    ("RightForeArm", "R_ELBOW"),
    ("RightHand", "R_WRIST"),
    ("LeftUpLeg", "L_HIP"),
    ("LeftLeg", "L_KNEE"),
    ("LeftFoot", "L_ANKLE"),
    ("LeftToeBase", "L_BALL"),
    ("LeftToe_End", "L_TOE"),
    ("RightUpLeg", "R_HIP"),
    ("RightLeg", "R_KNEE"),
    ("RightFoot", "R_ANKLE"),
    ("RightToeBase", "R_BALL"),
    ("RightToe_End", "R_TOE"),
];

const FINGERS: [(&str, &str); 5] = [("Thumb", "THUMB"), ("Index", "INDEX"), ("Middle", "MIDDLE"), ("Ring", "RING"), ("Pinky", "PINKY")];

/// Os terminaux : ils donnent la direction de leur parent mais ne sont pas animés.
fn is_end(target: &str) -> bool {
    target.ends_with("_END") || target.ends_with("_TOE")
}

/// Nom Mixamo sans espace de noms ni préfixe (« mixamorig:LeftArm », « mixamorig_LeftArm » → « LeftArm »).
fn short_name(n: &str) -> &str {
    let n = n.rsplit([':', '|']).next().unwrap_or(n);
    let lower = n.to_ascii_lowercase();
    if lower.starts_with("mixamorig") {
        let rest = &n["mixamorig".len()..];
        // « mixamorig1_Hips », « mixamorig_Hips »
        return rest.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['_', '.']);
    }
    n
}

/// Squelette des packs Motifect (Spine1, Chest, Neck1, LeftLeg, LeftShin…). Il se reconnaît à son
/// tibia « LeftShin » : « LeftLeg » y est la cuisse, alors que c'est le tibia chez Mixamo.
fn is_motifect(anim: &FbxAnimation) -> bool {
    let has = |n: &str| anim.names.iter().any(|x| short_name(x).eq_ignore_ascii_case(n));
    has("LeftShin") && has("LeftLeg") && !has("LeftUpLeg")
}

/// Nom Motifect de l'os Mixamo `canon`.
fn motifect_name(canon: &str) -> String {
    let split = |side: &'static str| canon.strip_prefix(side).map(|r| (side, r));
    let (side, rest) = split("Left").or_else(|| split("Right")).unwrap_or(("", canon));
    // doigts : l'os 1 est le métacarpien, la première phalange est donc l'os 2 (sauf le pouce,
    // qui n'en a pas de plus) ; le bout s'appelle « End »
    if let Some(fk) = rest.strip_prefix("Hand").filter(|s| !s.is_empty()) {
        let (finger, k) = fk.split_at(fk.len() - 1);
        return match k.parse::<usize>() {
            Ok(4) => format!("{side}Hand{finger}End"),
            Ok(k) if finger != "Thumb" => format!("{side}Hand{finger}{}", k + 1),
            _ => canon.to_string(),
        };
    }
    let name = match rest {
        "Spine" => "Spine1",
        "Spine1" => "Spine2",
        "Spine2" => "Chest",
        "Neck" => "Neck1",
        "HeadTop_End" => "HeadEnd",
        "UpLeg" => "Leg",
        "Leg" => "Shin",
        "Toe_End" => "ToeEnd",
        r => r,
    };
    format!("{side}{name}")
}

/// Cherche dans le FBX l'os Mixamo `canon` (« LeftForeArm », « RightHandIndex2 »…), sous son nom
/// Mixamo, sous son nom Motifect, ou sous son nom dans la convention Unreal (pelvis, spine_01,
/// thigh_l, upperarm_r, index_01_l…), courante dans les modèles Sketchfab et les exports Blender.
fn src_find(anim: &FbxAnimation, canon: &str) -> Option<usize> {
    let by = |n: &str| anim.names.iter().position(|x| short_name(x).eq_ignore_ascii_case(n));
    // avant les noms Mixamo : « LeftLeg » existe dans les deux, pour deux os différents
    if is_motifect(anim) {
        return by(&motifect_name(canon));
    }
    if let Some(i) = by(canon) {
        return Some(i);
    }
    let (side, rest) = match (canon.strip_prefix("Left"), canon.strip_prefix("Right")) {
        (Some(r), _) => ("l", r),
        (_, Some(r)) => ("r", r),
        _ => ("", canon),
    };
    // doigts : « HandIndex1 » → index_01_l. Les os « _end » des exports Blender ne suivent pas
    // l'axe du doigt : la phalange distale n'a pas de bout. Le pouce commence à thumb_00 s'il existe.
    if let Some(fk) = rest.strip_prefix("Hand").filter(|s| !s.is_empty()) {
        let k = fk.chars().last()?.to_digit(10)? as usize;
        let finger = fk[..fk.len() - 1].to_ascii_lowercase();
        let first = usize::from(!(finger == "thumb" && by(&format!("thumb_00_{side}")).is_some()));
        let n = first + k - 1;
        return if n <= 3 { by(&format!("{finger}_{n:02}_{side}")) } else { None };
    }
    let base = match rest {
        "Hips" => return by("pelvis"),
        "Spine" => return by("spine_01"),
        "Spine1" => return by("spine_02"),
        "Spine2" => return by("spine_03"),
        "Neck" => return by("neck_01").or_else(|| by("neck")),
        "Head" => return by("head"),
        "Shoulder" => "clavicle",
        "Arm" => "upperarm",
        "ForeArm" => "lowerarm",
        "Hand" => "hand",
        "UpLeg" => "thigh",
        "Leg" => "calf",
        "Foot" => "foot",
        "ToeBase" => "ball",
        _ => return None,
    };
    if let Some(i) = by(&format!("{base}_{side}")) {
        return Some(i);
    }
    // coude ou genou nommé autrement (« upperarm_twist_01_r », « RightUpLegTwist ») : c'est le
    // parent de la main ou du pied, s'il descend du bras ou de la cuisse
    let (top, bottom) = match rest {
        "ForeArm" => ("Arm", "Hand"),
        "Leg" => ("UpLeg", "Foot"),
        _ => return None,
    };
    let side_word = if side == "l" { "Left" } else { "Right" };
    let top = src_find(anim, &format!("{side_word}{top}"))?;
    let mid = anim.parents[src_find(anim, &format!("{side_word}{bottom}"))?]?;
    let mut cur = anim.parents[mid];
    while let Some(c) = cur {
        if c == top {
            return Some(mid);
        }
        cur = anim.parents[c];
    }
    None
}

fn full_map() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = BONE_MAP.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    for (side_src, side_dst) in [("Left", "L_"), ("Right", "R_")] {
        for (fs, fd) in FINGERS {
            for (k, suf) in ["A", "B", "C", "_END"].iter().enumerate() {
                v.push((format!("{side_src}Hand{fs}{}", k + 1), format!("{side_dst}{fd}{suf}")));
            }
        }
    }
    v
}

/// Repère orthonormé (direction principale, vecteur secondaire rendu perpendiculaire).
fn frame(dir: Vec3, side: Vec3) -> Option<Mat3> {
    let x = dir.normalize_or_zero();
    let y = (side - x * side.dot(x)).normalize_or_zero();
    if x.length_squared() < 0.5 || y.length_squared() < 0.5 {
        return None;
    }
    Some(Mat3::from_cols(x, y, x.cross(y)))
}

/// Rotation qui amène `from` sur `to` (directions, avec un vecteur secondaire facultatif).
fn align(from_dir: Vec3, from_side: Option<Vec3>, to_dir: Vec3, to_side: Option<Vec3>) -> Quat {
    if let (Some(fs), Some(ts)) = (from_side, to_side) {
        if let (Some(a), Some(b)) = (frame(from_dir, fs), frame(to_dir, ts)) {
            return Quat::from_mat3(&(b * a.transpose())).normalize();
        }
    }
    let (a, b) = (from_dir.normalize_or_zero(), to_dir.normalize_or_zero());
    if a.length_squared() < 0.5 || b.length_squared() < 0.5 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(a, b)
}

fn rot_of(m: &Mat4) -> Quat {
    let (_, r, _) = m.to_scale_rotation_translation();
    r.normalize()
}

/// Correspondance trouvée entre les deux squelettes.
struct Pair {
    src: usize,
    dst: usize,
    end: bool,
}

/// Transfère l'animation sur le squelette `sk`. `name` devient le nom du clip.
pub fn retarget(anim: &FbxAnimation, sk: &Skeleton, name: &str) -> Result<DecodedClip> {
    let src_index = |n: &str| src_find(anim, n);
    let dst_index = |n: &str| sk.bones.iter().position(|b| b.name.eq_ignore_ascii_case(n));
    let pairs: Vec<Pair> = full_map()
        .iter()
        .filter_map(|(s, d)| Some(Pair { src: src_index(s)?, dst: dst_index(d)?, end: is_end(d) }))
        .collect();
    let find = |dst_name: &str| pairs.iter().find(|p| sk.bones[p.dst].name.eq_ignore_ascii_case(dst_name));
    let (Some(hips), Some(lhip), Some(rhip), Some(neck)) = (find("COG"), find("L_HIP"), find("R_HIP"), find("NECK")) else {
        bail!(tr!(
            "squelette non reconnu : il faut un squelette Mixamo (Hips, Spine, LeftUpLeg, Neck…), Unreal (pelvis, thigh_l, neck_01…) ou Motifect (Hips, Chest, LeftShin, Neck1…) et un soldat",
            "unrecognized skeleton: a Mixamo (Hips, Spine, LeftUpLeg, Neck…), Unreal (pelvis, thigh_l, neck_01…) or Motifect (Hips, Chest, LeftShin, Neck1…) skeleton and a soldier are needed"
        ));
    };
    let animated = pairs.iter().filter(|p| !p.end).count();
    if animated < 10 {
        bail!("{}", trf!("trop peu d'os reconnus ({animated}) : ce FBX n'utilise ni les noms Mixamo, ni les noms Unreal, ni les noms Motifect", "too few recognized bones ({animated}): this FBX uses neither Mixamo, Unreal nor Motifect names"));
    }

    // ---- repères des deux squelettes au repos
    let src_pos = |i: usize| anim.rest_world[i].w_axis.truncate();
    let dst_world: Vec<Mat4> = sk.bones.iter().map(|b| b.bind_world).collect();
    let dst_pos = |i: usize| dst_world[i].w_axis.truncate();

    // orientation du personnage : gauche (hanche droite → gauche) et haut (bassin → cou)
    let basis = |left: Vec3, up: Vec3| frame(left, up);
    let (Some(bs), Some(bd)) = (
        basis(src_pos(lhip.src) - src_pos(rhip.src), src_pos(neck.src) - src_pos(hips.src)),
        basis(dst_pos(lhip.dst) - dst_pos(rhip.dst), dst_pos(neck.dst) - dst_pos(hips.dst)),
    ) else {
        bail!(tr!("orientation du squelette FBX indéterminée", "could not determine the FBX skeleton orientation"));
    };
    // repère FBX → repère du soldat
    let m = Quat::from_mat3(&(bd * bs.transpose())).normalize();

    // échelle : longueur des jambes
    let leg_len = |src: bool| -> Option<f32> {
        let idx = |n: &str| find(n).map(|p| if src { p.src } else { p.dst });
        let pos = |i: usize| if src { src_pos(i) } else { dst_pos(i) };
        let (a, b, c) = (idx("L_HIP")?, idx("L_KNEE")?, idx("L_ANKLE")?);
        Some(pos(a).distance(pos(b)) + pos(b).distance(pos(c)))
    };
    let scale = match (leg_len(true), leg_len(false)) {
        (Some(s), Some(d)) if s > 1e-6 => d / s,
        _ => {
            let s = src_pos(neck.src).distance(src_pos(hips.src));
            let d = dst_pos(neck.dst).distance(dst_pos(hips.dst));
            if s > 1e-6 {
                d / s
            } else {
                0.01
            }
        }
    };

    // ---- pose d'alignement : rotation monde corrective de chaque os du soldat
    let child_of = |p: &Pair| -> Option<&Pair> {
        // enfant associé qui donne la direction de l'os (premier trouvé dans l'ordre de la table)
        let preferred: &[&str] = match sk.bones[p.dst].name.to_ascii_uppercase().as_str() {
            "COG" => &[],
            "SPINEUPPER" => &["NECK"],
            n if n.ends_with("_WRIST") => &["MIDDLEA"],
            _ => &[],
        };
        let side = &sk.bones[p.dst].name[..2.min(sk.bones[p.dst].name.len())];
        for pref in preferred {
            let want = if *pref == "NECK" { pref.to_string() } else { format!("{side}{pref}") };
            if let Some(c) = pairs.iter().find(|c| sk.bones[c.dst].name.eq_ignore_ascii_case(&want)) {
                return Some(c);
            }
        }
        if sk.bones[p.dst].name.eq_ignore_ascii_case("COG") {
            return None;
        }
        pairs.iter().find(|c| sk.bones[c.dst].parent == Some(p.dst))
    };
    // largeur de la main (index → auriculaire) : fixe la rotation des mains et des doigts sur leur axe
    let hand_side = |side: &str, src: bool| -> Option<Vec3> {
        let idx = |n: &str| find(&format!("{side}{n}")).map(|p| if src { p.src } else { p.dst });
        let (i, k) = (idx("INDEXA")?, idx("PINKYA")?);
        Some(if src { m * (src_pos(i) - src_pos(k)) } else { dst_pos(i) - dst_pos(k) })
    };
    let mut correction = vec![Quat::IDENTITY; sk.bones.len()];
    for p in pairs.iter().filter(|p| !p.end) {
        let Some(c) = child_of(p) else { continue };
        let sdir = m * (src_pos(c.src) - src_pos(p.src));
        let ddir = dst_pos(c.dst) - dst_pos(p.dst);
        let name = sk.bones[p.dst].name.to_ascii_uppercase();
        let side = &name[..2.min(name.len())];
        let in_hand = (side == "L_" || side == "R_")
            && (name.ends_with("_WRIST") || FINGERS.iter().any(|(_, f)| name[2..].starts_with(f)) || name.ends_with("_ELBOW"));
        let (ss, ds) = if in_hand { (hand_side(side, true), hand_side(side, false)) } else { (None, None) };
        correction[p.dst] = align(ddir, ds, sdir, ss);
    }

    // ---- images
    let src_rest_rot: Vec<Quat> = anim.rest_world.iter().map(rot_of).collect();
    let dst_rest_rot: Vec<Quat> = dst_world.iter().map(rot_of).collect();
    let mut src_of = vec![None; sk.bones.len()];
    for p in pairs.iter().filter(|p| !p.end) {
        src_of[p.dst] = Some(p.src);
    }
    let order = sk.eval_order();
    let mut hips_rest = src_pos(hips.src);
    if is_motifect(anim) {
        // au repos, le bassin est à l'origine et les pieds sous le sol, alors que l'animation est à
        // la bonne hauteur : on remonte le repos pour que l'os le plus bas touche le sol
        let up = src_pos(neck.src) - hips_rest;
        let axis = if up.y.abs() >= up.z.abs() { Vec3::Y * up.y.signum() } else { Vec3::Z * up.z.signum() };
        let lowest = anim.rest_world.iter().map(|w| w.w_axis.truncate().dot(axis)).fold(f32::INFINITY, f32::min);
        hips_rest -= axis * lowest;
    }
    let cog_rest = dst_pos(hips.dst);
    // os écrits dans le clip : ceux qui sont associés (plus le COG pour la translation), et ceux que
    // le calcul suppose au repos (bassin, torsion des bras) : un soldat armé les a ailleurs, dans sa
    // tenue. Mais rien au bout des mains : sans doigts dans le FBX, elles restent sur l'arme.
    let above = |b: usize| std::iter::successors(sk.bones[b].parent, |&p| sk.bones[p].parent);
    let in_hand = |b: usize| above(b).any(|p| sk.bones[p].name.to_ascii_uppercase().ends_with("_WRIST"));
    let written: Vec<usize> =
        (0..sk.bones.len()).filter(|&b| src_of[b].is_some() || (above(b).any(|p| p == hips.dst) && !in_hand(b))).collect();

    let mut frames = Vec::with_capacity(anim.frames.len());
    for f in &anim.frames {
        let mut world = vec![Mat4::IDENTITY; sk.bones.len()];
        let mut local = vec![(Quat::IDENTITY, Vec3::ZERO); sk.bones.len()];
        for &b in &order {
            let bone = &sk.bones[b];
            let parent_world = bone.parent.map(|p| world[p]).unwrap_or(Mat4::IDENTITY);
            let parent_rot = rot_of(&parent_world);
            let mut t = bone.rest_local.translation;
            let rot_world = match src_of[b] {
                Some(s) => {
                    // rotation monde Mixamo par rapport à son repos, exprimée dans le repère du soldat
                    let delta = m * (rot_of(&f[s]) * src_rest_rot[s].inverse()) * m.inverse();
                    (delta * correction[b] * dst_rest_rot[b]).normalize()
                }
                None => (parent_rot * bone.rest_local.rotation).normalize(),
            };
            if b == hips.dst {
                let want = cog_rest + m * (f[hips.src].w_axis.truncate() - hips_rest) * scale;
                t = parent_world.inverse().transform_point3(want);
            }
            let rot_local = (parent_rot.inverse() * rot_world).normalize();
            local[b] = (rot_local, t);
            world[b] = parent_world * Mat4::from_scale_rotation_translation(bone.rest_local.scale, rot_local, t);
        }
        frames.push(written.iter().map(|&b| local[b]).collect::<Vec<_>>());
    }

    // continuité des quaternions d'une image à l'autre (interpolation sans retournement)
    for k in 1..frames.len() {
        for a in 0..written.len() {
            let prev = frames[k - 1][a].0;
            if prev.dot(frames[k][a].0) < 0.0 {
                frames[k][a].0 = -frames[k][a].0;
            }
        }
    }

    Ok(DecodedClip {
        name: name.to_string(),
        sample_rate: anim.fps,
        bone_hashes: written.iter().map(|&b| sk.bones[b].hash).collect(),
        bind: written.iter().map(|&b| (sk.bones[b].rest_local.rotation, sk.bones[b].rest_local.translation)).collect(),
        frames,
        trajectory: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use forgelight::skeleton::Bone;
    use forgelight::Transform;

    /// Os d'un personnage simplifié debout, bassin à 1 m : (nom Mixamo, nom Motifect, nom Unreal,
    /// parent, position en cm). Les métacarpiens n'existent que chez Motifect.
    type Row = (&'static str, &'static str, &'static str, &'static str, [f32; 3]);
    fn body() -> Vec<Row> {
        vec![
            ("Hips", "Hips", "pelvis", "", [0.0, 100.0, 0.0]),
            ("Spine", "Spine1", "spine_01", "Hips", [0.0, 105.0, 0.0]),
            ("Spine1", "Spine2", "spine_02", "Spine", [0.0, 112.0, 0.0]),
            ("Spine2", "Chest", "spine_03", "Spine1", [0.0, 120.0, 0.0]),
            ("Neck", "Neck1", "neck_01", "Spine2", [0.0, 146.0, 0.0]),
            ("Head", "Head", "head", "Neck", [0.0, 160.0, 2.0]),
            ("LeftShoulder", "LeftShoulder", "clavicle_l", "Spine2", [2.0, 143.0, 4.0]),
            ("LeftArm", "LeftArm", "upperarm_l", "LeftShoulder", [17.0, 143.0, 0.0]),
            ("LeftForeArm", "LeftForeArm", "lowerarm_l", "LeftArm", [45.0, 143.0, 0.0]),
            ("LeftHand", "LeftHand", "hand_l", "LeftForeArm", [72.0, 143.0, 0.0]),
            ("RightShoulder", "RightShoulder", "clavicle_r", "Spine2", [-2.0, 143.0, 4.0]),
            ("RightArm", "RightArm", "upperarm_r", "RightShoulder", [-17.0, 143.0, 0.0]),
            ("RightForeArm", "RightForeArm", "lowerarm_r", "RightArm", [-45.0, 143.0, 0.0]),
            ("RightHand", "RightHand", "hand_r", "RightForeArm", [-72.0, 143.0, 0.0]),
            ("LeftUpLeg", "LeftLeg", "thigh_l", "Hips", [10.0, 92.0, 2.0]),
            ("LeftLeg", "LeftShin", "calf_l", "LeftUpLeg", [10.0, 49.0, 2.0]),
            ("LeftFoot", "LeftFoot", "foot_l", "LeftLeg", [10.0, 7.0, -2.0]),
            ("LeftToeBase", "LeftToeBase", "ball_l", "LeftFoot", [10.0, 0.0, 12.0]),
            ("RightUpLeg", "RightLeg", "thigh_r", "Hips", [-10.0, 92.0, 2.0]),
            ("RightLeg", "RightShin", "calf_r", "RightUpLeg", [-10.0, 49.0, 2.0]),
            ("RightFoot", "RightFoot", "foot_r", "RightLeg", [-10.0, 7.0, -2.0]),
            ("RightToeBase", "RightToeBase", "ball_r", "RightFoot", [-10.0, 0.0, 12.0]),
        ]
    }

    /// Deux images : debout, puis bassin baissé et avancé avec la cuisse gauche levée.
    /// `rest_drop` abaisse la pose de repos (Motifect : bassin à l'origine).
    fn source(name: fn(&Row) -> &'static str, rest_drop: f32) -> FbxAnimation {
        let rows = body();
        let parents: Vec<Option<usize>> = rows.iter().map(|r| rows.iter().position(|p| p.0 == r.3)).collect();
        let at = |i: usize| Vec3::from(rows[i].4);
        let pose = |move_hips: Vec3, thigh: Quat| -> Vec<Mat4> {
            let mut w: Vec<Mat4> = Vec::new();
            for (i, r) in rows.iter().enumerate() {
                let m = match parents[i] {
                    None => Mat4::from_translation(at(i) + move_hips),
                    Some(p) => {
                        let rot = if r.0 == "LeftUpLeg" { thigh } else { Quat::IDENTITY };
                        w[p] * Mat4::from_rotation_translation(rot, at(i) - at(p))
                    }
                };
                w.push(m);
            }
            w
        };
        let rest_world = pose(Vec3::new(0.0, -rest_drop, 0.0), Quat::IDENTITY);
        let frames = vec![pose(Vec3::ZERO, Quat::IDENTITY), pose(Vec3::new(0.0, -20.0, 50.0), Quat::from_rotation_x(-0.8))];
        FbxAnimation {
            take: "test".into(),
            names: rows.iter().map(|r| name(r).to_string()).collect(),
            parents,
            rest_world,
            fps: 30.0,
            frames,
        }
    }

    /// Soldat aux mêmes proportions, en mètres.
    fn soldier() -> Skeleton {
        let rows = body();
        let target = |n: &str| BONE_MAP.iter().find(|(a, _)| *a == n).unwrap().1;
        let bones = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let parent = rows.iter().position(|p| p.0 == r.3);
                let at = |k: usize| Vec3::from(rows[k].4) * 0.01;
                let bind_world = Mat4::from_translation(at(i));
                let local = at(i) - parent.map(at).unwrap_or(Vec3::ZERO);
                Bone {
                    name: target(r.0).into(),
                    hash: i as u32,
                    parent,
                    inverse_bind: bind_world.inverse(),
                    bind_world,
                    rest_local: Transform { translation: local, ..Transform::IDENTITY },
                }
            })
            .collect();
        Skeleton { bones }
    }

    fn same(a: &DecodedClip, b: &DecodedClip) {
        assert_eq!(a.bone_hashes, b.bone_hashes);
        assert_eq!(a.frames.len(), b.frames.len());
        for (fa, fb) in a.frames.iter().zip(&b.frames) {
            for ((ra, ta), (rb, tb)) in fa.iter().zip(fb) {
                assert!(ra.dot(*rb).abs() > 0.9999, "{ra} / {rb}");
                assert!(ta.distance(*tb) < 1e-4, "{ta} / {tb}");
            }
        }
    }

    /// Le même mouvement donne le même clip, quelle que soit la convention de noms.
    #[test]
    fn motifect_and_unreal_match_mixamo() {
        let sk = soldier();
        let mixamo = retarget(&source(|r| r.0, 0.0), &sk, "m").unwrap();
        assert_eq!(mixamo.bone_hashes.len(), sk.bones.len());
        same(&mixamo, &retarget(&source(|r| r.2, 0.0), &sk, "u").unwrap());
        same(&mixamo, &retarget(&source(|r| r.1, 100.0), &sk, "f").unwrap());
    }

    /// Un soldat armé danse comme un autre : le clip écrit aussi le bassin et la torsion des bras,
    /// que sa tenue tourne ; l'arme et les doigts gardent la leur.
    #[test]
    fn same_dance_with_a_weapon_in_hand() {
        let mut sk = soldier();
        let index = |sk: &Skeleton, n: &str| sk.bones.iter().position(|b| b.name == n).unwrap();
        // os que le FBX n'a pas : (nom, parent, os qu'il prend au passage)
        for (name, parent, takes) in [("PELVIS", "COG", &["L_HIP", "R_HIP"][..]), ("L_FOREARM", "L_ELBOW", &[]), ("L_WEAPON", "L_WRIST", &[]), ("L_INDEXA", "L_WRIST", &[])] {
            let (p, new) = (index(&sk, parent), sk.bones.len());
            let (bind_world, inverse_bind) = (sk.bones[p].bind_world, sk.bones[p].inverse_bind);
            sk.bones.push(Bone { name: name.into(), hash: new as u32, parent: Some(p), inverse_bind, bind_world, rest_local: Transform::IDENTITY });
            for t in takes {
                let t = index(&sk, t);
                sk.bones[t].parent = Some(new);
            }
        }
        let clip = retarget(&source(|r| r.0, 0.0), &sk, "m").unwrap();
        let rest = sk.rest_pose();
        let tilt = Quat::from_rotation_y(0.5);
        let held: Vec<Transform> = rest.iter().map(|t| Transform { rotation: tilt, ..*t }).collect();
        let danced = |pose: &[Transform]| {
            let mut p = pose.to_vec();
            clip.add_pose(&sk, 1.0 / 30.0, &mut p);
            p
        };
        for ((b, free), armed) in sk.bones.iter().zip(danced(&rest)).zip(danced(&held)) {
            let kept = b.name == "L_WEAPON" || b.name == "L_INDEXA";
            let want = if kept { tilt } else { free.rotation };
            assert!(armed.rotation.dot(want).abs() > 0.9999, "{} : {}", b.name, armed.rotation);
        }
    }

    /// Repos Motifect avec le bassin à l'origine : le soldat reste au sol, il ne flotte pas.
    #[test]
    fn motifect_hips_height() {
        let clip = retarget(&source(|r| r.1, 100.0), &soldier(), "f").unwrap();
        let hips = |k: usize| clip.frames[k][0].1;
        assert!(hips(0).distance(Vec3::new(0.0, 1.0, 0.0)) < 1e-4, "{}", hips(0));
        assert!(hips(1).distance(Vec3::new(0.0, 0.8, 0.5)) < 1e-4, "{}", hips(1));
    }

    #[test]
    fn motifect_names() {
        for (canon, want) in [
            ("Hips", "Hips"),
            ("Spine2", "Chest"),
            ("LeftUpLeg", "LeftLeg"),
            ("RightLeg", "RightShin"),
            ("RightToe_End", "RightToeEnd"),
            ("LeftHand", "LeftHand"),
            ("LeftHandThumb1", "LeftHandThumb1"),
            ("LeftHandThumb4", "LeftHandThumbEnd"),
            ("LeftHandIndex1", "LeftHandIndex2"),
            ("RightHandPinky3", "RightHandPinky4"),
            ("RightHandPinky4", "RightHandPinkyEnd"),
        ] {
            assert_eq!(motifect_name(canon), want);
        }
    }
}
