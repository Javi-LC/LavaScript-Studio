//! Deterministic input harness for the real native UI (`--interaction-test`).
use crate::app::Editor;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use glam::Vec2;

pub struct HitTargets {
    pub viewport: Rect,
    pub ruler: Rect,
    pub key_button: Rect,
    pub clip: Rect,
    pub curves_button: Rect,
    pub property_key: Rect,
    pub curve_plot: Rect,
    pub curve_first_key: Rect,
    pub top_view: Rect,
    pointer: Pos2,
}
impl Default for HitTargets {
    fn default() -> Self {
        Self {
            viewport: Rect::NOTHING,
            ruler: Rect::NOTHING,
            key_button: Rect::NOTHING,
            clip: Rect::NOTHING,
            curves_button: Rect::NOTHING,
            property_key: Rect::NOTHING,
            curve_plot: Rect::NOTHING,
            curve_first_key: Rect::NOTHING,
            top_view: Rect::NOTHING,
            pointer: Pos2::ZERO,
        }
    }
}
fn key(input: &mut egui::RawInput, k: Key, pressed: bool, modifiers: Modifiers) {
    input.modifiers = modifiers;
    input.events.push(Event::Key {
        key: k,
        physical_key: Some(k),
        pressed,
        repeat: false,
        modifiers,
    });
}
fn pointer(
    e: &mut Editor,
    input: &mut egui::RawInput,
    p: Pos2,
    button: Option<bool>,
    secondary: bool,
) {
    e.hits.pointer = p;
    input.events.push(Event::PointerMoved(p));
    if let Some(pressed) = button {
        input.events.push(Event::PointerButton {
            pos: p,
            button: if secondary {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            },
            pressed,
            modifiers: input.modifiers,
        });
    }
}
fn gizmo(e: &Editor, axis: usize) -> (Pos2, egui::Vec2) {
    let t = lava_core::animation::evaluate(&e.project.objects[0], e.playback.time);
    let size = Vec2::new(e.hits.viewport.width(), e.hits.viewport.height());
    let a = e.camera.project(t.position, size).unwrap();
    let mut p = t.position;
    p[axis] += e.camera.distance * 0.12;
    let b = e.camera.project(p, size).unwrap();
    let d = (b - a).normalize();
    (
        e.hits.viewport.min + egui::vec2(a.x, a.y) + egui::vec2(b.x - a.x, b.y - a.y) * 0.7,
        egui::vec2(d.x, d.y),
    )
}
pub fn inject(frame: u32, e: &mut Editor, input: &mut egui::RawInput) {
    // Keep timing deterministic even when the desktop compositor runs faster than vsync.
    input.time = Some(frame as f64 / 60.0);
    input.focused = true;
    match frame {
        8 => {
            let (p, _) = gizmo(e, 0);
            pointer(e, input, p, None, false);
        }
        9 => pointer(e, input, e.hits.pointer, Some(true), false),
        10 => {
            let (_, d) = gizmo(e, 0);
            pointer(e, input, e.hits.pointer + d * 80.0, None, false);
        }
        11 => pointer(e, input, e.hits.pointer, Some(false), false),
        13 => {
            assert!(e.dirty, "edits mark the document dirty");
            assert!(
                e.project.objects[0].transform.position.x > 0.5,
                "gizmo move"
            );
            key(input, Key::Z, true, Modifiers::CTRL);
        }
        14 => key(input, Key::Z, false, Modifiers::CTRL),
        16 => {
            assert!(!e.dirty, "undo to saved state clears dirty status");
            assert_eq!(
                e.project.objects[0].transform.position.x, 0.0,
                "undo gesture"
            );
            key(input, Key::Y, true, Modifiers::CTRL);
        }
        17 => key(input, Key::Y, false, Modifiers::CTRL),
        19 => {
            assert!(
                e.project.objects[0].transform.position.x > 0.5,
                "redo gesture"
            );
            let p = e.hits.ruler.left_center() + egui::vec2(1.0, 0.0);
            pointer(e, input, p, Some(true), false);
        }
        20 => pointer(e, input, e.hits.pointer, Some(false), false),
        22 => {
            pointer(e, input, e.hits.key_button.center(), Some(true), false);
        }
        23 => pointer(e, input, e.hits.pointer, Some(false), false),
        25 => {
            assert_eq!(e.project.objects[0].keyframes.len(), 1, "add key button");
            let p = e.hits.ruler.left_center() + egui::vec2(e.hits.ruler.width() / 4.0, 0.0);
            pointer(e, input, p, Some(true), false);
        }
        26 => pointer(e, input, e.hits.pointer, Some(false), false),
        28 => {
            assert!((e.playback.time - 3.0).abs() < 0.1, "scrub ruler");
            let (p, _) = gizmo(e, 1);
            pointer(e, input, p, None, false);
        }
        29 => pointer(e, input, e.hits.pointer, Some(true), false),
        30 => {
            let (_, d) = gizmo(e, 1);
            pointer(e, input, e.hits.pointer + d * 60.0, None, false);
        }
        31 => pointer(e, input, e.hits.pointer, Some(false), false),
        33 => {
            assert_eq!(e.project.objects[0].keyframes.len(), 2, "auto key gizmo");
            let p = e.hits.clip.right_center() - egui::vec2(3.0, 0.0);
            pointer(e, input, p, None, false);
        }
        34 => pointer(e, input, e.hits.pointer, Some(true), false),
        35 => pointer(
            e,
            input,
            e.hits.pointer - egui::vec2(e.hits.ruler.width() / 3.0, 0.0),
            None,
            false,
        ),
        36 => pointer(e, input, e.hits.pointer, Some(false), false),
        38 => {
            assert!(
                (e.project.objects[0].clip.duration - 8.0).abs() < 0.2,
                "clip resize"
            );
            pointer(e, input, e.hits.clip.center(), None, false);
        }
        39 => pointer(e, input, e.hits.pointer, Some(true), false),
        40 => pointer(
            e,
            input,
            e.hits.pointer + egui::vec2(e.hits.ruler.width() / 12.0, 0.0),
            None,
            false,
        ),
        41 => pointer(e, input, e.hits.pointer, Some(false), false),
        43 => {
            assert!(
                (e.project.objects[0].clip.start - 1.0).abs() < 0.2,
                "clip drag"
            );
            pointer(e, input, e.hits.viewport.center(), None, true);
        }
        44 => pointer(e, input, e.hits.pointer, Some(true), true),
        45 => pointer(
            e,
            input,
            e.hits.pointer + egui::vec2(80.0, 15.0),
            None,
            true,
        ),
        46 => pointer(e, input, e.hits.pointer, Some(false), true),
        48 => {
            assert!((e.camera.yaw - 0.7).abs() > 0.2, "camera orbit");
            key(input, Key::Space, true, Modifiers::NONE);
        }
        49 => key(input, Key::Space, false, Modifiers::NONE),
        60 => {
            assert!(
                e.playback.playing && e.playback.time > 3.1,
                "local playback advances"
            );
            key(input, Key::Space, true, Modifiers::NONE);
        }
        61 => key(input, Key::Space, false, Modifiers::NONE),
        63 => {
            assert!(!e.playback.playing, "pause local playback");
            e.project.validate().unwrap();
        }
        65 => key(input, Key::E, true, Modifiers::NONE),
        66 => key(input, Key::E, false, Modifiers::NONE),
        67 => {
            let (p, _) = gizmo(e, 0);
            pointer(e, input, p, None, false);
        }
        68 => pointer(e, input, e.hits.pointer, Some(true), false),
        69 => {
            let (_, d) = gizmo(e, 0);
            pointer(e, input, e.hits.pointer + d * 60.0, None, false);
        }
        70 => pointer(e, input, e.hits.pointer, Some(false), false),
        72 => {
            assert!(
                e.project.objects[0].transform.rotation.x.abs() > 15.0,
                "rotation gizmo"
            );
        }
        73 => key(input, Key::R, true, Modifiers::NONE),
        74 => key(input, Key::R, false, Modifiers::NONE),
        76 => {
            let (p, _) = gizmo(e, 2);
            pointer(e, input, p, None, false);
        }
        77 => pointer(e, input, e.hits.pointer, Some(true), false),
        78 => {
            let (_, d) = gizmo(e, 2);
            pointer(e, input, e.hits.pointer + d * 50.0, None, false);
        }
        79 => pointer(e, input, e.hits.pointer, Some(false), false),
        81 => assert!(e.project.objects[0].transform.scale.z > 1.2, "scale gizmo"),
        82 => {
            let px = e.hits.ruler.width() / e.project.duration;
            let p = e.hits.clip.left_center()
                + egui::vec2(e.project.objects[0].keyframes[0].time * px, 0.0);
            pointer(e, input, p, None, false);
        }
        83 => pointer(e, input, e.hits.pointer, Some(true), false),
        84 => pointer(
            e,
            input,
            e.hits.pointer + egui::vec2(e.hits.ruler.width() / e.project.duration, 0.0),
            None,
            false,
        ),
        85 => pointer(e, input, e.hits.pointer, Some(false), false),
        87 => {
            assert!(
                e.project.objects[0].keyframes[0].time > 0.8,
                "keyframe drag"
            );
            e.project.validate().unwrap();
        }
        _ => {}
    }
    // Ensure all transformed positions stay finite throughout the full interaction sequence.
    assert!(e.project.objects[0].transform.position.is_finite());
}

