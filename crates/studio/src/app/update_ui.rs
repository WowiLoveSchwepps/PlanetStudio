//! Fenêtre « nouvelle version disponible » et options de mise à jour (menu Aide).
//!
//! La fenêtre suit la mise à jour du début à la fin : nouveautés et corrections, téléchargement,
//! redémarrage. Un bandeau donne le résultat des recherches qui n'ont rien trouvé.

use super::StudioApp;
use crate::update::{self, Release, Section, SectionKind, State};
use eframe::egui::{self, Color32, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;

/// Réglages de mise à jour, enregistrés dans la configuration.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct UpdateSettings {
    /// vérifier au démarrage s'il existe une version plus récente (sans rien installer)
    pub check_on_start: bool,
    /// version dont l'utilisateur ne veut pas (« Ne plus me proposer cette version »)
    pub skipped: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { check_on_start: true, skipped: None }
    }
}

impl StudioApp {
    /// Vérification au démarrage, si l'utilisateur ne l'a pas désactivée.
    pub(super) fn update_on_start(&self, ctx: &egui::Context) {
        if self.config.update.check_on_start && !update::is_source_build() {
            self.updater.check(ctx, false);
        }
    }

    /// Entrées du menu Aide.
    pub(super) fn update_menu(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(RichText::new(format!("PlanetStudio {}", update::CURRENT)).weak());
        ui.hyperlink_to(
            tr!("Logiciel libre, licence GPL-3.0 (sans garantie)", "Free software, GPL-3.0 license (no warranty)"),
            format!("https://github.com/{}/blob/main/LICENSE", update::REPO),
        );
        let source = update::is_source_build();
        let resp = ui.add_enabled(!source && !self.updater.busy(), egui::Button::new(tr!("🔄 Rechercher des mises à jour", "🔄 Check for updates")));
        let resp = if source {
            resp.on_disabled_hover_text(tr!("Version compilée depuis les sources : mets-la à jour avec git", "Built from source: update it with git"))
        } else {
            resp
        };
        if resp.clicked() {
            self.update_hidden = false;
            self.updater.check(ui.ctx(), true);
            ui.close_menu();
        }
        if ui
            .checkbox(&mut self.config.update.check_on_start, tr!("Vérifier au démarrage", "Check on startup"))
            .on_hover_text(tr!("Demande à GitHub s'il existe une version plus récente. Rien ne s'installe sans ton accord.", "Asks GitHub whether a newer version exists. Nothing is installed without your consent."))
            .changed()
        {
            self.config.save();
        }
    }

    /// Bandeau sous la barre de menus : recherche demandée par l'utilisateur, à jour ou ratée.
    pub(super) fn update_banner(&mut self, ctx: &egui::Context) {
        let state = self.updater.state();
        if !matches!(state, State::Checking { manual: true } | State::UpToDate { manual: true } | State::CheckFailed { manual: true, .. }) {
            return;
        }
        egui::TopBottomPanel::top("update_banner")
            .frame(egui::Frame::side_top_panel(&ctx.style()).fill(Color32::from_rgb(28, 40, 56)))
            .show(ctx, |ui| {
                ui.add_space(3.0);
                ui.horizontal(|ui| match state {
                    State::UpToDate { .. } => {
                        ui.label(trf!("✔ PlanetStudio {} est à jour.", "✔ PlanetStudio {} is up to date.", update::CURRENT));
                        if ui.button("OK").clicked() {
                            self.updater.set_idle();
                        }
                    }
                    State::CheckFailed { message, .. } => {
                        ui.colored_label(ERROR, trf!("Recherche impossible : {message}", "Check failed: {message}"));
                        if ui.button(tr!("Fermer", "Close")).clicked() {
                            self.updater.set_idle();
                        }
                    }
                    _ => {
                        ui.add(egui::Spinner::new().size(12.0));
                        ui.label(tr!("Recherche de mises à jour…", "Checking for updates…"));
                    }
                });
                ui.add_space(3.0);
            });
    }

