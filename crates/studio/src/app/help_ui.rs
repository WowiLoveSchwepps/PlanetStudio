//! Fenêtre d'aide : prise en main pas à pas, souris et caméras, et réglage des raccourcis.
//!
//! Les textes utilisent un petit balisage : `{id}` affiche les touches de l'action `id`
//! (voir [`Action::id`]) telles que réglées, `[texte]` dessine une touche, `**texte**` met en gras.

use super::StudioApp;
use crate::keymap::{Action, Binding, Group, Keymap};
use eframe::egui::{self, Color32, RichText};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum HelpTab {
    #[default]
    Start,
    Mouse,
    Keys,
}

#[derive(Default)]
pub(super) struct HelpState {
    pub open: bool,
    pub tab: HelpTab,
    /// raccourci en cours de modification : (action, emplacement 0 ou 1)
    pub capture: Option<(Action, usize)>,
}

impl HelpState {
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }
}

impl StudioApp {
    pub(super) fn open_help(&mut self, tab: HelpTab) {
        self.help.open = true;
        self.help.tab = tab;
        self.help.capture = None;
    }

    /// Lit la nouvelle touche pendant la modification d'un raccourci. Appelée en tout début
    /// d'image : la touche est retirée des évènements et ne déclenche donc rien d'autre.
    pub(super) fn capture_binding(&mut self, ctx: &egui::Context) {
        let Some((action, slot)) = self.help.capture else { return };
        if !self.help.open || self.help.tab != HelpTab::Keys {
            self.help.capture = None;
            return;
        }
        let got = ctx.input_mut(|i| {
            let mut got = None;
            i.events.retain(|ev| match ev {
                egui::Event::Key { key, physical_key, pressed, repeat, modifiers } => {
                    if *pressed && !*repeat && got.is_none() {
                        got = Some((*key, *physical_key, *modifiers));
                    }
                    false
                }
                egui::Event::Text(_) => false,
                _ => true,
            });
            got
        });
        let Some((key, physical, mods)) = got else { return };
        self.help.capture = None;
        // le bouton garde sinon le focus clavier, et Espace le cliquerait de nouveau
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        if key == egui::Key::Escape {
            return;
        }
        let b = if action.is_fly() { Binding::key(physical.unwrap_or(key)) } else { Binding::from_mods(key, mods) };
        let stolen = self.config.keymap.set(action, slot, Some(b));
        self.config.save();
        let name = b.label(action.is_fly());
        self.status = match stolen {
            Some(o) => trf!("{} : {name} (retirée de « {} »)", "{}: {name} (removed from “{}”)", action.label(), o.label()),
            None => trf!("{} : {name}", "{}: {name}", action.label()),
        };
    }

    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.help.open {
            return;
        }
        let mut open = true;
        egui::Window::new(tr!("Aide", "Help")).id(egui::Id::new("help_window"))
            .open(&mut open)
            .default_size([660.0, 580.0])
            .min_width(500.0)
            .min_height(300.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, name) in [
                        (HelpTab::Start, tr!("📖 Prise en main", "📖 Getting started")),
                        (HelpTab::Mouse, tr!("🖱 Souris et caméras", "🖱 Mouse and cameras")),
                        (HelpTab::Keys, tr!("⌨ Raccourcis", "⌨ Shortcuts")),
                    ] {
                        let r = ui.selectable_label(self.help.tab == tab, RichText::new(name).size(15.0));
                        if r.clicked() && self.help.tab != tab {
                            self.help.tab = tab;
                            self.help.capture = None;
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(4.0);
                    match self.help.tab {
                        HelpTab::Start => start_tab(ui, &self.config.keymap),
                        HelpTab::Mouse => mouse_tab(ui, &self.config.keymap),
                        HelpTab::Keys => self.keys_tab(ui),
                    }
                    ui.add_space(8.0);
                });
            });
        if !open {
            self.help.open = false;
            self.help.capture = None;
        }
    }

    fn keys_tab(&mut self, ui: &mut egui::Ui) {
        let km = &self.config.keymap;
        rich(ui, km, tr!(
            "Cliquez sur une touche, puis appuyez sur la nouvelle. [Échap] annule, un [Clic droit] l'efface.",
            "Click a key, then press the new one. [Esc] cancels, a [Right click] clears it."
        ));
        ui.add_space(2.0);
        ui.label(
            RichText::new(tr!(
                "Les touches de déplacement sont lues par leur position : elles restent sous les mêmes \
                 doigts en AZERTY et en QWERTY. Les réglages sont enregistrés tout de suite.",
                "Movement keys are read by their position: they stay under the same fingers on AZERTY \
                 and QWERTY keyboards. Settings are saved right away."
            ))
            .weak(),
        );

        for group in Group::ALL {
            heading(ui, group.title());
            egui::Grid::new(("keymap", group as u8))
                .num_columns(4)
                .spacing([10.0, 6.0])
                .striped(true)
                .min_col_width(0.0)
                .show(ui, |ui| {
                    for a in Action::ALL.into_iter().filter(|a| a.group() == group) {
                        ui.add_sized([210.0, 20.0], egui::Label::new(a.label()).truncate());
                        self.slot_button(ui, a, 0);
                        self.slot_button(ui, a, 1);
                        let km = &mut self.config.keymap;
                        let r = ui
                            .add_enabled(!km.is_default(a), egui::Button::new("↺").small())
                            .on_hover_text(tr!("Rétablir la touche par défaut", "Restore the default key"));
                        if r.clicked() {
                            km.reset(a);
                            self.config.save();
                            self.help.capture = None;
                        }
                        ui.end_row();
                    }
                });
        }

        ui.add_space(12.0);
        ui.separator();
        ui.horizontal(|ui| {
            let is_default = self.config.keymap == Keymap::default();
            if ui.add_enabled(!is_default, egui::Button::new(tr!("↺ Tout rétablir par défaut", "↺ Restore all defaults"))).clicked() {
                self.config.keymap = Keymap::default();
                self.config.save();
                self.help.capture = None;
                self.status = tr!("Raccourcis par défaut rétablis", "Default shortcuts restored").into();
            }
        });
    }

    fn slot_button(&mut self, ui: &mut egui::Ui, a: Action, slot: usize) {
        let capturing = self.help.capture == Some((a, slot));
        let km = &self.config.keymap;
        let clash = km.clash(a, slot);
        let text = if capturing {
            RichText::new(tr!("Appuyez sur une touche…", "Press a key…")).italics()
        } else {
            match km.slot_label(a, slot) {
                Some(t) if clash.is_some() => RichText::new(format!("⚠ {t}")).monospace().color(ui.visuals().warn_fg_color),
                Some(t) => RichText::new(t).monospace(),
                None => RichText::new("—").weak(),
            }
        };
        let r = ui.add(egui::Button::new(text).selected(capturing).min_size(egui::vec2(150.0, 0.0)));
        let r = match clash {
            Some(o) => r.on_hover_text(trf!("Cette touche sert aussi à « {} »", "This key is also used for “{}”", o.label())),
            None => r.on_hover_text(tr!("Clic : changer   ·   Clic droit : effacer", "Click: change   ·   Right click: clear")),
        };
        if r.clicked() {
            self.help.capture = if capturing { None } else { Some((a, slot)) };
            r.surrender_focus();
        }
        if r.secondary_clicked() {
            self.config.keymap.set(a, slot, None);
            self.config.save();
            self.help.capture = None;
        }
    }
}

