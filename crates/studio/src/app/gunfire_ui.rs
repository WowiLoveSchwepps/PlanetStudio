//! Interface des tirs (voir `crate::gunfire`) : bouton « Tirer » d'un soldat armé, « Tirer ici » au
//! clic droit dans la vue, réglages d'une rafale, et piste de la timeline.

use super::StudioApp;
use crate::anim::Interp;
use crate::gunfire::{self, Arsenal, Burst, Needs, Weapon, MATERIALS};
use crate::scene::Actor;
use crate::sound::Ear;
use eframe::egui::{self, Color32, RichText};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::sync::Arc;

/// État des tirs dans l'application.
#[derive(Default)]
pub(super) struct GunfireState {
    arsenal: Arsenal,
    /// effets en cours de lecture
    loading: Option<Needs>,
    kicks: Option<gunfire::Kicks>,
    player: crate::player::Player,
    steps: Option<crate::footsteps::Steps>,
    steps_loading: bool,
    trace: crate::footsteps::Trace,
    /// rafale choisie (réglages affichés)
    pub(super) sel: Option<u64>,
    /// rafale glissée dans la timeline : son numéro et sa dernière image
    pub(super) drag: Option<(u64, i32)>,
}

/// Où va un tir.
#[derive(Clone, Debug)]
pub(super) struct Aim {
    point: Vec3,
    normal: Option<Vec3>,
    material: String,
}

/// Distance où le rayon (o, d) traverse un triangle, et sa normale (non orientée).
fn ray_triangle(o: Vec3, d: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(f32, Vec3)> {
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = o - a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) / det;
    (t > 1e-3).then(|| (t, e1.cross(e2)))
}

/// Triangles d'un acteur dans sa pose courante.
pub(super) fn posed_triangles(a: &Actor) -> Vec<[Vec3; 3]> {
    let skin = a.skin_matrices();
    let mut out = Vec::new();
    for m in &a.model.meshes {
        let pts: Vec<Vec3> = m
            .vertices
            .iter()
            .map(|v| {
                let p = Vec3::from(v.position);
                if skin.len() == 1 {
                    return skin[0].transform_point3(p);
                }
                let mut out = Vec3::ZERO;
                for (j, w) in v.joints.iter().zip(v.weights) {
                    if w > 0.0 {
                        out += skin.get(*j as usize).copied().unwrap_or(a.root_world).transform_point3(p) * w;
                    }
                }
                out
            })
            .collect();
        for t in m.indices.chunks_exact(3) {
            if let (Some(&x), Some(&y), Some(&z)) = (pts.get(t[0] as usize), pts.get(t[1] as usize), pts.get(t[2] as usize)) {
                out.push([x, y, z]);
            }
        }
    }
    out
}

/// Premier de ces triangles que touche le rayon : sa distance et sa normale (non orientée).
pub(super) fn first_hit(triangles: &[[Vec3; 3]], o: Vec3, d: Vec3) -> Option<(f32, Vec3)> {
    triangles.iter().filter_map(|t| ray_triangle(o, d, *t)).min_by(|a, b| a.0.total_cmp(&b.0))
}

impl StudioApp {
    /// Un autre jeu est ouvert : ses effets sont à relire.
    pub(super) fn reset_gunfire(&mut self) {
        self.gun.player.stop();
        let player = std::mem::take(&mut self.gun.player);
        self.gun = GunfireState { player, ..Default::default() };
    }

    pub(super) fn gunfire_loaded(&mut self, mut a: Arsenal) {
        self.gun.loading = None;
        // (un export a pu lire entre-temps de quoi jouer davantage)
        if self.gun.arsenal.ready() && !self.gun.arsenal.needs.is_subset(&a.needs) {
            return;
        }
        let fx = std::mem::take(&mut a.effects);
        self.renderer.set_shot_effects(&fx);
        self.gun.arsenal = a;
        self.force_render = true;
    }

