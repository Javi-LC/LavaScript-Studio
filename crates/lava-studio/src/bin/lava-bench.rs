//! Local CPU sampler benchmark. Does not measure GPU time, FPS or Minecraft TPS.
use lava_core::{
    animation,
    curves::{self, Property},
    effects, *,
};
use std::time::Instant;
fn main() {
    for (name, objects, animated) in [
        ("static", 8, false),
        ("curves", 16, true),
        ("dense_keys", 128, true),
    ] {
        let mut p = Project {
            duration: 30.0,
            objects: vec![],
            ..Default::default()
        };
        for id in 1..=objects {
            let mut o = SceneObject::new(id, Shape::Sphere, 30.0);
            o.effect.rate = 500.0;
            o.effect.lifetime = 10.0;
            if animated {
                for index in 0..if name == "dense_keys" { 1024 } else { 32 } {
                    let time = index as f32 * 0.02;
                    o.transform.position.x = (time * 0.5).sin() * 2.0;
                    animation::insert_key(&mut o, time, Interpolation::Smooth);
                }
                curves::insert_property(&mut o, Property::Radius, 0.0, 1.0);
                curves::insert_property(&mut o, Property::Radius, 30.0, 4.0);
            }
            p.objects.push(o);
        }
        p.validate().unwrap();
        let mut particles = Vec::with_capacity(effects::PARTICLE_BUDGET);
        let mut timings = vec![];
        for frame in 0..140 {
            let time = 5.0 + (frame as f32 / 60.0);
            let start = Instant::now();
            effects::sample_into(&p, time, &mut particles);
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            if frame >= 20 {
                timings.push(ms);
            }
            assert!(particles.iter().all(|p| p.position.is_finite()));
        }
        timings.sort_by(f64::total_cmp);
        println!(
            "CPU_SAMPLE {name} objects={objects} particles={} median_ms={:.3} p95_ms={:.3} particle_upload_bytes={}",
            particles.len(),
            timings[timings.len() / 2],
            timings[timings.len() * 95 / 100],
            particles.len() * 32
        );
    }
}
