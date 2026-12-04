//! Document operations shared by shortcuts, menus and canvas gestures.
use crate::{Project, ProjectError, SceneObject, Transform, animation};
use glam::{Quat, Vec3};
use std::collections::BTreeSet;

pub type KeyRef = (u64, usize);
pub fn selected_center(project: &Project, ids: &BTreeSet<u64>, time: f32) -> Option<Vec3> {
    let mut center = Vec3::ZERO;
    let mut count = 0;
    for o in &project.objects {
        if ids.contains(&o.id) {
            center += animation::evaluate(o, time).position;
            count += 1;
        }
    }
    (count > 0).then(|| center / count as f32)
}
pub struct TransformDelta {
    pub pivot: Vec3,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
pub fn transform_objects(
    project: &mut Project,
    before: &Project,
    ids: &BTreeSet<u64>,
    time: f32,
    delta: TransformDelta,
) {
    let TransformDelta {
        pivot,
        translation,
        rotation,
        scale,
    } = delta;
    for object in &mut project.objects {
        if object.locked || !ids.contains(&object.id) {
            continue;
        }
        let Some(source) = before.objects.iter().find(|o| o.id == object.id) else {
            continue;
        };
        let initial = animation::evaluate(source, time);
        let (x, y, z) = (rotation * initial.quaternion()).to_euler(glam::EulerRot::XYZ);
        let t = Transform {
            position: (pivot + rotation * ((initial.position - pivot) * scale) + translation)
                .clamp(Vec3::splat(-30_000_000.0), Vec3::splat(30_000_000.0)),
            rotation: Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees()),
            scale: (initial.scale * scale).clamp(Vec3::splat(0.01), Vec3::splat(100.0)),
        };
        object.transform = t;
        if !object.keyframes.is_empty() {
            animation::insert_key(
                object,
                time - object.clip.start,
                crate::Interpolation::Linear,
            );
        }
    }
}

pub fn paste_objects(
    project: &mut Project,
    objects: &[SceneObject],
    offset: Vec3,
) -> Result<Vec<u64>, ProjectError> {
    if objects.is_empty() || project.objects.len() + objects.len() > crate::MAX_OBJECTS {
        return Err(ProjectError::Invalid(
            "no hay objetos o se supera el límite de 128".into(),
        ));
    }
    let mut next = project.clone();
    let mut ids = vec![];
    for source in objects {
        let mut object = source.clone();
        object.id = next.next_id();
        object.locked = false;
        object.name = format!("{} copia", source.name.chars().take(48).collect::<String>());
        object.transform.position += offset;
        for key in &mut object.keyframes {
            key.transform.position += offset;
        }
        next.duration = next.duration.max(object.clip.start + object.clip.duration);
        ids.push(object.id);
        next.objects.push(object);
    }
    next.validate()?;
    *project = next;
    Ok(ids)
}

pub fn move_clips(
    project: &mut Project,
    initial: &Project,
    ids: &BTreeSet<u64>,
    delta: f32,
) -> f32 {
    if !delta.is_finite() {
        return 0.0;
    }
    let mut min = f32::NEG_INFINITY;
    let mut max = f32::INFINITY;
    for o in &initial.objects {
        if ids.contains(&o.id) && !o.locked {
            min = min.max(-o.clip.start);
            max = max.min(initial.duration - o.clip.start - o.clip.duration);
        }
    }
    if !min.is_finite() || min > max {
        return 0.0;
    }
    let delta = delta.clamp(min, max);
    for o in &mut project.objects {
        if ids.contains(&o.id)
            && !o.locked
            && let Some(source) = initial.objects.iter().find(|s| s.id == o.id)
        {
            o.clip.start = source.clip.start + delta;
        }
    }
    delta
}

