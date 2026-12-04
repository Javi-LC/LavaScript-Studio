mod commands;
mod scene_ui;
use crate::{network::Connection, viewport::Tool};
use eframe::{
    egui::{self, Color32, RichText},
    egui_wgpu,
};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use glam::Vec3;
use lava_core::{
    Interpolation, Project, SceneObject, Shape,
    animation::{self, Playback},
    history::History,
};
use lava_protocol::{ClientMessage, Envelope, ServerMessage, TransportAction};
use lava_render::{Camera, Renderer};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

pub const ACCENT: Color32 = Color32::from_rgb(255, 142, 77);
pub const MUTED: Color32 = Color32::from_rgb(139, 151, 169);

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Panel {
    Viewport,
    Objects,
    Inspector,
    Timeline,
    Connection,
    Curves,
}

fn layout() -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Viewport]);
    let [center, _] =
        dock.main_surface_mut()
            .split_left(NodeIndex::root(), 0.18, vec![Panel::Objects]);
    let [center, _] = dock.main_surface_mut().split_right(
        center,
        0.76,
        vec![Panel::Inspector, Panel::Connection],
    );
    dock.main_surface_mut()
        .split_below(center, 0.70, vec![Panel::Timeline, Panel::Curves]);
    dock
}

pub struct Studio {
    interaction: bool,
    local_test: bool,
    fabric_test: u8,
    pub editor: Editor,
    dock: DockState<Panel>,
    started: Instant,
    frames: u32,
    smoke: bool,
}

enum FileResult {
    Loaded(PathBuf, Project),
    Saved(PathBuf, Project),
    Cancelled,
    Error(String),
}

pub struct Editor {
    pub hits: crate::interaction::HitTargets,
    pub project: Project,
    saved: Project,
    pub dirty: bool,
    path: Option<PathBuf>,
    history: History,
    gesture: Option<Project>,
    suppress_history: bool,
    pub selected: Option<u64>,
    pub selected_objects: std::collections::BTreeSet<u64>,
    pub selected_keys: std::collections::BTreeSet<(u64, usize)>,
    pub clipboard: Vec<SceneObject>,
    pub cursor: Vec3,
    pub local_axes: bool,
    pub show_paths: bool,
    pub box_select: Option<egui::Pos2>,
    pub timeline_offset: f32,
    pub timeline_fps: u32,
    pub timeline_drag: Option<crate::timeline::Drag>,
    pub curve_property: lava_core::curves::Property,
    pub curve_key: Option<usize>,
    pub curve_view: Option<(f32, f32)>,
    pub playback: Playback,
    pub camera: Camera,
    pub tool: Tool,
    pub snap: bool,
    pub grid_step: f32,
    pub gpu: egui_wgpu::RenderState,
    pub renderer: Renderer,
    pub texture: egui::TextureId,
    pub gizmo: Option<crate::viewport::GizmoDrag>,
    pub viewport_dirty: bool,
    pub status: String,
    pub timeline_zoom: f32,
    pub selected_key: Option<(u64, usize)>,
    endpoint: String,
    token: String,
    connection: Option<Connection>,
    ready: bool,
    revision: u64,
    request_id: u64,
    synced: Option<Project>,
    pending: Option<(u64, Project, Instant)>,
    changed_at: Instant,
    remote_playing: bool,
    remote_time: f32,
    remote_samples: u64,
    remote_packets: u64,
    origin: Vec3,
    dimension: String,
    server_info: String,
    file_rx: Option<mpsc::Receiver<FileResult>>,
    confirm: Option<Destructive>,
    fps: f32,
}

#[derive(Clone, Copy)]
enum Destructive {
    New,
    Open,
    Close,
}

