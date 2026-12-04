use crate::app::{ACCENT, Editor, MUTED};
use eframe::egui::{self, Color32, PointerButton, Sense, Stroke};
use glam::{Quat, Vec2, Vec3};
use lava_core::{Project, animation, editing};
use lava_render::{Camera, camera::Projection, geometry};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
}
pub struct GizmoDrag {
    axis: usize,
    initial: Project,
    pivot: Vec3,
    world_axis: Vec3,
    direction: Vec2,
    pixels_per_unit: f32,
    tool: Tool,
}
fn screen(camera: &Camera, p: Vec3, rect: egui::Rect) -> Option<egui::Pos2> {
    camera
        .project(p, Vec2::new(rect.width(), rect.height()))
        .map(|p| rect.min + egui::vec2(p.x, p.y))
}

pub fn show(e: &mut Editor, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (axis, label) in [(2, "Frontal"), (0, "Lateral"), (1, "Superior")] {
            let button = ui.small_button(label);
            if axis == 1 {
                e.hits.top_view = button.rect;
            }
            if button.clicked() {
                e.camera.preset(axis, ui.input(|i| i.modifiers.ctrl));
                e.viewport_dirty = true;
            }
        }
        if ui
            .selectable_label(e.camera.projection == Projection::Orthographic, "Orto")
            .clicked()
        {
            e.camera.projection = if e.camera.projection == Projection::Orthographic {
                Projection::Perspective
            } else {
                Projection::Orthographic
            };
            e.viewport_dirty = true;
        }
        ui.checkbox(&mut e.local_axes, "Local");
        ui.checkbox(&mut e.show_paths, "Trayectorias");
        if ui.small_button("Ver todo").clicked() {
            e.frame_objects(true);
        }
    });
    let (rect, response) = ui.allocate_exact_size(
        ui.available_size().max(egui::vec2(1.0, 1.0)),
        Sense::click_and_drag(),
    );
    e.hits.viewport = rect;
    let size = Vec2::new(rect.width(), rect.height());
    let delta = ui.input(|i| i.pointer.delta());
    if response.dragged_by(PointerButton::Secondary) {
        e.camera.orbit(Vec2::new(delta.x, delta.y));
        e.viewport_dirty = true;
    }
    if response.dragged_by(PointerButton::Middle) {
        let factor = e.camera.height() / rect.height().max(1.0);
        e.camera.target += (-e.camera.right() * delta.x + e.camera.up() * delta.y) * factor;
        e.viewport_dirty = true;
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            e.camera.zoom(scroll);
            e.viewport_dirty = true;
        }
        if ui.input(|i| i.pointer.secondary_down()) {
            let motion = ui.input(|i| {
                let axis = |a, b| (i.key_down(a) as i32 - i.key_down(b) as i32) as f32;
                Vec3::new(
                    axis(egui::Key::D, egui::Key::A),
                    axis(egui::Key::Q, egui::Key::Z),
                    axis(egui::Key::W, egui::Key::S),
                )
            });
            if motion != Vec3::ZERO {
                let forward = (e.camera.target - e.camera.eye()).normalize();
                let speed = if ui.input(|i| i.modifiers.shift) {
                    3.0
                } else {
                    1.0
                };
                e.camera.target +=
                    (e.camera.right() * motion.x + Vec3::Y * motion.y + forward * motion.z)
                        * ui.input(|i| i.stable_dt).min(0.1)
                        * e.camera.distance.max(4.0)
                        * speed;
                e.viewport_dirty = true;
                ui.ctx().request_repaint();
            }
        }
    }
    let ids = e.selection_ids();
    let pivot = editing::selected_center(&e.project, &ids, e.playback.time);
    let rotation = if e.local_axes {
        e.project
            .objects
            .iter()
            .find(|o| Some(o.id) == e.selected)
            .map(|o| animation::evaluate(o, e.playback.time).quaternion())
            .unwrap_or(Quat::IDENTITY)
    } else {
        Quat::IDENTITY
    };
    let mut axes = vec![];
    if e.tool != Tool::Select
        && let Some(pivot) = pivot
        && let Some(center) = screen(&e.camera, pivot, rect)
    {
        let length = e.camera.distance * 0.12;
        for axis in 0..3 {
            let mut world_axis = Vec3::ZERO;
            world_axis[axis] = 1.0;
            world_axis = rotation * world_axis;
            if let Some(end) = screen(&e.camera, pivot + world_axis * length, rect) {
                axes.push((axis, center, end, length, world_axis));
            }
        }
    }
    if response.drag_started_by(PointerButton::Primary)
        && let Some(pointer) = ui.input(|i| i.pointer.press_origin())
    {
        let hit = axes
            .iter()
            .filter_map(|(axis, start, end, length, world)| {
                let d = segment_distance(pointer, *start, *end);
                (d < 10.0).then_some((d, *axis, *start, *end, *length, *world))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let center_hit = e.tool == Tool::Move
            && pivot
                .and_then(|p| screen(&e.camera, p, rect))
                .is_some_and(|p| p.distance(pointer) < 8.0);
        if let Some(pivot) = pivot
            && center_hit
        {
            e.gizmo = Some(GizmoDrag {
                axis: 3,
                initial: e.project.clone(),
                pivot,
                world_axis: Vec3::ZERO,
                direction: Vec2::ZERO,
                pixels_per_unit: rect.height() / e.camera.height(),
                tool: e.tool,
            });
        } else if let (Some((_, axis, start, end, length, world_axis)), Some(pivot)) = (hit, pivot)
        {
            let direction = Vec2::new(end.x - start.x, end.y - start.y);
            if direction.length() > 1.0 {
                e.gizmo = Some(GizmoDrag {
                    axis,
                    initial: e.project.clone(),
                    pivot,
                    world_axis,
                    direction: direction.normalize(),
                    pixels_per_unit: (direction.length() / length).max(0.01),
                    tool: e.tool,
                });
            }
        } else {
            e.box_select = Some(pointer);
        }
    }
    if response.dragged_by(PointerButton::Primary)
        && let Some(drag) = &e.gizmo
    {
        let delta = response.drag_delta();
        let precision = if ui.input(|i| i.modifiers.shift) {
            0.1
        } else {
            1.0
        };
        let projected = Vec2::new(delta.x, delta.y).dot(drag.direction) * precision;
        let snap = e.snap && !ui.input(|i| i.modifiers.ctrl);
        let mut translation = Vec3::ZERO;
        let mut rotate = Quat::IDENTITY;
        let mut scale = Vec3::ONE;
        match drag.tool {
            Tool::Move => {
                if drag.axis == 3 {
                    translation = (e.camera.right() * delta.x - e.camera.up() * delta.y)
                        * precision
                        / drag.pixels_per_unit;
                    if snap {
                        translation = (translation / e.grid_step).round() * e.grid_step;
                    }
                } else {
                    let initial = drag.pivot.dot(drag.world_axis);
                    let raw = initial + projected / drag.pixels_per_unit;
                    let value = if snap {
                        (raw / e.grid_step).round() * e.grid_step
                    } else {
                        raw
                    };
                    translation = drag.world_axis * (value - initial);
                }
            }
            Tool::Rotate => {
                let angle = projected * 0.8;
                let angle = if snap {
                    (angle / 15.0).round() * 15.0
                } else {
                    angle
                };
                rotate = Quat::from_axis_angle(drag.world_axis, angle.to_radians());
            }
            Tool::Scale => {
                let factor = 1.0 + projected * 0.01;
                scale[drag.axis] = (if snap {
                    (factor * 10.0).round() / 10.0
                } else {
                    factor
                })
                .clamp(0.01, 100.0);
            }
            Tool::Select => {}
        }
        editing::transform_objects(
            &mut e.project,
            &drag.initial,
            &ids,
            e.playback.time,
            editing::TransformDelta {
                pivot: drag.pivot,
                translation,
                rotation: rotate,
                scale,
            },
        );
        e.viewport_dirty = true;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        if let Some(drag) = e.gizmo.take() {
            e.project = drag.initial;
            e.viewport_dirty = true;
        }
        e.box_select = None;
    }
    if response.drag_stopped_by(PointerButton::Primary) {
        if let Some(start) = e.box_select.take()
            && let Some(end) = response.interact_pointer_pos()
        {
            let bounds = egui::Rect::from_two_pos(start, end);
            let additive = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            if !additive {
                e.select(None, false);
            }
            let selected: Vec<_> = e
                .project
                .objects
                .iter()
                .filter(|o| o.enabled)
                .filter(|o| {
                    screen(
                        &e.camera,
                        animation::evaluate(o, e.playback.time).position,
                        rect,
                    )
                    .is_some_and(|p| bounds.contains(p))
                })
                .map(|o| o.id)
                .collect();
            for id in selected {
                e.selected_objects.insert(id);
                e.selected = Some(id);
            }
            e.viewport_dirty = true;
        }
        e.gizmo = None;
    }
    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let mut hit: Option<(f32, f32, u64)> = None;
        for o in e.project.objects.iter().filter(|o| o.enabled) {
            let center = screen(
                &e.camera,
                animation::evaluate(o, e.playback.time).position,
                rect,
            );
            let mut distance =
                center.map_or(f32::INFINITY, |p| (p.distance(pointer) - 10.0).max(0.0));
            geometry::wire_segments(o, e.playback.time, |a, b| {
                if let (Some(a), Some(b)) = (screen(&e.camera, a, rect), screen(&e.camera, b, rect))
                {
                    distance = distance.min(segment_distance(pointer, a, b));
                }
            });
            let depth = animation::evaluate(o, e.playback.time)
                .position
                .distance_squared(e.camera.eye());
            if distance < 8.0
                && hit.is_none_or(|(d, z, _)| {
                    distance < d - 0.1 || (distance - d).abs() < 0.1 && depth < z
                })
            {
                hit = Some((distance, depth, o.id));
            }
        }
        e.select(
            hit.map(|(_, _, id)| id),
            ui.input(|i| i.modifiers.shift || i.modifiers.command),
        );
    }
    if response.secondary_clicked()
        && ui.input(|i| i.modifiers.shift)
        && let Some(p) = response.interact_pointer_pos()
    {
        let local = p - rect.min;
        let (a, d) = e.camera.ray(Vec2::new(local.x, local.y), size);
        if d.y.abs() > 0.0001 {
            let distance = -a.y / d.y;
            if distance > 0.0 {
                let p = a + d * distance;
                e.cursor = if e.snap {
                    (p / e.grid_step).round() * e.grid_step
                } else {
                    p
                };
            }
        }
    }
    if !ui.input(|i| i.modifiers.shift) {
        response.context_menu(|ui| {
            if ui.button("Encuadrar selección").clicked() {
                e.focus();
                ui.close();
            }
            if ui.button("Encuadrar todo").clicked() {
                e.frame_objects(true);
                ui.close();
            }
            if ui.button("Duplicar").clicked() {
                e.duplicate();
                ui.close();
            }
            if ui.button("Alinear con el suelo").clicked() {
                e.ground();
                ui.close();
            }
            if ui.button("Cursor a la selección").clicked() {
                if let Some(p) = pivot {
                    e.cursor = p;
                }
                ui.close();
            }
            if ui.button("Eliminar").clicked() {
                e.delete_selected();
                ui.close();
            }
        });
    }
    let ppp = ui.ctx().pixels_per_point();
    if e.renderer.resize(
        &e.gpu.device,
        [(rect.width() * ppp) as u32, (rect.height() * ppp) as u32],
    ) {
        e.gpu
            .renderer
            .write()
            .update_egui_texture_from_wgpu_texture(
                &e.gpu.device,
                &e.renderer.view,
                eframe::egui_wgpu::wgpu::FilterMode::Linear,
                e.texture,
            );
        e.viewport_dirty = true;
    }
    if e.viewport_dirty {
        let selected = e.selection_ids();
        e.renderer.render(
            &e.gpu.device,
            &e.gpu.queue,
            &e.project,
            &e.camera,
            e.playback.time,
            &selected,
        );
        e.viewport_dirty = false;
    }
    let painter = ui.painter().with_clip_rect(rect);
    painter.image(
        e.texture,
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    for o in e.project.objects.iter().filter(|o| o.enabled) {
        if let Some(p) = screen(
            &e.camera,
            animation::evaluate(o, e.playback.time).position,
            rect,
        ) {
            let color = if ids.contains(&o.id) { ACCENT } else { MUTED };
            painter.circle_stroke(p, 5.0, Stroke::new(1.5_f32, color));
            painter.text(
                p + egui::vec2(10.0, -14.0),
                egui::Align2::LEFT_CENTER,
                &o.name,
                egui::FontId::proportional(11.0),
                color,
            );
        }
        if e.show_paths && ids.contains(&o.id) && o.keyframes.len() > 1 {
            let mut previous = None;
            for i in 0..=64 {
                let t = o.clip.start + o.clip.duration * i as f32 / 64.0;
                if let Some(p) = screen(&e.camera, animation::evaluate(o, t).position, rect) {
                    if let Some(a) = previous {
                        painter.line_segment(
                            [a, p],
                            Stroke::new(1.0_f32, Color32::from_rgb(100, 170, 190)),
                        );
                    }
                    previous = Some(p);
                }
            }
            for k in &o.keyframes {
                if let Some(p) = screen(&e.camera, k.transform.position, rect) {
                    painter.circle_filled(p, 3.0, Color32::LIGHT_BLUE);
                }
            }
        }
    }
    for (axis, start, end, _, _) in axes {
        let color = [
            Color32::from_rgb(237, 105, 116),
            Color32::from_rgb(115, 217, 151),
            Color32::from_rgb(107, 156, 245),
        ][axis];
        painter.line_segment([start, end], Stroke::new(2.5_f32, color));
        match e.tool {
            Tool::Move => painter.circle_filled(end, 4.0, color),
            Tool::Rotate => painter.circle_stroke(end, 7.0, Stroke::new(2.0_f32, color)),
            Tool::Scale => painter.rect_filled(
                egui::Rect::from_center_size(end, egui::vec2(8.0, 8.0)),
                1.0,
                color,
            ),
            Tool::Select => continue,
        };
        painter.text(
            end + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_CENTER,
            ["X", "Y", "Z"][axis],
            egui::FontId::proportional(12.0),
            color,
        );
    }
    if e.tool == Tool::Move
        && let Some(center) = pivot.and_then(|p| screen(&e.camera, p, rect))
    {
        painter.rect_stroke(
            egui::Rect::from_center_size(center, egui::vec2(10.0, 10.0)),
            1.0,
            Stroke::new(1.5_f32, Color32::WHITE),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(p) = screen(&e.camera, e.cursor, rect) {
        let c = Color32::from_rgb(90, 200, 190);
        painter.line_segment(
            [p - egui::vec2(6.0, 0.0), p + egui::vec2(6.0, 0.0)],
            Stroke::new(1.0_f32, c),
        );
        painter.line_segment(
            [p - egui::vec2(0.0, 6.0), p + egui::vec2(0.0, 6.0)],
            Stroke::new(1.0_f32, c),
        );
    }
    if let Some(start) = e.box_select
        && let Some(end) = response.interact_pointer_pos()
    {
        let r = egui::Rect::from_two_pos(start, end);
        painter.rect_filled(r, 0.0, ACCENT.linear_multiply(0.12));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.0_f32, ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(rect.left_bottom()+egui::vec2(12.0,-12.0),egui::Align2::LEFT_BOTTOM,format!("{} · {} seleccionados · {:.2} s   |   Shift precisión · Ctrl sin ajuste · Esc cancelar",if e.camera.projection==Projection::Perspective{"Perspectiva"}else{"Ortográfica"},ids.len(),e.playback.time),egui::FontId::monospace(10.0),MUTED);
}
pub fn segment_distance(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let v = b - a;
    let t = ((p - a).dot(v) / v.length_sq().max(0.001)).clamp(0.0, 1.0);
    p.distance(a + v * t)
}