    /// Fait lire les effets des armes qui tirent, s'il en manque, et prépare les animations de
    /// recul. `wait` : tout de suite (export), sinon en arrière-plan.
    fn sync_gunfire(&mut self, wait: bool) {
        let Some(game) = self.game.clone() else { return };
        let need = gunfire::needs(&self.scene);
        // rien à lire tant qu'il n'y a pas d'arme dans la scène
        if need.is_empty() && !self.scene.actors.iter().any(|a| Weapon::of(&a.asset).is_some()) {
            return;
        }
        let have = &self.gun.arsenal;
        if !have.ready() || !need.is_subset(&have.needs) {
            let all: Needs = need.union(&have.needs).cloned().collect();
            if wait {
                self.gunfire_loaded(Arsenal::load(&game, all));
            } else if self.gun.loading.is_none() {
                self.gun.loading = Some(all.clone());
                self.loader.load_gunfire(game, all);
            }
        }
        if self.gun.kicks.is_none() && !self.scene.gunfire.is_empty() {
            if let Some(net) = &self.walk_net {
                self.gun.kicks = Some(gunfire::Kicks { clips: Arc::new(gunfire::Kicks::load(net)), fps: self.fps });
            }
        }
        if let Some(k) = &mut self.gun.kicks {
            k.fps = self.fps;
        }
        self.scene.kicks = self.gun.kicks.clone();
    }

    /// Avant l'évaluation de la scène : effets et reculs prêts.
    pub(super) fn prepare_gunfire(&mut self) {
        self.sync_gunfire(false);
        self.sync_footsteps(false);
    }

    pub(super) fn prepare_gunfire_export(&mut self) {
        self.sync_gunfire(true);
    }

    pub(super) fn footsteps_loaded(&mut self, s: crate::footsteps::Steps) {
        self.gun.steps_loading = false;
        self.gun.steps = Some(s);
    }

    /// Fait lire les bruits de pas s'il y a quelqu'un pour marcher ; `wait` : tout de suite.
    fn sync_footsteps(&mut self, wait: bool) {
        if self.gun.steps.is_some() || !self.config.sound.steps || !crate::footsteps::anyone(&self.scene) {
            return;
        }
        let Some(game) = self.game.clone() else { return };
        if wait {
            self.footsteps_loaded(crate::footsteps::Steps::load(&game));
        } else if !self.gun.steps_loading {
            self.gun.steps_loading = true;
            self.loader.load_footsteps(game);
        }
    }

    /// Bruits des pas de l'image `from` à l'image `to`.
    fn footstep_sounds(&mut self, from: f32, to: f32, ear: impl Fn(&mut crate::scene::Scene, f32) -> Ear) -> Vec<crate::sound::Voice> {
        let Some(lib) = self.gun.steps.as_ref().filter(|_| self.config.sound.steps) else { return Vec::new() };
        let decor = self.decor_origin().zip(self.decor.relief.clone()).map(|((zone, origin), relief)| {
            (crate::relief::Footing { relief, ground: origin.y, max_slope: 90.0 }, zone)
        });
        let water = if decor.is_some() { self.renderer.water_planes() } else { Vec::new() };
        let floor = crate::footsteps::Floor { decor, water: &water, material: &self.config.sound.steps_on };
        let voices = crate::footsteps::sounds_between(&mut self.scene, lib, &floor, &mut self.gun.trace, from, to, self.fps, ear);
        let volume = self.config.sound.steps_volume.max(0.0);
        voices.into_iter().map(|v| v.scaled(volume)).collect()
    }

    /// Envoie au rendu les tirs de l'image `frame`.
    pub(super) fn apply_gunfire(&mut self, frame: f32) {
        let decor = self.decor_origin();
        let decor = decor.as_ref().map(|(z, o)| (z.as_str(), *o));
        let fired = gunfire::fire(&mut self.scene, &self.gun.arsenal, frame, self.fps, decor, &self.impact_catalog);
        self.renderer.set_shots(fired, &self.impact_catalog);
    }