impl Studio {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(23, 27, 34);
        style.visuals.window_fill = Color32::from_rgb(27, 32, 40);
        style.visuals.extreme_bg_color = Color32::from_rgb(16, 20, 26);
        style.visuals.selection.bg_fill = Color32::from_rgb(91, 54, 38);
        style.visuals.selection.stroke.color = ACCENT;
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(110, 64, 42);
        style.visuals.widgets.active.fg_stroke.color = ACCENT;
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 56, 68);
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        ctx.set_style(style);
        let gpu = cc
            .wgpu_render_state
            .clone()
            .expect("wgpu renderer required");
        let renderer = Renderer::new(&gpu.device);
        let texture = gpu.renderer.write().register_native_texture(
            &gpu.device,
            &renderer.view,
            egui_wgpu::wgpu::FilterMode::Linear,
        );
        let mut project = Project::default();
        let args: Vec<_> = std::env::args().collect();
        let local_test = args.iter().any(|s| s == "--local-test");
        let interaction = local_test || args.iter().any(|s| s == "--interaction-test");
        let fabric_test = args.iter().any(|s| s == "--fabric-test");
        let smoke = interaction || fabric_test || args.iter().any(|s| s == "--smoke-test");
        let mut path = None;
        let mut status = "Listo · previsualización local".to_string();
        if let Some(arg) = args.iter().skip(1).find(|s| !s.starts_with("--")) {
            match Project::load(std::path::Path::new(arg)) {
                Ok(p) => {
                    project = p;
                    path = Some(PathBuf::from(arg));
                }
                Err(e) => status = e.to_string(),
            }
        }
        let selected = project.objects.first().map(|o| o.id);
        let mut dock = if smoke {
            layout()
        } else {
            cc.storage
                .and_then(|s| {
                    eframe::get_value(s, "dock-v2").or_else(|| eframe::get_value(s, "dock-v1"))
                })
                .unwrap_or_else(layout)
        };
        if dock.find_tab(&Panel::Curves).is_none() {
            if let Some((surface, node, tab)) = dock.find_tab(&Panel::Timeline) {
                dock.set_focused_node_and_surface((surface, node));
                dock.push_to_focused_leaf(Panel::Curves);
                dock.set_active_tab((surface, node, tab));
            } else {
                dock.push_to_focused_leaf(Panel::Curves);
            }
        }

        if args.iter().any(|a| a == "--curves")
            && let Some(tab) = dock.find_tab(&Panel::Curves)
        {
            dock.set_active_tab(tab);
        }
        let mut studio = Self {
            fabric_test: if fabric_test { 1 } else { 0 },
            interaction,
            local_test,
            dock,
            started: Instant::now(),
            frames: 0,
            smoke,
            editor: Editor {
                hits: Default::default(),
                saved: project.clone(),
                dirty: false,
                project,
                path,
                history: History::default(),
                gesture: None,
                suppress_history: false,
                selected,
                selected_objects: selected.into_iter().collect(),
                selected_keys: Default::default(),
                clipboard: vec![],
                cursor: Vec3::ZERO,
                local_axes: false,
                show_paths: true,
                box_select: None,
                timeline_offset: 0.0,
                timeline_fps: 60,
                timeline_drag: None,
                curve_property: lava_core::curves::Property::Radius,
                curve_key: None,
                curve_view: None,
                playback: Playback {
                    time: if smoke { 1.5 } else { 0.0 },
                    ..Default::default()
                },
                camera: Camera::default(),
                tool: Tool::Move,
                snap: true,
                grid_step: 1.0,
                gpu,
                renderer,
                texture,
                gizmo: None,
                viewport_dirty: true,
                status,
                timeline_zoom: 1.0,
                selected_key: None,
                endpoint: "ws://127.0.0.1:9321".into(),
                token: String::new(),
                connection: None,
                ready: false,
                revision: 0,
                request_id: 1,
                synced: None,
                pending: None,
                changed_at: Instant::now(),
                remote_playing: false,
                remote_time: 0.0,
                remote_samples: 0,
                remote_packets: 0,
                origin: Vec3::new(0.0, 80.0, 0.0),
                dimension: "minecraft:overworld".into(),
                server_info: String::new(),
                file_rx: None,
                confirm: None,
                fps: 0.0,
            },
        };
        if fabric_test {
            let file = std::env::var("LAVA_TEST_CONFIG")
                .unwrap_or_else(|_| "fabric/run/config/lavascript.json".into());
            let config: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(file).expect("local Fabric config"))
                    .unwrap();
            studio.editor.endpoint = format!("ws://127.0.0.1:{}", config["port"].as_u64().unwrap());
            studio.editor.token = config["token"].as_str().unwrap().into();
            studio.editor.connection = Some(Connection::start(
                studio.editor.endpoint.clone(),
                studio.editor.token.clone(),
                ctx.clone(),
            ));
        }
        if !smoke
            && let Some(workspace) = cc
                .storage
                .and_then(|s| eframe::get_value::<Workspace>(s, "workspace-v2"))
        {
            workspace.restore(&mut studio.editor);
        }
        studio
    }
}

