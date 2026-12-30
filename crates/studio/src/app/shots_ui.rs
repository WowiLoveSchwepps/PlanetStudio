//! Fenêtre « 🎞 Caméra prédéfinie » : on choisit un mouvement (tour à 360°, arc, spirale,
//! travelling, grue), un plan fixe ou une caméra embarquée (POV), on règle le cadrage, et « OK » écrit les clés sur la
//! caméra de prise, ciblées sur le personnage sélectionné.

use super::speed_graph::speed_graph;
use super::speed_library_ui::speed_library_ui;
use super::StudioApp;
use crate::anim::{CamKey, CamTrack};
use crate::mount::{self, Mount, Place};
use crate::shots::{self, Framing, Height, Move, ShotSettings, Side, Speed};
use eframe::egui::{self, Color32, RichText};

const ACCENT: Color32 = Color32::from_rgb(90, 200, 255);
const WARN: Color32 = Color32::from_rgb(255, 190, 90);

/// Aperçu du plan, tant que la fenêtre est ouverte : la caméra de prise affichée le suit,
/// sans rien écrire dans le projet. « OK » écrit exactement cette piste.
pub(super) struct ShotPreview {
    settings: ShotSettings,
    start: i32,
    subject: u64,
    /// caméra de prise réelle à partir de laquelle l'aperçu a été calculé
    base: CamTrack,
    /// dernière image du plan
    end: i32,
    /// piste montrée ; `None` : aperçu en pause (caméra modifiée à la main)
    pub(super) track: Option<CamTrack>,
}

impl StudioApp {
    /// Personnage visé : la sélection (ramenée au corps qui la porte), sinon le seul
    /// personnage de la scène. Une caméra embarquée va sur le soldat, même attaché à un véhicule.
    fn shot_subject_id(&self) -> Option<u64> {
        if let Some(id) = self.sel_actor.filter(|id| self.scene.actor(*id).is_some()) {
            let soldier = self.scene.holder(id).filter(|_| self.config.shots.onboard);
            return Some(soldier.unwrap_or_else(|| shots::root_actor(&self.scene, id)));
        }
        let mut roots = self.scene.actors.iter().filter(|a| a.visible && a.attachment.is_none());
        match (roots.next(), roots.next()) {
            (Some(a), None) => Some(a.id),
            _ => None,
        }
    }

