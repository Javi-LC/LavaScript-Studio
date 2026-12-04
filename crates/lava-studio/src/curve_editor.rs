use crate::app::{ACCENT, Editor, MUTED};
use eframe::egui::{self, Color32, Sense, Stroke};
use lava_core::curves::{CurveMode, Property};

pub fn show(e: &mut Editor, ui: &mut egui::Ui) {
    let Some(index) = e
        .project
        .objects
        .iter()
        .position(|o| Some(o.id) == e.selected)
    else {
        ui.label("Selecciona un emisor para editar sus curvas.");
        return;
    };
    let old = e.curve_property;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("curve-property")
            .selected_text(e.curve_property.label())
            .show_ui(ui, |ui| {
                for p in Property::ALL {
                    ui.selectable_value(&mut e.curve_property, p, p.label());
                }
            });
        if ui.button("+ Clave en cabezal").clicked() {
            e.property_key(e.curve_property);
        }
        if ui.small_button("Encuadrar").clicked() {
            e.curve_view = None;
        }
        ui.label(
            egui::RichText::new("Doble clic: crear · Arrastrar: tiempo/valor")
                .small()
                .color(MUTED),
        );
    });
    if old != e.curve_property {
        e.curve_key = None;
        e.curve_view = None;
    }
    let o = &mut e.project.objects[index];
    let locked = o.locked;
    let property = e.curve_property;
    let Some(track_index) = o
        .property_tracks
        .iter()
        .position(|t| t.property == property)
    else {
        ui.label("Esta propiedad aún no tiene animación. Inserta una clave en el cabezal.");
        return;
    };
    if let Some(key_index) = e.curve_key
        && key_index < o.property_tracks[track_index].keys.len()
    {
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal(|ui| {
                let track = &mut o.property_tracks[track_index];
                let cubic_incoming =
                    key_index > 0 && track.keys[key_index - 1].interpolation == CurveMode::Cubic;
                let key = &mut track.keys[key_index];
                egui::ComboBox::from_id_salt("curve-mode")
                    .width(90.0)
                    .selected_text(match key.interpolation {
                        CurveMode::Linear => "Lineal",
                        CurveMode::Smooth => "Suave",
                        CurveMode::Step => "Escalonada",
                        CurveMode::Cubic => "Cúbica Hermite",
                    })
                    .show_ui(ui, |ui| {
                        for (mode, label) in [
                            (CurveMode::Linear, "Lineal"),
                            (CurveMode::Smooth, "Suave"),
                            (CurveMode::Step, "Escalonada"),
                            (CurveMode::Cubic, "Cúbica Hermite"),
                        ] {
                            ui.selectable_value(&mut key.interpolation, mode, label);
                        }
                    });
                let (min, max) = property.bounds();
                ui.label("Valor");
                ui.add(
                    egui::DragValue::new(&mut key.value)
                        .speed(0.01)
                        .range(min..=max),
                );
                if key.interpolation == CurveMode::Cubic || cubic_incoming {
                    ui.label("Entrada");
                    ui.add(
                        egui::DragValue::new(&mut key.tangent_in)
                            .speed(0.1)
                            .range(-10000.0..=10000.0),
                    );
                    ui.label("Salida");
                    ui.add(
                        egui::DragValue::new(&mut key.tangent_out)
                            .speed(0.1)
                            .range(-10000.0..=10000.0),
                    );
                }
                if ui.small_button("Eliminar").clicked() {
                    track.keys.remove(key_index);
                    e.curve_key = None;
                }
            });
        });
    } else {
        ui.label(
            egui::RichText::new(format!(
                "{} · {} claves · tiempo relativo al clip",
                o.name,
                o.property_tracks[track_index].keys.len()
            ))
            .small()
            .color(MUTED),
        );
    }
    if o.property_tracks[track_index].keys.is_empty() {
        o.property_tracks.remove(track_index);
        e.curve_key = None;
        return;
    }
    let keys = &o.property_tracks[track_index].keys;
    let min = keys.iter().map(|k| k.value).fold(f32::INFINITY, f32::min);
    let max = keys
        .iter()
        .map(|k| k.value)
        .fold(f32::NEG_INFINITY, f32::max);
    let padding = ((max - min) * 0.15).max(if property == Property::Size {
        0.05
    } else {
        0.25
    });
    let (mut low, mut high) = e.curve_view.unwrap_or((min - padding, max + padding));
    if high - low < 0.01 {
        high = low + 0.01;
    }
    let (all, response) = ui.allocate_exact_size(
        ui.available_size().max(egui::vec2(100.0, 80.0)),
        Sense::click_and_drag(),
    );
    let rect = egui::Rect::from_min_max(
        all.min + egui::vec2(48.0, 12.0),
        all.max - egui::vec2(12.0, 22.0),
    );
    e.hits.curve_plot = rect;
    if response.hovered() {
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            ui.ctx().request_repaint();
            let factor = 1.0 / zoom;
            let mid = (low + high) * 0.5;
            let half = ((high - low) * 0.5 * factor).clamp(0.005, 1000.0);
            low = mid - half;
            high = mid + half;
            e.curve_view = Some((low, high));
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    let point = |time: f32, value: f32| {
        egui::pos2(
            rect.left() + time / o.clip.duration * rect.width(),
            rect.bottom() - (value - low) / (high - low) * rect.height(),
        )
    };
    let painter = ui.painter().with_clip_rect(all);
    painter.rect_filled(all, 0.0, Color32::from_rgb(17, 21, 28));
    for i in 0..=5 {
        let t = o.clip.duration * i as f32 / 5.0;
        let value = low + (high - low) * i as f32 / 5.0;
        let x = point(t, low).x;
        let y = point(0.0, value).y;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            Stroke::new(1.0_f32, Color32::from_rgb(37, 44, 54)),
        );
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0_f32, Color32::from_rgb(37, 44, 54)),
        );
        painter.text(
            egui::pos2(x, rect.bottom() + 5.0),
            egui::Align2::CENTER_TOP,
            format!("{t:.2}"),
            egui::FontId::monospace(10.0),
            MUTED,
        );
        painter.text(
            egui::pos2(rect.left() - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{value:.2}"),
            egui::FontId::monospace(10.0),
            MUTED,
        );
    }
    let track = &mut o.property_tracks[track_index];
    let steps = (rect.width() as usize).clamp(32, 512);
    let mut previous = None;
    for i in 0..=steps {
        let t = o.clip.duration * i as f32 / steps as f32;
        let p = point(t, track.evaluate(t).unwrap());
        if let Some(a) = previous {
            painter.with_clip_rect(rect).line_segment(
                [a, p],
                Stroke::new(2.0_f32, Color32::from_rgb(95, 200, 210)),
            );
        }
        previous = Some(p);
    }
    for k in 0..track.keys.len() {
        let key = &track.keys[k];
        let p = point(key.time, key.value);
        let response = ui.interact(
            egui::Rect::from_center_size(p, egui::vec2(14.0, 14.0)),
            ui.id().with(("scalar-key", o.id, property, k)),
            Sense::click_and_drag(),
        );
        if k == 0 {
            e.hits.curve_first_key = response.rect;
        }
        let id = response.id.with("start");
        if response.clicked() || response.drag_started() {
            e.curve_key = Some(k);
        }
        if response.drag_started() {
            ui.data_mut(|d| d.insert_temp(id, (key.time, key.value)));
        }
        if response.dragged() && !locked {
            let (t, v) = ui
                .data(|d| d.get_temp::<(f32, f32)>(id))
                .unwrap_or((key.time, key.value));
            let delta = response.drag_delta();
            let raw = t + delta.x / rect.width() * o.clip.duration;
            let raw = if e.snap {
                (raw * e.timeline_fps as f32).round() / e.timeline_fps as f32
            } else {
                raw
            };
            let min = if k == 0 {
                0.0
            } else {
                track.keys[k - 1].time + 0.001
            };
            let max = if k + 1 == track.keys.len() {
                o.clip.duration
            } else {
                track.keys[k + 1].time - 0.001
            };
            let (a, b) = property.bounds();
            if min <= max {
                track.keys[k].time = raw.clamp(min, max);
            }
            track.keys[k].value = (v - delta.y / rect.height() * (high - low)).clamp(a, b);
        }
        painter.circle_filled(
            p,
            if e.curve_key == Some(k) { 5.0 } else { 3.5 },
            if e.curve_key == Some(k) {
                ACCENT
            } else {
                Color32::LIGHT_BLUE
            },
        );
        if e.curve_key == Some(k)
            && track.keys[k].interpolation == CurveMode::Cubic
            && k + 1 < track.keys.len()
        {
            let key = &track.keys[k];
            let dt = (track.keys[k + 1].time - key.time) * 0.25;
            let handle = point(key.time + dt, key.value + key.tangent_out * dt);
            painter
                .with_clip_rect(rect)
                .line_segment([p, handle], Stroke::new(1.0_f32, ACCENT));
            painter.circle_stroke(handle, 3.0, Stroke::new(1.0_f32, ACCENT));
        }
    }
    if response.double_clicked()
        && !locked
        && let Some(p) = response.interact_pointer_pos()
    {
        let time =
            ((p.x - rect.left()) / rect.width() * o.clip.duration).clamp(0.0, o.clip.duration);
        let (a, b) = property.bounds();
        let value = (low + (rect.bottom() - p.y) / rect.height() * (high - low)).clamp(a, b);
        track.insert(time, value);
        e.curve_key = track
            .keys
            .iter()
            .position(|k| (k.time - time).abs() < 0.001);
    }
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        e.playback.time = o.clip.start
            + ((p.x - rect.left()) / rect.width() * o.clip.duration).clamp(0.0, o.clip.duration);
        e.viewport_dirty = true;
    }
    let xx = point(e.playback.time - o.clip.start, low).x;
    painter.with_clip_rect(rect).line_segment(
        [egui::pos2(xx, rect.top()), egui::pos2(xx, rect.bottom())],
        Stroke::new(1.0_f32, ACCENT),
    );
}