    /// Version que la fenêtre de mise à jour présente ; `None` quand elle est fermée.
    fn update_shown<'a>(&self, state: &'a State) -> Option<&'a Release> {
        match state {
            State::Available { release, manual } => {
                let refused = !manual && self.config.update.skipped.as_deref() == Some(release.version.as_str());
                (!self.update_hidden && !refused).then_some(release)
            }
            State::Downloading(release) | State::Installed(release) | State::InstallFailed { release, .. } => Some(release),
            _ => None,
        }
    }

    pub(super) fn update_window_open(&self) -> bool {
        self.update_shown(&self.updater.state()).is_some()
    }

    /// Fenêtre de mise à jour : ce que la version apporte, puis « Mettre à jour » ou rester.
    /// Un clic à côté ne la ferme pas : elle s'ouvre toute seule, parfois sous la souris.
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        enum Choice {
            Install,
            Stay,
            Restart,
            Close,
        }
        let state = self.updater.state();
        let Some(rel) = self.update_shown(&state) else { return };
        let mut skip = self.update_skip.unwrap_or(self.config.update.skipped.as_deref() == Some(rel.version.as_str()));
        let mut choice = None;
        let frame = egui::Frame::popup(&ctx.style()).inner_margin(16);
        let modal = egui::Modal::new(egui::Id::new("update_window")).frame(frame).show(ctx, |ui| {
            ui.set_width(540.0);
            ui.heading(match &state {
                State::Installed(_) => trf!("✔ PlanetStudio {} est installé", "✔ PlanetStudio {} is installed", rel.version),
                _ => trf!("⬆ PlanetStudio {} est disponible", "⬆ PlanetStudio {} is available", rel.version),
            });
            ui.label(RichText::new(trf!("Tu utilises la version {}.", "You are using version {}.", update::CURRENT)).weak());
            ui.separator();
            let height = (ctx.screen_rect().height() - 280.0).clamp(80.0, 380.0);
            egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| notes_ui(ui, rel.notes.current()));
            ui.separator();
            match &state {
                State::Downloading(_) => {
                    let p = &self.updater.progress;
                    let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
                    let (bytes, stage) = (p.bytes.load(Ordering::Relaxed), p.stage.load(Ordering::Relaxed));
                    let text = match stage {
                        0 => trf!("Téléchargement : {:.1} / {:.1} Mo", "Downloading: {:.1} / {:.1} MB", mb(bytes), mb(rel.zip_size)),
                        1 => tr!("Vérification du fichier…", "Checking the file…").to_string(),
                        _ => tr!("Installation…", "Installing…").to_string(),
                    };
                    ui.add(egui::ProgressBar::new(bytes as f32 / rel.zip_size.max(1) as f32).text(text));
                    ui.add_space(4.0);
                    // à droite : à la place de « Mettre à jour », un double-clic annulerait aussitôt
                    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), BUTTON.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(stage == 0, egui::Button::new(tr!("Annuler", "Cancel")).min_size(BUTTON)).clicked() {
                            self.updater.cancel();
                        }
                    });
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
                State::Installed(_) => {
                    ui.label(tr!("La nouvelle version sera utilisée au prochain démarrage.", "The new version will be used on next startup."));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if main_button(ui, tr!("Redémarrer maintenant", "Restart now").into())
                            .on_hover_text(tr!("Ferme PlanetStudio (le projet est enregistré si l'enregistrement automatique est actif) et le relance", "Closes PlanetStudio (the project is saved if autosave is on) and starts it again"))
                            .clicked()
                        {
                            choice = Some(Choice::Restart);
                        }
                        if ui.add(egui::Button::new(tr!("Plus tard", "Later")).min_size(BUTTON)).clicked() {
                            choice = Some(Choice::Close);
                        }
                    });
                }
                State::InstallFailed { message, .. } => {
                    ui.add(egui::Label::new(RichText::new(trf!("Mise à jour impossible : {message}", "Update failed: {message}")).color(ERROR)).wrap());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if main_button(ui, tr!("Réessayer", "Try again").into()).clicked() {
                            choice = Some(Choice::Install);
                        }
                        if ui.add(egui::Button::new(tr!("Fermer", "Close")).min_size(BUTTON)).clicked() {
                            choice = Some(Choice::Close);
                        }
                        github_link(ui, rel);
                    });
                }
                _ => {
                    if ui
                        .checkbox(&mut skip, tr!("Ne plus me proposer cette version", "Don't offer this version again"))
                        .on_hover_text(tr!(
                            "Sinon, cette fenêtre reviendra au prochain démarrage. Tu peux toujours la rouvrir par Aide > Rechercher des mises à jour.",
                            "Otherwise this window comes back on next startup. You can always reopen it with Help > Check for updates."
                        ))
                        .changed()
                    {
                        self.update_skip = Some(skip);
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if main_button(ui, tr!("Mettre à jour", "Update").into())
                            .on_hover_text(trf!("Télécharge {:.1} Mo, puis propose de redémarrer", "Downloads {:.1} MB, then offers to restart", rel.zip_size as f64 / 1_048_576.0))
                            .clicked()
                        {
                            choice = Some(Choice::Install);
                        }
                        if ui.add(egui::Button::new(trf!("Rester sur la {}", "Stay on {}", update::CURRENT)).min_size(BUTTON)).clicked() {
                            choice = Some(Choice::Stay);
                        }
                        github_link(ui, rel);
                    });
                }
            }
        });
        let closable = !matches!(state, State::Downloading(_)) && modal.is_top_modal && !modal.any_popup_open;
        if choice.is_none() && closable && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            choice = Some(if matches!(state, State::Available { .. }) { Choice::Stay } else { Choice::Close });
        }
        match choice {
            None => {}
            Some(Choice::Install) => self.updater.install(rel.clone(), ctx),
            Some(Choice::Stay) => {
                let skipped = skip.then(|| rel.version.clone());
                if self.config.update.skipped != skipped {
                    self.config.update.skipped = skipped;
                    self.config.save();
                }
                self.update_skip = None;
                self.update_hidden = true;
            }
            Some(Choice::Restart) => {
                self.restart_after_exit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(Choice::Close) => self.updater.set_idle(),
        }
    }
}