// ------------------------------------------------------------------ onglets

fn start_tab(ui: &mut egui::Ui, km: &Keymap) {
    ui.label(
        RichText::new(tr!(
            "Six étapes pour passer d'une scène vide à une vidéo. Les touches affichées suivent vos réglages.",
            "Six steps from an empty scene to a video. The keys shown follow your settings."
        ))
        .weak(),
    );
    ui.add_space(10.0);

    if crate::i18n::en() {
        step(ui, km, 1, "Add models", "Click **Create soldier**, [Right click] the ground in the view (**Add a soldier here**), or double-click an asset in the list on the left.", &[
            "[Right click] a character to put a **weapon or tool** in its hands.",
            "[Right click] an asset to **merge** it (head, helmet) or **attach it to a bone**.",
        ]);
        step(ui, km, 2, "Select a bone", "[Left click] a joint in the viewport, or a bone in the tree on the right.", &[]);
        step(ui, km, 3, "Pose", "Rotate the bone with the gizmo, or type its angles in the inspector.", &[
            "Red, green and blue rings: local axes. Grey ring: free rotation.",
            "Rotation gizmo {gizmo_rotate}, translation gizmo {gizmo_translate}.",
            "Every change sets a key on the current frame. {set_key} sets one by hand.",
        ]);
        step(ui, km, 4, "Animate", "Move to another frame in the timeline, then pose again: playback interpolates between keys.", &[
            "Previous frame {prev_frame}, next {next_frame}, play {play_pause}.",
            "Click a diamond to go to its key, drag it to move the key, [Right click] it to delete it.",
        ]);
        step(ui, km, 5, "Film", "The **shot camera** 🎥 films, the **work camera** 🛠 is for posing. {toggle_camera} switches between them.", &[
            "In Shot view, flying (right click + {fly_forward} {fly_left} {fly_back} {fly_right}), the wheel, orbiting and framing {frame_selection} drive the shot camera. If it has keys, every move sets one.",
            "**📷 Copy view** (timeline) puts the shot camera on the work view.",
            "Animate the camera: on each frame you want, frame the shot then **🔑 Key** (Shot) or {set_key} with no actor selected. In Work view, the key takes the work view.",
            "The monitor at the top right shows what it films: click it to switch to it.",
        ]);
        step(ui, km, 6, "Export", "{photo} or File > Photo: the current frame as a PNG.", &[
            "File > Export: MP4 video or PNG sequence.",
            "{save} saves the project. {undo} undoes, {redo} redoes.",
            "The project also saves itself (every 2 min and on close): setting in the File menu.",
        ]);
        return;
    }
    step(ui, km, 1, "Ajouter des modèles", "Cliquez sur **Créer le soldat**, faites un [Clic droit] sur le sol de la vue (**Ajouter un soldat ici**), ou double-cliquez sur un asset dans la liste de gauche.", &[
        "[Clic droit] sur un personnage pour lui mettre une **arme ou un outil** en main.",
        "[Clic droit] sur un asset pour le **fusionner** (tête, casque) ou l'**attacher à un os**.",
    ]);
    step(ui, km, 2, "Sélectionner un os", "[Clic gauche] sur une articulation dans la vue, ou sur un os dans l'arbre à droite.", &[]);
    step(ui, km, 3, "Poser", "Tournez l'os avec le gizmo, ou tapez ses angles dans l'inspecteur.", &[
        "Anneaux rouge, vert et bleu : axes locaux. Anneau gris : rotation libre.",
        "Gizmo de rotation {gizmo_rotate}, de translation {gizmo_translate}.",
        "Chaque modification pose une clé à l'image courante. {set_key} en pose une à la main.",
    ]);
    step(ui, km, 4, "Animer", "Changez d'image dans la timeline, puis reposez : la lecture interpole entre les clés.", &[
        "Image précédente {prev_frame}, suivante {next_frame}, lecture {play_pause}.",
        "Cliquez sur un losange pour aller à sa clé, glissez-le pour la déplacer, [Clic droit] dessus pour la supprimer.",
    ]);
    step(ui, km, 5, "Filmer", "La **caméra de prise** 🎥 filme, la **caméra de travail** 🛠 sert à poser. {toggle_camera} passe de l'une à l'autre.", &[
        "En vue Prise, le vol (clic droit + {fly_forward} {fly_left} {fly_back} {fly_right}), la molette, l'orbite et le cadrage {frame_selection} pilotent la caméra de prise. Si elle a des clés, chaque mouvement en pose une.",
        "**📷 Copier la vue** (timeline) place la caméra de prise sur la vue de travail.",
        "Animer la caméra : à chaque image voulue, cadrez puis **🔑 Clé** (Prise) ou {set_key} sans acteur sélectionné. En vue Travail, la clé reprend la vue de travail.",
        "Le moniteur en haut à droite montre ce qu'elle filme : cliquez dessus pour y passer.",
    ]);
    step(ui, km, 6, "Exporter", "{photo} ou Fichier > Photo : l'image courante en PNG.", &[
        "Fichier > Exporter : vidéo MP4 ou séquence PNG.",
        "{save} enregistre le projet. {undo} annule, {redo} rétablit.",
        "Le projet s'enregistre aussi tout seul (toutes les 2 min et à la fermeture) : réglage dans le menu Fichier.",
    ]);
}