    /// Fait entendre les tirs et les pas pendant la lecture, depuis la caméra affichée.
    pub(super) fn sound_tick(&mut self) {
        if !self.playing {
            self.gun.player.stop();
            return;
        }
        // la sortie audio ne s'ouvre que s'il y a de quoi l'utiliser
        let shots = !self.scene.gunfire.is_empty() && self.gun.arsenal.ready();
        let steps = self.gun.steps.is_some() && self.config.sound.steps && crate::footsteps::anyone(&self.scene);
        if !shots && !steps {
            return;
        }
        let fps = self.fps.max(1.0);
        let volume = if self.config.sound.mute { 0.0 } else { self.config.sound.volume };
        let end = (self.play_range().1 as f64 + 0.01) / fps as f64;
        let Some(w) = self.gun.player.tick(self.frame as f64 / fps as f64, end, volume) else { return };
        let (from, to) = (w.from as f32 * fps, w.to as f32 * fps);
        let (from, steps_from) = if w.fresh { (gunfire::ringing(from, fps), crate::footsteps::ringing(from, fps)) } else { (from, from) };
        if w.fresh {
            self.gun.trace.clear();
        }
        // la caméra de prise peut bouger d'ici au coup ; celle de travail ne se devine pas
        let through = self.shot_view && self.cam_rec.is_none() && self.shot_preview.is_none();
        let now = Ear::of(&self.current_view());
        let ear = |s: &mut crate::scene::Scene, f: f32| if through { Ear::of(&s.shot_view(f)) } else { now };
        let mut voices = gunfire::sounds_between(&mut self.scene, &self.gun.arsenal, from, to, fps, ear);
        voices.extend(self.footstep_sounds(steps_from, to, ear));
        self.gun.player.play(voices);
    }

    /// Bruits des tirs et des pas de l'image `first` et des `frames` suivantes, entendus depuis la caméra de
    /// prise ; `None` s'il n'y en a pas.
    pub(super) fn soundtrack(&mut self, first: f32, frames: f64, rate: crate::video::FrameRate) -> Option<crate::export::Soundtrack> {
        self.scene.ground = self.footing();
        self.scene.walking = self.walking();
        self.prepare_gunfire_export();
        self.sync_footsteps(true);
        let fps = self.fps.max(1.0);
        let ear = |s: &mut crate::scene::Scene, f: f32| Ear::of(&s.shot_view(f));
        let from = gunfire::ringing(first, fps);
        let mut voices = gunfire::sounds_between(&mut self.scene, &self.gun.arsenal, from, first + frames as f32, fps, ear);
        self.gun.trace.clear();
        voices.extend(self.footstep_sounds(crate::footsteps::ringing(first, fps), first + frames as f32, ear));
        self.gun.trace.clear();
        for v in &mut voices {
            v.at -= first as f64 / fps as f64;
        }
        (!voices.is_empty()).then_some(crate::export::Soundtrack { voices, rate })
    }

