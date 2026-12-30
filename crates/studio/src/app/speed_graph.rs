//! Graphique de vitesse d'un mouvement de caméra : le temps en horizontal, la vitesse en vertical.
//! On glisse ses points ; un clic à côté en ajoute un, un clic droit l'enlève.

use crate::speed_curve::SpeedCurve;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};

const CURVE: Color32 = Color32::from_rgb(90, 200, 255);
const HEIGHT: f32 = 120.0;
const POINT: f32 = 4.5;
/// Distance à laquelle la souris attrape un point.
const GRAB: f32 = 11.0;

/// Point tenu à la souris : sa place dans la courbe, et l'écart entre lui et la souris (il ne
/// saute pas sous elle quand on l'attrape par le bord).
#[derive(Clone, Copy)]
struct Held {
    point: usize,
    offset: Vec2,
}

/// Affiche `curve` sur `secs` secondes, avec la tête de lecture à `now` (0 → 1). Renvoie la courbe
/// quand elle vient d'être modifiée.
pub(super) fn speed_graph(ui: &mut egui::Ui, curve: &SpeedCurve, secs: f32, now: Option<f32>) -> Option<SpeedCurve> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::click_and_drag());
    // marge : les points des bords restent entiers ; la ligne du bas porte les secondes
    let plot = Rect::from_min_max(rect.min + Vec2::new(10.0, 18.0), rect.max - Vec2::new(10.0, 18.0));
    let to_screen = |[t, v]: [f32; 2]| Pos2::new(plot.min.x + t * plot.width(), plot.max.y - v * plot.height());
    let from_screen = |p: Pos2| ((p.x - plot.min.x) / plot.width(), (plot.max.y - p.y) / plot.height());
    let mut new = curve.clone();
    let near = |c: &SpeedCurve, pos: Pos2| {
        let dist = |i: &usize| to_screen(c.points()[*i]).distance(pos);
        (0..c.points().len()).min_by(|a, b| dist(a).total_cmp(&dist(b))).filter(|i| dist(i) <= GRAB)
    };

    // dès l'appui, sans attendre qu'egui annonce un glisser : le point suit tout de suite
    let held_id = resp.id.with("held");
    let mut held: Option<Held> = ui.data(|d| d.get_temp(held_id));
    let (pressed, down, pos) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos()));
    if let Some(pos) = pos {
        if pressed && resp.contains_pointer() {
            held = near(&new, pos).map(|i| Held { point: i, offset: to_screen(new.points()[i]) - pos }).or_else(|| {
                let (t, v) = from_screen(pos);
                new.insert(t, v).map(|i| Held { point: i, offset: Vec2::ZERO })
            });
        } else if let Some(h) = held.filter(|h| h.point < new.points().len()) {
            let (t, v) = from_screen(pos + h.offset);
            // immobile, le point garde sa valeur exacte (pas d'arrondi de l'écran)
            if to_screen(new.points()[h.point]).distance(pos + h.offset) > 0.01 {
                new.set(h.point, t, v);
            }
        }
    }
    if !down {
        held = None;
    }
    if resp.secondary_clicked() && held.is_none() {
        if let Some(i) = resp.interact_pointer_pos().and_then(|p| near(&new, p)) {
            new.remove(i);
        }
    }
    ui.data_mut(|d| match held {
        Some(h) => d.insert_temp(held_id, h),
        None => d.remove::<Held>(held_id),
    });
    let hover = resp.hover_pos().and_then(|p| near(&new, p));
    let active = held.map(|h| h.point).or(hover);
    if held.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if hover.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }

    // ---- dessin
    let p = ui.painter_at(rect);
    let (axis, faint) = (Stroke::new(1.5_f32, Color32::from_gray(120)), Color32::from_gray(150));
    p.rect_filled(rect, 4.0, Color32::from_black_alpha(90));
    for k in 1..4 {
        let x = plot.min.x + plot.width() * k as f32 / 4.0;
        p.line_segment([Pos2::new(x, plot.min.y), Pos2::new(x, plot.max.y)], Stroke::new(1.0_f32, Color32::from_gray(48)));
    }
    p.line_segment([plot.left_top(), plot.left_bottom()], axis);
    p.line_segment([plot.left_bottom(), plot.right_bottom()], axis);
    let font = FontId::proportional(11.0);
    let secs_text = |s: f32| format!("{s:.1} s").replace('.', tr!(",", "."));
    p.text(Pos2::new(rect.min.x + 6.0, rect.min.y + 2.0), Align2::LEFT_TOP, tr!("vitesse", "speed"), font.clone(), faint);
    p.text(Pos2::new(plot.min.x, rect.max.y - 2.0), Align2::LEFT_BOTTOM, "0 s", font.clone(), faint);
    p.text(Pos2::new(plot.center().x, rect.max.y - 2.0), Align2::CENTER_BOTTOM, tr!("temps", "time"), font.clone(), faint);
    p.text(Pos2::new(plot.max.x, rect.max.y - 2.0), Align2::RIGHT_BOTTOM, secs_text(secs), font.clone(), faint);
    if let Some(t) = now.filter(|t| (0.0..=1.0).contains(t)) {
        let x = to_screen([t, 0.0]).x;
        p.line_segment([Pos2::new(x, plot.min.y), Pos2::new(x, plot.max.y)], Stroke::new(1.0_f32, Color32::from_rgb(255, 90, 90)));
    }
    let samples = plot.width().max(2.0) as usize;
    let line = (0..=samples).map(|k| k as f32 / samples as f32).map(|t| to_screen([t, new.at(t)])).collect();
    p.add(Shape::line(line, Stroke::new(2.0_f32, CURVE)));
    for (i, pt) in new.points().iter().enumerate() {
        let on = active == Some(i);
        p.circle(to_screen(*pt), if on { POINT + 1.5 } else { POINT }, if on { Color32::WHITE } else { CURVE }, Stroke::new(1.5_f32, Color32::from_gray(20)));
    }
    // point tenu ou survolé : son instant, et sa vitesse comparée à la moyenne du mouvement
    if let Some([t, v]) = active.map(|i| new.points()[i]) {
        let ratio = format!("{:.1}", new.mean().map_or(1.0, |m| v / m)).replace('.', tr!(",", "."));
        let text = trf!("à {} : {ratio} × la vitesse moyenne", "at {}: {ratio} × the average speed", secs_text(t * secs));
        p.text(Pos2::new(plot.max.x, rect.min.y + 2.0), Align2::RIGHT_TOP, text, font, Color32::WHITE);
    }
    (new != *curve).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton};

    /// Joue des évènements de souris, une image chacun, et rend la courbe obtenue. `at` place un
    /// point de la courbe à l'écran.
    struct Bench {
        ctx: egui::Context,
        curve: SpeedCurve,
        changes: usize,
        time: f64,
    }

    impl Bench {
        const SIZE: Vec2 = Vec2::new(420.0, 200.0);

        fn new(curve: SpeedCurve) -> Self {
            let mut b = Self { ctx: egui::Context::default(), curve, changes: 0, time: 0.0 };
            b.frame(vec![]);
            b
        }

        fn at(t: f32, v: f32) -> Pos2 {
            // la zone sans marge : 420 × HEIGHT, moins les marges du graphique
            Pos2::new(10.0 + t * (Self::SIZE.x - 20.0), HEIGHT - 18.0 - v * (HEIGHT - 36.0))
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.016;
            let screen = Rect::from_min_size(Pos2::ZERO, Self::SIZE);
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(self.time), events, ..Default::default() };
            let ctx = self.ctx.clone();
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    if let Some(c) = speed_graph(ui, &self.curve, 8.0, Some(0.5)) {
                        self.curve = c;
                        self.changes += 1;
                    }
                });
            });
        }

        fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
            self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers: Default::default() }]);
        }

        fn drag(&mut self, from: Pos2, to: Pos2) {
            self.frame(vec![Event::PointerMoved(from)]);
            self.button(from, PointerButton::Primary, true);
            self.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
            self.frame(vec![Event::PointerMoved(to)]);
            self.button(to, PointerButton::Primary, false);
            // relâché : la souris n'emmène plus rien
            self.frame(vec![Event::PointerMoved(Self::at(0.5, 0.5))]);
        }
    }

    fn close(a: &[[f32; 2]], b: &[[f32; 2]]) -> bool {
        a.len() == b.len() && a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 2e-3)
    }

    #[test]
    fn drag_add_and_remove_points() {
        let mut b = Bench::new(SpeedCurve::eased());
        // attrapé par le bord, le point se déplace d'autant que la souris
        let edge = Vec2::new(4.0, 3.0);
        b.drag(Bench::at(0.25, 1.0) + edge, Bench::at(0.4, 0.5) + edge);
        assert!(close(b.curve.points(), &[[0.0, 0.0], [0.4, 0.5], [0.75, 1.0], [1.0, 0.0]]), "{:?}", b.curve);
        // à côté des points : un nouveau, qui suit la souris dans le même geste
        b.drag(Bench::at(0.55, 0.2), Bench::at(0.6, 0.1));
        assert!(close(b.curve.points(), &[[0.0, 0.0], [0.4, 0.5], [0.6, 0.1], [0.75, 1.0], [1.0, 0.0]]), "{:?}", b.curve);
        // un bout ne bouge qu'en hauteur, même si la souris sort du graphique
        b.drag(Bench::at(1.0, 0.0), Bench::at(0.5, 3.0));
        assert_eq!(*b.curve.points().last().unwrap(), [1.0, 1.0]);
        // clic droit : enlève un point, jamais un bout
        for (t, v) in [(0.6, 0.1), (0.0, 0.0)] {
            b.frame(vec![Event::PointerMoved(Bench::at(t, v))]);
            b.button(Bench::at(t, v), PointerButton::Secondary, true);
            b.button(Bench::at(t, v), PointerButton::Secondary, false);
        }
        assert!(close(b.curve.points(), &[[0.0, 0.0], [0.4, 0.5], [0.75, 1.0], [1.0, 1.0]]), "{:?}", b.curve);
    }

    /// Survoler le graphique ou cliquer sur un point sans bouger ne change rien : la vitesse
    /// choisie ne devient pas « perso » pour si peu.
    #[test]
    fn a_still_click_on_a_point_changes_nothing() {
        let mut b = Bench::new(SpeedCurve::bursts());
        for p in SpeedCurve::bursts().points() {
            let pos = Bench::at(p[0], p[1]) + Vec2::new(3.0, -2.0);
            b.drag(pos, pos);
        }
        assert_eq!((b.changes, b.curve), (0, SpeedCurve::bursts()));
    }
}
