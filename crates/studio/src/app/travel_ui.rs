//! Durée conseillée d'un déplacement : au bout du tracé de la sélection, distance, durée et
//! vitesse, et de quoi reculer l'arrivée quand le personnage irait plus vite qu'un sprint.

use super::{DragKind, StudioApp};
use crate::travel::{Step, PACES, SPRINT};
use eframe::egui::{self, Color32, Rect, RichText, Vec2 as EVec2};
use glam::{Mat4, Vec2};

impl StudioApp {
    /// Trajet montré : celui du personnage sélectionné qui arrive à l'image courante, sinon
    /// celui en cours.
    fn shown_step(&self) -> Option<(u64, Step)> {
        let id = self.sel_actor.filter(|_| self.sel_bone.is_none() && !self.playing)?;
        if !self.scene.actor(id)?.is_soldier() {
            return None;
        }
        let f = self.cur_frame();
        let steps = || self.travel.get(&id).into_iter().flat_map(|t| &t.legs).flat_map(|l| &l.steps).filter(|s| s.is_travel());
        let step = steps().find(|s| s.to == f).or_else(|| steps().find(|s| s.from < f && f < s.to))?;
        Some((id, *step))
    }

    /// Étiquette au bout du trajet (dans la vue `rect`, caméra `vp`).
    pub(super) fn travel_label(&mut self, ctx: &egui::Context, rect: Rect, vp: &Mat4) {
        let moving = matches!(self.drag, Some(DragKind::MoveGround { .. } | DragKind::TranslateAxis(_) | DragKind::TranslateFree));
        if self.drag.is_some() && !moving {
            return;
        }
        let Some((id, step)) = self.shown_step() else { return };
        let Some(p) = crate::camera::project(vp, step.end, Vec2::new(rect.width(), rect.height())) else { return };
        let at = rect.min + EVec2::new(p.x, p.y);
        if !rect.contains(at) {
            return;
        }
        let fps = self.fps;
        let (mut pace, mut always) = (None, false);
        egui::Area::new(egui::Id::new("travel_label"))
            .fixed_pos(at + EVec2::new(28.0, 14.0))
            .constrain_to(rect)
            .interactable(!moving)
            .show(ctx, |ui| {
                egui::Frame::NONE.fill(Color32::from_black_alpha(190)).corner_radius(5.0).inner_margin(6.0).show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    let (len, secs, speed) = (step.length, step.seconds(fps), step.speed(fps));
                    let fast = step.too_fast(fps);
                    let color = if fast { Color32::from_rgb(255, 120, 100) } else { Color32::from_rgb(255, 200, 130) };
                    ui.label(RichText::new(trf!("{len:.1} m en {secs:.1} s, {speed:.1} m/s", "{len:.1} m in {secs:.1} s, {speed:.1} m/s")).color(color));
                    if !fast {
                        return;
                    }
                    let need = len / SPRINT;
                    ui.label(RichText::new(trf!("Trop rapide : il faudrait {need:.1} s en sprint", "Too fast: it would take {need:.1} s sprinting")).color(Color32::WHITE));
                    // pas de boutons sous la souris pendant qu'on glisse
                    if moving {
                        return;
                    }
                    ui.horizontal(|ui| {
                        for (v, fr, en) in PACES {
                            let secs = len / v;
                            let b = ui.button(format!("{} {secs:.1} s", tr!(fr, en))).on_hover_text(trf!(
                                "Recule l'arrivée pour aller à {v} m/s. Les clés et les tirs suivants de ce personnage se décalent d'autant.",
                                "Delays the arrival to go at {v} m/s. This character's later keys and shots shift by the same amount."
                            ));
                            if b.clicked() {
                                pace = Some(v);
                            }
                        }
                    });
                    always = ui.checkbox(&mut self.config.ground.limit_speed, tr!("Toujours limiter au sprint", "Always limit to a sprint")).changed();
                });
            });
        if always {
            self.config.save();
            if self.config.ground.limit_speed {
                pace = Some(SPRINT);
            }
        }
        if let Some(v) = pace {
            self.begin_edit();
            self.set_pace(id, step.to, v);
            self.editing = false;
        }
    }

    /// Le personnage arrive à l'image `to` à la vitesse `speed` : clés décalées, tête de lecture
    /// et fin de la timeline comprises. Rend la nouvelle image d'arrivée.
    fn set_pace(&mut self, id: u64, to: i32, speed: f32) -> Option<i32> {
        let r = crate::travel::set_pace(&mut self.scene, id, to, speed, self.fps)?;
        let a = self.scene.actor(id)?;
        let last = std::iter::once(&a.anim.root).chain(&a.anim.bones).filter_map(|t| t.keys.last()).map(|k| k.frame).max();
        let shots = self.scene.gunfire.iter().filter(|b| self.scene.holder(b.weapon) == Some(id)).map(|b| b.frame).max();
        self.end = self.end.max(last.unwrap_or(r.to)).max(shots.unwrap_or(r.to));
        let f = r.map(self.cur_frame()).min(self.end);
        self.set_frame(f as f32);
        Some(r.to)
    }

    /// Option « Limiter la vitesse » : la clé qu'on vient de déplacer à l'image courante est
    /// retardée si l'on y arrive plus vite qu'un sprint, puis la suivante si l'on en repart trop vite.
    pub(super) fn limit_speed(&mut self) {
        if !self.config.ground.limit_speed || self.sel_bone.is_some() {
            return;
        }
        let Some(id) = self.sel_actor else { return };
        let Some(a) = self.scene.actor(id).filter(|a| a.is_soldier() && a.attachment.is_none()) else { return };
        let mut key = self.cur_frame();
        if a.anim.root.key_at(key).is_none() {
            return;
        }
        for arriving in [true, false] {
            let Some(a) = self.scene.actor(id) else { return };
            let legs = crate::travel::legs(&a.anim.root, self.scene.ground.as_ref());
            let step = legs.iter().flat_map(|l| &l.steps).find(|s| key == if arriving { s.to } else { s.from });
            let Some(step) = step.copied().filter(|s| s.too_fast(self.fps)) else { continue };
            let Some(to) = self.set_pace(id, step.to, SPRINT) else { continue };
            self.status = trf!(
                "Trop rapide : arrivée repoussée de l'image {} à l'image {to} (sprint, {SPRINT} m/s)",
                "Too fast: arrival delayed from frame {} to frame {to} (sprint, {SPRINT} m/s)",
                step.to
            );
            if arriving {
                key = to;
            }
        }
    }
}
