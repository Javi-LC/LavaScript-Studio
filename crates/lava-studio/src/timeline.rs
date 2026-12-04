use crate::app::{ACCENT, Editor, MUTED};
use eframe::egui::{self, Color32, Sense, Stroke};
use lava_core::{Interpolation, Project, animation, editing};
use std::collections::BTreeSet;

pub enum Drag {
    Clips {
        before: Project,
        ids: BTreeSet<u64>,
    },
    Resize {
        before: Project,
        id: u64,
        retime: bool,
    },
    Keys {
        before: Project,
        keys: BTreeSet<(u64, usize)>,
    },
    Marquee {
        start: egui::Pos2,
        additive: bool,
    },
}
fn snapped(value: f32, e: &Editor) -> f32 {
    if e.snap {
        (value * e.timeline_fps as f32).round() / e.timeline_fps as f32
    } else {
        value
    }
}

pub fn show(e: &mut Editor, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui.button("|<").on_hover_text("Inicio · Home").clicked() {
            e.seek(0.0);
        }
        if ui
            .button(if e.playback.playing {
                "Pausar"
            } else {
                "Reproducir"
            })
            .on_hover_text("Espacio")
            .clicked()
        {
            e.toggle_play();
        }
        if ui.button("Parar").clicked() {
            e.playback.playing = false;
            e.seek(e.playback.bounds(e.project.duration).0);
        }
        ui.checkbox(&mut e.playback.looping, "Bucle");
        let mut time = e.playback.time;
        if ui
            .add(
                egui::DragValue::new(&mut time)
                    .speed(1.0 / e.timeline_fps as f64)
                    .range(0.0..=e.project.duration)
                    .suffix(" s"),
            )
            .changed()
        {
            e.seek(time);
        }
        egui::ComboBox::from_id_salt("fps")
            .width(58.0)
            .selected_text(format!("{} fps", e.timeline_fps))
            .show_ui(ui, |ui| {
                for fps in [20, 24, 25, 30, 60, 120] {
                    ui.selectable_value(&mut e.timeline_fps, fps, format!("{fps} fps"));
                }
            });
        ui.add(
            egui::DragValue::new(&mut e.playback.speed)
                .speed(0.05)
                .range(0.1..=4.0)
                .suffix("x"),
        );
        if ui.small_button("Ajustar").clicked() {
            e.timeline_zoom = 1.0;
            e.timeline_offset = 0.0;
        }
    });
    ui.horizontal(|ui| {
        let add = ui.add_enabled(e.selected.is_some(), egui::Button::new("+ Clave"));
        e.hits.key_button = add.rect;
        if add.clicked() {
            let ids = e.selection_ids();
            for o in &mut e.project.objects {
                if ids.contains(&o.id) && !o.locked {
                    o.transform = animation::evaluate(o, e.playback.time);
                    animation::insert_key(o, e.playback.time - o.clip.start, Interpolation::Smooth);
                }
            }
        }
        if !e.selected_keys.is_empty() || e.selected_key.is_some() {
            if e.selected_keys.is_empty() {
                e.selected_keys.extend(e.selected_key);
            }
            let mut mode = e
                .selected_key
                .and_then(|(id, k)| {
                    e.project
                        .objects
                        .iter()
                        .find(|o| o.id == id)
                        .and_then(|o| o.keyframes.get(k))
                })
                .map_or(Interpolation::Linear, |k| k.interpolation);
            let before = mode;
            egui::ComboBox::from_id_salt("keys-mode")
                .width(75.0)
                .selected_text(match mode {
                    Interpolation::Linear => "Lineal",
                    Interpolation::Smooth => "Suave",
                    Interpolation::Step => "Escalonada",
                })
                .show_ui(ui, |ui| {
                    for (v, l) in [
                        (Interpolation::Linear, "Lineal"),
                        (Interpolation::Smooth, "Suave"),
                        (Interpolation::Step, "Escalonada"),
                    ] {
                        ui.selectable_value(&mut mode, v, l);
                    }
                });
            if before != mode {
                for o in &mut e.project.objects {
                    if o.locked {
                        continue;
                    }
                    for (i, k) in o.keyframes.iter_mut().enumerate() {
                        if e.selected_keys.contains(&(o.id, i)) {
                            k.interpolation = mode;
                        }
                    }
                }
            }
            if ui.small_button("Eliminar claves").clicked() {
                e.delete_selected();
            }
        }
        if ui
            .small_button("IN")
            .on_hover_text("Inicio del rango en el cabezal")
            .clicked()
        {
            let (_, end) = e.playback.bounds(e.project.duration);
            if e.playback.time < end {
                e.playback.range = Some([e.playback.time, end]);
            }
        }
        if ui
            .small_button("OUT")
            .on_hover_text("Fin del rango en el cabezal")
            .clicked()
        {
            let (start, _) = e.playback.bounds(e.project.duration);
            if e.playback.time > start {
                e.playback.range = Some([start, e.playback.time]);
            }
        }
        if ui.small_button("Todo").clicked() {
            e.playback.range = None;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Slider::new(&mut e.timeline_zoom, 1.0..=64.0)
                    .logarithmic(true)
                    .show_value(false)
                    .text("Zoom"),
            );
        });
    });
    let label_width = 120.0;
    let available = (ui.available_width() - label_width - 20.0).max(100.0);
    let span = e.project.duration / e.timeline_zoom;
    let mut px = available / span;
    let region = ui.available_rect_before_wrap();
    if ui.rect_contains_pointer(region) {
        let (scroll, shift, pointer, zoom) = ui.input(|i| {
            (
                i.smooth_scroll_delta,
                i.modifiers.shift,
                i.pointer.hover_pos(),
                i.zoom_delta(),
            )
        });
        if zoom != 1.0 {
            ui.ctx().request_repaint();
            let x = pointer.map_or(0.0, |p| {
                (p.x - region.left() - label_width).clamp(0.0, available)
            });
            let anchor = e.timeline_offset + x / px;
            e.timeline_zoom = (e.timeline_zoom * zoom).clamp(1.0, 64.0);
            px = available / (e.project.duration / e.timeline_zoom);
            e.timeline_offset = (anchor - x / px).max(0.0);
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        } else if shift || scroll.x != 0.0 {
            e.timeline_offset -= (scroll.x + scroll.y) / px;
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    let span = available / px;
    e.timeline_offset = e
        .timeline_offset
        .clamp(0.0, (e.project.duration - span).max(0.0));
    let mut movement = None;
    let mut resize = None;
    let mut choose = None;
    let mut remove = false;
    let mut duplicate = false;
    let mut key_positions = vec![];
    egui::ScrollArea::vertical()
        .id_salt("tracks")
        .show(ui, |ui| {
            let (all, body) = ui.allocate_exact_size(
                egui::vec2(
                    ui.available_width(),
                    (30.0 + e.project.objects.len() as f32 * 38.0)
                        .max(ui.available_height() - 18.0),
                ),
                Sense::click_and_drag(),
            );
            let start = all.left() + label_width;
            let offset = e.timeline_offset;
            let x = |time: f32| start + (time - offset) * px;
            let time_rect = egui::Rect::from_min_max(egui::pos2(start, all.top()), all.max)
                .intersect(ui.clip_rect());
            let painter = ui.painter().with_clip_rect(all.intersect(ui.clip_rect()));
            painter.rect_filled(all, 0.0, Color32::from_rgb(17, 21, 28));
            let timeline_painter = painter.with_clip_rect(time_rect);
            let ruler = egui::Rect::from_min_max(
                egui::pos2(x(0.0), all.top()),
                egui::pos2(x(e.project.duration), all.top() + 28.0),
            );
            e.hits.ruler = ruler;
            let ruler_response = ui.interact(
                ruler.intersect(time_rect),
                ui.id().with("ruler"),
                Sense::click_and_drag(),
            );
            if (ruler_response.clicked() || ruler_response.dragged())
                && let Some(p) = ruler_response.interact_pointer_pos()
            {
                e.playback.time = snapped(e.timeline_offset + (p.x - start) / px, e)
                    .clamp(0.0, e.project.duration);
                e.viewport_dirty = true;
            }
            if body.dragged_by(egui::PointerButton::Middle) {
                e.timeline_offset = (e.timeline_offset - ui.input(|i| i.pointer.delta().x) / px)
                    .clamp(0.0, (e.project.duration - span).max(0.0));
            }
            let target = 65.0 / px;
            let tick = [
                1.0 / e.timeline_fps as f32,
                0.1,
                0.25,
                0.5,
                1.0,
                2.0,
                5.0,
                10.0,
                30.0,
                60.0,
                300.0,
            ]
            .into_iter()
            .find(|t| *t >= target)
            .unwrap_or(600.0);
            let first = (e.timeline_offset / tick).floor() as i32;
            let last = ((e.timeline_offset + span) / tick).ceil() as i32;
            for i in first..=last {
                let t = i as f32 * tick;
                let xx = x(t);
                timeline_painter.line_segment(
                    [
                        egui::pos2(xx, all.top() + 22.0),
                        egui::pos2(xx, all.bottom()),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgb(34, 41, 51)),
                );
                timeline_painter.text(
                    egui::pos2(xx + 4.0, all.top() + 5.0),
                    egui::Align2::LEFT_TOP,
                    format!("{t:.2}"),
                    egui::FontId::monospace(10.0),
                    MUTED,
                );
            }
            let (range_start, range_end) = e.playback.bounds(e.project.duration);
            if e.playback.range.is_some() {
                timeline_painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(x(range_start), all.top() + 19.0),
                        egui::pos2(x(range_end), all.top() + 26.0),
                    ),
                    1.0,
                    Color32::from_rgb(50, 107, 112),
                );
            }
            let ids = e.selection_ids();
            for (row, o) in e.project.objects.iter().enumerate() {
                let y = all.top() + 30.0 + row as f32 * 38.0;
                let label = egui::Rect::from_min_size(
                    egui::pos2(all.left(), y),
                    egui::vec2(label_width - 5.0, 32.0),
                );
                let label_response =
                    ui.interact(label, ui.id().with(("track", o.id)), Sense::click());
                if label_response.clicked() {
                    choose = Some((o.id, ui.input(|i| i.modifiers.shift || i.modifiers.command)));
                }
                painter.text(
                    label.left_center() + egui::vec2(7.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    format!(
                        "{}{}",
                        if o.locked { "L " } else { "" },
                        o.name.chars().take(17).collect::<String>()
                    ),
                    egui::FontId::proportional(11.0),
                    if ids.contains(&o.id) { ACCENT } else { MUTED },
                );
                let clip = egui::Rect::from_min_max(
                    egui::pos2(x(o.clip.start), y),
                    egui::pos2(x(o.clip.start + o.clip.duration), y + 30.0),
                );
                if Some(o.id) == e.selected {
                    e.hits.clip = clip;
                }
                let response = ui.interact(
                    clip.intersect(time_rect),
                    ui.id().with(("clip", o.id)),
                    Sense::click_and_drag(),
                );
                let edge = egui::Rect::from_min_max(
                    clip.right_top() - egui::vec2(7.0, 0.0),
                    clip.right_bottom(),
                );
                let edge_response = ui.interact(
                    edge.intersect(time_rect),
                    ui.id().with(("resize", o.id)),
                    Sense::drag(),
                );
                if response.clicked() {
                    choose = Some((o.id, ui.input(|i| i.modifiers.shift || i.modifiers.command)));
                }
                if response.drag_started() && !o.locked {
                    let ids = if ids.contains(&o.id) {
                        ids.clone()
                    } else {
                        BTreeSet::from([o.id])
                    };
                    e.selected = Some(o.id);
                    e.selected_objects = ids.clone();
                    e.selected_keys.clear();
                    e.selected_key = None;
                    e.timeline_drag = Some(Drag::Clips {
                        before: e.project.clone(),
                        ids,
                    });
                }
                if response.dragged() {
                    movement = Some(snapped(response.drag_delta().x / px, e));
                }
                if edge_response.drag_started() && !o.locked {
                    e.timeline_drag = Some(Drag::Resize {
                        before: e.project.clone(),
                        id: o.id,
                        retime: ui.input(|i| i.modifiers.alt),
                    });
                }
                if edge_response.dragged() {
                    resize = Some(snapped(edge_response.drag_delta().x / px, e));
                }
                response.context_menu(|ui| {
                    if ui.button("Duplicar selección").clicked() {
                        duplicate = true;
                        ui.close();
                    }
                    if ui.button("Eliminar selección").clicked() {
                        remove = true;
                        ui.close();
                    }
                });
                timeline_painter.rect_filled(
                    clip,
                    4.0,
                    if o.locked || !o.enabled {
                        Color32::from_rgb(43, 45, 50)
                    } else if ids.contains(&o.id) {
                        Color32::from_rgb(106, 63, 43)
                    } else {
                        Color32::from_rgb(44, 62, 78)
                    },
                );
                timeline_painter.line_segment(
                    [
                        edge.center_top() + egui::vec2(0.0, 7.0),
                        edge.center_bottom() - egui::vec2(0.0, 7.0),
                    ],
                    Stroke::new(2.0_f32, MUTED),
                );
                for (index, key) in o.keyframes.iter().enumerate() {
                    let reference = (o.id, index);
                    let p = egui::pos2(x(o.clip.start + key.time), y + 15.0);
                    key_positions.push((reference, p));
                    let hit = egui::Rect::from_center_size(p, egui::vec2(14.0, 22.0))
                        .intersect(time_rect);
                    let r = ui.interact(
                        hit,
                        ui.id().with(("key", o.id, index)),
                        Sense::click_and_drag(),
                    );
                    if r.clicked() || r.drag_started() {
                        let additive = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                        if !additive && !e.selected_keys.contains(&reference) {
                            e.selected_keys.clear();
                        }
                        if r.clicked() && additive && e.selected_keys.contains(&reference) {
                            e.selected_keys.remove(&reference);
                        } else {
                            e.selected_keys.insert(reference);
                        }
                        e.selected_key = Some(reference);
                        e.selected = Some(o.id);
                        e.selected_objects.insert(o.id);
                    }
                    if r.clicked() {
                        e.playback.time = o.clip.start + key.time;
                        e.viewport_dirty = true;
                    }
                    if r.drag_started() && !o.locked {
                        e.timeline_drag = Some(Drag::Keys {
                            before: e.project.clone(),
                            keys: e.selected_keys.clone(),
                        });
                    }
                    if r.dragged() {
                        movement = Some(snapped(r.drag_delta().x / px, e));
                    }
                    let color = if e.selected_keys.contains(&reference) {
                        Color32::WHITE
                    } else {
                        ACCENT
                    };
                    timeline_painter.add(egui::Shape::convex_polygon(
                        vec![
                            p + egui::vec2(0.0, -6.0),
                            p + egui::vec2(5.0, 0.0),
                            p + egui::vec2(0.0, 6.0),
                            p + egui::vec2(-5.0, 0.0),
                        ],
                        color,
                        Stroke::NONE,
                    ));
                }
                for track in &o.property_tracks {
                    for key in &track.keys {
                        let p = egui::pos2(x(o.clip.start + key.time), y + 26.0);
                        timeline_painter.circle_filled(p, 2.0, Color32::from_rgb(90, 190, 200));
                    }
                }
            }
            if body.drag_started_by(egui::PointerButton::Primary)
                && e.timeline_drag.is_none()
                && let Some(p) = ui.input(|i| i.pointer.press_origin())
            {
                e.timeline_drag = Some(Drag::Marquee {
                    start: p,
                    additive: ui.input(|i| i.modifiers.shift || i.modifiers.command),
                });
            }
            if let Some(Drag::Marquee { start, additive }) = &e.timeline_drag
                && let Some(end) = body.interact_pointer_pos()
            {
                let r = egui::Rect::from_two_pos(*start, end);
                timeline_painter.rect_filled(r, 0.0, ACCENT.linear_multiply(0.1));
                timeline_painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0_f32, ACCENT),
                    egui::StrokeKind::Inside,
                );
                if body.drag_stopped() {
                    if !*additive {
                        e.selected_keys.clear();
                    }
                    for (reference, p) in &key_positions {
                        if r.contains(*p) {
                            e.selected_keys.insert(*reference);
                            e.selected_key = Some(*reference);
                        }
                    }
                }
            }
            let xx = x(e.playback.time);
            timeline_painter.line_segment(
                [egui::pos2(xx, all.top()), egui::pos2(xx, all.bottom())],
                Stroke::new(1.5_f32, ACCENT),
            );
            timeline_painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(xx - 5.0, all.top()),
                    egui::pos2(xx + 5.0, all.top()),
                    egui::pos2(xx, all.top() + 8.0),
                ],
                ACCENT,
                Stroke::NONE,
            ));
        });
    if let Some(delta) = movement
        && let Some(drag) = &e.timeline_drag
    {
        match drag {
            Drag::Clips { before, ids } => {
                editing::move_clips(&mut e.project, before, ids, delta);
            }
            Drag::Keys { before, keys } => {
                editing::move_keys(&mut e.project, before, keys, delta);
            }
            _ => {}
        }
    }
    if let Some(delta) = resize
        && let Some(Drag::Resize { before, id, retime }) = &e.timeline_drag
        && let Some(source) = before.objects.iter().find(|o| o.id == *id)
    {
        let mut next = source.clone();
        let minimum = if *retime {
            0.05
        } else {
            source
                .keyframes
                .last()
                .map_or(0.05, |k| k.time.max(0.05))
                .max(
                    source
                        .property_tracks
                        .iter()
                        .filter_map(|t| t.keys.last())
                        .map(|k| k.time)
                        .fold(0.05, f32::max),
                )
        };
        let duration =
            (source.clip.duration + delta).clamp(minimum, before.duration - source.clip.start);
        if *retime {
            editing::retime(&mut next, duration);
        } else {
            next.clip.duration = duration;
        }
        if let Some(o) = e.project.objects.iter_mut().find(|o| o.id == *id) {
            *o = next;
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        && let Some(drag) = e.timeline_drag.take()
    {
        match drag {
            Drag::Clips { before, .. }
            | Drag::Resize { before, .. }
            | Drag::Keys { before, .. } => e.project = before,
            _ => {}
        }
        e.viewport_dirty = true;
    }
    if !ui.input(|i| i.pointer.any_down()) {
        e.timeline_drag = None;
    }
    if let Some((id, add)) = choose {
        e.select(Some(id), add);
    }
    if remove {
        e.delete_selected();
    }
    if duplicate {
        e.duplicate();
    }
    if e.timeline_zoom > 1.0 {
        ui.add(
            egui::Slider::new(
                &mut e.timeline_offset,
                0.0..=(e.project.duration - span).max(0.0),
            )
            .show_value(false),
        );
    }
}