impl eframe::App for Studio {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.interaction {
            if self.local_test && self.frames >= 105 {
                crate::interaction::inject_local(self.frames, &mut self.editor, input);
            } else {
                crate::interaction::inject(self.frames, &mut self.editor, input);
            }
        }
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frames += 1;
        let e = &mut self.editor;
        e.poll_files();
        e.poll_network(ctx);
        let before = ctx
            .input(|i| {
                i.pointer.any_down()
                    || i.events.iter().any(|ev| {
                        !matches!(
                            ev,
                            egui::Event::PointerMoved(_)
                                | egui::Event::MouseMoved(_)
                                | egui::Event::PointerGone
                        )
                    })
            })
            .then(|| e.project.clone());
        e.suppress_history = false;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0001, 0.25);
        e.fps = e.fps * 0.95 + (1.0 / dt) * 0.05;
        let old_time = e.playback.time;
        e.playback.advance(dt, e.project.duration);
        if old_time != e.playback.time {
            e.viewport_dirty = true;
        }
        if !ctx.wants_keyboard_input() && !ctx.input(|i| i.pointer.secondary_down()) {
            ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::D) {
                    e.duplicate();
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::C) {
                    e.copy(ctx);
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::A) {
                    e.select_all();
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::B) {
                    e.tool = Tool::Select;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
                    e.seek(0.0);
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::End) {
                    e.seek(e.project.duration);
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                    e.seek(e.playback.time - 1.0 / e.timeline_fps as f32);
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                    e.seek(e.playback.time + 1.0 / e.timeline_fps as f32);
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
                    e.toggle_play();
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::S) {
                    e.save_file(false);
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::O) {
                    e.request(Destructive::Open);
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::Z) {
                    e.undo();
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::Y) {
                    e.redo();
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) {
                    e.delete_selected();
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::W) {
                    e.tool = Tool::Move;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::E) {
                    e.tool = Tool::Rotate;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::R) {
                    e.tool = Tool::Scale;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::F) {
                    e.focus();
                }
            });
        }
        if !ctx.wants_keyboard_input() {
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Paste(text) = event {
                    e.paste_text(&text);
                }
            }
        }
        if !ctx.wants_keyboard_input() {
            let panel = if ctx.input(|i| i.key_pressed(egui::Key::F7)) {
                Some(Panel::Curves)
            } else if ctx.input(|i| i.key_pressed(egui::Key::F6)) {
                Some(Panel::Timeline)
            } else {
                None
            };
            if let Some(panel) = panel
                && let Some(tab) = self.dock.find_tab(&panel)
            {
                self.dock.set_active_tab(tab);
            }
        }
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("L").color(ACCENT).size(24.0));
                ui.label(RichText::new("LAVASCRIPT").strong().size(17.0));
                ui.label(RichText::new("STUDIO").color(MUTED).size(17.0));
                ui.separator();
                ui.menu_button("Archivo", |ui| {
                    if ui.button("Nuevo").clicked() {
                        e.request(Destructive::New);
                        ui.close();
                    }
                    if ui.button("Abrir…     Ctrl+O").clicked() {
                        e.request(Destructive::Open);
                        ui.close();
                    }
                    if ui.button("Guardar     Ctrl+S").clicked() {
                        e.save_file(false);
                        ui.close();
                    }
                    if ui.button("Guardar como…").clicked() {
                        e.save_file(true);
                        ui.close();
                    }
                });
                ui.menu_button("Editar", |ui| {
                    if ui
                        .add_enabled(
                            e.history.can_undo(),
                            egui::Button::new("Deshacer     Ctrl+Z"),
                        )
                        .clicked()
                    {
                        e.undo();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            e.history.can_redo(),
                            egui::Button::new("Rehacer     Ctrl+Y"),
                        )
                        .clicked()
                    {
                        e.redo();
                        ui.close();
                    }
                });
                ui.menu_button("Objetos", |ui| {
                    if ui.button("Duplicar · Ctrl+D").clicked() {
                        e.duplicate();
                        ui.close();
                    }
                    if ui.button("Copiar · Ctrl+C").clicked() {
                        e.copy(ctx);
                        ui.close();
                    }
                    if ui.button("Pegar · Ctrl+V").clicked() {
                        e.paste();
                        ui.close();
                    }
                    if ui.button("Seleccionar todo · Ctrl+A").clicked() {
                        e.select_all();
                        ui.close();
                    }
                    if ui.button("Alinear con el suelo").clicked() {
                        e.ground();
                        ui.close();
                    }
                });
                let curve_button = ui.button("Curvas · F7");
                e.hits.curves_button = curve_button.rect;
                if curve_button.clicked()
                    && let Some(tab) = self.dock.find_tab(&Panel::Curves)
                {
                    self.dock.set_active_tab(tab);
                }
                if ui.button("Restaurar paneles").clicked() {
                    self.dock = layout();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("STUDIO 0.2").small().color(ACCENT));
                    ui.label(format!(
                        "{}{}",
                        e.project.name,
                        if e.dirty { " *" } else { "" }
                    ));
                });
            });
            ui.add_space(4.0);
        });
        egui::TopBottomPanel::top("tools").show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (tool, label) in [
                    (Tool::Select, "Selección · B"),
                    (Tool::Move, "Mover · W"),
                    (Tool::Rotate, "Rotar · E"),
                    (Tool::Scale, "Escalar · R"),
                ] {
                    if ui.selectable_label(e.tool == tool, label).clicked() {
                        e.tool = tool;
                    }
                }
                ui.separator();
                ui.checkbox(&mut e.snap, "Ajustar");
                ui.add(
                    egui::DragValue::new(&mut e.grid_step)
                        .range(0.1..=16.0)
                        .speed(0.1)
                        .suffix(" bloques"),
                );
                ui.separator();
                ui.menu_button("+ Emisor", |ui| {
                    for (shape, label) in [
                        (Shape::Point, "Punto"),
                        (Shape::Ring, "Anillo"),
                        (Shape::Line, "Línea"),
                        (Shape::Box, "Caja"),
                        (Shape::Sphere, "Esfera"),
                        (Shape::Cone, "Cono"),
                    ] {
                        if ui.button(label).clicked() {
                            e.add_object(shape);
                            ui.close();
                        }
                    }
                });
                if ui.button("Encuadrar · F").clicked() {
                    e.focus();
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if e.ready { "● FABRIC" } else { "● LOCAL" })
                        .color(if e.ready {
                            Color32::LIGHT_GREEN
                        } else {
                            ACCENT
                        })
                        .small(),
                );
                ui.separator();
                ui.label(RichText::new(&e.status).small().color(MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{:.0} FPS · {} partículas · {} objetos",
                            e.fps,
                            e.renderer.particle_count,
                            e.project.objects.len()
                        ))
                        .small()
                        .color(MUTED),
                    );
                });
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                DockArea::new(&mut self.dock)
                    .style(egui_dock::Style::from_egui(ui.style()))
                    .show_close_buttons(false)
                    .show_leaf_close_all_buttons(false)
                    .show_inside(ui, &mut Viewer(e));
            });
        if ctx.input(|i| i.viewport().close_requested()) && e.dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            e.confirm = Some(Destructive::Close);
        }
        e.confirm_dialog(ctx);
        if let Some(before) = before
            && before != e.project
        {
            e.viewport_dirty = true;
            e.playback.playing = false;
            e.changed_at = Instant::now();
            if let Err(error) = e.project.validate() {
                e.project = before;
                e.status = error.to_string();
            } else {
                e.dirty = e.project != e.saved;
                if !e.suppress_history && e.gesture.is_none() {
                    e.gesture = Some(before);
                }
            }
        }
        if !ctx.input(|i| i.pointer.any_down())
            && let Some(before) = e.gesture.take()
        {
            e.history.record(before, &e.project);
        }
        e.playback.time = e.playback.time.clamp(0.0, e.project.duration);
        if e.selected
            .is_some_and(|id| !e.project.objects.iter().any(|o| o.id == id))
        {
            e.selected = None;
        }
        e.clean_selection();
        e.sync_if_needed();
        if e.viewport_dirty {
            ctx.request_repaint();
        }
        if e.playback.playing {
            ctx.request_repaint_after(Duration::from_millis(8));
        } else if e.connection.is_some() || e.file_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.smoke {
            ctx.request_repaint();
            if self.fabric_test > 0 {
                match self.fabric_test {
                    1 if e.ready
                        && e.pending.is_none()
                        && e.synced.as_ref() == Some(&e.project) =>
                    {
                        e.project.objects[0].transform.position.x += 2.0;
                        e.viewport_dirty = true;
                        self.fabric_test = 2;
                    }
                    2 if e.pending.is_none() && e.synced.as_ref() == Some(&e.project) => {
                        e.send(ClientMessage::Transport {
                            action: TransportAction::Play,
                            time: 1.0,
                            origin: e.origin.to_array(),
                            dimension: e.dimension.clone(),
                        });
                        self.fabric_test = 3;
                    }
                    3 if e.remote_playing && e.remote_time > 1.05 && e.remote_samples > 0 => {
                        println!(
                            "FABRIC_GUI_SAMPLES {} deliveries={}",
                            e.remote_samples, e.remote_packets
                        );
                        e.send(ClientMessage::Transport {
                            action: TransportAction::Stop,
                            time: 0.0,
                            origin: e.origin.to_array(),
                            dimension: e.dimension.clone(),
                        });
                        self.fabric_test = 4;
                    }
                    4 if !e.remote_playing && e.remote_time == 0.0 => {
                        self.fabric_test = 5;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                            egui::UserData::new("fabric"),
                        ));
                    }
                    _ => {}
                }
            }
            if self.fabric_test == 0
                && self.frames
                    == if self.local_test {
                        200
                    } else if self.interaction {
                        100
                    } else {
                        20
                    }
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    "smoke",
                )));
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let path = std::env::var("LAVA_SCREENSHOT").unwrap_or_else(|_| {
                        if self.fabric_test > 0 {
                            "captures/fabric.png".into()
                        } else if self.local_test {
                            "captures/local-workflow.png".into()
                        } else if self.interaction {
                            "captures/interaction.png".into()
                        } else {
                            "captures/studio.png".into()
                        }
                    });
                    let _ = std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap());
                    let mut bytes = Vec::with_capacity(image.pixels.len() * 4);
                    for c in &image.pixels {
                        bytes.extend_from_slice(&c.to_array());
                    }
                    image::save_buffer(
                        &path,
                        &bytes,
                        image.size[0] as u32,
                        image.size[1] as u32,
                        image::ColorType::Rgba8,
                    )
                    .expect("write smoke screenshot");
                    if self.fabric_test > 0 {
                        e.saved = e.project.clone();
                        e.dirty = false;
                        println!(
                            "FABRIC_GUI_E2E_OK authentication, initial load, automatic patch, remote samples, stop"
                        );
                    } else if self.interaction {
                        e.saved = e.project.clone();
                        e.dirty = false;
                        println!(
                            "UI_INTERACTION_OK gizmo, undo, redo, scrub, keyframes, clips, camera, playback"
                        );
                    } else {
                        assert_eq!(
                            e.project, e.saved,
                            "passive UI must not modify the document"
                        );
                    }
                    println!(
                        "GPU_SMOKE_OK frames={} elapsed={:.2}s particles={} screenshot={path}",
                        self.frames,
                        self.started.elapsed().as_secs_f32(),
                        e.renderer.particle_count
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            if self.started.elapsed() > Duration::from_secs(30) {
                panic!(
                    "Native verification timed out: phase={} status={}",
                    self.fabric_test, e.status
                );
            }
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if !self.smoke {
            eframe::set_value(storage, "dock-v2", &self.dock);
        }
        if !self.smoke {
            eframe::set_value(storage, "workspace-v2", &Workspace::capture(&self.editor));
        }
    }
}

