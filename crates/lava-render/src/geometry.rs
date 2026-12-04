use glam::Vec3;
use lava_core::{SceneObject, Shape, animation, curves};

/// The same world-space guides are used by rendering and picking.
pub fn wire_segments(o: &SceneObject, time: f32, mut line: impl FnMut(Vec3, Vec3)) {
    let matrix = animation::evaluate(o, time).matrix();
    let radius = curves::evaluate_effect(o, time).radius.max(0.15);
    let mut local = |a, b| line(matrix.transform_point3(a), matrix.transform_point3(b));
    let circle = |axis: usize, height: f32, r: f32, draw: &mut dyn FnMut(Vec3, Vec3)| {
        for i in 0..64 {
            let a = i as f32 * std::f32::consts::TAU / 64.0;
            let b = (i + 1) as f32 * std::f32::consts::TAU / 64.0;
            let mut p = Vec3::ZERO;
            let mut q = Vec3::ZERO;
            p[axis] = height;
            q[axis] = height;
            p[(axis + 1) % 3] = a.cos() * r;
            p[(axis + 2) % 3] = a.sin() * r;
            q[(axis + 1) % 3] = b.cos() * r;
            q[(axis + 2) % 3] = b.sin() * r;
            draw(p, q);
        }
    };
    match o.effect.shape {
        Shape::Ring => circle(1, 0.0, radius, &mut local),
        Shape::Sphere => {
            for axis in 0..3 {
                circle(axis, 0.0, radius, &mut local);
            }
        }
        Shape::Cone => {
            circle(1, radius, radius, &mut local);
            for p in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                local(Vec3::ZERO, (p + Vec3::Y) * radius);
            }
        }
        Shape::Line => local(Vec3::NEG_X * radius, Vec3::X * radius),
        Shape::Box | Shape::Point => {
            let r = if o.effect.shape == Shape::Point {
                0.15
            } else {
                radius
            };
            for axis in 0..3 {
                for a in [-1.0, 1.0] {
                    for b in [-1.0, 1.0] {
                        let mut p = Vec3::ZERO;
                        p[axis] = -r;
                        p[(axis + 1) % 3] = a * r;
                        p[(axis + 2) % 3] = b * r;
                        let mut q = p;
                        q[axis] = r;
                        local(p, q);
                    }
                }
            }
        }
    }
}