    /// Volume de la lecture (barre de transport).
    pub(super) fn volume_ui(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.config.sound;
        let icon = if s.mute || s.volume <= 0.0 { "🔇" } else { "🔊" };
        let mut save = false;
        ui.menu_button(icon, |ui| {
            save |= ui.checkbox(&mut s.mute, tr!("Couper le son", "Mute")).changed();
            let mut pct = s.volume * 100.0;
            let r = ui.add_enabled(!s.mute, egui::Slider::new(&mut pct, 0.0..=100.0).fixed_decimals(0).suffix(" %"));
            s.volume = pct / 100.0;
            save |= r.drag_stopped() || (r.changed() && !r.dragged());
            ui.separator();
            save |= ui
                .checkbox(&mut s.steps, tr!("Bruits de pas", "Footsteps"))
                .on_hover_text(tr!("Dans la vue et dans les exports.", "In the view and in exports."))
                .changed();
            let grounds = crate::footsteps::GROUNDS;
            let auto = tr!("selon le décor", "from the scenery");
            let label = grounds.iter().find(|g| g.0 == s.steps_on).map_or(auto, |g| tr!(g.1, g.2));
            ui.add_enabled_ui(s.steps, |ui| {
                let mut pct = s.steps_volume * 100.0;
                let r = ui
                    .add(egui::Slider::new(&mut pct, 0.0..=400.0).fixed_decimals(0).suffix(" %"))
                    .on_hover_text(tr!("Volume des pas, dans la vue et les exports (100 % : celui du jeu, très discret).", "Footstep volume, in the view and in exports (100%: the game's, very quiet)."));
                s.steps_volume = pct / 100.0;
                save |= r.drag_stopped() || (r.changed() && !r.dragged());
                ui.horizontal(|ui| {
                    ui.label(tr!("Sol", "Ground"));
                    egui::ComboBox::from_id_salt("sol_des_pas")
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            save |= ui.selectable_value(&mut s.steps_on, String::new(), auto).changed();
                            for g in grounds {
                                save |= ui.selectable_value(&mut s.steps_on, g.0.to_string(), tr!(g.1, g.2)).changed();
                            }
                        })
                        .response
                        .on_hover_text(tr!(
                            "Matière sous les pas. Selon le décor : celle du sol ou de l'objet sous le pied, comme dans le jeu ; du métal sans décor.",
                            "Material under the feet. From the scenery: that of the ground or object under the foot, as in the game; metal without scenery."
                        ));
                });
            });
        })
        .response
        .on_hover_text(tr!("Son des tirs, des impacts et des pas pendant la lecture (les exports gardent leur propre volume)", "Sound of gunfire, impacts and footsteps during playback (exports keep their own volume)"));
        if save {
            self.config.save();
        }
    }

    /// Arme à feu d'un acteur : lui-même, ou la première que porte son personnage.
    pub(super) fn gun_of(&self, id: u64) -> Option<(u64, Weapon)> {
        let of = |id: u64| self.scene.actor(id).and_then(|a| Weapon::of(&a.asset)).map(|w| (id, w));
        of(id).or_else(|| {
            let mut ids = self.scene.descendants(self.scene.merge_root(id));
            ids.sort_by_key(|&d| self.scene.actor(d).is_none_or(|a| !a.visible));
            ids.into_iter().find_map(of)
        })
    }

    /// Ce que touche un tir le long du rayon : un autre acteur, le décor, ou la grille quand il n'y
    /// a pas de décor. `shooter` : le tireur, que ses propres balles ne touchent pas.
    pub(super) fn aim_along(&self, o: Vec3, d: Vec3, shooter: u64) -> Aim {
        let d = d.normalize_or(Vec3::Z);
        let mut aim = Aim { point: o + d * gunfire::FAR, normal: None, material: MATERIALS[0].0.into() };
        let mut best = gunfire::FAR;
        if let Some((zone, origin)) = self.decor_origin() {
            if let Some(relief) = self.decor.relief.clone() {
                let f = crate::relief::Footing { relief, ground: origin.y, max_slope: 90.0 };
                if let Some(hit) = f.ray_surface(o, d, 3000.0) {
                    best = hit.point.distance(o);
                    aim = Aim { point: hit.point, normal: Some(hit.normal), material: gunfire::surface_material(&hit, &zone) };
                }
            }
        } else if d.y < -1e-4 && o.y > 0.0 {
            let t = -o.y / d.y;
            if t < best {
                best = t;
                aim = Aim { point: o + d * t, normal: Some(Vec3::Y), material: "METAL".into() };
            }
        }
        let own: Vec<u64> = std::iter::once(shooter).chain(self.scene.descendants(shooter)).collect();
        for a in self.scene.drawn_actors().filter(|a| !own.contains(&a.id)) {
            if let Some((t, n)) = first_hit(&posed_triangles(a), o, d).filter(|h| h.0 < best) {
                best = t;
                let n = n.normalize_or(-d);
                let soldier = self.scene.holder(a.id).is_some();
                aim = Aim {
                    point: o + d * t,
                    normal: Some(if n.dot(d) > 0.0 { -n } else { n }),
                    material: if soldier { "FLESH" } else { "METAL" }.into(),
                };
            }
        }
        aim
    }

    /// L'arme `asset` va remplacer `old` : leurs tirs prennent ses réglages, sauf ceux changés à la
    /// main (un fusil à pompe disperse, pas un fusil d'assaut).
    pub(super) fn refit_bursts(&mut self, old: &[u64], asset: &str) {
        // (à la cadence du jeu, si elle est lue)
        let of = |a: &str| Weapon::of(a).map(|w| Weapon { rate: self.gun.arsenal.rate(a, &w), ..w });
        let Some(new) = of(asset) else { return };
        for &id in old {
            let Some(was) = self.scene.actor(id).and_then(|a| of(&a.asset)) else { continue };
            for b in self.scene.gunfire.iter_mut().filter(|b| b.weapon == id) {
                b.refit(&was, &new);
            }
        }
    }

    /// Celui qui tire, avec tout ce qu'il porte.
    fn shooter(&self, weapon: u64) -> u64 {
        self.scene.holder(weapon).unwrap_or(weapon)
    }

    /// Bout du canon à une image, son axe Z vers l'avant.
    fn barrel(&mut self, weapon: u64, frame: f32) -> Option<Mat4> {
        let m = self.scene.world_at(weapon, frame)?;
        let asset = self.scene.actor(weapon)?.asset.clone();
        Some(m * self.gun.arsenal.muzzle(&asset).unwrap_or(Mat4::IDENTITY))
    }

    /// Droit devant le canon, à une image.
    fn aim_ahead(&mut self, weapon: u64, frame: f32) -> Option<Aim> {
        let m = self.barrel(weapon, frame)?;
        let shooter = self.shooter(weapon);
        Some(self.aim_along(m.w_axis.truncate(), m.transform_vector3(Vec3::Z), shooter))
    }

    /// Ajoute une rafale à l'image courante, vers `aim` (rien : droit devant le canon).
    pub(super) fn shoot(&mut self, weapon: u64, w: &Weapon, aim: Option<Aim>) {
        let frame = self.cur_frame();
        let Some(aim) = aim.or_else(|| self.aim_ahead(weapon, frame as f32)) else { return };
        let Some(a) = self.scene.actor(weapon) else { return };
        let (rate, name) = (self.gun.arsenal.rate(&a.asset, w), a.name.clone());
        let id = self.scene.gunfire.iter().map(|b| b.id + 1).max().unwrap_or(1);
        self.history.push(self.scene.snapshot());
        self.scene.gunfire.push(Burst {
            id,
            weapon,
            frame,
            shots: w.shots,
            rate,
            target: aim.point.to_array(),
            normal: aim.normal.map(|n| n.to_array()),
            material: aim.material,
            spread: w.spread,
            speed: w.speed,
            tracer: true,
            recoil: 1.0,
            seed: (id as u32).wrapping_mul(0x9e37_79b9) ^ frame as u32,
        });
        self.gun.sel = Some(id);
        self.force_render = true;
        self.status = trf!("{name} tire à l'image {frame} (Ctrl+Z pour l'annuler)", "{name} fires at frame {frame} (Ctrl+Z to undo)");
    }

    pub(super) fn delete_burst(&mut self, id: u64) {
        self.history.push(self.scene.snapshot());
        self.scene.gunfire.retain(|b| b.id != id);
        self.gun.sel = self.gun.sel.filter(|s| *s != id);
        self.force_render = true;
        self.status = tr!("Tir supprimé", "Shot deleted").into();
    }

    /// Tourne le tireur (autour de la verticale) pour que son canon pointe vers la cible à l'image
    /// du tir. Faux s'il ne peut pas tourner (il suit autre chose) : rien n'a changé.
    fn turn_to_target(&mut self, b: &Burst) -> bool {
        let who = self.shooter(b.weapon);
        let Some(a) = self.scene.actor(who) else { return false };
        if a.attachment.is_some() {
            self.status = tr!("Ce tireur est attaché : tournez plutôt ce qui le porte", "This shooter is attached: turn what carries it instead").into();
            return false;
        }
        let animated = !a.anim.root.is_empty();
        let at = b.frame as f32;
        self.history.push(self.scene.snapshot());
        let Some(m) = self.barrel(b.weapon, at) else { return false };
        let Some(a) = self.scene.actor_mut(who) else { return false };
        let mut t = a.anim.root.sample(at).unwrap_or(a.anim.root_static);
        let yaw = yaw_to(t.translation, m.w_axis.truncate(), m.transform_vector3(Vec3::Z), b.target.into());
        t.rotation = (Quat::from_rotation_y(yaw) * t.rotation).normalize();
        a.key_root(b.frame, t, Interp::Smooth, animated);
        self.scene.evaluate(self.frame);
        self.force_render = true;
        true
    }

    /// Entrées « tirer » du menu du clic droit : l'arme du soldat sélectionné vers le point cliqué.
    pub(super) fn gunfire_menu(&mut self, ui: &mut egui::Ui, ray: (Vec3, Vec3)) -> bool {
        let Some((weapon, w)) = self.sel_actor.and_then(|id| self.gun_of(id)) else { return false };
        ui.separator();
        let mut done = false;
        let who = self.shooter(weapon);
        let name = self.scene.actor(who).map(|a| a.name.clone()).unwrap_or_default();
        let here = ui.button(tr!("🔫 Tirer ici", "🔫 Shoot here")).on_hover_text(trf!(
            "{name} tire vers ce point à l'image courante",
            "{name} shoots at this point on the current frame"
        ));
        let turn = ui.button(tr!("🔫 Se tourner et tirer ici", "🔫 Turn and shoot here"));
        if here.clicked() || turn.clicked() {
            let aim = self.aim_along(ray.0, ray.1, who);
            self.shoot(weapon, &w, Some(aim));
            if turn.clicked() {
                if let Some(b) = self.scene.gunfire.last().cloned() {
                    if self.turn_to_target(&b) {
                        // un seul Ctrl+Z pour les deux
                        self.history.merge_last();
                    }
                }
            }
            done = true;
        }
        done
    }

    /// Partie « tirs » de l'inspecteur d'un soldat armé ou d'une arme.
    pub(super) fn gunfire_ui(&mut self, ui: &mut egui::Ui, aid: u64) {
        let Some((weapon, w)) = self.gun_of(aid) else { return };
        ui.label(RichText::new(tr!("Tirs", "Gunfire")).strong());
        ui.horizontal(|ui| {
            let ready = self.gun.arsenal.ready();
            if ui
                .add_enabled(ready, egui::Button::new(tr!("🔫 Tirer", "🔫 Shoot")))
                .on_hover_text(tr!(
                    "Ajoute un tir à l'image courante, droit devant le canon : flamme, douilles, traçante, impact et recul du jeu.\n\
                     Pour viser un point précis : clic droit dans la vue > Tirer ici.",
                    "Adds a shot on the current frame, straight ahead of the barrel: the game's muzzle flash, casings, tracer, impact and recoil.\n\
                     To aim at a given point: right click in the view > Shoot here."
                ))
                .clicked()
            {
                self.shoot(weapon, &w, None);
            }
            if !ready || self.gun.loading.is_some() {
                ui.spinner();
                ui.label(RichText::new(tr!("Lecture des effets…", "Reading effects…")).small().weak());
            }
        });
        let mut list: Vec<(u64, i32, u32)> = self.scene.gunfire.iter().filter(|b| b.weapon == weapon).map(|b| (b.id, b.frame, b.shots)).collect();
        list.sort_by_key(|b| b.1);
        if list.is_empty() {
            return;
        }
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            for (id, frame, shots) in &list {
                let text = if *shots > 1 { trf!("image {frame} ×{shots}", "frame {frame} ×{shots}") } else { trf!("image {frame}", "frame {frame}") };
                if ui.selectable_label(self.gun.sel == Some(*id), text).clicked() {
                    go = Some((*id, *frame));
                }
            }
        });
        if let Some((id, frame)) = go {
            self.gun.sel = Some(id);
            self.playing = false;
            self.set_frame(frame as f32);
        }
        let Some(old) = self.scene.gunfire.iter().find(|b| Some(b.id) == self.gun.sel && b.weapon == weapon).cloned() else { return };
        let mut b = old.clone();
        egui::Grid::new(("burst", b.id)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label(tr!("Image", "Frame"));
            ui.add(crate::calc::drag(&mut b.frame).range(self.start..=self.end));
            ui.end_row();
            ui.label(tr!("Coups", "Shots"));
            ui.add(crate::calc::drag(&mut b.shots).range(1..=gunfire::MAX_SHOTS));
            ui.end_row();
            ui.label(tr!("Cadence", "Fire rate"));
            ui.add(crate::calc::drag(&mut b.rate).range(5.0..=3000.0).speed(5.0).suffix(tr!(" coups/min", " rpm"))).on_hover_text(tr!(
                "Pour les armes automatiques, celle du jeu au départ",
                "For automatic weapons, starts as the game's own"
            ));
            ui.end_row();
            ui.label(tr!("Dispersion", "Spread"));
            ui.add(crate::calc::drag(&mut b.spread).range(0.0..=20.0).speed(0.05).suffix("°")).on_hover_text(tr!("Le premier coup part toujours droit", "The first shot always goes straight"));
            ui.end_row();
            ui.label(tr!("Vitesse", "Velocity"));
            ui.add(crate::calc::drag(&mut b.speed).range(5.0..=3000.0).speed(5.0).suffix(" m/s"))
                .on_hover_text(tr!("Plus lente, la traçante se voit sur plus d'images", "Slower, the tracer shows on more frames"));
            ui.end_row();
            ui.label(tr!("Recul", "Recoil"));
            ui.add_enabled(w.recoil.is_some(), egui::Slider::new(&mut b.recoil, 0.0..=3.0).max_decimals(2));
            ui.end_row();
            ui.label(tr!("Matière touchée", "Material hit"));
            egui::ComboBox::from_id_salt(("burst_material", b.id)).selected_text(gunfire::material_label(&b.material)).show_ui(ui, |ui| {
                // (la matière lue dans le décor peut manquer à la liste : on doit pouvoir y revenir)
                let own = Some(b.material.clone()).filter(|m| !MATERIALS.iter().any(|k| k.0.eq_ignore_ascii_case(m)));
                for key in own.as_deref().into_iter().chain(MATERIALS.iter().map(|m| m.0)) {
                    ui.selectable_value(&mut b.material, key.to_string(), gunfire::material_label(key));
                }
            });
            ui.end_row();
        });
        if w.tracer.is_some() {
            ui.checkbox(&mut b.tracer, tr!("Traçante", "Tracer"));
        }
        if b.normal.is_none() {
            ui.label(RichText::new(tr!("Ce tir ne touche rien : pas d'impact.", "This shot hits nothing: no impact.")).small().color(Color32::from_rgb(230, 150, 90)));
        }
        let (mut ahead, mut turn, mut delete) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            ahead = ui
                .button(tr!("Viser droit devant", "Aim straight ahead"))
                .on_hover_text(tr!("La cible devient ce qu'il y a devant le canon à l'image du tir", "The target becomes what is ahead of the barrel on the shot's frame"))
                .clicked();
            turn = ui
                .button(tr!("Tourner vers la cible", "Turn to target"))
                .on_hover_text(tr!("Tourne le tireur pour que son canon pointe vers la cible", "Turns the shooter so that the barrel points at the target"))
                .clicked();
            delete = ui.button(tr!("🗑 Supprimer ce tir", "🗑 Delete this shot")).clicked();
        });
        if ahead {
            if let Some(aim) = self.aim_ahead(weapon, b.frame as f32) {
                b.target = aim.point.to_array();
                b.normal = aim.normal.map(|n| n.to_array());
                b.material = aim.material;
            }
        }
        if b != old {
            self.begin_edit();
            if let Some(s) = self.scene.gunfire.iter_mut().find(|s| s.id == b.id) {
                *s = b.clone();
            }
            self.force_render = true;
        }
        if turn {
            self.turn_to_target(&b);
        }
        if delete {
            self.delete_burst(b.id);
        }
        // rappel si la cible est loin de l'axe du canon : la balle partirait de travers
        if let Some(m) = self.barrel(weapon, b.frame as f32) {
            let off = m.transform_vector3(Vec3::Z).angle_between(Vec3::from(b.target) - m.w_axis.truncate()).to_degrees();
            if off > 15.0 {
                ui.label(
                    RichText::new(trf!("Le canon pointe à {off:.0}° de la cible.", "The barrel points {off:.0}° away from the target."))
                        .small()
                        .color(Color32::from_rgb(230, 150, 90)),
                );
            }
        }
    }

    /// Choisit une rafale : son tireur est sélectionné, ses réglages s'affichent.
    pub(super) fn select_burst(&mut self, id: u64) {
        let Some(weapon) = self.scene.gunfire.iter().find(|b| b.id == id).map(|b| b.weapon) else { return };
        self.gun.sel = Some(id);
        if self.sel_actor.and_then(|a| self.gun_of(a)).is_none_or(|g| g.0 != weapon) {
            self.sel_actor = Some(self.shooter(weapon));
            self.sel_bone = None;
        }
    }

    /// Nom du tireur d'une rafale.
    pub(super) fn burst_label(&self, b: &Burst) -> String {
        let id = self.scene.holder(b.weapon).unwrap_or(b.weapon);
        self.scene.actor(id).map(|a| a.name.clone()).unwrap_or_default()
    }
}

