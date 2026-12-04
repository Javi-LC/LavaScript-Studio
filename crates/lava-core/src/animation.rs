use crate::{Interpolation, Keyframe, SceneObject, Transform};

pub fn evaluate(object: &SceneObject, scene_time: f32) -> Transform {
    let t = scene_time - object.clip.start;
    let keys = &object.keyframes;
    if keys.is_empty() {
        return object.transform;
    }
    if t <= keys[0].time {
        return keys[0].transform;
    }
    let right = keys.partition_point(|k| k.time <= t);
    if right < keys.len() {
        let a = &keys[right - 1];
        let b = &keys[right];
        let mut u = (t - a.time) / (b.time - a.time);
        u = match a.interpolation {
            Interpolation::Linear => u,
            Interpolation::Smooth => u * u * (3.0 - 2.0 * u),
            Interpolation::Step => 0.0,
        };
        return a.transform.blend(b.transform, u);
    }
    keys.last().unwrap().transform
}

pub fn insert_key(object: &mut SceneObject, time: f32, interpolation: Interpolation) {
    let time = time.clamp(0.0, object.clip.duration);
    if object.keyframes.len() >= 1024
        && !object
            .keyframes
            .iter()
            .any(|k| (k.time - time).abs() <= 0.001)
    {
        return;
    }
    object.keyframes.retain(|k| (k.time - time).abs() > 0.001);
    object.keyframes.push(Keyframe {
        time,
        transform: object.transform,
        interpolation,
    });
    object.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
}

pub struct Playback {
    pub time: f32,
    pub playing: bool,
    pub looping: bool,
    pub speed: f32,
    pub range: Option<[f32; 2]>,
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            time: 0.0,
            playing: false,
            looping: false,
            speed: 1.0,
            range: None,
        }
    }
}

impl Playback {
    pub fn bounds(&self, duration: f32) -> (f32, f32) {
        if let Some([a, b]) = self.range
            && a.is_finite()
            && b.is_finite()
        {
            let a = a.clamp(0.0, (duration - 0.001).max(0.0));
            let b = b.clamp((a + 0.001).min(duration), duration);
            (a, b)
        } else {
            (0.0, duration)
        }
    }
    pub fn advance(&mut self, dt: f32, duration: f32) {
        if !self.playing || !dt.is_finite() || dt < 0.0 {
            return;
        }
        let (start, end) = self.bounds(duration);
        if self.time < start {
            self.time = start;
        }
        self.time += dt.min(0.25) * self.speed.clamp(0.1, 4.0);
        if self.time >= end {
            if self.looping {
                self.time = start + (self.time - start) % (end - start);
            } else {
                self.time = end;
                self.playing = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Shape, Transform};
    use glam::Vec3;
    #[test]
    fn interpolates_and_clamps_in_clip_local_time() {
        let mut o = SceneObject::new(1, Shape::Point, 4.0);
        o.clip.start = 3.0;
        insert_key(&mut o, 0.0, Interpolation::Linear);
        o.transform.position = Vec3::new(4.0, 0.0, 0.0);
        insert_key(&mut o, 4.0, Interpolation::Smooth);
        assert_eq!(evaluate(&o, 2.0), Transform::default());
        assert!((evaluate(&o, 5.0).position.x - 2.0).abs() < 1e-5);
        assert_eq!(evaluate(&o, 20.0).position.x, 4.0);
        o.keyframes[0].interpolation = Interpolation::Step;
        assert_eq!(evaluate(&o, 5.0).position.x, 0.0);
        assert_eq!(evaluate(&o, 7.0).position.x, 4.0);
    }
    #[test]
    fn end_stops_and_loop_preserves_remainder() {
        let mut p = Playback {
            time: 0.9,
            playing: true,
            looping: false,
            ..Default::default()
        };
        p.advance(0.2, 1.0);
        assert!(!p.playing);
        assert_eq!(p.time, 1.0);
        p.playing = true;
        p.looping = true;
        p.advance(0.2, 1.0);
        assert!((p.time - 0.2).abs() < 1e-5);
    }
}

#[cfg(test)]
mod range_tests {
    use super::*;
    #[test]
    fn range_loop_and_speed_preserve_remainder() {
        let mut p = Playback {
            time: 3.9,
            playing: true,
            looping: true,
            range: Some([2.0, 4.0]),
            speed: 2.0,
        };
        p.advance(0.2, 12.0);
        assert!((p.time - 2.3).abs() < 0.0001);
        p.looping = false;
        p.time = 3.9;
        p.playing = true;
        p.advance(0.2, 12.0);
        assert_eq!(p.time, 4.0);
        assert!(!p.playing);
    }
    #[test]
    fn range_is_clamped_when_project_duration_shrinks() {
        let p = Playback {
            range: Some([10.0, 20.0]),
            ..Default::default()
        };
        let (start, end) = p.bounds(5.0);
        assert!(start < end);
        assert_eq!(end, 5.0);
    }
}
