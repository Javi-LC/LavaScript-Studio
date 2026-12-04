use crate::{Emitter, ProjectError, SceneObject};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Property {
    Radius,
    Speed,
    Gravity,
    Size,
    Red,
    Green,
    Blue,
}

impl Property {
    pub const ALL: [Self; 7] = [
        Self::Radius,
        Self::Speed,
        Self::Gravity,
        Self::Size,
        Self::Red,
        Self::Green,
        Self::Blue,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Radius => "Radio",
            Self::Speed => "Velocidad Y",
            Self::Gravity => "Gravedad",
            Self::Size => "Tamaño",
            Self::Red => "Color R",
            Self::Green => "Color G",
            Self::Blue => "Color B",
        }
    }
    pub fn bounds(self) -> (f32, f32) {
        match self {
            Self::Radius => (0.0, 128.0),
            Self::Speed | Self::Gravity => (-30.0, 30.0),
            Self::Size => (0.01, 1.0),
            _ => (0.0, 1.0),
        }
    }
    pub fn get(self, e: &Emitter) -> f32 {
        match self {
            Self::Radius => e.radius,
            Self::Speed => e.speed,
            Self::Gravity => e.gravity,
            Self::Size => e.size,
            Self::Red => e.color[0],
            Self::Green => e.color[1],
            Self::Blue => e.color[2],
        }
    }
    pub fn set(self, e: &mut Emitter, value: f32) {
        let (a, b) = self.bounds();
        let value = value.clamp(a, b);
        match self {
            Self::Radius => e.radius = value,
            Self::Speed => e.speed = value,
            Self::Gravity => e.gravity = value,
            Self::Size => e.size = value,
            Self::Red => e.color[0] = value,
            Self::Green => e.color[1] = value,
            Self::Blue => e.color[2] = value,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveMode {
    #[default]
    Linear,
    Smooth,
    Step,
    Cubic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarKey {
    pub time: f32,
    pub value: f32,
    pub interpolation: CurveMode,
    #[serde(default)]
    pub tangent_in: f32,
    #[serde(default)]
    pub tangent_out: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyTrack {
    pub property: Property,
    pub keys: Vec<ScalarKey>,
}

impl PropertyTrack {
    pub fn evaluate(&self, time: f32) -> Option<f32> {
        let first = self.keys.first()?;
        let right = self.keys.partition_point(|k| k.time <= time);
        let v = if right == 0 {
            first.value
        } else if right == self.keys.len() {
            self.keys.last()?.value
        } else {
            let a = &self.keys[right - 1];
            let b = &self.keys[right];
            let dt = b.time - a.time;
            let u = (time - a.time) / dt;
            match a.interpolation {
                CurveMode::Step => a.value,
                CurveMode::Linear => a.value + (b.value - a.value) * u,
                CurveMode::Smooth => a.value + (b.value - a.value) * u * u * (3.0 - 2.0 * u),
                CurveMode::Cubic => {
                    let u2 = u * u;
                    let u3 = u2 * u;
                    (2.0 * u3 - 3.0 * u2 + 1.0) * a.value
                        + (u3 - 2.0 * u2 + u) * dt * a.tangent_out
                        + (-2.0 * u3 + 3.0 * u2) * b.value
                        + (u3 - u2) * dt * b.tangent_in
                }
            }
        };
        let (min, max) = self.property.bounds();
        Some(v.clamp(min, max))
    }
    pub fn insert(&mut self, time: f32, value: f32) -> bool {
        if !time.is_finite() || !value.is_finite() {
            return false;
        }
        if let Some(key) = self
            .keys
            .iter_mut()
            .find(|k| (k.time - time).abs() <= 0.001)
        {
            key.value = value;
            return true;
        }
        if self.keys.len() >= 1024 {
            return false;
        }
        self.keys.push(ScalarKey {
            time,
            value,
            interpolation: CurveMode::Smooth,
            tangent_in: 0.0,
            tangent_out: 0.0,
        });
        self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        true
    }
    pub fn validate(&self, duration: f32) -> Result<(), ProjectError> {
        let (min, max) = self.property.bounds();
        let mut previous = -1.0;
        if self.keys.is_empty() || self.keys.len() > 1024 {
            return Err(ProjectError::Invalid(
                "curva vacía o demasiado grande".into(),
            ));
        }
        for k in &self.keys {
            if !k.time.is_finite()
                || k.time < 0.0
                || k.time > duration
                || k.time <= previous
                || !k.value.is_finite()
                || !(min..=max).contains(&k.value)
                || !k.tangent_in.is_finite()
                || !k.tangent_out.is_finite()
                || k.tangent_in.abs() > 10000.0
                || k.tangent_out.abs() > 10000.0
            {
                return Err(ProjectError::Invalid("clave de propiedad inválida".into()));
            }
            previous = k.time;
        }
        Ok(())
    }
}

pub fn evaluate_effect(object: &SceneObject, scene_time: f32) -> Emitter {
    let mut e = object.effect.clone();
    let time = scene_time - object.clip.start;
    for track in &object.property_tracks {
        if let Some(value) = track.evaluate(time) {
            track.property.set(&mut e, value);
        }
    }
    e
}

pub fn insert_property(
    object: &mut SceneObject,
    property: Property,
    time: f32,
    value: f32,
) -> bool {
    let time = time.clamp(0.0, object.clip.duration);
    let (min, max) = property.bounds();
    let value = value.clamp(min, max);
    if let Some(track) = object
        .property_tracks
        .iter_mut()
        .find(|t| t.property == property)
    {
        track.insert(time, value)
    } else {
        let mut track = PropertyTrack {
            property,
            keys: vec![],
        };
        let inserted = track.insert(time, value);
        if inserted {
            object.property_tracks.push(track);
        }
        inserted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_and_exact_keys() {
        let mut t = PropertyTrack {
            property: Property::Radius,
            keys: vec![],
        };
        t.insert(0.0, 1.0);
        t.insert(2.0, 5.0);
        for mode in [CurveMode::Linear, CurveMode::Smooth, CurveMode::Cubic] {
            t.keys[0].interpolation = mode;
            assert_eq!(t.evaluate(1.0), Some(3.0));
        }
        t.keys[0].interpolation = CurveMode::Step;
        assert_eq!(t.evaluate(1.999), Some(1.0));
        assert_eq!(t.evaluate(2.0), Some(5.0));
        assert_eq!(t.evaluate(-1.0), Some(1.0));
        assert_eq!(t.evaluate(20.0), Some(5.0));
    }
    #[test]
    fn cubic_tangents_are_effective_and_overshoot_is_bounded() {
        let mut t = PropertyTrack {
            property: Property::Size,
            keys: vec![],
        };
        t.insert(0.0, 0.2);
        t.insert(1.0, 0.8);
        t.keys[0].interpolation = CurveMode::Cubic;
        t.keys[0].tangent_out = 20.0;
        assert_eq!(t.evaluate(0.5), Some(1.0));
        t.validate(1.0).unwrap();
        t.keys[1].time = 0.0;
        assert!(t.validate(1.0).is_err());
    }
}