/// Angle dont tourner autour de la verticale passant par `pivot` pour que la ligne de tir (partant
/// de `muzzle` vers `dir`) passe au-dessus ou au-dessous de `target`. Le canon n'est pas dans l'axe du corps :
/// sa ligne reste à la même distance du pivot quand on tourne, d'où l'arc sinus.
fn yaw_to(pivot: Vec3, muzzle: Vec3, dir: Vec3, target: Vec3) -> f32 {
    let (to, arm) = (target - pivot, muzzle - pivot);
    let far = Vec2::new(to.x, to.z).length();
    let flat = Vec2::new(dir.x, dir.z).normalize_or_zero();
    if far < 0.1 || flat == Vec2::ZERO {
        return 0.0;
    }
    let side = arm.x * flat.y - arm.z * flat.x;
    to.x.atan2(to.z) - flat.x.atan2(flat.y) - (side / far).clamp(-1.0, 1.0).asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_puts_the_target_on_the_barrel_line() {
        let pivot = Vec3::new(4.0, 1.0, -2.0);
        let (arm, dir) = (Vec3::new(-0.15, 1.5, 0.9), Vec3::new(0.05, 0.02, 1.0));
        // du plus proche (à peine devant le canon) au plus lointain, de tous les côtés
        for far in [1.2, 1.4, 5.0, 300.0] {
            for i in 0..12 {
                let az = i as f32 * std::f32::consts::TAU / 12.0;
                let target = pivot + Vec3::new(az.sin() * far, 0.0, az.cos() * far);
                let turn = Quat::from_rotation_y(yaw_to(pivot, pivot + arm, dir, target));
                let (d, to) = (turn * dir, target - (pivot + turn * arm));
                let (d, to) = (Vec2::new(d.x, d.z).normalize(), Vec2::new(to.x, to.z).normalize());
                assert!(d.dot(to) > 0.9999, "{far} m, {i} : {d} au lieu de {to}");
            }
        }
    }

    #[test]
    fn ray_hits_triangle() {
        let t = [Vec3::new(-1.0, -1.0, 5.0), Vec3::new(1.0, -1.0, 5.0), Vec3::new(0.0, 1.0, 5.0)];
        let (d, n) = ray_triangle(Vec3::ZERO, Vec3::Z, t).unwrap();
        assert!((d - 5.0).abs() < 1e-5 && n.normalize().z.abs() > 0.999);
        assert!(ray_triangle(Vec3::new(2.0, 0.0, 0.0), Vec3::Z, t).is_none());
        // derrière le tireur
        assert!(ray_triangle(Vec3::ZERO, Vec3::NEG_Z, t).is_none());
    }
}