struct Viewer<'a>(&'a mut Editor);
impl TabViewer for Viewer<'_> {
    type Tab = Panel;
    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        match tab {
            Panel::Viewport => "Visor 3D",
            Panel::Objects => "Escena",
            Panel::Inspector => "Propiedades",
            Panel::Timeline => "Timeline",
            Panel::Connection => "Servidor Fabric",
            Panel::Curves => "Curvas",
        }
        .into()
    }
    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        match tab {
            Panel::Viewport => crate::viewport::show(self.0, ui),
            Panel::Timeline => crate::timeline::show(self.0, ui),
            Panel::Objects => self.0.objects(ui),
            Panel::Inspector => self.0.inspector(ui),
            Panel::Connection => self.0.server(ui),
            Panel::Curves => crate::curve_editor::show(self.0, ui),
        }
    }
    fn scroll_bars(&self, tab: &Panel) -> [bool; 2] {
        match tab {
            Panel::Viewport | Panel::Timeline | Panel::Curves => [false, false],
            _ => [false, true],
        }
    }
}

impl Editor {
    pub fn toggle_play(&mut self) {
        let (start, end) = self.playback.bounds(self.project.duration);
        if self.playback.time >= end {
            self.playback.time = start;
        }
        self.playback.playing = !self.playback.playing;
        self.viewport_dirty = true;
    }
    fn undo(&mut self) {
        self.history.undo(&mut self.project);
        self.suppress_history = true;
        self.gesture = None;
        self.viewport_dirty = true;
    }
    fn redo(&mut self) {
        self.history.redo(&mut self.project);
        self.suppress_history = true;
        self.gesture = None;
        self.viewport_dirty = true;
    }
    fn add_object(&mut self, shape: Shape) {
        if self.project.objects.len() >= lava_core::MAX_OBJECTS {
            return;
        }
        let id = self.project.next_id();
        self.project
            .objects
            .push(SceneObject::new(id, shape, self.project.duration));
        self.project.objects.last_mut().unwrap().transform.position = self.cursor;
        self.select(Some(id), false);
    }
    fn request(&mut self, action: Destructive) {
        if self.dirty {
            self.confirm = Some(action);
        } else {
            self.execute(action);
        }
    }
    fn execute(&mut self, action: Destructive) {
        match action {
            Destructive::New => self.replace(Project::default(), None),
            Destructive::Open => {
                if self.file_rx.is_some() {
                    return;
                }
                let (tx, rx) = mpsc::channel();
                self.file_rx = Some(rx);
                std::thread::spawn(move || {
                    let result = if let Some(p) = rfd::FileDialog::new()
                        .add_filter("LavaScript", &["lava"])
                        .pick_file()
                    {
                        match Project::load(&p) {
                            Ok(project) => FileResult::Loaded(p, project),
                            Err(e) => FileResult::Error(e.to_string()),
                        }
                    } else {
                        FileResult::Cancelled
                    };
                    let _ = tx.send(result);
                });
            }
            Destructive::Close => {
                self.saved = self.project.clone();
                self.dirty = false;
            }
        }
    }
    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        if let Some(action) = self.confirm {
            egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
                ui.heading("Hay cambios sin guardar");
                ui.label("Guarda el proyecto antes de continuar, o descarta estos cambios.");
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        self.confirm = None;
                    }
                    if ui.button("Descartar y continuar").clicked() {
                        self.confirm = None;
                        self.execute(action);
                        if matches!(action, Destructive::Close) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                });
            });
        }
    }
    fn replace(&mut self, p: Project, path: Option<PathBuf>) {
        self.project = p.clone();
        self.saved = p;
        self.dirty = self.project != self.saved;
        self.path = path;
        self.selected = self.project.objects.first().map(|o| o.id);
        self.selected_key = None;
        self.selected_keys.clear();
        self.selected_objects = self.selected.into_iter().collect();
        self.timeline_offset = 0.0;
        self.curve_key = None;
        self.history = History::default();
        self.gesture = None;
        self.playback = Playback::default();
        self.suppress_history = true;
        self.viewport_dirty = true;
    }
    fn save_file(&mut self, save_as: bool) {
        if self.file_rx.is_some() {
            return;
        }
        let path = if save_as { None } else { self.path.clone() };
        let p = self.project.clone();
        let (tx, rx) = mpsc::channel();
        self.file_rx = Some(rx);
        std::thread::spawn(move || {
            let path = path.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("LavaScript", &["lava"])
                    .set_file_name("espectaculo.lava")
                    .save_file()
            });
            let result = if let Some(path) = path {
                match p.save(&path) {
                    Ok(()) => FileResult::Saved(path, p),
                    Err(e) => FileResult::Error(e.to_string()),
                }
            } else {
                FileResult::Cancelled
            };
            let _ = tx.send(result);
        });
    }
    fn poll_files(&mut self) {
        let result = self.file_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(r) = result {
            self.file_rx = None;
            match r {
                FileResult::Loaded(path, p) => {
                    self.replace(p, Some(path));
                    self.status = "Proyecto abierto".into();
                }
                FileResult::Saved(path, p) => {
                    self.path = Some(path);
                    self.saved = p;
                    self.dirty = self.project != self.saved;
                    self.status = "Proyecto guardado".into();
                }
                FileResult::Error(e) => self.status = e,
                FileResult::Cancelled => {}
            }
        }
    }
    fn send(&mut self, message: ClientMessage) -> Option<u64> {
        let id = self.request_id;
        self.request_id += 1;
        if let Some(c) = &self.connection {
            if c.outgoing.try_send(Envelope::new(id, message)).is_ok() {
                return Some(id);
            }
            self.status = "No se pudo enviar: cola llena o conexión cerrada".into();
        }
        None
    }
    fn poll_network(&mut self, _ctx: &egui::Context) {
        let events: Vec<_> = self
            .connection
            .as_ref()
            .map(|c| c.incoming.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                Err(error) => {
                    self.status = format!("Conexión: {error}");
                    self.disconnect();
                }
                Ok(e) => match e.message {
                    ServerMessage::Welcome {
                        revision,
                        minecraft,
                        capabilities,
                    } => {
                        if !capabilities.iter().any(|s| s == "scene.format.v2") {
                            self.status =
                                "El mod necesita actualizarse: falta scene.format.v2".into();
                            self.disconnect();
                            continue;
                        }
                        self.ready = true;
                        self.revision = revision;
                        self.server_info = minecraft;
                        self.synced = None;
                        self.status = "Autenticado · enviando proyecto inicial".into();
                    }
                    ServerMessage::Ack { revision } => {
                        if let Some(pending) = &self.pending {
                            match lava_protocol::sync::acknowledge(
                                pending.0,
                                e.request_id,
                                self.revision,
                                revision,
                            ) {
                                Ok(false) => continue,
                                Err(error) => {
                                    self.status = error.to_string();
                                    self.disconnect();
                                    continue;
                                }
                                Ok(true) => {}
                            }
                            let (_, p, _) = self.pending.take().unwrap();
                            self.synced = Some(p);
                            self.revision = revision;
                            self.status = format!("Proyecto sincronizado · revisión {revision}");
                        }
                    }
                    ServerMessage::TransportState {
                        playing,
                        time,
                        sampled_particles,
                        delivered_packets,
                    } => {
                        self.remote_samples = sampled_particles;
                        self.remote_packets = delivered_packets;
                        self.remote_playing = playing;
                        self.remote_time = time;
                    }
                    ServerMessage::Error { code, message } => {
                        self.status = format!("Fabric [{code}]: {message}");
                        self.disconnect();
                    }
                },
            }
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.2.elapsed() > Duration::from_secs(8))
        {
            self.status = "Fabric no confirmó la sincronización".into();
            self.disconnect();
        }
    }
    fn disconnect(&mut self) {
        self.connection = None;
        self.ready = false;
        self.synced = None;
        self.pending = None;
        self.remote_playing = false;
    }
    fn sync_if_needed(&mut self) {
        if !self.ready
            || self.pending.is_some()
            || self.synced.is_some() && self.changed_at.elapsed() < Duration::from_millis(160)
        {
            return;
        }
        match lava_protocol::sync::plan_update(self.synced.as_ref(), &self.project, self.revision) {
            Ok(Some(message)) => {
                if let Some(id) = self.send(message) {
                    self.pending = Some((id, self.project.clone(), Instant::now()));
                }
            }
            Ok(None) => {}
            Err(error) => {
                self.status = error.to_string();
                self.disconnect();
            }
        }
    }
    fn server(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(
            RichText::new("CONEXIÓN REAL · PROTOCOLO V1")
                .small()
                .color(ACCENT),
        );
        ui.label("WebSocket");
        ui.add_enabled(
            self.connection.is_none(),
            egui::TextEdit::singleline(&mut self.endpoint),
        );
        ui.label("Token del servidor");
        ui.add_enabled(
            self.connection.is_none(),
            egui::TextEdit::singleline(&mut self.token).password(true),
        );
        ui.label(
            RichText::new("El token solo se mantiene en memoria.")
                .small()
                .color(MUTED),
        );
        if self.connection.is_some() {
            if ui.button("Desconectar").clicked() {
                self.disconnect();
                self.status = "Desconectado · ejecución remota detenida por el servidor".into();
            }
        } else if ui
            .add_enabled(
                !self.token.is_empty(),
                egui::Button::new("Conectar y sincronizar"),
            )
            .clicked()
        {
            self.connection = Some(Connection::start(
                self.endpoint.clone(),
                self.token.clone(),
                ui.ctx().clone(),
            ));
            self.status = "Conectando…".into();
        }
        if self.ready {
            ui.label(format!(
                "Minecraft {} · revisión {}",
                self.server_info, self.revision
            ));
        }
        ui.separator();
        ui.label(RichText::new("Ejecución en Minecraft").strong());
        vec3_editor(
            ui,
            "Origen",
            &mut self.origin,
            1.0,
            -29_000_000.0..=29_000_000.0,
        );
        ui.text_edit_singleline(&mut self.dimension);
        let synced =
            self.ready && self.pending.is_none() && self.synced.as_ref() == Some(&self.project);
        if ui
            .add_enabled(synced, egui::Button::new("▶ Ejecutar desde el cabezal"))
            .clicked()
        {
            self.send(ClientMessage::Transport {
                action: TransportAction::Play,
                time: self.playback.time,
                origin: self.origin.to_array(),
                dimension: self.dimension.clone(),
            });
        }
        ui.horizontal(|ui| {
            for (action, label) in [
                (TransportAction::Pause, "Pausar"),
                (TransportAction::Stop, "Detener"),
            ] {
                if ui
                    .add_enabled(self.ready, egui::Button::new(label))
                    .clicked()
                {
                    self.send(ClientMessage::Transport {
                        action,
                        time: 0.0,
                        origin: self.origin.to_array(),
                        dimension: self.dimension.clone(),
                    });
                }
            }
        });
        ui.label(format!(
            "Servidor: {} · {:.2} s",
            if self.remote_playing {
                "reproduciendo"
            } else {
                "detenido"
            },
            self.remote_time
        ));
        ui.separator();
        ui.label(format!(
            "{} muestras · {} entregas a jugadores",
            self.remote_samples, self.remote_packets
        ));
        ui.label(RichText::new("El visor usa coordenadas locales. El origen desplaza el espectáculo al mundo. Los chunks del mundo aún no se reciben.").small().color(MUTED));
    }
}