fn mouse_tab(ui: &mut egui::Ui, km: &Keymap) {
    heading(ui, tr!("🚁 Vol libre (drone)", "🚁 Free flight (drone)"));
    ui.label(
        RichText::new(tr!(
            "La caméra se pilote comme un drone ou la caméra d'observateur d'un jeu : on regarde avec la \
             souris en tenant le clic droit, et on vole au clavier.",
            "The camera flies like a drone or a game's spectator camera: look around with the mouse \
             while holding the right button, and fly with the keyboard."
        ))
        .weak(),
    );
    ui.add_space(4.0);
    if crate::i18n::en() {
        table(ui, km, "fly", &[
            ("Look around", "[Right click] held (the cursor disappears)"),
            ("Forward / back", "{fly_forward} / {fly_back}"),
            ("Left / right", "{fly_left} / {fly_right}"),
            ("Up / down", "{fly_up_rmb} / {fly_down_rmb} while holding the right button, or {fly_up} / {fly_down}"),
            ("Faster", "[Shift] held"),
            ("Adjust speed", "[Right click] + [Wheel], or the viewport's 🚁 menu"),
            ("Step forward", "[Wheel]"),
        ]);
    } else {
        table(ui, km, "fly", &[
            ("Regarder autour", "[Clic droit] tenu (le curseur disparaît)"),
            ("Avancer / reculer", "{fly_forward} / {fly_back}"),
            ("Gauche / droite", "{fly_left} / {fly_right}"),
            ("Monter / descendre", "{fly_up_rmb} / {fly_down_rmb} en tenant le clic droit, ou {fly_up} / {fly_down}"),
            ("Plus vite", "[Maj] tenue"),
            ("Régler la vitesse", "[Clic droit] + [Molette], ou le menu 🚁 de la vue"),
            ("Avancer d'un cran", "[Molette]"),
        ]);
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(tr!(
            "On avance dans la direction du regard. Le menu 🚁 en haut de la vue règle aussi la \
             sensibilité de la souris, l'inertie (accélération et freinage en douceur) et l'inversion verticale.",
            "You move in the direction you look. The 🚁 menu at the top of the viewport also sets mouse \
             sensitivity, inertia (smooth acceleration and braking) and vertical inversion."
        ))
        .weak(),
    );

    heading(ui, tr!("🖱 Autour de la sélection", "🖱 Around the selection"));
    if crate::i18n::en() {
        table(ui, km, "mouse", &[
            ("Orbit around the target point", "[Alt] + [Left click]"),
            ("Pan the view", "[Middle click], or [Alt] + [Shift] + [Left click]"),
            ("Select a bone", "[Left click] a joint"),
            ("Move a character on the ground", "[Left click] held on its body, then drag ([Ctrl]: snap to grid)"),
            ("Frame the selection", "{frame_selection} (the orbit point moves onto it)"),
            ("Copy the character's pose", "[Ctrl] + [C], or right click it in the Scene list"),
            ("Paste the pose onto another", "[Ctrl] + [V] ([Ctrl] + [Shift] + [V]: mirrored)"),
            ("Put a character where another one is", "Copy the first one's pose, then right click > Paste position"),
            ("Rotate the ground grid", "View > Grid > Rotation"),
        ]);
    } else {
        table(ui, km, "mouse", &[
            ("Orbiter autour du point visé", "[Alt] + [Clic gauche]"),
            ("Glisser la vue", "[Clic milieu], ou [Alt] + [Maj] + [Clic gauche]"),
            ("Sélectionner un os", "[Clic gauche] sur une articulation"),
            ("Déplacer un personnage au sol", "[Clic gauche] tenu sur son corps, puis glisser ([Ctrl] : aimanté à la grille)"),
            ("Cadrer la sélection", "{frame_selection} (le point d'orbite passe sur elle)"),
            ("Copier la pose du personnage", "[Ctrl] + [C], ou clic droit sur lui dans la liste Scène"),
            ("Coller la pose sur un autre", "[Ctrl] + [V] ([Ctrl] + [Maj] + [V] : en miroir)"),
            ("Placer un personnage au même endroit qu'un autre", "Copier la pose du premier, puis clic droit > Coller la position"),
            ("Tourner la grille au sol", "Affichage > Grille > Rotation"),
        ]);
    }

    heading(ui, tr!("🎥 Les deux caméras", "🎥 The two cameras"));
    bullet(ui, km, tr!(
        "**Caméra de travail** 🛠 : libre, pour poser et régler la scène. Elle n'est jamais rendue.",
        "**Work camera** 🛠: free, for posing and setting up the scene. It is never rendered."
    ));
    bullet(ui, km, tr!(
        "**Caméra de prise** 🎥 : celle de la photo et de la vidéo. Fixe au départ, elle devient animée dès qu'on lui pose une clé.",
        "**Shot camera** 🎥: the one used for photos and videos. Still at first, it becomes animated as soon as it gets a key."
    ));
    bullet(ui, km, tr!(
        "{toggle_camera} bascule de l'une à l'autre. En vue Prise, souris et clavier pilotent la caméra de prise.",
        "{toggle_camera} switches between them. In Shot view, the mouse and keyboard drive the shot camera."
    ));
}

