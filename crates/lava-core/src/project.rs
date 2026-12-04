use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

pub const FORMAT_VERSION: u32 = 2;
pub const MAX_OBJECTS: usize = 128;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("Error de archivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON inválido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Proyecto inválido: {0}")]
    Invalid(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "ProjectFile")]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub duration: f32,
    pub objects: Vec<SceneObject>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFile {
    format_version: u32,
    name: String,
    duration: f32,
    objects: Vec<SceneObject>,
}
impl From<ProjectFile> for Project {
    fn from(p: ProjectFile) -> Self {
        Self {
            format_version: if p.format_version == 1 {
                FORMAT_VERSION
            } else {
                p.format_version
            },
            name: p.name,
            duration: p.duration,
            objects: p.objects,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneObject {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub transform: Transform,
    pub clip: Clip,
    pub effect: Emitter,
    pub keyframes: Vec<Keyframe>,
    #[serde(default)]
    pub property_tracks: Vec<crate::curves::PropertyTrack>,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transform {
    pub position: Vec3,
    /// Euler XYZ angles in degrees, Minecraft units (one unit = one block).
    pub rotation: Vec3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.quaternion(), self.position)
    }
    pub fn quaternion(self) -> Quat {
        Quat::from_euler(
            EulerRot::XYZ,
            self.rotation.x.to_radians(),
            self.rotation.y.to_radians(),
            self.rotation.z.to_radians(),
        )
    }
    pub fn blend(self, other: Self, t: f32) -> Self {
        let (x, y, z) = self
            .quaternion()
            .slerp(other.quaternion(), t)
            .to_euler(EulerRot::XYZ);
        Self {
            position: self.position.lerp(other.position, t),
            rotation: Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees()),
            scale: self.scale.lerp(other.scale, t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub start: f32,
    pub duration: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub time: f32,
    pub transform: Transform,
    pub interpolation: Interpolation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interpolation {
    Linear,
    Smooth,
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Point,
    Ring,
    Line,
    Box,
    Sphere,
    Cone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    pub shape: Shape,
    pub radius: f32,
    pub rate: f32,
    pub lifetime: f32,
    pub speed: f32,
    pub gravity: f32,
    pub color: [f32; 3],
    pub size: f32,
}

impl Default for Emitter {
    fn default() -> Self {
        Self {
            shape: Shape::Ring,
            radius: 2.0,
            rate: 60.0,
            lifetime: 2.0,
            speed: 2.5,
            gravity: 0.6,
            color: [1.0, 0.32, 0.08],
            size: 0.09,
        }
    }
}

impl SceneObject {
    pub fn new(id: u64, shape: Shape, duration: f32) -> Self {
        Self {
            id,
            name: format!("Emisor {id:02}"),
            enabled: true,
            transform: Transform::default(),
            clip: Clip {
                start: 0.0,
                duration,
            },
            effect: Emitter {
                shape,
                ..Default::default()
            },
            keyframes: vec![],
            property_tracks: vec![],
            group: String::new(),
            locked: false,
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        let mut object = SceneObject::new(1, Shape::Ring, 12.0);
        object.transform.position.y = 0.5;
        Self {
            format_version: FORMAT_VERSION,
            name: "Espectáculo sin título".into(),
            duration: 12.0,
            objects: vec![object],
        }
    }
}

impl Project {
    pub fn validate(&self) -> Result<(), ProjectError> {
        let invalid = |s: &str| Err(ProjectError::Invalid(s.into()));
        if self.format_version != FORMAT_VERSION {
            return invalid("versión no compatible");
        }
        if self.name.len() > 256
            || !self.duration.is_finite()
            || !(0.1..=3600.0).contains(&self.duration)
            || self.objects.len() > MAX_OBJECTS
        {
            return invalid("nombre, duración o número de objetos fuera de límites");
        }
        let mut ids = HashSet::new();
        for o in &self.objects {
            if o.group.len() > 128 || o.property_tracks.len() > crate::curves::Property::ALL.len() {
                return invalid("grupo o número de curvas inválido");
            }
            let mut properties = std::collections::BTreeSet::new();
            for track in &o.property_tracks {
                if !properties.insert(track.property) {
                    return invalid("propiedad animada duplicada");
                }
                track.validate(o.clip.duration)?;
            }
            if o.id == 0 || o.id > 9_007_199_254_740_991 || !ids.insert(o.id) || o.name.len() > 256
            {
                return invalid("ID o nombre de objeto inválido/duplicado");
            }
            if !valid_transform(o.transform)
                || !o.clip.start.is_finite()
                || !o.clip.duration.is_finite()
                || o.clip.start < 0.0
                || o.clip.duration < 0.05
                || o.clip.start + o.clip.duration > self.duration + 0.001
            {
                return invalid("transformación o clip inválido");
            }
            let e = &o.effect;
            if !bounded(e.radius, 0.0, 128.0)
                || !bounded(e.rate, 1.0, 500.0)
                || !bounded(e.lifetime, 0.05, 10.0)
                || !bounded(e.speed, -30.0, 30.0)
                || !bounded(e.gravity, -30.0, 30.0)
                || !bounded(e.size, 0.01, 1.0)
                || e.color.iter().any(|v| !bounded(*v, 0.0, 1.0))
            {
                return invalid("parámetros del emisor fuera de límites");
            }
            if o.keyframes.len() > 1024 {
                return invalid("demasiados keyframes");
            }
            let mut previous = -1.0;
            for k in &o.keyframes {
                if !k.time.is_finite()
                    || k.time < 0.0
                    || k.time > o.clip.duration
                    || k.time <= previous
                    || !valid_transform(k.transform)
                {
                    return invalid("keyframes inválidos o desordenados");
                }
                previous = k.time;
            }
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        if std::fs::metadata(path)?.len() > 8 * 1024 * 1024 {
            return Err(ProjectError::Invalid("archivo mayor de 8 MiB".into()));
        }
        let project: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        project.validate()?;
        Ok(project)
    }
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        self.validate()?;
        // Write a sibling then replace atomically, including on Windows (persist uses ReplaceFileW).
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        use std::io::Write;
        let bytes = serde_json::to_vec_pretty(self)?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err(ProjectError::Invalid("archivo mayor de 8 MiB".into()));
        }
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn estimated_bytes(&self) -> usize {
        size_of::<Self>()
            + self.name.capacity()
            + self.objects.capacity() * size_of::<SceneObject>()
            + self
                .objects
                .iter()
                .map(|o| {
                    o.name.capacity()
                        + o.group.capacity()
                        + o.keyframes.capacity() * size_of::<Keyframe>()
                        + o.property_tracks.capacity() * size_of::<crate::curves::PropertyTrack>()
                        + o.property_tracks
                            .iter()
                            .map(|t| t.keys.capacity() * size_of::<crate::curves::ScalarKey>())
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
    pub fn next_id(&self) -> u64 {
        let max = self.objects.iter().map(|o| o.id).max().unwrap_or(0);
        if max < 9_007_199_254_740_991 {
            max + 1
        } else {
            (1..=MAX_OBJECTS as u64 + 1)
                .find(|id| !self.objects.iter().any(|o| o.id == *id))
                .unwrap()
        }
    }
}

fn bounded(v: f32, min: f32, max: f32) -> bool {
    v.is_finite() && (min..=max).contains(&v)
}
fn valid_transform(t: Transform) -> bool {
    t.position.is_finite()
        && t.position.abs().max_element() <= 30_000_000.0
        && t.rotation.is_finite()
        && t.rotation.abs().max_element() <= 36000.0
        && t.scale.is_finite()
        && t.scale.min_element() >= 0.01
        && t.scale.max_element() <= 100.0
}