fn group_gizmo(e: &Editor, axis: usize) -> (Pos2, egui::Vec2) {
    let pivot =
        lava_core::editing::selected_center(&e.project, &e.selection_ids(), e.playback.time)
            .unwrap();
    let size = Vec2::new(e.hits.viewport.width(), e.hits.viewport.height());
    let a = e.camera.project(pivot, size).unwrap();
    let mut p = pivot;
    p[axis] += e.camera.distance * 0.12;
    let b = e.camera.project(p, size).unwrap();
    let d = (b - a).normalize();
    (
        e.hits.viewport.min + egui::vec2(a.x, a.y) + egui::vec2(b.x - a.x, b.y - a.y) * 0.7,
        egui::vec2(d.x, d.y),
    )
}
/// Extended workflow on top of the original 0.1 input regression. No Minecraft connection.
pub fn inject_local(frame: u32, e: &mut Editor, input: &mut egui::RawInput) {
    input.time = Some(frame as f64 / 60.0 + if frame >= 140 { 1.0 } else { 0.0 });
    input.focused = true;
    match frame {
        106 => key(input, Key::D, true, Modifiers::CTRL),
        107 => key(input, Key::D, false, Modifiers::CTRL),
        109 => {
            assert_eq!(e.project.objects.len(), 2, "duplicate shortcut");
            assert_eq!(e.selected, Some(2));
            key(input, Key::A, true, Modifiers::CTRL);
        }
        110 => key(input, Key::A, false, Modifiers::CTRL),
        112 => {
            assert_eq!(e.selection_ids().len(), 2, "select all");
            let text = serde_json::to_string(
                &serde_json::json!({"schema":"lavascript.objects.v2","objects":e.project.objects}),
            )
            .unwrap();
            input.events.push(Event::Paste(text));
        }
        114 => {
            assert_eq!(e.project.objects.len(), 4, "paste event");
            e.project.validate().unwrap();
            key(input, Key::Z, true, Modifiers::CTRL);
        }
        115 => key(input, Key::Z, false, Modifiers::CTRL),
        117 => {
            assert_eq!(e.project.objects.len(), 2, "undo paste");
            key(input, Key::A, true, Modifiers::CTRL);
        }
        118 => key(input, Key::A, false, Modifiers::CTRL),
        120 => {
            e.tool = crate::viewport::Tool::Move;
            let (p, _) = group_gizmo(e, 0);
            pointer(e, input, p, None, false);
        }
        121 => pointer(e, input, e.hits.pointer, Some(true), false),
        122 => {
            let (_, d) = group_gizmo(e, 0);
            pointer(e, input, e.hits.pointer + d * 60.0, None, false);
        }
        123 => pointer(e, input, e.hits.pointer, Some(false), false),
        125 => {
            let a = lava_core::animation::evaluate(&e.project.objects[0], e.playback.time);
            let b = lava_core::animation::evaluate(&e.project.objects[1], e.playback.time);
            assert!(
                (b.position.x - a.position.x - 1.0).abs() < 0.01,
                "group transform preserves separation"
            );
            assert!(a.position.x > 3.5, "group moved");
            pointer(e, input, e.hits.top_view.center(), Some(true), false);
        }
        126 => pointer(e, input, e.hits.pointer, Some(false), false),
        128 => {
            assert_eq!(
                e.camera.projection,
                lava_render::camera::Projection::Orthographic
            );
            key(input, Key::B, true, Modifiers::NONE);
        }
        129 => key(input, Key::B, false, Modifiers::NONE),
        130 => {
            let size = Vec2::new(e.hits.viewport.width(), e.hits.viewport.height());
            let other =
                lava_core::animation::evaluate(&e.project.objects[1], e.playback.time).position;
            let other = e.camera.project(other, size).unwrap();
            let mut best = None;
            lava_render::geometry::wire_segments(&e.project.objects[0], e.playback.time, |a, _| {
                if let Some(p) = e.camera.project(a, size) {
                    let score = p.distance_squared(other);
                    if best.is_none_or(|(s, _)| score > s) {
                        best = Some((score, p));
                    }
                }
            });
            let (_, p) = best.unwrap();
            pointer(
                e,
                input,
                e.hits.viewport.min + egui::vec2(p.x, p.y),
                None,
                false,
            );
        }
        131 => pointer(e, input, e.hits.pointer, Some(true), false),
        132 => pointer(e, input, e.hits.pointer, Some(false), false),
        134 => {
            assert_eq!(e.selected, Some(1), "pick guide geometry beyond center");
            assert_eq!(e.selection_ids().len(), 1);
            pointer(e, input, e.hits.property_key.center(), Some(true), false);
        }
        135 => pointer(e, input, e.hits.pointer, Some(false), false),
        137 => {
            assert_eq!(
                e.project.objects[0].property_tracks.len(),
                1,
                "inspector property key"
            );
            key(input, Key::F7, true, Modifiers::NONE);
        }
        138 => key(input, Key::F7, false, Modifiers::NONE),
        141 => {
            assert!(e.hits.curve_plot.is_positive(), "curve panel visible");
            let p = e.hits.curve_plot.min + e.hits.curve_plot.size() * egui::vec2(0.75, 0.25);
            pointer(e, input, p, None, false);
        }
        142 => pointer(e, input, e.hits.pointer, Some(true), false),
        143 => pointer(e, input, e.hits.pointer, Some(false), false),
        144 => pointer(e, input, e.hits.pointer, Some(true), false),
        145 => pointer(e, input, e.hits.pointer, Some(false), false),
        147 => {
            assert_eq!(
                e.project.objects[0].property_tracks[0].keys.len(),
                2,
                "double-click creates curve key: status={} selected={:?}",
                e.status,
                e.selected
            );
            pointer(e, input, e.hits.curve_first_key.center(), None, false);
        }
        148 => pointer(e, input, e.hits.pointer, Some(true), false),
        149 => pointer(
            e,
            input,
            e.hits.pointer - egui::vec2(0.0, 25.0),
            None,
            false,
        ),
        150 => pointer(e, input, e.hits.pointer, Some(false), false),
        153 => {
            assert!(
                e.project.objects[0].property_tracks[0].keys[0].value > 2.02,
                "drag edits curve value"
            );
            key(input, Key::Z, true, Modifiers::CTRL);
        }
        154 => key(input, Key::Z, false, Modifiers::CTRL),
        156 => {
            assert!(
                (e.project.objects[0].property_tracks[0].keys[0].value - 2.0).abs() < 0.001,
                "undo scalar curve gesture"
            );
            key(input, Key::Y, true, Modifiers::CTRL);
        }
        157 => key(input, Key::Y, false, Modifiers::CTRL),
        160 => {
            assert!(
                e.project.objects[0].property_tracks[0].keys[0].value > 2.02,
                "redo scalar curve gesture"
            );
            e.project.validate().unwrap();
            let path = std::path::Path::new("captures/local-regression.lava");
            std::fs::create_dir_all("captures").unwrap();
            e.project.save(path).unwrap();
            assert_eq!(lava_core::Project::load(path).unwrap(), e.project);
            println!(
                "LOCAL_WORKFLOW_OK duplicate, multi-select, paste, grouped gizmo, orthographic view, guide picking, scalar curve, undo/redo, project roundtrip"
            );
        }
        165 => key(input, Key::F6, true, Modifiers::NONE),
        166 => key(input, Key::F6, false, Modifiers::NONE),
        167 => {
            let o = &e.project.objects[0];
            let p = e.hits.clip.left_center()
                + egui::vec2(
                    o.keyframes[0].time / o.clip.duration * e.hits.clip.width(),
                    0.0,
                );
            pointer(e, input, p, None, false);
        }
        168 => pointer(e, input, e.hits.pointer, Some(true), false),
        169 => pointer(e, input, e.hits.pointer, Some(false), false),
        170 => {
            let o = &e.project.objects[0];
            let p = e.hits.clip.left_center()
                + egui::vec2(
                    o.keyframes[1].time / o.clip.duration * e.hits.clip.width(),
                    0.0,
                );
            input.modifiers = Modifiers::SHIFT;
            pointer(e, input, p, None, false);
        }
        171 => {
            input.modifiers = Modifiers::SHIFT;
            pointer(e, input, e.hits.pointer, Some(true), false);
        }
        172 => {
            input.modifiers = Modifiers::SHIFT;
            pointer(e, input, e.hits.pointer, Some(false), false);
        }
        174 => {
            assert_eq!(e.selected_keys.len(), 2, "multi-key selection");
            let o = &e.project.objects[0];
            let p = e.hits.clip.left_center()
                + egui::vec2(
                    o.keyframes[0].time / o.clip.duration * e.hits.clip.width(),
                    0.0,
                );
            pointer(e, input, p, None, false);
        }
        175 => pointer(e, input, e.hits.pointer, Some(true), false),
        176 => pointer(
            e,
            input,
            e.hits.pointer + egui::vec2(e.hits.ruler.width() / e.project.duration * 0.5, 0.0),
            None,
            false,
        ),
        177 => pointer(e, input, e.hits.pointer, Some(false), false),
        179 => {
            assert_eq!(e.selected_keys.len(), 2);
            assert!(
                e.project.objects[0].keyframes[0].time > 1.4,
                "multi-key drag"
            );
            key(input, Key::A, true, Modifiers::CTRL);
        }
        180 => key(input, Key::A, false, Modifiers::CTRL),
        182 => pointer(e, input, e.hits.clip.center(), None, false),
        183 => pointer(e, input, e.hits.pointer, Some(true), false),
        184 => pointer(
            e,
            input,
            e.hits.pointer + egui::vec2(e.hits.ruler.width() / e.project.duration, 0.0),
            None,
            false,
        ),
        185 => pointer(e, input, e.hits.pointer, Some(false), false),
        188 => {
            assert!(
                (e.project.objects[0].clip.start - 2.0).abs() < 0.05,
                "multi-clip drag first"
            );
            assert!(
                (e.project.objects[1].clip.start - 2.0).abs() < 0.05,
                "multi-clip drag second"
            );
            let p = e.hits.ruler.center();
            pointer(e, input, p, None, false);
            input.modifiers = Modifiers::CTRL;
            input.events.push(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 120.0),
                modifiers: Modifiers::CTRL,
            });
        }
        193 => {
            assert!(e.timeline_zoom > 1.2, "cursor zoom timeline");
            e.project.validate().unwrap();
            println!(
                "TIMELINE_WORKFLOW_OK multiple key selection, rigid key drag, grouped clip drag, anchored zoom"
            );
        }
        _ => {}
    }
}
