//! Caméra embarquée (POV) : la caméra de prise fixée sur un personnage — yeux, casque, épaule,
//! torse. Rien n'est figé dans les clés : une clé de caméra retient la fixation ([`Mount`]), et la
//! vue se calcule à chaque image depuis la pose du personnage. Retoucher son animation suffit
//! donc à corriger le plan.
//!
//! Le point de fixation se mesure sur ses vraies pièces (casque, épaulières) dans la pose de
//! liaison, où tout soldat regarde vers +z ; la déformation de l'os porteur (monde × liaison
//! inverse) l'amène ensuite à sa place, avec la direction du regard.

use crate::anim::{CamTrack, Interp};
use crate::camera::ViewParams;
use crate::scene::{Actor, Scene};
use forgelight::{Model, Skeleton};
use glam::{Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// Où la caméra est fixée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Eyes,
    Helmet,
    ShoulderRight,
    ShoulderLeft,
    Chest,
}

impl Place {
    pub const ALL: [Place; 5] = [Place::Eyes, Place::Helmet, Place::ShoulderRight, Place::ShoulderLeft, Place::Chest];

    pub fn label(self) -> &'static str {
        match self {
            Place::Eyes => tr!("Yeux", "Eyes"),
            Place::Helmet => tr!("Casque", "Helmet"),
            Place::ShoulderRight => tr!("Épaule droite", "Right shoulder"),
            Place::ShoulderLeft => tr!("Épaule gauche", "Left shoulder"),
            Place::Chest => tr!("Torse", "Chest"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Place::Eyes => tr!("Ce que voit le personnage, comme dans un jeu à la première personne", "What the character sees, like a first-person game"),
            Place::Helmet => tr!("Petite caméra posée sur le casque : elle suit la tête", "Small camera on top of the helmet: it follows the head"),
            Place::ShoulderRight | Place::ShoulderLeft => {
                tr!("Caméra d'épaule : la tête et l'arme restent au bord de l'image", "Shoulder camera: the head and the weapon stay at the edge of the frame")
            }
            Place::Chest => tr!("Caméra de torse, plus basse : les bras et l'arme passent devant", "Chest camera, lower down: the arms and the weapon pass in front"),
        }
    }

    /// Os qui porte la caméra. Elle regarde toujours où regarde la tête : en position de tir le
    /// buste est penché et tourné d'un quart, une caméra dans son axe filmerait le sol.
    fn bone(self) -> &'static str {
        match self {
            Place::Eyes | Place::Helmet => "HEAD",
            Place::ShoulderRight | Place::ShoulderLeft | Place::Chest => "SPINEUPPER",
        }
    }
}

/// Fixation de la caméra sur un personnage.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mount {
    /// personnage qui la porte (le corps, pas une de ses pièces)
    pub actor: u64,
    pub place: Place,
    /// décalage depuis l'emplacement, en mètres : vers sa droite, le haut, l'avant
    pub offset: [f32; 3],
    /// angles depuis droit devant, en degrés : vers sa droite, vers le haut
    pub yaw: f32,
    pub pitch: f32,
    /// secousses de l'angle gommées, de 0 (tout) à 1
    pub steady: f32,
    /// part de l'inclinaison de la tête que prend l'image, de 0 (horizon droit) à 1
    pub lean: f32,
}

impl Default for Mount {
    fn default() -> Self {
        Self { actor: 0, place: Place::Helmet, offset: [0.0; 3], yaw: 0.0, pitch: 0.0, steady: 0.3, lean: 0.25 }
    }
}

/// Décalage au plus, sur chaque axe (m).
pub const MAX_OFFSET: f32 = 1.5;
pub const MAX_PITCH: f32 = 89.0;
/// Champ de vision (vertical, en degrés) proposé pour une caméra embarquée.
pub const FOV: f32 = 70.0;
/// Distance du point visé (m), devant la caméra : c'est là que se fait la mise au point.
const AIM: f32 = 10.0;
/// Portée du stabilisateur à fond, de chaque côté de l'image (s), et poses lues au plus de chaque
/// côté : une par image à 30 images/s, sinon les secousses rapides passent entre deux.
const STEADY_SECS: f32 = 0.5;
const STEADY_SAMPLES: f32 = 16.0;

/// L'emplacement à une image : position, et orientation (+z devant, +y en haut).
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pos: Vec3,
    rot: Quat,
}

impl Mount {
    /// La vue depuis l'emplacement `rig`.
    pub fn view(&self, rig: &Rig, fov_deg: f32) -> ViewParams {
        let [right, up, front] = self.offset;
        let eye = rig.pos + rig.rot * Vec3::new(-right, up, front);
        // sa droite est vers -x
        let rot = rig.rot * Quat::from_rotation_y(-self.yaw.to_radians()) * Quat::from_rotation_x(-self.pitch.to_radians());
        let dir = rot * Vec3::Z;
        ViewParams { eye, target: eye + dir * AIM, fov_deg, up: self.up(dir, rot * Vec3::Y) }
    }