pub fn move_keys(
    project: &mut Project,
    initial: &Project,
    keys: &BTreeSet<KeyRef>,
    delta: f32,
) -> f32 {
    if !delta.is_finite() {
        return 0.0;
    }
    let mut min = f32::NEG_INFINITY;
    let mut max = f32::INFINITY;
    for &(id, index) in keys {
        let Some(o) = initial.objects.iter().find(|o| o.id == id && !o.locked) else {
            return 0.0;
        };
        let Some(k) = o.keyframes.get(index) else {
            return 0.0;
        };
        let previous = (0..index)
            .rev()
            .find(|i| !keys.contains(&(id, *i)))
            .map_or(0.0, |i| o.keyframes[i].time + 0.001);
        let next = (index + 1..o.keyframes.len())
            .find(|i| !keys.contains(&(id, *i)))
            .map_or(o.clip.duration, |i| o.keyframes[i].time - 0.001);
        min = min.max((previous - k.time).min(0.0));
        max = max.min((next - k.time).max(0.0));
    }
    if !min.is_finite() || min > max {
        return 0.0;
    }
    let delta = delta.clamp(min, max);
    for &(id, index) in keys {
        if let (Some(o), Some(source)) = (
            project.objects.iter_mut().find(|o| o.id == id),
            initial.objects.iter().find(|o| o.id == id),
        ) {
            o.keyframes[index].time = source.keyframes[index].time + delta;
        }
    }
    delta
}

pub fn retime(object: &mut SceneObject, duration: f32) {
    let factor = duration / object.clip.duration;
    for key in &mut object.keyframes {
        key.time = (key.time * factor).min(duration);
    }
    for track in &mut object.property_tracks {
        for key in &mut track.keys {
            key.time = (key.time * factor).min(duration);
            key.tangent_in = (key.tangent_in / factor).clamp(-10000.0, 10000.0);
            key.tangent_out = (key.tangent_out / factor).clamp(-10000.0, 10000.0);
        }
    }
    object.clip.duration = duration;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Interpolation, Shape,
        curves::{Property, insert_property},
    };
    #[test]
    fn duplicate_preserves_animation_with_unique_ids_and_offset() {
        let mut p = Project::default();
        animation::insert_key(&mut p.objects[0], 0.0, Interpolation::Linear);
        let source = p.objects.clone();
        let ids = paste_objects(&mut p, &source, Vec3::X).unwrap();
        assert_eq!(ids, vec![2]);
        assert_eq!(p.objects[1].keyframes[0].transform.position.x, 1.0);
        p.validate().unwrap();
    }
    #[test]
    fn group_movement_clamps_as_one_and_locked_objects_do_not_move() {
        let mut p = Project::default();
        p.objects[0].clip.duration = 4.0;
        p.objects.push(SceneObject::new(2, Shape::Point, 4.0));
        p.objects[1].clip.start = 7.0;
        let before = p.clone();
        let ids = BTreeSet::from([1, 2]);
        assert_eq!(move_clips(&mut p, &before, &ids, 20.0), 1.0);
        assert_eq!(p.objects[0].clip.start, 1.0);
        assert_eq!(p.objects[1].clip.start, 8.0);
        p.objects[1].locked = true;
        let before = p.clone();
        move_clips(&mut p, &before, &ids, -1.0);
        assert_eq!(p.objects[0].clip.start, 0.0);
        assert_eq!(p.objects[1].clip.start, 8.0);
        p.validate().unwrap();
    }
    #[test]
    fn moving_multiple_keys_preserves_spacing_and_cannot_cross_neighbors() {
        let mut p = Project::default();
        for t in [0.0, 2.0, 4.0, 6.0] {
            animation::insert_key(&mut p.objects[0], t, Interpolation::Linear);
        }
        let before = p.clone();
        let keys = BTreeSet::from([(1, 1), (1, 2)]);
        let delta = move_keys(&mut p, &before, &keys, 10.0);
        assert!(delta < 2.0);
        assert_eq!(
            p.objects[0].keyframes[2].time - p.objects[0].keyframes[1].time,
            2.0
        );
        p.validate().unwrap();
    }
    #[test]
    fn retiming_preserves_scalar_curve_shape() {
        let mut o = SceneObject::new(1, Shape::Ring, 4.0);
        insert_property(&mut o, Property::Radius, 0.0, 1.0);
        insert_property(&mut o, Property::Radius, 4.0, 5.0);
        let old = o.property_tracks[0].evaluate(1.0);
        retime(&mut o, 8.0);
        assert_eq!(old, o.property_tracks[0].evaluate(2.0));
    }
}