    /// Bouton de la barre de la vue qui ouvre la fenêtre.
    pub(super) fn shots_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.shots_open, tr!("🎞 Caméra prédéfinie", "🎞 Preset camera"))
            .on_hover_text(tr!("Tour à 360°, arc, spirale, travelling… autour du personnage sélectionné, ou caméra embarquée sur lui (POV)", "360° orbit, arc, spiral, dolly… around the selected character, or a camera mounted on it (POV)"))
            .clicked()
        {
            self.shots_open = !self.shots_open;
            if self.shots_open {
                self.shots_start = self.cur_frame();
                self.mount_aims.clear();
                self.load_mount();
            }
        }
    }

    /// La fenêtre reprend les réglages de la caméra embarquée affichée, orientée depuis à la main :
    /// on peut ainsi changer son emplacement ou sa stabilisation sans perdre le reste.
    fn load_mount(&mut self) {
        let Some((m, fov)) = mount::mounted(&self.scene.camera, self.frame) else { return };
        let s = &mut self.config.shots;
        (s.onboard, s.mount, s.onboard_fov) = (true, Mount { actor: 0, ..m }, fov);
        if !s.replace {
            self.shots_start = mount::starts_at(&self.scene.camera, self.frame).unwrap_or(self.shots_start);
        }
    }

    /// Avertissement quand on enregistre ou exporte pendant qu'un aperçu est affiché : il n'est pas
    /// dans le projet.
    pub(super) fn preview_warning(&self) -> &'static str {
        if self.shot_preview.as_ref().is_some_and(|p| p.track.as_ref().is_some_and(|t| *t != self.scene.camera)) {
            tr!(
                "⚠ Sans l'aperçu de la caméra prédéfinie (cliquez sur OK dans sa fenêtre pour le garder). ",
                "⚠ Without the preset camera preview (click OK in its window to keep it). "
            )
        } else {
            ""
        }
    }

    /// Retient l'orientation de l'aperçu embarqué au début d'un geste, pour Ctrl+Z.
    pub(super) fn remember_mount_aim(&mut self) {
        self.mount_aims.push((self.history.depth(), self.config.shots.mount, self.config.shots.onboard_fov));
    }

    /// Ctrl+Z pendant l'aperçu embarqué : annule le dernier geste, s'il est plus récent que la
    /// dernière modification du projet.
    pub(super) fn undo_mount_aim(&mut self) -> bool {
        let depth = self.history.depth();
        self.mount_aims.retain(|a| a.0 <= depth);
        if !self.mount_previewed() {
            return false;
        }
        while let Some((_, m, fov)) = self.mount_aims.pop_if(|a| a.0 == depth) {
            let s = &mut self.config.shots;
            let back = Mount { yaw: m.yaw, pitch: m.pitch, offset: m.offset, ..s.mount };
            // un clic sans mouvement n'a rien changé
            if (back, fov) != (s.mount, s.onboard_fov) {
                (s.mount, s.onboard_fov) = (back, fov);
                self.config.save();
                self.force_render = true;
                return true;
            }
        }
        false
    }

    /// Fenêtre de la caméra prédéfinie.
    pub(super) fn shots_window(&mut self, ctx: &egui::Context) {
        if !self.shots_open {
            if self.shot_preview.take().is_some() {
                self.force_render = true;
            }
            return;
        }
        let before = self.config.shots.clone();
        let subject = self.shot_subject_id();
        let subject_name = subject.and_then(|id| self.scene.actor(id)).map(|a| a.name.clone());
        let mut start = self.shots_start;
        let (t0, cur) = (self.start, self.cur_frame());
        let fps = self.fps;
        let has_keys = !self.scene.camera.keys.is_empty();
        // champ de vision de la caméra de prise au départ, et le personnage (pour la distance auto)
        let cam_fov = self.real_shot(start as f32).fov_deg;
        let subj = subject.and_then(|id| shots::subject(&self.scene, id));
        let preview_end = self.shot_preview.as_ref().filter(|p| p.track.is_some()).map(|p| p.end);
        let timeline_end = self.end;
        let fits = subject.is_some_and(|id| mount::fits(&self.scene, id, self.config.shots.mount.place));
        // tête de lecture dans le plan montré, de 0 (début) à 1 (fin)
        let now = preview_end.filter(|e| *e > start).map(|e| (self.frame - start as f32) / (e - start) as f32);
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let mut clear = false;
        let mut play = false;
        let mut import = None;
        // écran trop bas pour tout montrer : le contenu défile, OK reste accessible
        let height = ctx.screen_rect().height() - 60.0;
        egui::Window::new(tr!("🎞 Caméra prédéfinie", "🎞 Preset camera"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .show(ctx, |ui| egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
                let s = &mut self.config.shots;

                // ---- 1. personnage
                step(ui, "1", tr!("Personnage filmé", "Filmed character"));
                match &subject_name {
                    Some(name) => ui.label(RichText::new(format!("🎯 {name}")).strong()),
                    None => ui.label(
                        RichText::new(tr!("Aucun : cliquez sur le personnage à filmer (dans la vue ou dans la liste Scène).", "None: click the character to film (in the viewport or in the Scene list)."))
                            .color(WARN),
                    ),
                };
                ui.add_space(8.0);

                // ---- 2. mouvement
                step(ui, "2", tr!("Mouvement de la caméra", "Camera move"));
                egui::Grid::new("shot_moves").num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
                    let mut i = 0;
                    for choice in Move::ALL.into_iter().map(Some).chain([None]) {
                        let label = choice.map_or(tr!("📍 Plan fixe (sans mouvement)", "📍 Static shot (no move)"), Move::label);
                        if ui.add_sized([175.0, 24.0], egui::SelectableLabel::new(!s.onboard && s.choice == choice, label)).clicked() {
                            (s.choice, s.onboard) = (choice, false);
                        }
                        i += 1;
                        if i % 2 == 0 {
                            ui.end_row();
                        }
                    }
                });
                let onboard = egui::SelectableLabel::new(s.onboard, tr!("📹 Caméra embarquée (POV) : casque, épaule…", "📹 Onboard camera (POV): helmet, shoulder…"));
                if ui.add_sized([356.0, 24.0], onboard).clicked() {
                    s.onboard = true;
                }
                let hint = match s.choice {
                    _ if s.onboard => tr!("La caméra est fixée sur le personnage et suit tous ses mouvements, même si vous changez son animation ensuite.", "The camera is mounted on the character and follows its every move, even if you change its animation later."),
                    None => tr!("La caméra se place devant le personnage et ne bouge pas.", "The camera goes in front of the character and stays still."),
                    Some(m) => m.hint(),
                };
                ui.label(RichText::new(hint).weak().italics());
                ui.add_space(8.0);

                // ---- 3. réglages
                step(ui, "3", tr!("Réglages", "Settings"));
                if s.onboard {
                    mount_ui(ui, s, &mut start, t0, cur);
                    if subject.is_some() && !fits {
                        ui.label(RichText::new(tr!("Ce modèle n'a pas cet emplacement : choisissez un soldat, un MAX ou un robot NSO.", "This model has no such spot: choose a soldier, a MAX or an NSO robot.")).color(WARN));
                    }
                }
                let moves = s.choice.is_some() && !s.onboard;
                let rotates = matches!(s.choice, Some(Move::Orbit360 | Move::Orbit180 | Move::Arc90 | Move::Spiral));
                if !s.onboard {
                    egui::Grid::new("shot_settings").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label(tr!("Cadrage", "Framing"));
                        combo(ui, "shot_framing", &mut s.framing, &Framing::ALL, |f| f.label());
                        ui.end_row();
                        ui.label(tr!("Champ de vision", "Field of view"));
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(!s.fov_manual, trf!("caméra ({cam_fov:.0}°)", "camera ({cam_fov:.0}°)"))
                                .on_hover_text(tr!("Garde le champ de vision actuel de la caméra de prise", "Keeps the shot camera's current field of view"))
                                .clicked()
                            {
                                s.fov_manual = false;
                            }
                            if ui.selectable_label(s.fov_manual, tr!("réglé", "set")).on_hover_text(tr!("Champ de vision propre au plan", "Field of view specific to this shot")).clicked() && !s.fov_manual {
                                s.fov_manual = true;
                                s.fov_deg = cam_fov.round().clamp(shots::MIN_FOV, shots::MAX_FOV);
                            }
                            if s.fov_manual {
                                ui.add(
                                    crate::calc::drag(&mut s.fov_deg)
                                        .range(shots::MIN_FOV..=shots::MAX_FOV)
                                        .speed(0.3)
                                        .suffix("°")
                                        .max_decimals(1),
                                )
                                .on_hover_text(tr!("Petit : téléobjectif, fond rapproché.  Grand : grand-angle, perspective accentuée.", "Small: telephoto, compressed background.  Large: wide angle, stronger perspective."));
                            }
                        });
                        ui.end_row();
                        ui.label("Distance");
                        ui.horizontal(|ui| {
                            let auto = subj.map(|p| shots::auto_distance(s.framing, &p, s.fov(cam_fov)));
                            let auto_text = auto.map_or("auto".to_string(), |d| format!("auto ({})", meters(d)));
                            if ui
                                .selectable_label(!s.dist_manual, auto_text)
                                .on_hover_text(tr!("La distance qui donne le cadrage choisi avec ce champ de vision", "The distance that gives the chosen framing with this field of view"))
                                .clicked()
                            {
                                s.dist_manual = false;
                            }
                            if ui
                                .selectable_label(s.dist_manual, tr!("réglée", "set"))
                                .on_hover_text(tr!("Distance fixe entre la caméra et le point visé du personnage", "Fixed distance between the camera and the character's target point"))
                                .clicked()
                                && !s.dist_manual
                            {
                                s.dist_manual = true;
                                if let Some(d) = auto {
                                    s.dist_m = ((d * 10.0).round() / 10.0).clamp(shots::MIN_DIST, shots::MAX_DIST);
                                }
                            }
                            if s.dist_manual {
                                ui.add(
                                    crate::calc::drag(&mut s.dist_m)
                                        .range(shots::MIN_DIST..=shots::MAX_DIST)
                                        .speed(0.02)
                                        .suffix(" m")
                                        .max_decimals(2),
                                )
                                .on_hover_text(tr!("Mètres entre la caméra et le point visé (travelling : distance au plus près)", "Meters between the camera and the target point (dolly: closest distance)"));
                            }
                        });
                        ui.end_row();
                        ui.label(tr!("Hauteur", "Height"));
                        combo(ui, "shot_height", &mut s.height, &Height::ALL, |h| h.label());
                        ui.end_row();
                        ui.label(if rotates { tr!("Départ", "Start side") } else { tr!("Côté", "Side") });
                        ui.horizontal(|ui| {
                            let mut side = (!s.side_manual).then_some(s.side);
                            combo(ui, "shot_side", &mut side, &Side::ALL.map(Some), |c| c.map_or(tr!("Angle réglé", "Custom angle"), Side::label));
                            if let Some(side) = side {
                                s.side = side;
                                s.side_manual = false;
                            }
                            // sans bornes : au-delà de 180°, l'angle continue de l'autre côté
                            let mut deg = s.azimuth();
                            if ui
                                .add(crate::calc::drag(&mut deg).speed(0.5).suffix("°").max_decimals(1))
                                .on_hover_text(tr!(
                                    "Angle de la caméra autour du personnage : 0° de face, 90° à sa gauche, 180° de dos, -90° à sa droite",
                                    "Camera angle around the character: 0° in front, 90° on its left, 180° behind, -90° on its right"
                                ))
                                .changed()
                            {
                                s.set_azimuth(deg);
                            }
                        });
                        ui.end_row();
                        if rotates {
                            ui.label(tr!("Sens", "Direction"));
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut s.clockwise, false, tr!("↺ vers la gauche", "↺ to the left"));
                                ui.selectable_value(&mut s.clockwise, true, tr!("↻ vers la droite", "↻ to the right"));
                            });
                            ui.end_row();
                        }
                        start_row(ui, &mut start, t0, cur);
                        if moves {
                            secs_row(ui, s);
                            ui.label(tr!("Vitesse", "Speed"));
                            ui.horizontal(|ui| {
                                for speed in Speed::ALL {
                                    ui.selectable_value(&mut s.speed, speed, speed.label()).on_hover_text(speed.hint());
                                }
                            });
                            ui.end_row();
                        }
                    });
                }
                if moves {
                    if let Some(curve) = speed_graph(ui, &s.curve(), s.secs, now) {
                        s.speed = Speed::Custom;
                        s.speed_curve = curve;
                    }
                    ui.label(
                        RichText::new(tr!(
                            "Glisser un point · clic : en ajouter un · clic droit : l'enlever",
                            "Drag a point · click: add one · right click: remove it"
                        ))
                        .weak(),
                    );
                    import = speed_library_ui(ui, s, &mut self.speed_library, &mut self.status);
                    ui.add_space(4.0);
                    ui.checkbox(&mut s.follow, tr!("Suivre le personnage s'il bouge (danse, marche)", "Follow the character if it moves (dance, walk)"));
                    ui.checkbox(&mut s.replace, tr!("Effacer les anciennes clés de caméra", "Erase the old camera keys")).on_hover_text(
                        tr!(
                            "Décoché : le mouvement est ajouté à partir de l'image courante, \
                             les clés de caméra avant et après sont gardées.",
                            "Unchecked: the move is added from the current frame, \
                             camera keys before and after are kept."
                        ),
                    );
                }
                ui.add_space(8.0);

                // ---- résumé
                egui::Frame::group(ui.style()).fill(Color32::from_black_alpha(60)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let fov = s.fov(cam_fov);
                    let dist = subj.map(|p| s.distance(&p, fov));
                    let who = subject_name.as_deref();
                    let text = if s.onboard { mount_summary(s, who, start, fps, has_keys) } else { summary(s, who, start, fps, has_keys, fov, dist) };
                    ui.label(RichText::new(text).color(Color32::from_gray(220)));
                });
                ui.add_space(4.0);

                // ---- aperçu
                ui.horizontal(|ui| {
                    let can_play = preview_end.is_some();
                    if ui
                        .add_enabled(can_play, egui::Button::new(tr!("▶ Lire l'aperçu", "▶ Play preview")))
                        .on_hover_text(tr!("Passe en vue Prise et lit le plan depuis son début", "Switches to Shot view and plays the shot from its start"))
                        .on_disabled_hover_text(tr!("Aperçu en pause : changez un réglage pour le relancer", "Preview paused: change a setting to restart it"))
                        .clicked()
                    {
                        play = true;
                    }
                    let note = match preview_end {
                        Some(_) => tr!("👁 Aperçu en direct dans la caméra de prise (rien n'est écrit avant OK)", "👁 Live preview in the shot camera (nothing is written before OK)"),
                        None if subject_name.is_some() => tr!("⏸ Aperçu en pause : la caméra a été déplacée à la main", "⏸ Preview paused: the camera was moved by hand"),
                        None => "",
                    };
                    ui.label(RichText::new(note).small().weak());
                });
                if let Some(end) = preview_end.filter(|e| *e > timeline_end) {
                    ui.label(
                        RichText::new(trf!(
                            "Le plan finit à l'image {end}, après la fin de la timeline ({timeline_end}) : \
                             OK l'allongera ; l'aperçu s'arrête à {timeline_end}.",
                "The shot ends at frame {end}, after the end of the timeline ({timeline_end}): OK will extend it; the preview stops at {timeline_end}."
                        ))
                        .small()
                        .color(WARN),
                    );
                }
                ui.add_space(6.0);

                // ---- OK / Annuler
                ui.horizontal(|ui| {
                    let ok = egui::Button::new(RichText::new("   ✔ OK   ").strong().color(Color32::BLACK))
                        .fill(ACCENT)
                        .min_size(egui::vec2(110.0, 28.0));
                    if ui
                        .add_enabled(subject_name.is_some() && (fits || !s.onboard), ok)
                        .on_hover_text(tr!("Crée les clés de la caméra de prise", "Creates the shot camera keys"))
                        .on_disabled_hover_text(tr!("Sélectionnez d'abord le personnage à filmer", "First select the character to film"))
                        .clicked()
                    {
                        apply = true;
                    }
                    if ui.add(egui::Button::new(tr!("Annuler", "Cancel")).min_size(egui::vec2(90.0, 28.0))).clicked() {
                        cancel = true;
                    }
                });

                // ---- remise à zéro
                ui.add_space(4.0);
                ui.separator();
                let n = self.scene.camera.keys.len();
                let label = if n == 0 {
                    tr!("🗑 Effacer toutes les clés de caméra", "🗑 Erase all camera keys").to_string()
                } else {
                    trf!("🗑 Effacer toutes les clés de caméra ({n})", "🗑 Erase all camera keys ({n})")
                };
                if ui
                    .add_enabled(n > 0, egui::Button::new(label))
                    .on_hover_text(tr!("La caméra de prise ne bouge plus : elle reste là où elle est à l'image courante. Ctrl+Z pour annuler.", "The shot camera stops moving: it stays where it is on the current frame. Ctrl+Z to undo."))
                    .on_disabled_hover_text(tr!("La caméra de prise n'a aucune clé", "The shot camera has no keys"))
                    .clicked()
                {
                    clear = true;
                }
            }));
        if let Some(file) = import {
            self.import_speed_curve(&file);
        }
        if self.config.shots != before {
            self.config.save();
        }
        self.shots_start = start;
        if clear {
            self.playing = false;
            self.clear_camera_keys();
        }
        if apply {
            self.make_shot();
        }
        self.shots_open = open && !apply && !cancel;
        if self.shots_open {
            self.update_shot_preview(subject);
            if play {
                if let Some(p) = &self.shot_preview {
                    let whole = p.settings.onboard && p.settings.replace;
                    let from = if whole { self.start } else { p.start };
                    self.shot_view = true;
                    self.set_frame(from as f32);
                    self.playing = true;
                    self.last_tick = std::time::Instant::now();
                }
            }
        } else if self.shot_preview.take().is_some() {
            self.force_render = true;
        }
    }

    /// Recalcule l'aperçu quand un réglage, le début ou le personnage change (ou la caméra
    /// réelle, par Ctrl+Z). En pause après une modification à la main, il attend le
    /// prochain changement de réglage.
    fn update_shot_preview(&mut self, subject: Option<u64>) {
        let (Some(id), None) = (subject, &self.cam_rec) else {
            if self.shot_preview.take().is_some() {
                self.force_render = true;
            }
            return;
        };
        let s = self.config.shots.clone();
        let start = self.shots_start;
        let same = self.shot_preview.as_ref().filter(|p| p.settings == s && p.start == start && p.subject == id);
        if let Some(p) = same {
            if p.track.is_none() || p.base == self.scene.camera {
                return;
            }
        }
        let whole = s.onboard && s.replace;
        // un réglage a changé (pas à l'ouverture) : on montre la caméra de prise
        let changed = self.shot_preview.is_some() && same.is_none();
        self.shot_preview = self.build_shot(id, start).map(|(track, end)| ShotPreview {
            settings: s,
            start,
            subject: id,
            base: self.scene.camera.clone(),
            end,
            track: Some(track),
        });
        if changed {
            self.shot_view = true;
            // tête de lecture hors du plan : on la ramène à son début
            let end = self.shot_preview.as_ref().map_or(start, |p| p.end);
            if !self.playing && !whole && (self.cur_frame() < start || self.cur_frame() > end) {
                self.set_frame(start as f32);
            }
        }
        self.force_render = true;
    }

    /// Piste de la caméra de prise avec le plan réglé dans la fenêtre à partir de l'image `start`,
    /// et la dernière image du plan. Ne modifie pas le projet.
    fn build_shot(&mut self, id: u64, start: i32) -> Option<(CamTrack, i32)> {
        let s = self.config.shots.clone();
        if s.onboard {
            return self.build_mounted(id, &s, start);
        }
        self.scene.evaluate(start as f32);
        let Some(first) = shots::subject(&self.scene, id) else {
            self.scene.evaluate(self.frame);
            return None;
        };
        let fov = s.fov(self.real_shot(start as f32).fov_deg);
        let mut track = self.scene.camera.clone();
        let end = match s.choice {
            None => {
                let v = shots::pose(None, &s, &first, first.facing, 0.0, fov);
                track.set_pose(start, v.eye, v.target, v.fov_deg, self.interp);
                start
            }
            Some(mv) => {
                let scene = &mut self.scene;
                let keys = shots::plan(mv, &s, start, self.fps, fov, |f| {
                    if !s.follow {
                        return first;
                    }
                    scene.evaluate(f as f32);
                    shots::subject(scene, id).unwrap_or(first)
                });
                let end = keys.last().map_or(start, |k| k.frame);
                shots::insert(&mut track, keys, s.replace);
                end
            }
        };
        self.scene.evaluate(self.frame);
        Some((track, end))
    }

    /// La même chose pour une caméra embarquée : une seule clé, qui la fixe au personnage.
    fn build_mounted(&mut self, id: u64, s: &ShotSettings, start: i32) -> Option<(CamTrack, i32)> {
        // pour toute la vidéo : dès le début de la timeline
        let (from, last) = if s.replace { (self.start, None) } else { (start, Some(start + s.frames(self.fps))) };
        let m = Mount { actor: id, ..s.mount };
        let rig = mount::rig(&mut self.scene, &m, from as f32)?;
        let key = CamKey { mount: Some(m), ..CamKey::new(from, &m.view(&rig, s.onboard_fov), self.interp) };
        let mut track = self.scene.camera.clone();
        shots::insert_mounted(&mut track, key, self.start, last);
        Some((track, last.unwrap_or(self.end)))
    }

    /// L'image affichée montre la caméra embarquée de l'aperçu : les commandes de la vue Prise
    /// changent alors les réglages de la fenêtre.
    pub(super) fn mount_previewed(&self) -> bool {
        let frame = self.cur_frame();
        self.shot_preview.as_ref().is_some_and(|p| {
            p.track.is_some() && p.settings.onboard && (p.settings.replace || (p.start..=p.end).contains(&frame))
        })
    }

    /// Personnage qui porte la caméra de prise affichée (celle de l'aperçu ou la vraie), si elle est
    /// embarquée.
    pub(super) fn mount_bearer(&self) -> Option<u64> {
        if self.cam_rec.is_some() {
            return None;
        }
        match self.shot_preview.as_ref().filter(|_| self.mount_previewed()) {
            Some(p) => Some(p.subject),
            None => mount::mounted(&self.scene.camera, self.frame).map(|(m, _)| m.actor),
        }
    }

    /// Règle la caméra embarquée affichée, celle de l'aperçu ou la vraie : `edit` reçoit sa
    /// fixation, son champ de vision et l'emplacement. Faux si la caméra est libre.
    pub(super) fn edit_mount(&mut self, edit: impl FnOnce(&mut Mount, &mut f32, &mount::Rig)) -> bool {
        if self.cam_rec.is_some() {
            return false;
        }
        let previewed = self.shot_preview.as_ref().filter(|_| self.mount_previewed()).map(|p| p.subject);
        let s = &self.config.shots;
        let current = match previewed {
            Some(id) => Some((Mount { actor: id, ..s.mount }, s.onboard_fov)),
            None => mount::mounted(&self.scene.camera, self.frame),
        };
        let Some((mut m, mut fov)) = current else { return false };
        let Some(rig) = mount::rig(&mut self.scene, &m, self.frame) else { return false };
        edit(&mut m, &mut fov, &rig);
        if previewed.is_some() {
            self.config.shots.mount = Mount { actor: 0, ..m };
            self.config.shots.onboard_fov = fov;
            self.config.save();
        } else {
            self.pause_shot_preview();
            let frame = self.cur_frame();
            mount::adjust(&mut self.scene.camera, frame, m, &m.view(&rig, fov));
            self.status = trf!(
                "Caméra embarquée ({}) : orientation {:.0}° / {:.0}°, champ {fov:.0}° (Ctrl+Z pour annuler)",
                "Onboard camera ({}): aim {:.0}° / {:.0}°, field of view {fov:.0}° (Ctrl+Z to undo)",
                m.place.label().to_lowercase(),
                m.yaw,
                m.pitch
            );
        }
        self.force_render = true;
        true
    }

    /// Crée le plan réglé dans la fenêtre sur la caméra de prise.
    fn make_shot(&mut self) {
        let Some(id) = self.shot_subject_id() else {
            self.status = tr!("Sélectionnez d'abord le personnage à filmer.", "First select the character to film.").into();
            return;
        };
        if self.cam_rec.is_some() {
            self.stop_recording();
        }
        self.playing = false;
        self.shot_preview = None;
        let s = self.config.shots.clone();
        let start = self.shots_start;
        // une caméra embarquée sur toute la vidéo ne commence nulle part : l'image ne change pas
        if !(s.onboard && s.replace) {
            self.set_frame(start as f32);
        }
        // la même piste que l'aperçu
        let Some((track, end)) = self.build_shot(id, start) else {
            return;
        };
        self.begin_edit();
        self.scene.camera = track;
        self.scene.evaluate(self.frame);
        self.editing = false;
        self.end = self.end.max(end);
        self.status = match s.choice {
            _ if s.onboard => {
                let who = self.scene.actor(id).map_or("", |a| a.name.as_str());
                trf!(
                    "Caméra embarquée sur {who} ({}). Clic droit tenu dans la vue Prise pour l'orienter (Ctrl+Z pour annuler)",
                    "Camera mounted on {who} ({}). Hold right click in the Shot view to aim it (Ctrl+Z to undo)",
                    s.mount.place.label().to_lowercase()
                )
            }
            None => trf!(
                "Caméra de prise placée à l'image {start} : {}, {}, {} (Ctrl+Z pour annuler)",
                "Shot camera placed at frame {start}: {}, {}, {} (Ctrl+Z to undo)",
                s.framing.label(),
                s.height.label(),
                s.side_label()
            ),
            Some(mv) => {
                let play = self.config.keymap.label(crate::keymap::Action::PlayPause);
                trf!(
                    "{} créé de l'image {start} à {end} — {play} pour le voir (Ctrl+Z pour annuler)",
                    "{} created from frame {start} to {end} — {play} to watch it (Ctrl+Z to undo)",
                    plain(mv.label())
                )
            }
        };
        self.shot_view = true;
        self.force_render = true;
    }
}

