use lava_core::{Project, SceneObject};
use serde::{Deserialize, Serialize};
pub mod sync;

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_MESSAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub version: u32,
    pub request_id: u64,
    #[serde(flatten)]
    pub message: T,
}
impl<T> Envelope<T> {
    pub fn new(request_id: u64, message: T) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request_id,
            message,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        token: String,
    },
    Load {
        project: Project,
    },
    Patch {
        base_revision: u64,
        patch: Patch,
    },
    Transport {
        action: TransportAction,
        time: f32,
        origin: [f32; 3],
        dimension: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportAction {
    Play,
    Pause,
    Stop,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        revision: u64,
        minecraft: String,
        capabilities: Vec<String>,
    },
    Ack {
        revision: u64,
    },
    TransportState {
        playing: bool,
        time: f32,
        #[serde(default)]
        sampled_particles: u64,
        #[serde(default)]
        delivered_packets: u64,
    },
    Error {
        code: String,
        message: String,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Patch {
    pub name: String,
    pub duration: f32,
    pub upsert: Vec<SceneObject>,
    pub remove: Vec<u64>,
}
impl Patch {
    pub fn between(old: &Project, new: &Project) -> Option<Self> {
        if old == new {
            return None;
        }
        Some(Self {
            name: new.name.clone(),
            duration: new.duration,
            upsert: new
                .objects
                .iter()
                .filter(|o| old.objects.iter().find(|a| a.id == o.id) != Some(o))
                .cloned()
                .collect(),
            remove: old
                .objects
                .iter()
                .filter(|o| !new.objects.iter().any(|n| n.id == o.id))
                .map(|o| o.id)
                .collect(),
        })
    }
    pub fn apply(&self, old: &Project) -> Result<Project, lava_core::ProjectError> {
        let upserts: std::collections::BTreeSet<_> = self.upsert.iter().map(|o| o.id).collect();
        let removals: std::collections::BTreeSet<_> = self.remove.iter().copied().collect();
        if self.upsert.len() > lava_core::MAX_OBJECTS
            || self.remove.len() > lava_core::MAX_OBJECTS
            || upserts.len() != self.upsert.len()
            || removals.len() != self.remove.len()
            || !upserts.is_disjoint(&removals)
        {
            return Err(lava_core::ProjectError::Invalid(
                "patch ambiguo o fuera de límites".into(),
            ));
        }
        let mut next = old.clone();
        next.name = self.name.clone();
        next.duration = self.duration;
        next.objects.retain(|o| !self.remove.contains(&o.id));
        for object in &self.upsert {
            if let Some(slot) = next.objects.iter_mut().find(|o| o.id == object.id) {
                *slot = object.clone();
            } else {
                next.objects.push(object.clone());
            }
        }
        next.validate()?;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incremental_delta_roundtrip() {
        let old = Project::default();
        let mut new = old.clone();
        new.objects[0].transform.position.x = 3.0;
        let patch = Patch::between(&old, &new).unwrap();
        assert_eq!(patch.upsert.len(), 1);
        assert_eq!(patch.apply(&old).unwrap(), new);
        new.objects.clear();
        assert_eq!(
            Patch::between(&old, &new).unwrap().apply(&old).unwrap(),
            new
        );
    }
    #[test]
    fn shared_wire_fixture_matches_rust() {
        let raw = include_str!("../../../examples/protocol-load.json");
        let e: Envelope<ClientMessage> = serde_json::from_str(raw).unwrap();
        assert_eq!(e.version, PROTOCOL_VERSION);
        if let ClientMessage::Load { project } = e.message {
            project.validate().unwrap();
        } else {
            panic!("load fixture");
        }
    }
}
