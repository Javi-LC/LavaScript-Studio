use crate::{Project, Shape, animation::evaluate};
use glam::Vec3;

pub const PARTICLE_BUDGET: usize = 8000;
pub struct Particle {
    pub position: Vec3,
    pub color: [f32; 4],
    pub size: f32,
}

/// Stateless sampling makes seeking, pausing and replay deterministic.
/// Minecraft executes the emitter independently; preview particles are never sent over the wire.
pub fn sample(project: &Project, time: f32) -> Vec<Particle> {
    let mut out = Vec::with_capacity(1024);
    sample_into(project, time, &mut out);
    out
}

pub fn sample_into(project: &Project, time: f32, particles: &mut Vec<Particle>) {
    particles.clear();
    if !time.is_finite() || time < 0.0 || time >= project.duration {
        return;
    }
    for object in &project.objects {
        let local = time - object.clip.start;
        if !object.enabled || local < 0.0 || local >= object.clip.duration + object.effect.lifetime
        {
            continue;
        }
        let current = crate::curves::evaluate_effect(object, time);
        let rate = object.effect.rate;
        let last =
            ((local * rate).floor() as u32).min((object.clip.duration * rate).ceil() as u32 - 1);
        let first = ((local - object.effect.lifetime).max(0.0) * rate).ceil() as u32;
        let static_matrix = object
            .keyframes
            .is_empty()
            .then(|| object.transform.matrix());
        for i in (first..=last).rev() {
            if particles.len() >= PARTICLE_BUDGET {
                return;
            }
            let born = i as f32 / rate;
            let age = local - born;
            let e = crate::curves::evaluate_effect(object, born + object.clip.start);
            let p = emission_point(e.shape, e.radius, i);
            let matrix = static_matrix
                .unwrap_or_else(|| evaluate(object, born + object.clip.start).matrix());
            let mut position = matrix.transform_point3(p);
            position.y += e.speed * age - 0.5 * e.gravity * age * age;
            particles.push(Particle {
                position,
                color: [
                    current.color[0],
                    current.color[1],
                    current.color[2],
                    (1.0 - age / e.lifetime).max(0.0),
                ],
                size: current.size,
            });
        }
    }
}

pub fn emission_point(shape: Shape, radius: f32, i: u32) -> Vec3 {
    let f = (i as f32 * 0.618_034).fract();
    let angle = i as f32 * 2.399_963_1;
    match shape {
        Shape::Point => Vec3::ZERO,
        Shape::Ring => Vec3::new(angle.cos(), 0.0, angle.sin()) * radius,
        Shape::Line => Vec3::new((f * 2.0 - 1.0) * radius, 0.0, 0.0),
        Shape::Box => {
            Vec3::new(
                f * 2.0 - 1.0,
                (i.wrapping_mul(37) % 101) as f32 / 50.0 - 1.0,
                (i.wrapping_mul(53) % 103) as f32 / 51.0 - 1.0,
            ) * radius
        }
        Shape::Sphere => {
            let y = f * 2.0 - 1.0;
            let r = (1.0 - y * y).sqrt();
            Vec3::new(angle.cos() * r, y, angle.sin() * r) * radius
        }
        Shape::Cone => {
            let height = (i.wrapping_mul(37) % 101) as f32 / 100.0;
            Vec3::new(angle.cos() * height, height, angle.sin() * height) * radius
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrub_is_deterministic_and_bounded() {
        let p = Project::default();
        let a = sample(&p, 1.0);
        let b = sample(&p, 1.0);
        assert_eq!(a.len(), b.len());
        assert_eq!(a[12].position, b[12].position);
        assert!(sample(&p, -1.0).is_empty());
        assert!(sample(&p, p.duration).is_empty());
        assert!(a.len() <= PARTICLE_BUDGET);
    }
}

#[cfg(test)]
mod extended_tests {
    use super::*;
    use crate::curves::{self, Property};
    #[test]
    fn particles_finish_their_lives_after_a_short_clip() {
        let mut p = Project::default();
        p.objects[0].clip.duration = 1.0;
        assert!(!sample(&p, 1.5).is_empty());
        assert!(sample(&p, 3.1).is_empty());
    }
    #[test]
    fn scalar_animation_changes_particle_color_and_size_when_scrubbing() {
        let mut p = Project::default();
        curves::insert_property(&mut p.objects[0], Property::Red, 0.0, 1.0);
        curves::insert_property(&mut p.objects[0], Property::Red, 2.0, 0.0);
        curves::insert_property(&mut p.objects[0], Property::Size, 0.0, 0.1);
        curves::insert_property(&mut p.objects[0], Property::Size, 2.0, 0.5);
        let a = sample(&p, 0.0);
        let b = sample(&p, 2.0);
        assert_eq!(a[0].color[0], 1.0);
        assert_eq!(b[0].color[0], 0.0);
        assert_eq!(b[0].size, 0.5);
    }
    #[test]
    fn sphere_is_on_the_surface_and_cone_is_bounded() {
        for i in 0..1000 {
            let p = emission_point(Shape::Sphere, 3.0, i);
            assert!((p.length() - 3.0).abs() < 0.0001);
            let c = emission_point(Shape::Cone, 3.0, i);
            assert!((0.0..=3.0).contains(&c.y));
            assert!((c.x * c.x + c.z * c.z).sqrt() <= c.y + 0.0001);
        }
    }
}