// ------------------------------------------------------------------ mise en forme

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).strong().size(16.0));
    ui.add_space(4.0);
}

/// Étape numérotée : pastille, titre, phrase principale et détails à puces.
fn step(ui: &mut egui::Ui, km: &Keymap, n: u32, title: &str, lead: &str, details: &[&str]) {
    ui.horizontal_top(|ui| {
        let accent = ui.visuals().selection.bg_fill;
        egui::Frame::new().fill(accent).corner_radius(11.0).inner_margin(egui::Margin::symmetric(7, 2)).show(ui, |ui| {
            ui.label(RichText::new(n.to_string()).strong().size(14.0).color(Color32::WHITE));
        });
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).strong().size(15.5));
            ui.add_space(2.0);
            rich(ui, km, lead);
            for d in details {
                bullet(ui, km, d);
            }
        });
    });
    ui.add_space(12.0);
}

fn bullet(ui: &mut egui::Ui, km: &Keymap, text: &str) {
    ui.horizontal_top(|ui| {
        ui.label(RichText::new("•").weak());
        ui.vertical(|ui| rich(ui, km, text));
    });
}

/// Tableau à deux colonnes : action, contrôle.
fn table(ui: &mut egui::Ui, km: &Keymap, id: &str, rows: &[(&str, &str)]) {
    egui::Grid::new(id).num_columns(2).spacing([24.0, 8.0]).striped(true).show(ui, |ui| {
        for (what, how) in rows {
            ui.label(*what);
            rich(ui, km, how);
            ui.end_row();
        }
    });
}