    /// Haut de l'image pour un regard `dir`, entre la verticale et `own`, celui de la tête.
    fn up(&self, dir: Vec3, own: Vec3) -> Vec3 {
        // regard presque vertical : plus d'horizon à redresser
        let tilt = 1.0 - ((dir.y.abs() - 0.9) / 0.09).clamp(0.0, 1.0);
        let level = (Vec3::Y - dir * dir.y).normalize_or(own);
        // angle qui redresse l'image, autour du regard
        let angle = own.cross(level).dot(dir).atan2(own.dot(level));
        Quat::from_axis_angle(dir, angle * tilt * (1.0 - self.lean.clamp(0.0, 1.0))) * own
    }

    /// Tourne la caméra sur sa fixation (radians : vers la droite, vers le bas).
    pub fn turn(&mut self, d: Vec2) {
        self.yaw = (self.yaw + d.x.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        self.pitch = (self.pitch - d.y.to_degrees()).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Amène la caméra en `eye` (à moins de [`MAX_OFFSET`] de l'emplacement), sans la tourner.
    pub fn move_to(&mut self, rig: &Rig, eye: Vec3) {
        let d = rig.rot.inverse() * (eye - rig.pos);
        self.offset = [-d.x, d.y, d.z].map(|v| v.clamp(-MAX_OFFSET, MAX_OFFSET));
    }

    /// Même emplacement du même personnage : la caméra passe d'un réglage à l'autre en douceur.
    pub fn same_spot(&self, o: &Mount) -> bool {
        self.actor == o.actor && self.place == o.place
    }

    fn lerp(&self, o: &Mount, t: f32) -> Mount {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        // le plus court chemin : de 170° à -170° en passant par l'arrière
        let turn = (o.yaw - self.yaw + 540.0).rem_euclid(360.0) - 180.0;
        Mount {
            offset: std::array::from_fn(|i| mix(self.offset[i], o.offset[i])),
            yaw: self.yaw + turn * t,
            pitch: mix(self.pitch, o.pitch),
            steady: mix(self.steady, o.steady),
            lean: mix(self.lean, o.lean),
            ..*self
        }
    }
}

/// Ce qu'une image de la piste donne à la caméra embarquée : la fixation et le champ de vision,
/// `None` si elle n'est pas embarquée à cette image.
pub fn mounted(track: &CamTrack, frame: f32) -> Option<(Mount, f32)> {
    let i = track.key_before(frame)?;
    let a = &track.keys[i];
    let m = a.mount?;
    match linked(track, i) {
        Some((b, to)) if frame > a.frame as f32 => {
            let t = a.interp.weight((frame - a.frame as f32) / (b.frame - a.frame) as f32);
            Some((m.lerp(&to, t), a.fov_deg + (b.fov_deg - a.fov_deg) * t))
        }
        _ => Some((m, a.fov_deg)),
    }
}

/// Clé qui suit la clé `i`, si la caméra embarquée passe de l'une à l'autre en douceur.
fn linked(track: &CamTrack, i: usize) -> Option<(&crate::anim::CamKey, Mount)> {
    let (a, b) = (track.keys.get(i)?, track.keys.get(i + 1)?);
    let to = b.mount.filter(|m| a.interp != Interp::Step && a.mount.is_some_and(|from| from.same_spot(m)))?;
    Some((b, to))
}

/// Première image de la caméra embarquée affichée à l'image `frame` : la clé d'où elle passe en
/// douceur d'un réglage à l'autre jusque-là.
pub fn starts_at(track: &CamTrack, frame: f32) -> Option<i32> {
    let mut i = track.key_before(frame).filter(|i| track.keys[*i].mount.is_some())?;
    while i > 0 && linked(track, i - 1).is_some() {
        i -= 1;
    }
    Some(track.keys[i].frame)
}

/// Clé `i + 1`, si elle ne fait que tenir le réglage de la clé `i` jusqu'à la coupe de l'image
/// suivante (posée en insérant un autre plan).
fn holds(track: &CamTrack, i: usize) -> bool {
    let Some([a, hold, cut]) = track.keys.get(i..i + 3) else { return false };
    hold.interp == Interp::Step && cut.frame == hold.frame + 1 && hold.mount == a.mount && hold.fov_deg == a.fov_deg
}

/// Change le réglage de la caméra embarquée à l'image `frame` : la clé qui la porte, ou une
/// nouvelle clé si la caméra est en train de passer d'un réglage à un autre.
pub fn adjust(track: &mut CamTrack, frame: i32, m: Mount, v: &ViewParams) {
    let Some(mut i) = track.key_before(frame as f32) else { return };
    if i > 0 && holds(track, i - 1) {
        i -= 1;
    }
    let mut k = track.keys[i];
    (k.mount, k.fov_deg) = (Some(m), v.fov_deg);
    let held = holds(track, i);
    if held {
        (track.keys[i + 1].mount, track.keys[i + 1].fov_deg) = (k.mount, k.fov_deg);
    }
    let animated = (!held && linked(track, i).is_some()) || (i > 0 && linked(track, i - 1).is_some());
    if animated && frame > k.frame {
        (k.frame, k.eye, k.target) = (frame, v.eye.to_array(), v.target.to_array());
        track.set_key(k);
    } else {
        track.keys[i] = k;
    }
}

/// Vue d'une piste de caméra à l'image `frame`, caméra embarquée comprise.
pub fn track_view(track: &CamTrack, scene: &mut Scene, frame: f32) -> ViewParams {
    if let Some((m, fov)) = mounted(track, frame) {
        return match rig(scene, &m, frame) {
            Some(r) => m.view(&r, fov),
            // personnage supprimé, ou pas encore chargé : là où elle était en posant la clé
            None => track.view_at(frame),
        };
    }
    // mouvement qui finit sur une clé embarquée : la caméra rejoint sa place à cette image-là
    let next = track.key_before(frame).filter(|&i| frame > track.keys[i].frame as f32).map(|i| i + 1);
    let Some(b) = next.and_then(|n| track.keys.get(n)).filter(|b| b.mount.is_some()).copied() else {
        return track.view_at(frame);
    };
    let n = next.unwrap();
    let there = track_view(track, scene, b.frame as f32);
    let mut near = CamTrack { keys: track.keys[n.saturating_sub(2)..=n].to_vec(), ..track.clone_empty() };
    if let Some(k) = near.keys.last_mut() {
        (k.eye, k.target) = (there.eye.to_array(), there.target.to_array());
    }
    let mut v = near.view_at(frame);
    let a = &track.keys[n - 1];
    let t = a.interp.weight((frame - a.frame as f32) / (b.frame - a.frame) as f32);
    v.up = Vec3::Y.lerp(there.up, t).normalize_or(Vec3::Y);
    v
}

/// L'emplacement de `m` à l'image `frame` ; `None` si le personnage est absent ou n'a pas cet os.
pub fn rig(scene: &mut Scene, m: &Mount, frame: f32) -> Option<Rig> {
    let point = anchor(scene, m.actor, m.place)?;
    let body = scene.actor(m.actor)?;
    let bone = body.bone_index(m.place.bone())?;
    let look = body.bone_index("HEAD").unwrap_or(bone);
    let bind = [bone, look].map(|b| body.model.skeleton.bones[b].inverse_bind);
    let read = |a: &Actor| {
        let (_, rot, _) = (a.world[look] * bind[1]).to_scale_rotation_translation();
        Rig { pos: (a.world[bone] * bind[0]).transform_point3(point), rot: rot.normalize() }
    };
    let mut r = scene.shown_at(m.actor, frame, read)?;
    let steady = m.steady.clamp(0.0, 1.0);
    if steady > 0.0 {
        // seul l'angle est lissé : vissée au personnage, la caméra ne peut pas entrer dans son casque
        let fps = if scene.timeline.fps > 0.0 { scene.timeline.fps } else { 30.0 };
        let reach = steady * STEADY_SECS * fps;
        // retouches et aperçu d'animation affichés mais pas encore en clés : les images voisines les
        // ignorent, on les ajoute donc après le lissage
        let keyed = scene.upper_angles_at(m.actor, frame, read)?.rot;
        let mut sum = Vec4::from(keyed);
        let n = reach.ceil().min(STEADY_SAMPLES) as i32;
        for k in (-n..=n).filter(|k| *k != 0) {
            let t = k as f32 / (n + 1) as f32;
            let q = Vec4::from(scene.upper_angles_at(m.actor, frame + t * reach, read)?.rot);
            let weight = (t * std::f32::consts::FRAC_PI_2).cos().powi(2);
            sum += q * weight * q.dot(Vec4::from(keyed)).signum();
        }
        r.rot = (r.rot * keyed.inverse() * Quat::from_vec4(sum.normalize())).normalize();
    }
    Some(r)
}

/// Vrai si une caméra peut se fixer là sur ce personnage.
pub fn fits(scene: &Scene, actor: u64, place: Place) -> bool {
    scene.actor(actor).is_some_and(|a| a.bone_index(place.bone()).is_some()) && anchor(scene, actor, place).is_some()
}

/// Point de fixation dans la pose de liaison du personnage, juste hors de ses pièces visibles.
fn anchor(scene: &Scene, actor: u64, place: Place) -> Option<Vec3> {
    let body = scene.actor(actor)?;
    let sk = &body.model.skeleton;
    let at = |name: &str| body.bone_index(name).map(|b| sk.bones[b].bind_world.w_axis.truncate());
    let parts: Vec<&Model> = scene.drawn_actors().filter(|a| scene.merge_root(a.id) == actor).map(|a| &*a.model).collect();
    // le plus loin que vont les pièces dans la direction `of`, parmi les sommets que `keep` retient
    let reach = |head_only: bool, keep: &dyn Fn(Vec3) -> bool, of: fn(Vec3) -> f32| -> Option<f32> {
        let mut best: Option<f32> = None;
        for m in &parts {
            let head = head_only.then(|| under(&m.skeleton, "HEAD"));
            for v in m.meshes.iter().flat_map(|m| &m.vertices) {
                let p = Vec3::from(v.position);
                if keep(p) && head.as_ref().is_none_or(|h| h.get(v.joints[0] as usize) == Some(&true)) {
                    best = Some(best.map_or(of(p), |b| b.max(of(p))));
                }
            }
        }
        best
    };
    match place {
        Place::Eyes | Place::Helmet => {
            let head = at("HEAD")?;
            // l'os de la tête est à la base du crâne, les yeux à mi-hauteur
            let skull = at("HEAD_END").map_or(0.18, |e| e.y - head.y).max(0.05);
            if place == Place::Eyes {
                let y = head.y + skull * 0.5;
                let front = reach(true, &|p| (p.x - head.x).abs() < skull * 0.5 && (p.y - y).abs() < skull * 0.4, |p| p.z);
                return Some(Vec3::new(head.x, y, front.unwrap_or(head.z + skull * 0.6) + 0.03));
            }
            let z = head.z + skull * 0.45;
            let top = reach(true, &|p| (p.x - head.x).abs() < skull * 0.35 && p.z > z - 0.04, |p| p.y);
            Some(Vec3::new(head.x, top.unwrap_or(head.y + skull * 1.2) + 0.05, z))
        }
        Place::ShoulderRight | Place::ShoulderLeft => {
            let s = at(if place == Place::ShoulderRight { "R_SHOULDER" } else { "L_SHOULDER" })?;
            // vers l'extérieur et au-dessus : en position de tir, la tête se couche sur l'épaule
            let x = s.x * 1.3;
            let top = reach(false, &|p| (p.x - x).abs() < 0.06 && (p.z - s.z).abs() < 0.12 && p.y > s.y - 0.1, |p| p.y);
            Some(Vec3::new(x, top.unwrap_or(s.y + 0.1) + 0.1, s.z))
        }
        Place::Chest => {
            let c = at("SPINEUPPER")?;
            // sous la poitrine, hors du champ du menton
            let y = c.y - 0.06;
            let front = reach(false, &|p| (p.x - c.x).abs() < 0.1 && (p.y - y).abs() < 0.08, |p| p.z);
            Some(Vec3::new(c.x, y, front.unwrap_or(c.z + 0.2) + 0.05))
        }
    }
}

/// Os d'un squelette situés sous l'os `name`, lui compris.
fn under(sk: &Skeleton, name: &str) -> Vec<bool> {
    let mut out = vec![false; sk.bones.len()];
    for b in sk.eval_order() {
        out[b] = sk.bones[b].name.eq_ignore_ascii_case(name) || sk.bones[b].parent.is_some_and(|p| out[p]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::CamKey;
    use crate::scene::Attachment;
    use crate::shots::insert_mounted;
    use forgelight::model::{Mesh, Vertex};
    use forgelight::skeleton::Bone;
    use forgelight::Transform;
    use glam::Mat4;
    use std::sync::Arc;

    /// Os à ces hauteurs (m), chacun fils du précédent, tournés d'un quart comme ceux du jeu.
    fn model(bones: &[(&str, f32)], points: &[(usize, [f32; 3])]) -> Arc<Model> {
        let turned = Quat::from_rotation_z(1.2) * Quat::from_rotation_x(0.7);
        let bind: Vec<Mat4> = bones.iter().map(|(_, y)| Mat4::from_rotation_translation(turned, Vec3::Y * *y)).collect();
        let bones = bones
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                let parent = i.checked_sub(1);
                let local = parent.map_or(bind[i], |p| bind[p].inverse() * bind[i]);
                Bone {
                    name: name.to_string(),
                    hash: forgelight::hash::jenkins_upper(name),
                    parent,
                    inverse_bind: bind[i].inverse(),
                    bind_world: bind[i],
                    rest_local: Transform::from_mat4(local),
                }
            })
            .collect();
        let vertices = points
            .iter()
            .map(|(bone, p)| Vertex { position: *p, joints: [*bone as u32, 0, 0, 0], weights: [1.0, 0.0, 0.0, 0.0], ..Default::default() })
            .collect();
        Arc::new(Model { skeleton: Skeleton { bones }, meshes: vec![Mesh { vertices, ..Default::default() }], ..Default::default() })
    }

    /// Un corps, et son casque : le nez à 12 cm devant l'os de la tête, la visière à 20 cm.
    fn soldier() -> (Scene, u64, u64) {
        let mut scene = Scene::default();
        scene.timeline.fps = 30.0;
        let body = scene.add("corps.adr", model(&[("SPINEUPPER", 1.3), ("HEAD", 1.6), ("HEAD_END", 1.8)], &[(1, [0.0, 1.7, 0.12]), (0, [0.0, 1.7, 0.6])]));
        let helmet = scene.add("casque.adr", model(&[("HEAD", 1.6)], &[(0, [0.0, 1.7, 0.2]), (0, [0.0, 1.9, 0.1])]));
        scene.actor_mut(helmet).unwrap().attachment = Some(Attachment::BoneMerge { parent: body });
        scene.evaluate(0.0);
        (scene, body, helmet)
    }

    #[test]
    fn what_the_bearer_carries_is_told_apart_from_the_others() {
        let (mut scene, body, helmet) = soldier();
        let weapon = scene.add("arme.adr", model(&[("HEAD", 1.0)], &[]));
        scene.actor_mut(weapon).unwrap().attachment = Some(Attachment::Bone { parent: body, bone: "HEAD".into() });
        let other = scene.add("autre.adr", model(&[("HEAD", 1.6)], &[]));
        assert!([body, helmet, weapon].iter().all(|id| scene.carried_by(*id, body)));
        assert!(!scene.carried_by(other, body) && !scene.carried_by(body, weapon));
    }

    fn eyes(actor: u64) -> Mount {
        Mount { actor, place: Place::Eyes, steady: 0.0, lean: 1.0, ..Default::default() }
    }

    fn key(frame: i32, mount: Option<Mount>) -> CamKey {
        CamKey { mount, ..CamKey::new(frame, &ViewParams::new(Vec3::new(9.0, 1.0, 9.0), Vec3::ZERO, 40.0), Interp::Smooth) }
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-3
    }

    fn dir(v: &ViewParams) -> Vec3 {
        (v.target - v.eye).normalize()
    }

    #[test]
    fn sits_just_outside_the_helmet() {
        let (mut scene, body, helmet) = soldier();
        scene.camera.keys = vec![key(0, Some(eyes(body)))];
        let v = scene.shot_view(0.0);
        // devant la visière, à hauteur des yeux, tourné vers où il regarde ; l'arme (un sommet
        // d'un autre os, plus loin devant) ne compte pas
        assert!(close(v.eye, Vec3::new(0.0, 1.7, 0.23)), "{:?}", v.eye);
        assert!(close(dir(&v), Vec3::Z) && close(v.up, Vec3::Y));
        // sans casque visible : devant le nez
        scene.actor_mut(helmet).unwrap().visible = false;
        assert!(close(scene.shot_view(0.0).eye, Vec3::new(0.0, 1.7, 0.15)));
        // un modèle sans tête n'en porte pas
        let crate_ = scene.add("caisse.adr", model(&[("WORLDROOT", 0.0)], &[(0, [0.0; 3])]));
        assert!(fits(&scene, body, Place::Helmet) && !fits(&scene, crate_, Place::Helmet));
    }

    #[test]
    fn follows_the_character() {
        let (mut scene, body, _) = soldier();
        scene.camera.keys = vec![key(0, Some(eyes(body)))];
        // il avance, tourné vers +x, sur 30 images
        let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        for (f, x) in [(0, 0.0), (30, 3.0)] {
            let tr = Transform { translation: Vec3::X * x, rotation: turned, scale: Vec3::ONE };
            scene.actor_mut(body).unwrap().key_root(f, tr, Interp::Linear, true);
        }
        scene.evaluate(0.0);
        for f in [0.0, 12.5, 30.0] {
            let v = scene.shot_view(f);
            assert!(close(v.eye, Vec3::new(f * 0.1 + 0.23, 1.7, 0.0)), "image {f} : {:?}", v.eye);
            assert!(close(dir(&v), Vec3::X));
        }
        // lire une autre image ne change pas la pose affichée
        assert!(close(scene.actor(body).unwrap().root_world.w_axis.truncate(), Vec3::ZERO));
        // une retouche pas encore posée en clé se voit tout de suite
        scene.actor_mut(body).unwrap().root_pose.translation.y = 1.0;
        scene.update_world();
        assert!((scene.shot_view(0.0).eye.y - 2.7).abs() < 1e-3);
        // personnage supprimé : la caméra reste où elle était en posant la clé, et ne se fixera pas
        // sur celui qui reprendrait son numéro
        scene.remove(body);
        assert!(close(scene.shot_view(10.0).eye, Vec3::new(9.0, 1.0, 9.0)));
        assert_eq!(scene.camera.keys[0].mount, None);
    }

    /// La tête penche de 30° sur le côté : l'image penche selon la dose, le regard ne bouge pas.
    #[test]
    fn leans_as_much_as_asked() {
        let rig = Rig { pos: Vec3::ZERO, rot: Quat::from_rotation_z(30f32.to_radians()) };
        for (lean, angle) in [(0.0, 0.0), (0.25, 7.5), (1.0, 30.0)] {
            let v = Mount { lean, yaw: 0.0, ..Default::default() }.view(&rig, 70.0);
            assert!(close(dir(&v), Vec3::Z));
            assert!((v.up.angle_between(Vec3::Y).to_degrees() - angle).abs() < 0.01, "{lean} : {:?}", v.up);
        }
        // un regard à la verticale garde une image valable
        for pitch in [-MAX_PITCH, 0.0, MAX_PITCH] {
            for rot in [Quat::IDENTITY, Quat::from_rotation_x(1.5), Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)] {
                let v = Mount { pitch, lean: 0.0, ..Default::default() }.view(&Rig { pos: Vec3::ZERO, rot }, 70.0);
                assert!(v.view().is_finite() && v.up.dot(dir(&v)).abs() < 1e-3, "{pitch} {rot:?}");
            }
        }
    }

    #[test]
    fn stabilizer_smooths_the_angle_only() {
        let (mut scene, body, _) = soldier();
        // une tête qui tremble de ±10° d'une image à l'autre
        for f in 0..=60 {
            let a = if f % 2 == 0 { 10f32 } else { -10.0 };
            let tr = Transform { rotation: Quat::from_rotation_y(a.to_radians()), ..Transform::IDENTITY };
            scene.actor_mut(body).unwrap().key_root(f, tr, Interp::Linear, true);
        }
        scene.evaluate(0.0);
        let mut shake = |steady: f32| {
            let m = Mount { steady, ..eyes(body) };
            let at: Vec<Rig> = (20..40).map(|f| rig(&mut scene, &m, f as f32).unwrap()).collect();
            let turn = at.windows(2).map(|w| w[0].rot.angle_between(w[1].rot).to_degrees()).sum::<f32>() / 19.0;
            (turn, at[0].pos)
        };
        let ((raw, p0), (steady, p1)) = (shake(0.0), shake(1.0));
        assert!((raw - 20.0).abs() < 0.1 && steady < raw * 0.4, "{raw}° → {steady}°");
        assert!(close(p0, p1));
    }

    /// Un aperçu d'animation tourne le personnage sans poser de clé : la caméra tourne autant que lui.
    #[test]
    fn stabilizer_keeps_what_is_not_keyed_yet() {
        let (mut scene, body, _) = soldier();
        scene.evaluate(5.0);
        scene.actor_mut(body).unwrap().root_pose.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        scene.update_world();
        for steady in [0.0, 0.3, 1.0] {
            scene.camera.keys = vec![key(0, Some(Mount { steady, ..eyes(body) }))];
            let v = scene.shot_view(5.0);
            assert!(close(dir(&v), Vec3::X), "{steady} : {:?}", dir(&v));
        }
    }

    #[test]
    fn controls_turn_and_shift_it() {
        let rig = Rig { pos: Vec3::new(1.0, 2.0, 3.0), rot: Quat::from_rotation_y(0.8) };
        let mut m = Mount { lean: 0.0, ..Default::default() };
        let right = m.view(&rig, 70.0).axes().0;
        // souris à droite, puis en bas
        m.turn(Vec2::new(0.2, 0.0));
        assert!(dir(&m.view(&rig, 70.0)).dot(right) > 0.15 && m.yaw > 0.0);
        m.turn(Vec2::new(0.0, 0.2));
        assert!(dir(&m.view(&rig, 70.0)).y < -0.15);
        // décalée, elle va où on la met sans tourner, jamais trop loin
        let before = dir(&m.view(&rig, 70.0));
        let eye = m.view(&rig, 70.0).eye + Vec3::new(0.1, -0.2, 0.05);
        m.move_to(&rig, eye);
        assert!(close(m.view(&rig, 70.0).eye, eye) && close(dir(&m.view(&rig, 70.0)), before));
        m.move_to(&rig, Vec3::splat(100.0));
        assert!(m.offset.iter().all(|o| o.abs() <= MAX_OFFSET));
    }

    #[test]
    fn eases_from_one_setting_to_the_next() {
        let (a, b) = (eyes(1), Mount { yaw: 40.0, ..eyes(1) });
        let mut t = CamTrack { keys: vec![key(0, Some(a)), key(20, Some(b)), key(40, None)], ..Default::default() };
        let yaw = |t: &CamTrack, f: f32| mounted(t, f).unwrap().0.yaw;
        assert_eq!((yaw(&t, -5.0), yaw(&t, 0.0), yaw(&t, 10.0), yaw(&t, 20.0), yaw(&t, 39.9)), (0.0, 0.0, 20.0, 40.0, 40.0));
        assert!(mounted(&t, 40.0).is_none());
        // un réglage pendant le passage : une clé à cette image
        adjust(&mut t, 10, Mount { yaw: -30.0, ..a }, &ViewParams::new(Vec3::ZERO, Vec3::Z, 70.0));
        assert_eq!((t.keys.len(), yaw(&t, 0.0), yaw(&t, 10.0), yaw(&t, 20.0)), (4, 0.0, -30.0, 40.0));
        // une seule clé : c'est elle qui change, où que soit la tête de lecture
        let mut t = CamTrack { keys: vec![key(0, Some(a))], ..Default::default() };
        adjust(&mut t, 50, b, &ViewParams::new(Vec3::ZERO, Vec3::Z, 70.0));
        assert_eq!((t.keys.len(), yaw(&t, 0.0)), (1, 40.0));
        // un plan inséré en 50 : avant lui, le réglage est tenu, le changer ne fait pas bouger la caméra
        for frame in [0, 10, 49] {
            let mut t = CamTrack { keys: vec![key(0, Some(a))], ..Default::default() };
            crate::shots::insert(&mut t, vec![key(50, None), key(80, None)], false);
            adjust(&mut t, frame, b, &ViewParams::new(Vec3::ZERO, Vec3::Z, 70.0));
            assert_eq!([0.0, 10.0, 30.0, 49.0].map(|f| yaw(&t, f)), [40.0; 4], "réglée à l'image {frame}");
            assert!(mounted(&t, 50.0).is_none());
        }
        // un passage qui finit avant le plan inséré garde son arrivée
        let mut t = CamTrack { keys: vec![key(0, Some(a)), key(20, Some(b))], ..Default::default() };
        crate::shots::insert(&mut t, vec![key(50, None)], false);
        adjust(&mut t, 30, Mount { yaw: 60.0, ..a }, &ViewParams::new(Vec3::ZERO, Vec3::Z, 70.0));
        assert_eq!([0.0, 20.0, 30.0, 49.0].map(|f| yaw(&t, f)), [0.0, 40.0, 60.0, 60.0]);
        assert_eq!((starts_at(&t, 40.0), starts_at(&t, 60.0)), (Some(0), None));
        // un autre personnage : coupe franche
        let t = CamTrack { keys: vec![key(0, Some(a)), key(20, Some(eyes(2)))], ..Default::default() };
        assert_eq!(mounted(&t, 19.9).unwrap().0, a);
    }

    #[test]
    fn cuts_into_and_out_of_the_old_camera() {
        let (mut scene, body, _) = soldier();
        let free = |frame: i32, x: f32| CamKey::new(frame, &ViewParams::new(Vec3::new(x, 1.0, 5.0), Vec3::ZERO, 40.0), Interp::Linear);
        let old = CamTrack { keys: vec![free(0, 0.0), free(100, 10.0)], ..Default::default() };
        scene.camera = old.clone();
        insert_mounted(&mut scene.camera, key(30, Some(eyes(body))), 0, Some(60));
        for f in 0..=100 {
            let v = scene.shot_view(f as f32);
            if (30..=60).contains(&f) {
                assert!(close(v.eye, Vec3::new(0.0, 1.7, 0.23)), "image {f}");
            } else {
                assert!(close(v.eye, old.view_at(f as f32).eye), "image {f} : {:?}", v.eye);
            }
        }
        // au milieu d'une autre caméra embarquée au même endroit : son réglage revient après
        let mut t = CamTrack { keys: vec![key(0, Some(eyes(body)))], ..Default::default() };
        insert_mounted(&mut t, key(30, Some(Mount { yaw: 90.0, ..eyes(body) })), 0, Some(60));
        let yaws = [0.0, 29.0, 29.9, 30.0, 60.9, 61.0, 90.0].map(|f| mounted(&t, f).unwrap().0.yaw);
        assert_eq!(yaws, [0.0, 0.0, 0.0, 90.0, 90.0, 0.0, 0.0]);
        // une caméra fixe : elle encadre le plan
        let mut t = CamTrack::default();
        insert_mounted(&mut t, key(30, Some(eyes(body))), 0, Some(60));
        assert!([10.0, 80.0].iter().all(|f| mounted(&t, *f).is_none() && close(t.view_at(*f).eye, Vec3::from(t.base.eye))));
        // dès la première image de la vidéo : aucune clé avant elle
        let mut t = CamTrack::default();
        insert_mounted(&mut t, key(0, Some(eyes(body))), 0, Some(30));
        assert_eq!(t.keys.iter().map(|k| k.frame).collect::<Vec<_>>(), [0, 31]);
    }

    /// Une clé libre avant la caméra embarquée : la caméra vole jusqu'au casque, sans saut.
    #[test]
    fn a_move_lands_on_the_mount() {
        let (mut scene, body, _) = soldier();
        scene.camera.keys = vec![key(0, None), key(30, Some(eyes(body)))];
        let gap = |scene: &mut Scene, a: f32, b: f32| scene.shot_view(a).eye.distance(scene.shot_view(b).eye);
        assert!(gap(&mut scene, 0.0, 30.0) > 5.0);
        assert!(gap(&mut scene, 29.99, 30.0) < 0.02);
        assert!(gap(&mut scene, 30.0, 200.0) < 1e-3);
    }

    #[test]
    fn projects_keep_the_mount() {
        let k = key(3, Some(Mount { yaw: 12.0, ..eyes(4) }));
        assert_eq!(serde_json::from_str::<CamKey>(&serde_json::to_string(&k).unwrap()).unwrap(), k);
        // une clé libre s'écrit comme avant, et celles des anciens projets se lisent
        let json = serde_json::to_string(&key(3, None)).unwrap();
        assert!(!json.contains("mount"));
        assert_eq!(serde_json::from_str::<CamKey>(&json).unwrap().mount, None);
    }

    /// Caméra embarquée dans un vrai projet : la vue reste rapide quand le personnage marche longtemps
    /// dans un décor. `PS2_DIR` : le jeu ; `PROJET` : un .psproj avec un décor, dont le premier acteur
    /// va d'une clé à l'autre. `cargo test --release -- --ignored in_a_real_project --nocapture`
    #[test]
    #[ignore]
    fn in_a_real_project() {
        use std::sync::atomic::AtomicUsize;
        let game = forgelight::GameData::open(std::path::Path::new(&std::env::var("PS2_DIR").unwrap())).unwrap();
        let file: crate::scene::ProjectFile = serde_json::from_str(&std::fs::read_to_string(std::env::var("PROJET").unwrap()).unwrap()).unwrap();
        let mut scene = Scene::default();
        scene.timeline.fps = file.fps;
        let mut ids = std::collections::HashMap::new();
        for a in &file.actors {
            let id = scene.add(&a.asset, std::sync::Arc::new(game.load_model(&a.asset).unwrap()));
            ids.insert(a.id, id);
            let s = scene.actor_mut(id).unwrap();
            s.anim.root = a.root.clone();
            s.attachment = match &a.attachment {
                Some(Attachment::BoneMerge { parent }) => Some(Attachment::BoneMerge { parent: ids[parent] }),
                Some(Attachment::Bone { parent, bone }) => Some(Attachment::Bone { parent: ids[parent], bone: bone.clone() }),
                None => None,
            };
        }
        let s = crate::decor::DecorSettings { flora: false, ..file.decor.clone().unwrap() };
        let (p, t) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let d = crate::decor::load(&game, &s, &Default::default(), &p, &t).unwrap();
        let net = game.load_network(crate::walk::NETWORK).unwrap();
        let gaits = std::sync::Arc::new(crate::walk::Gaits::load(&net, "Rifle").unwrap());
        scene.ground = Some(crate::relief::Footing { relief: d.relief.clone().unwrap(), ground: s.ground.unwrap(), max_slope: 35.0 });
        scene.walking = Some(crate::walk::Walking { gaits, fps: file.fps });
        let body = ids[&file.actors[0].id];
        let keys = scene.actor(body).unwrap().anim.root.keys.clone();
        let (from, to) = (keys[0].frame, keys.last().unwrap().frame);
        // au départ et à l'arrivée du trajet : la vue ne coûte pas plus cher à la fin
        for steady in [0.0, 0.3, 1.0] {
            scene.camera.keys = vec![key(from, Some(Mount { actor: body, place: Place::Chest, steady, ..Default::default() }))];
            for (a, b) in [(from, from + 60), (to - 60, to)] {
                let mut cost = std::time::Duration::ZERO;
                for f in a..b {
                    scene.evaluate(f as f32 + 0.4);
                    let t0 = std::time::Instant::now();
                    std::hint::black_box(scene.shot_view(f as f32 + 0.4));
                    cost += t0.elapsed();
                }
                println!("stabilisation {steady}, images {a} à {b} : {:?} par vue", cost / 60);
                assert!(cost / 60 < std::time::Duration::from_millis(2));
            }
        }
        // les angles lus par le stabilisateur, sans chercher le sol, sont ceux de la vraie pose
        let head = scene.actor(body).unwrap().bone_index("HEAD").unwrap();
        for f in (from * 2..to * 2).map(|f| f as f32 * 0.5) {
            let turn = |a: &Actor| a.world[head].to_scale_rotation_translation().1.normalize();
            let (whole, quick) = (scene.pose_at(body, f, turn).unwrap(), scene.upper_angles_at(body, f, turn).unwrap());
            assert!(whole.dot(quick).abs() > 1.0 - 1e-5, "image {f} : {whole} au lieu de {quick}");
        }
    }
}
