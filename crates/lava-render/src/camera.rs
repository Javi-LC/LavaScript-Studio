use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Projection {
    #[default]
    Perspective,
    Orthographic,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Camera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub projection: Projection,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 1.5, 0.0),
            yaw: 0.7,
            pitch: 0.45,
            distance: 16.0,
            projection: Projection::Perspective,
        }
    }
}
impl Camera {
    pub fn eye(&self) -> Vec3 {
        self.target
            + Vec3::new(
                self.yaw.sin() * self.pitch.cos(),
                self.pitch.sin(),
                self.yaw.cos() * self.pitch.cos(),
            ) * self.distance
    }
    fn reference_up(&self) -> Vec3 {
        if self.pitch.abs() > 1.56 {
            Vec3::NEG_Z * self.pitch.signum()
        } else {
            Vec3::Y
        }
    }
    pub fn height(&self) -> f32 {
        2.0 * self.distance * (25_f32.to_radians()).tan()
    }
    pub fn matrix(&self, aspect: f32) -> Mat4 {
        let aspect = aspect.max(0.01);
        let projection = match self.projection {
            Projection::Perspective => {
                Mat4::perspective_rh(50_f32.to_radians(), aspect, 0.05, 4000.0)
            }
            Projection::Orthographic => {
                let h = self.height() * 0.5;
                Mat4::orthographic_rh(-h * aspect, h * aspect, -h, h, 0.05, 4000.0)
            }
        };
        projection * Mat4::look_at_rh(self.eye(), self.target, self.reference_up())
    }
    pub fn right(&self) -> Vec3 {
        (self.target - self.eye())
            .normalize()
            .cross(self.reference_up())
            .normalize()
    }
    pub fn up(&self) -> Vec3 {
        self.right()
            .cross((self.target - self.eye()).normalize())
            .normalize()
    }
    pub fn orbit(&mut self, delta: Vec2) {
        self.yaw -= delta.x * 0.008;
        self.pitch = (self.pitch + delta.y * 0.008).clamp(-1.55, 1.55);
    }
    pub fn pan(&mut self, delta: Vec2) {
        self.target += (-self.right() * delta.x + self.up() * delta.y) * self.distance * 0.0015;
    }
    pub fn zoom(&mut self, scroll: f32) {
        self.distance = (self.distance * (-scroll * 0.0015).exp()).clamp(0.5, 1600.0);
    }
    pub fn preset(&mut self, axis: usize, reverse: bool) {
        self.projection = Projection::Orthographic;
        (self.yaw, self.pitch) = match axis {
            0 => (std::f32::consts::FRAC_PI_2, 0.0),
            1 => (0.0, std::f32::consts::FRAC_PI_2),
            _ => (0.0, 0.0),
        };
        if reverse {
            if axis == 1 {
                self.pitch = -self.pitch;
            } else {
                self.yaw += std::f32::consts::PI;
            }
        }
    }
    pub fn frame(&mut self, min: Vec3, max: Vec3) {
        self.target = (min + max) * 0.5;
        self.distance = ((max - min).length() * 1.35).clamp(3.0, 1600.0);
    }
    pub fn project(&self, point: Vec3, size: Vec2) -> Option<Vec2> {
        let p = self.matrix(size.x / size.y.max(1.0)) * point.extend(1.0);
        if p.w <= 0.0 || p.z < 0.0 || p.z > p.w {
            return None;
        }
        let p = p.truncate() / p.w;
        Some(Vec2::new(
            (p.x + 1.0) * size.x * 0.5,
            (1.0 - p.y) * size.y * 0.5,
        ))
    }
    pub fn ray(&self, pixel: Vec2, size: Vec2) -> (Vec3, Vec3) {
        let inverse = self.matrix(size.x / size.y.max(1.0)).inverse();
        let x = pixel.x / size.x.max(1.0) * 2.0 - 1.0;
        let y = 1.0 - pixel.y / size.y.max(1.0) * 2.0;
        let a = inverse.project_point3(Vec3::new(x, y, 0.0));
        let b = inverse.project_point3(Vec3::new(x, y, 0.99));
        (a, (b - a).normalize())
    }
    pub fn valid(&self) -> bool {
        self.target.is_finite()
            && self.target.abs().max_element() < 30_000_000.0
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.pitch.abs() <= std::f32::consts::FRAC_PI_2
            && self.distance.is_finite()
            && (0.5..=1600.0).contains(&self.distance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_and_picking_ray_agree_in_all_views() {
        let mut c = Camera::default();
        let size = Vec2::new(1000.0, 600.0);
        for view in 0..4 {
            if view < 3 {
                c.preset(view, false);
            } else {
                c.projection = Projection::Perspective;
            }
            let p = c.target + c.right() * 1.3 + c.up() * 0.7;
            let pixel = c.project(p, size).unwrap();
            let (a, d) = c.ray(pixel, size);
            assert!(d.cross(p - a).length() < 0.002);
            assert!(c.matrix(1.5).is_finite());
        }
    }
    #[test]
    fn navigation_stays_finite_at_top_and_bottom() {
        let mut c = Camera::default();
        for reverse in [false, true] {
            c.preset(1, reverse);
            c.pan(Vec2::new(20.0, 30.0));
            c.zoom(1000.0);
            assert!(c.valid());
            assert!(c.right().is_finite());
        }
    }
}