/// Une touche dessinée comme sur un clavier.
fn keycap(ui: &mut egui::Ui, text: &str) {
    let v = ui.visuals();
    let fill = v.widgets.inactive.weak_bg_fill;
    let stroke = egui::Stroke::new(1.0_f32, v.widgets.noninteractive.bg_stroke.color);
    ui.add_space(1.0);
    egui::Frame::new().fill(fill).stroke(stroke).corner_radius(4.0).inner_margin(egui::Margin::symmetric(5, 0)).show(
        ui,
        |ui| {
            ui.add(egui::Label::new(RichText::new(text).monospace().strong()).extend());
        },
    );
    ui.add_space(1.0);
}

/// Texte avec touches en ligne (voir le balisage en tête de fichier).
fn rich(ui: &mut egui::Ui, km: &Keymap, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut rest = text;
        let mut bold = false;
        loop {
            let cut = rest
                .char_indices()
                .find(|&(i, c)| c == '{' || c == '[' || rest[i..].starts_with("**"))
                .map(|(i, _)| i);
            let (plain, tail) = rest.split_at(cut.unwrap_or(rest.len()));
            if !plain.is_empty() {
                let t = RichText::new(plain);
                ui.label(if bold { t.strong() } else { t });
            }
            if tail.is_empty() {
                break;
            }
            if let Some(t) = tail.strip_prefix("**") {
                bold = !bold;
                rest = t;
                continue;
            }
            let close = if tail.starts_with('{') { '}' } else { ']' };
            let Some(end) = tail.find(close) else {
                ui.label(tail);
                break;
            };
            let inner = &tail[1..end];
            if close == ']' {
                keycap(ui, inner);
            } else if let Some(a) = Action::from_id(inner) {
                action_keys(ui, km, a);
            } else {
                ui.label(inner);
            }
            rest = &tail[end + 1..];
        }
    });
}

fn action_keys(ui: &mut egui::Ui, km: &Keymap, a: Action) {
    let labels: Vec<String> = (0..2).filter_map(|s| km.slot_label(a, s)).collect();
    if labels.is_empty() {
        ui.label(RichText::new(tr!("(aucune touche)", "(no key)")).weak().italics());
    }
    for (i, l) in labels.iter().enumerate() {
        if i > 0 {
            ui.label(tr!(" ou ", " or "));
        }
        keycap(ui, l);
    }
}