pub fn vec3_editor(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Vec3,
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
) {
    ui.label(RichText::new(label).small().color(MUTED));
    ui.horizontal(|ui| {
        for (axis, color) in [
            (0, Color32::from_rgb(220, 100, 105)),
            (1, Color32::from_rgb(120, 200, 140)),
            (2, Color32::from_rgb(100, 150, 235)),
        ] {
            ui.label(RichText::new(["X", "Y", "Z"][axis]).color(color));
            ui.add(
                egui::DragValue::new(&mut value[axis])
                    .speed(speed)
                    .range(range.clone())
                    .max_decimals(3),
            );
        }
    });
}

#[derive(Serialize, Deserialize)]
struct Workspace {
    camera: Camera,
    cursor: Vec3,
    snap: bool,
    grid_step: f32,
    local_axes: bool,
    show_paths: bool,
    timeline_zoom: f32,
    timeline_offset: f32,
    timeline_fps: u32,
    last_project: Option<PathBuf>,
    time: f32,
    looping: bool,
    #[serde(default)]
    range: Option<[f32; 2]>,
    #[serde(default = "default_speed")]
    speed: f32,
    #[serde(default = "default_tool")]
    tool: Tool,
}
impl Workspace {
    fn capture(e: &Editor) -> Self {
        Self {
            camera: e.camera,
            cursor: e.cursor,
            snap: e.snap,
            grid_step: e.grid_step,
            local_axes: e.local_axes,
            show_paths: e.show_paths,
            timeline_zoom: e.timeline_zoom,
            timeline_offset: e.timeline_offset,
            timeline_fps: e.timeline_fps,
            last_project: e.path.clone(),
            time: e.playback.time,
            looping: e.playback.looping,
            range: e.playback.range,
            speed: e.playback.speed,
            tool: e.tool,
        }
    }
    fn restore(self, e: &mut Editor) {
        let same_document = e.path.is_none() || e.path == self.last_project;
        if e.path.is_none()
            && let Some(path) = self.last_project
        {
            match Project::load(&path) {
                Ok(p) => e.replace(p, Some(path)),
                Err(error) => e.status = format!("Último proyecto: {error}"),
            }
        }
        if same_document && self.camera.valid() {
            e.camera = self.camera;
        }
        if self.cursor.is_finite() && self.cursor.abs().max_element() < 30_000_000.0 {
            e.cursor = self.cursor;
        }
        e.snap = self.snap;
        e.grid_step = if self.grid_step.is_finite() {
            self.grid_step.clamp(0.1, 16.0)
        } else {
            1.0
        };
        e.local_axes = self.local_axes;
        e.show_paths = self.show_paths;
        e.timeline_zoom = if self.timeline_zoom.is_finite() {
            self.timeline_zoom.clamp(0.5, 64.0)
        } else {
            1.0
        };
        e.timeline_offset = if self.timeline_offset.is_finite() {
            self.timeline_offset.clamp(0.0, e.project.duration)
        } else {
            0.0
        };
        e.timeline_fps = self.timeline_fps.clamp(1, 240);
        e.playback.looping = self.looping;
        e.playback.range = self.range;
        e.playback.speed = if self.speed.is_finite() {
            self.speed.clamp(0.1, 4.0)
        } else {
            1.0
        };
        e.tool = self.tool;
        if same_document && self.time.is_finite() {
            e.playback.time = self.time.clamp(0.0, e.project.duration);
        }
        if !same_document {
            e.frame_objects(true);
        }
    }
}

