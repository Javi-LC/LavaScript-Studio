use super::*;
use lava_core::{curves::Property, editing};
use std::collections::BTreeSet;

#[derive(Clone, Serialize, Deserialize)]
struct ObjectClipboard {
    schema: String,
    objects: Vec<SceneObject>,
}

impl Editor {
    pub fn selection_ids(&self) -> BTreeSet<u64> {
        let mut ids = self.selected_objects.clone();
        ids.extend(self.selected);
        ids
    }
    pub fn select(&mut self, id: Option<u64>, additive: bool) {
        if !additive {
            self.selected_objects.clear();
        }
        if let Some(id) = id {
            if additive && self.selected_objects.contains(&id) {
                self.selected_objects.remove(&id);
                self.selected = self.selected_objects.last().copied();
            } else {
                self.selected_objects.insert(id);
                self.selected = Some(id);
            }
        } else if !additive {
            self.selected = None;
        }
        self.selected_key = None;
        self.selected_keys.clear();
        self.curve_key = None;
        self.viewport_dirty = true;
    }
    pub fn select_all(&mut self) {
        self.selected_objects = self.project.objects.iter().map(|o| o.id).collect();
        self.selected = self.selected_objects.first().copied();
        self.selected_keys.clear();
        self.selected_key = None;
        self.viewport_dirty = true;
    }
    pub fn clean_selection(&mut self) {
        self.selected_objects
            .retain(|id| self.project.objects.iter().any(|o| o.id == *id));
        if let Some(id) = self.selected {
            self.selected_objects.insert(id);
        } else if !self.selected_objects.is_empty() {
            self.selected = self.selected_objects.first().copied();
        }
        self.selected_keys.retain(|(id, index)| {
            self.project
                .objects
                .iter()
                .any(|o| o.id == *id && *index < o.keyframes.len())
        });
        if self.selected_key.is_some_and(|(id, index)| {
            !self
                .project
                .objects
                .iter()
                .any(|o| o.id == id && index < o.keyframes.len())
        }) {
            self.selected_key = None;
        }
    }
    pub fn seek(&mut self, time: f32) {
        self.playback.time = time.clamp(0.0, self.project.duration);
        self.viewport_dirty = true;
    }
    pub fn focus(&mut self) {
        self.frame_objects(false);
    }
    pub fn frame_objects(&mut self, all: bool) {
        let ids = self.selection_ids();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for o in &self.project.objects {
            if !all && !ids.contains(&o.id) {
                continue;
            }
            let t = animation::evaluate(o, self.playback.time);
            let r = Vec3::splat(o.effect.radius.max(0.5) * t.scale.max_element());
            min = min.min(t.position - r);
            max = max.max(t.position + r);
        }
        if min.is_finite() {
            self.camera.frame(min, max);
            self.viewport_dirty = true;
        }
    }
    pub fn duplicate(&mut self) {
        let ids = self.selection_ids();
        let objects: Vec<_> = self
            .project
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .cloned()
            .collect();
        self.paste_objects(&objects, Vec3::X * self.grid_step);
    }
    pub fn copy(&mut self, ctx: &egui::Context) {
        let ids = self.selection_ids();
        self.clipboard = self
            .project
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .cloned()
            .collect();
        if !self.clipboard.is_empty() {
            let data = ObjectClipboard {
                schema: "lavascript.objects.v2".into(),
                objects: self.clipboard.clone(),
            };
            if let Ok(text) = serde_json::to_string(&data) {
                ctx.copy_text(text);
            }
            self.status = format!("{} objetos copiados", self.clipboard.len());
        }
    }
    pub fn paste_text(&mut self, text: &str) {
        if text.len() > lava_protocol::MAX_MESSAGE_BYTES {
            return;
        }
        if let Ok(data) = serde_json::from_str::<ObjectClipboard>(text)
            && data.schema == "lavascript.objects.v2"
        {
            self.clipboard = data.objects;
            self.paste();
        }
    }
    pub fn paste(&mut self) {
        let objects = self.clipboard.clone();
        self.paste_objects(&objects, Vec3::ZERO);
    }
    fn paste_objects(&mut self, objects: &[SceneObject], offset: Vec3) {
        match editing::paste_objects(&mut self.project, objects, offset) {
            Ok(ids) => {
                self.selected = ids.first().copied();
                self.selected_objects = ids.into_iter().collect();
                self.selected_keys.clear();
                self.selected_key = None;
                self.viewport_dirty = true;
            }
            Err(error) => self.status = error.to_string(),
        }
    }
    pub fn delete_selected(&mut self) {
        if self.selected_keys.is_empty()
            && let Some(key) = self.selected_key
        {
            self.selected_keys.insert(key);
        }
        if !self.selected_keys.is_empty() {
            for o in &mut self.project.objects {
                if o.locked {
                    continue;
                }
                let mut index = 0;
                o.keyframes.retain(|_| {
                    let keep = !self.selected_keys.contains(&(o.id, index));
                    index += 1;
                    keep
                });
            }
            self.selected_keys.clear();
            self.selected_key = None;
            return;
        }
        let ids = self.selection_ids();
        self.project
            .objects
            .retain(|o| o.locked || !ids.contains(&o.id));
        self.selected_objects
            .retain(|id| self.project.objects.iter().any(|o| o.id == *id));
        self.selected = self.selected_objects.first().copied();
        self.viewport_dirty = true;
    }
    pub fn ground(&mut self) {
        let ids = self.selection_ids();
        for o in &mut self.project.objects {
            if ids.contains(&o.id) && !o.locked {
                o.transform = animation::evaluate(o, self.playback.time);
                o.transform.position.y = 0.0;
                if !o.keyframes.is_empty() {
                    animation::insert_key(
                        o,
                        self.playback.time - o.clip.start,
                        Interpolation::Linear,
                    );
                }
            }
        }
    }
    pub fn set_group(&mut self, group: &str) {
        let ids = self.selection_ids();
        for o in &mut self.project.objects {
            if ids.contains(&o.id) && !o.locked {
                o.group = group.chars().take(32).collect();
            }
        }
    }
    pub fn property_key(&mut self, property: Property) {
        let ids = self.selection_ids();
        for o in &mut self.project.objects {
            if ids.contains(&o.id) && !o.locked {
                let e = lava_core::curves::evaluate_effect(o, self.playback.time);
                lava_core::curves::insert_property(
                    o,
                    property,
                    self.playback.time - o.clip.start,
                    property.get(&e),
                );
            }
        }
    }
}
