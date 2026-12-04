use lava_core::{Project, ProjectError};

#[test]
fn save_replace_and_reload_preserve_project() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("show.lava");
    let mut p = Project::default();
    p.save(&file).unwrap();
    p.name = "Modificado".into();
    p.save(&file).unwrap();
    assert_eq!(Project::load(&file).unwrap(), p);
}

#[test]
fn rejects_versions_duplicates_and_invalid_tracks() {
    let mut p = Project {
        format_version: 999,
        ..Default::default()
    };
    assert!(matches!(p.validate(), Err(ProjectError::Invalid(_))));
    p.format_version = lava_core::FORMAT_VERSION;
    p.objects.push(p.objects[0].clone());
    assert!(p.validate().is_err());
    p.objects.pop();
    p.objects[0].clip.duration = 100.0;
    assert!(p.validate().is_err());
    p.objects[0].clip.duration = 12.0;
    p.objects[0].effect.rate = f32::NAN;
    assert!(p.validate().is_err());
}

#[test]
fn future_version_fails_before_overwriting_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("future.lava");
    let raw = serde_json::to_string(&Project::default())
        .unwrap()
        .replace("\"format_version\":2", "\"format_version\":42");
    std::fs::write(&file, &raw).unwrap();
    assert!(Project::load(&file).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), raw);
}

#[test]
fn legacy_v1_is_migrated_in_memory_and_preserved_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.lava");
    let legacy = include_str!("../../../examples/anillo.lava");
    std::fs::write(&path, legacy).unwrap();
    let p = Project::load(&path).unwrap();
    assert_eq!(p.format_version, 2);
    assert!(p.objects[0].property_tracks.is_empty());
    assert!(!p.objects[0].locked);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), legacy);
    p.save(&path).unwrap();
    assert_eq!(Project::load(&path).unwrap(), p);
}
#[test]
fn v2_curves_roundtrip_and_invalid_curves_are_rejected() {
    let p: Project =
        serde_json::from_str(include_str!("../../../examples/animated-v2.lava")).unwrap();
    p.validate().unwrap();
    let bytes = serde_json::to_vec(&p).unwrap();
    assert_eq!(serde_json::from_slice::<Project>(&bytes).unwrap(), p);
    let mut invalid = p;
    let duplicate = invalid.objects[0].property_tracks[0].clone();
    invalid.objects[0].property_tracks.push(duplicate);
    assert!(invalid.validate().is_err());
}