/// Ligne « Début » d'un plan.
fn start_row(ui: &mut egui::Ui, start: &mut i32, first: i32, cur: i32) {
    ui.label(tr!("Début", "Start"));
    ui.horizontal(|ui| {
        ui.add(crate::calc::drag(start).range(first..=i32::MAX).prefix(tr!("image ", "frame ")))
            .on_hover_text(tr!("Image où le plan commence", "Frame where the shot starts"));
        if *start != cur
            && ui.small_button(tr!("= tête de lecture", "= playhead")).on_hover_text(trf!("Commencer à l'image {cur}", "Start at frame {cur}")).clicked()
        {
            *start = cur;
        }
    });
    ui.end_row();
}

/// Ligne « Durée » d'un plan.
fn secs_row(ui: &mut egui::Ui, s: &mut ShotSettings) {
    ui.label(tr!("Durée", "Duration"));
    ui.add(egui::Slider::new(&mut s.secs, 1.0..=60.0).logarithmic(true).suffix(" s").max_decimals(1));
    ui.end_row();
}

/// Réglages de la caméra embarquée.
fn mount_ui(ui: &mut egui::Ui, s: &mut ShotSettings, start: &mut i32, first: i32, cur: i32) {
    egui::Grid::new("shot_mount").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr!("Emplacement", "Spot"));
        let mut place = s.mount.place;
        combo(ui, "mount_place", &mut place, &Place::ALL, |p| p.label());
        ui.end_row();
        if place != s.mount.place {
            // le décalage et l'angle réglés valaient pour l'ancien emplacement
            s.mount = Mount { place, steady: s.mount.steady, lean: s.mount.lean, ..Default::default() };
        }
        let m = &mut s.mount;
        ui.label(tr!("Champ de vision", "Field of view"));
        ui.add(egui::Slider::new(&mut s.onboard_fov, 30.0..=shots::MAX_FOV).suffix("°").max_decimals(0))
            .on_hover_text(tr!("Vertical. Grand : l'aspect d'une petite caméra d'action. Petit : image plus calme.", "Vertical. Large: the look of a small action camera. Small: a calmer image."));
        ui.end_row();
        ui.label("Orientation");
        ui.horizontal(|ui| {
            ui.add(crate::calc::drag(&mut m.yaw).range(-180.0..=180.0).speed(0.3).prefix("↔ ").suffix("°").max_decimals(1))
                .on_hover_text(tr!("Vers sa droite (négatif : sa gauche). 0 : là où il regarde, 180 : derrière lui", "To its right (negative: its left). 0: where it looks, 180: behind it"));
            ui.add(crate::calc::drag(&mut m.pitch).range(-mount::MAX_PITCH..=mount::MAX_PITCH).speed(0.3).prefix("↕ ").suffix("°").max_decimals(1))
                .on_hover_text(tr!("Vers le haut (négatif : vers le bas)", "Up (negative: down)"));
        });
        ui.end_row();
        ui.label(tr!("Décalage", "Offset"));
        ui.horizontal(|ui| {
            let names = [
                (tr!("droite ", "right "), tr!("Vers sa droite (négatif : sa gauche)", "To its right (negative: its left)")),
                (tr!("haut ", "up "), tr!("Vers le haut (négatif : vers le bas)", "Up (negative: down)")),
                (tr!("avant ", "front "), tr!("Vers l'avant (négatif : vers l'arrière)", "Forward (negative: backward)")),
            ];
            for (v, (name, tip)) in m.offset.iter_mut().zip(names) {
                let mut cm = *v * 100.0;
                let max = mount::MAX_OFFSET * 100.0;
                if ui.add(crate::calc::drag(&mut cm).range(-max..=max).speed(0.2).prefix(name).suffix(" cm").max_decimals(1)).on_hover_text(tip).changed() {
                    *v = cm / 100.0;
                }
            }
        });
        ui.end_row();
        ui.label(tr!("Stabilisation", "Stabilization"));
        percent(ui, &mut m.steady)
            .on_hover_text(tr!("0 % : chaque secousse de la tête se voit. 100 % : l'image glisse, comme avec un stabilisateur", "0%: every shake of the head shows. 100%: the image glides, as with a stabilizer"));
        ui.end_row();
        ui.label(tr!("Inclinaison", "Tilt"));
        percent(ui, &mut m.lean)
            .on_hover_text(tr!("0 % : l'horizon reste droit. 100 % : l'image penche autant que la tête (beaucoup quand il vise)", "0%: the horizon stays level. 100%: the image tilts as much as the head (a lot when aiming)"));
        ui.end_row();
        if !s.replace {
            start_row(ui, start, first, cur);
            secs_row(ui, s);
        }
    });
    ui.label(RichText::new(s.mount.place.hint()).weak());
    ui.label(
        RichText::new(tr!("Dans la vue Prise : clic droit tenu pour orienter la caméra, touches de vol pour la décaler.", "In the Shot view: hold right click to aim the camera, use the flight keys to shift it.")).weak(),
    );
    ui.checkbox(&mut s.replace, tr!("Pour toute la vidéo (efface les anciennes clés de caméra)", "For the whole video (erases the old camera keys)"))
        .on_hover_text(tr!(
            "Décoché : la caméra embarquée dure le temps choisi, entre deux coupes franches, puis l'ancienne caméra reprend.",
            "Unchecked: the onboard camera lasts for the chosen time, between two cuts, then the old camera takes over again."
        ));
}