const ERROR: Color32 = Color32::from_rgb(255, 120, 100);
/// taille minimale des boutons de la fenêtre
const BUTTON: Vec2 = Vec2::new(130.0, 30.0);

/// Bouton de l'action conseillée.
fn main_button(ui: &mut egui::Ui, text: String) -> egui::Response {
    let fill = ui.visuals().selection.bg_fill;
    ui.add(egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(fill).min_size(BUTTON))
}

/// Lien vers la Release, au bout de la ligne des boutons.
fn github_link(ui: &mut egui::Ui, rel: &Release) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.hyperlink_to(tr!("Voir sur GitHub", "See on GitHub"), &rel.page);
    });
}

/// Notes de version : une couleur par rubrique, un point par élément.
fn notes_ui(ui: &mut egui::Ui, notes: &[Section]) {
    if notes.is_empty() {
        ui.label(RichText::new(tr!("Pas de notes pour cette version.", "No notes for this version.")).weak());
    }
    for (i, section) in notes.iter().enumerate() {
        if i > 0 {
            ui.add_space(10.0);
        }
        let (title, color) = match &section.kind {
            SectionKind::Features => (tr!("Nouveautés", "Features"), Color32::from_rgb(110, 175, 245)),
            SectionKind::Fixes => (tr!("Corrections", "Bug fixes"), Color32::from_rgb(125, 200, 130)),
            SectionKind::Untitled => (tr!("Changements", "Changes"), Color32::from_rgb(110, 175, 245)),
            SectionKind::Other(title) => (title.as_str(), Color32::from_gray(200)),
        };
        ui.label(RichText::new(title).size(15.0).strong().color(color));
        ui.add_space(2.0);
        for item in &section.items {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new("•").color(color));
                ui.add(egui::Label::new(item).wrap());
            });
        }
    }
}
