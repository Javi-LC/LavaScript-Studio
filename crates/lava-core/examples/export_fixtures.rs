use glam::Vec3;
use lava_core::{
    animation,
    curves::{self, CurveMode, Property},
    effects, *,
};
fn main() {
    let mut p = Project {
        name: "Órbita y cono · curvas".into(),
        ..Default::default()
    };
    let o = &mut p.objects[0];
    o.name = "Órbita".into();
    o.group = "Escenario".into();
    o.effect.shape = Shape::Sphere;
    o.clip = Clip {
        start: 1.0,
        duration: 4.0,
    };
    animation::insert_key(o, 0.0, Interpolation::Smooth);
    o.transform.position = Vec3::new(4.0, 2.0, 0.0);
    o.transform.rotation.y = 90.0;
    o.transform.scale = Vec3::new(1.5, 1.0, 1.5);
    animation::insert_key(o, 4.0, Interpolation::Smooth);
    for (property, a, b) in [
        (Property::Radius, 1.0, 3.0),
        (Property::Speed, 1.0, 3.0),
        (Property::Red, 1.0, 0.2),
        (Property::Green, 0.32, 0.8),
        (Property::Size, 0.06, 0.15),
    ] {
        curves::insert_property(o, property, 0.0, a);
        curves::insert_property(o, property, 4.0, b);
    }
    o.property_tracks[0].keys[0].interpolation = CurveMode::Cubic;
    o.property_tracks[0].keys[0].tangent_out = 0.7;
    o.property_tracks[0].keys[1].tangent_in = 0.3;
    let mut cone = SceneObject::new(2, Shape::Cone, 8.0);
    cone.name = "Cono".into();
    cone.group = "Escenario".into();
    cone.effect.rate = 20.0;
    cone.effect.gravity = 0.2;
    cone.transform.position = Vec3::new(-4.0, 0.5, 0.0);
    p.objects.push(cone);
    p.validate().unwrap();
    std::fs::write(
        "examples/animated-v2.lava",
        serde_json::to_vec_pretty(&p).unwrap(),
    )
    .unwrap();
    let samples:Vec<_>=[0.0,0.5,1.0,2.0,3.0,5.0,6.0,7.0,10.0,12.0].into_iter().map(|time|{let points=effects::sample(&p,time);let indices:std::collections::BTreeSet<_>=[0,1,points.len()/2,points.len().saturating_sub(1)].into_iter().filter(|i|*i<points.len()).collect();let selected:Vec<_>=indices.into_iter().map(|index|{let pt=&points[index];serde_json::json!({"index":index,"position":pt.position.to_array(),"color":&pt.color[..3],"size":pt.size})}).collect();serde_json::json!({"time":time,"count":points.len(),"points":selected})}).collect();
    std::fs::write(
        "examples/sampling-v2.json",
        serde_json::to_vec_pretty(&serde_json::json!({"project":p,"samples":samples})).unwrap(),
    )
    .unwrap();
}