/// Curseur de 0 à 100 % d'une valeur de 0 à 1.
fn percent(ui: &mut egui::Ui, v: &mut f32) -> egui::Response {
    let mut pct = *v * 100.0;
    let r = ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %").max_decimals(0));
    if r.changed() {
        *v = pct / 100.0;
    }
    r
}

/// Ce que fera « OK » pour une caméra embarquée.
fn mount_summary(s: &ShotSettings, who: Option<&str>, start: i32, fps: f32, has_keys: bool) -> String {
    let who = who.unwrap_or(tr!("(personnage à choisir)", "(character to choose)"));
    let place = s.mount.place.label().to_lowercase();
    if s.replace {
        let erase = if has_keys { tr!("\nLes anciennes clés de caméra seront effacées.", "\nThe old camera keys will be erased.") } else { "" };
        trf!(
            "Avec OK : la caméra de prise se fixe sur {who} ({place}) pour toute la vidéo.{erase}",
            "With OK: the shot camera is mounted on {who} ({place}) for the whole video.{erase}"
        )
    } else {
        let end = start + s.frames(fps);
        trf!(
            "Avec OK : la caméra de prise se fixe sur {who} ({place}) de l'image {start} à {end}, puis l'ancienne caméra reprend.",
            "With OK: the shot camera is mounted on {who} ({place}) from frame {start} to {end}, then the old camera takes over again."
        )
    }
}

