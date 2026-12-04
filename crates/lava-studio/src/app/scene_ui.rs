use super::*;
use lava_core::curves::{self, Property};

impl Editor {
    pub(super) fn objects(&mut self, ui: &mut egui::Ui) {
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("COLECCIONES").small().color(MUTED));
            if ui.small_button("Todo").clicked() {
                self.select_all();
            }
        });
        let groups: std::collections::BTreeSet<_> = self
            .project
            .objects
            .iter()
            .map(|o| o.group.clone())
            .collect();
        for group in groups {
            let name = if group.is_empty() {
                "Sin colección"
            } else {
                &group
            };
            egui::CollapsingHeader::new(name)
                .id_salt(("collection", &group))
                .default_open(true)
                .show(ui, |ui| {
                    let ids: Vec<_> = self
                        .project
                        .objects
                        .iter()
                        .filter(|o| o.group == group)
                        .map(|o| o.id)
                        .collect();
                    for id in ids {
                        let index = self
                            .project
                            .objects
                            .iter()
                            .position(|o| o.id == id)
                            .unwrap();
                        ui.horizontal(|ui| {
                            let o = &mut self.project.objects[index];
                            ui.checkbox(&mut o.enabled, "")
                                .on_hover_text("Activar emisión");
                            if ui
                                .small_button(if o.locked { "L" } else { "-" })
                                .on_hover_text("Bloquear edición")
                                .clicked()
                            {
                                o.locked = !o.locked;
                            }
                            let name = o.name.clone();
                            let selected = self.selection_ids().contains(&id);
                            let response = ui.selectable_label(selected, name);
                            if response.clicked() {
                                self.select(
                                    Some(id),
                                    ui.input(|i| i.modifiers.shift || i.modifiers.command),
                                );
                            }
                            response.context_menu(|ui| {
                                if !self.selection_ids().contains(&id) {
                                    self.select(Some(id), false);
                                }
                                if ui.button("Duplicar · Ctrl+D").clicked() {
                                    self.duplicate();
                                    ui.close();
                                }
                                if ui.button("Copiar · Ctrl+C").clicked() {
                                    self.copy(ui.ctx());
                                    ui.close();
                                }
                                if ui.button("Encuadrar · F").clicked() {
                                    self.focus();
                                    ui.close();
                                }
                                if ui.button("Eliminar").clicked() {
                                    self.delete_selected();
                                    ui.close();
                                }
                            });
                        });
                    }
                });
        }
        ui.separator();
        if ui.button("+ Añadir anillo").clicked() {
            self.add_object(Shape::Ring);
        }
        ui.label(
            RichText::new("Shift/Ctrl: selección múltiple")
                .small()
                .color(MUTED),
        );
        ui.add_space(12.0);
        ui.label(RichText::new("PROYECTO").small().color(MUTED));
        ui.text_edit_singleline(&mut self.project.name);
        let minimum = self
            .project
            .objects
            .iter()
            .map(|o| o.clip.start + o.clip.duration)
            .fold(0.1, f32::max);
        ui.add(
            egui::DragValue::new(&mut self.project.duration)
                .speed(0.1)
                .range(minimum..=3600.0)
                .prefix("Duración: ")
                .suffix(" s"),
        );
    }
    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        let ids = self.selection_ids();
        let Some(index) = self
            .project
            .objects
            .iter()
            .position(|o| Some(o.id) == self.selected)
        else {
            ui.label("Selecciona emisores en la escena o el visor.");
            return;
        };
        if ids.len() > 1 {
            ui.label(
                RichText::new(format!("{} objetos seleccionados", ids.len()))
                    .strong()
                    .color(ACCENT),
            );
            ui.label("Los gizmos transforman la selección alrededor de su centro. El inspector muestra el objeto activo.");
            let mut group = self.project.objects[index].group.clone();
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut group);
                if ui.button("Asignar colección").clicked() {
                    self.set_group(&group);
                }
            });
        }
        let o = &mut self.project.objects[index];
        ui.add_space(5.0);
        ui.label(RichText::new("EMISOR DE PARTÍCULAS").small().color(ACCENT));
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut o.name);
            ui.checkbox(&mut o.locked, "Bloquear");
        });
        ui.add_enabled_ui(!o.locked, |ui| {
            ui.horizontal(|ui| {
                ui.label("Colección");
                ui.text_edit_singleline(&mut o.group);
            });
            ui.separator();
            ui.label(RichText::new("Transformación").strong());
            let mut t = animation::evaluate(o, self.playback.time);
            let old = t;
            vec3_editor(
                ui,
                "Posición",
                &mut t.position,
                0.05,
                -30_000_000.0..=30_000_000.0,
            );
            vec3_editor(ui, "Rotación °", &mut t.rotation, 0.5, -36000.0..=36000.0);
            vec3_editor(ui, "Escala", &mut t.scale, 0.01, 0.01..=100.0);
            if t != old {
                o.transform = t;
                if !o.keyframes.is_empty() {
                    animation::insert_key(
                        o,
                        self.playback.time - o.clip.start,
                        Interpolation::Linear,
                    );
                }
            }
            if ui.button("+ Insertar clave de transformación").clicked() {
                o.transform = t;
                animation::insert_key(o, self.playback.time - o.clip.start, Interpolation::Smooth);
            }
            ui.separator();
            ui.label(RichText::new("Emisión y propiedades animables").strong());
            egui::ComboBox::from_id_salt("shape")
                .selected_text(match o.effect.shape {
                    Shape::Point => "Punto",
                    Shape::Ring => "Anillo",
                    Shape::Line => "Línea",
                    Shape::Box => "Caja",
                    Shape::Sphere => "Esfera",
                    Shape::Cone => "Cono",
                })
                .show_ui(ui, |ui| {
                    for (s, l) in [
                        (Shape::Point, "Punto"),
                        (Shape::Ring, "Anillo"),
                        (Shape::Line, "Línea"),
                        (Shape::Box, "Caja"),
                        (Shape::Sphere, "Esfera"),
                        (Shape::Cone, "Cono"),
                    ] {
                        ui.selectable_value(&mut o.effect.shape, s, l);
                    }
                });
            let evaluated = curves::evaluate_effect(o, self.playback.time);
            let mut color = evaluated.color;
            if ui.color_edit_button_rgb(&mut color).changed() {
                for (property, value) in [Property::Red, Property::Green, Property::Blue]
                    .into_iter()
                    .zip(color)
                {
                    if o.property_tracks.iter().any(|t| t.property == property) {
                        curves::insert_property(
                            o,
                            property,
                            self.playback.time - o.clip.start,
                            value,
                        );
                    } else {
                        property.set(&mut o.effect, value);
                    }
                }
            }
            for property in [
                Property::Radius,
                Property::Speed,
                Property::Gravity,
                Property::Size,
            ] {
                let mut value = property.get(&evaluated);
                let (min, max) = property.bounds();
                let animated = o.property_tracks.iter().any(|t| t.property == property);
                ui.horizontal(|ui| {
                    ui.label(property.label());
                    if ui
                        .add(
                            egui::DragValue::new(&mut value)
                                .speed(if property == Property::Size {
                                    0.01
                                } else {
                                    0.05
                                })
                                .range(min..=max),
                        )
                        .changed()
                    {
                        if animated {
                            curves::insert_property(
                                o,
                                property,
                                self.playback.time - o.clip.start,
                                value,
                            );
                        } else {
                            property.set(&mut o.effect, value);
                        }
                    }
                    let key_button = ui
                        .small_button(if animated { "*" } else { "+" })
                        .on_hover_text("Insertar clave; editar en Curvas");
                    if property == Property::Radius {
                        self.hits.property_key = key_button.rect;
                    }
                    if key_button.clicked() {
                        curves::insert_property(
                            o,
                            property,
                            self.playback.time - o.clip.start,
                            value,
                        );
                        self.curve_property = property;
                        self.curve_key = None;
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("Partículas/s");
                ui.add(
                    egui::DragValue::new(&mut o.effect.rate)
                        .range(1.0..=500.0)
                        .speed(1.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Vida (s)");
                ui.add(
                    egui::DragValue::new(&mut o.effect.lifetime)
                        .range(0.05..=10.0)
                        .speed(0.05),
                );
            });
            ui.separator();
            ui.label(RichText::new("Clip").strong());
            ui.add(
                egui::DragValue::new(&mut o.clip.start)
                    .range(0.0..=(self.project.duration - o.clip.duration).max(0.0))
                    .speed(0.05)
                    .prefix("Inicio: ")
                    .suffix(" s"),
            );
            let minimum = o.keyframes.last().map_or(0.05, |k| k.time.max(0.05)).max(
                o.property_tracks
                    .iter()
                    .filter_map(|t| t.keys.last())
                    .map(|k| k.time)
                    .fold(0.05, f32::max),
            );
            ui.add(
                egui::DragValue::new(&mut o.clip.duration)
                    .range(minimum..=(self.project.duration - o.clip.start).max(minimum))
                    .speed(0.05)
                    .prefix("Duración: ")
                    .suffix(" s"),
            );
        });
    }
}