fn default_speed() -> f32 {
    1.0
}
fn default_tool() -> Tool {
    Tool::Move
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    #[derive(Default)]
    struct MemoryStorage(std::collections::HashMap<String, String>);
    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn flush(&mut self) {}
    }
    #[test]
    fn eframe_workspace_roundtrip_preserves_navigation_and_editing_state() {
        let workspace = Workspace {
            camera: Camera::default(),
            cursor: Vec3::new(3.0, 0.0, 4.0),
            snap: false,
            grid_step: 0.5,
            local_axes: true,
            show_paths: true,
            timeline_zoom: 4.0,
            timeline_offset: 2.0,
            timeline_fps: 30,
            last_project: Some(PathBuf::from("ejemplo con espacios.lava")),
            time: 3.5,
            looping: true,
            range: Some([2.0, 6.0]),
            speed: 0.5,
            tool: Tool::Rotate,
        };
        let mut storage = MemoryStorage::default();
        eframe::set_value(&mut storage, "workspace-v2", &workspace);
        let restored: Workspace = eframe::get_value(&storage, "workspace-v2").unwrap();
        assert_eq!(restored.cursor, workspace.cursor);
        assert_eq!(restored.last_project, workspace.last_project);
        assert_eq!(restored.range, Some([2.0, 6.0]));
        assert_eq!(restored.timeline_fps, 30);
        assert_eq!(restored.speed, 0.5);
        assert!(restored.camera.valid());
        assert!(restored.local_axes);
        assert!(!restored.snap);
        assert!(restored.tool == Tool::Rotate);
    }
}