/// Titre d'étape numérotée.
fn step(ui: &mut egui::Ui, n: &str, title: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!(" {n} ")).strong().color(Color32::BLACK).background_color(ACCENT));
        ui.label(RichText::new(title).strong().size(15.0));
    });
    ui.add_space(2.0);
}

/// Libellé sans son icône.
fn plain(label: &str) -> &str {
    label.split_once(' ').map_or(label, |(_, l)| l)
}

/// Distance lisible : « 4,2 m ».
fn meters(d: f32) -> String {
    let decimals = if d < 10.0 { 1 } else { 0 };
    format!("{d:.decimals$} m").replace('.', tr!(",", "."))
}

/// Ce que fera « OK », en une phrase.
fn summary(s: &ShotSettings, who: Option<&str>, start: i32, fps: f32, has_keys: bool, fov: f32, dist: Option<f32>) -> String {
    let who = who.unwrap_or(tr!("(personnage à choisir)", "(character to choose)"));
    let lens = match dist {
        Some(d) => trf!("\nChamp de vision {fov:.0}°, à {} du personnage.", "\nField of view {fov:.0}°, {} from the character.", meters(d)),
        None => trf!("\nChamp de vision {fov:.0}°.", "\nField of view {fov:.0}°."),
    };
    let text = match s.choice {
        None => trf!(
            "Avec OK : la caméra de prise se place sur {who} ({}, {}, {}) à l'image {start}.",
            "With OK: the shot camera goes onto {who} ({}, {}, {}) at frame {start}.",
            s.framing.label().to_lowercase(),
            s.height.label().to_lowercase(),
            s.side_label().to_lowercase()
        ),
        Some(mv) => {
            let end = start + s.frames(fps);
            let erase = if !has_keys {
                ""
            } else if s.replace {
                tr!("\nLes anciennes clés de caméra seront effacées.", "\nThe old camera keys will be erased.")
            } else {
                tr!("\nLes clés de caméra hors de ces images sont gardées.", "\nCamera keys outside these frames are kept.")
            };
            trf!(
                "Avec OK : {} autour de {who}, en {:.1} s, de l'image {start} à {end}. \
                 Ensuite, Espace pour le voir.{erase}",
                "With OK: {} around {who}, over {:.1} s, from frame {start} to {end}. \
                 Then press Space to watch it.{erase}",
                plain(mv.label()).to_lowercase(),
                s.secs
            )
        }
    };
    text + &lens
}

fn combo<T: Copy + PartialEq>(ui: &mut egui::Ui, id: &str, value: &mut T, all: &[T], label: impl Fn(T) -> &'static str) {
    egui::ComboBox::from_id_salt(id).selected_text(label(*value)).width(190.0).show_ui(ui, |ui| {
        for &v in all {
            ui.selectable_value(value, v, label(v));
        }
    });
}
