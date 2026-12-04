use crate::{ClientMessage, Envelope, MAX_MESSAGE_BYTES, Patch};
use lava_core::{Project, ProjectError};

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("{0}")]
    InvalidProject(#[from] ProjectError),
    #[error("El cambio supera el límite de 2 MiB del protocolo")]
    TooLarge,
    #[error("Confirmación con revisión inesperada; vuelve a conectar")]
    Revision,
    #[error("Error al serializar el cambio: {0}")]
    Json(#[from] serde_json::Error),
}

/// Plans only against the confirmed snapshot. An in-flight snapshot must not replace it yet.
pub fn plan_update(
    confirmed: Option<&Project>,
    current: &Project,
    revision: u64,
) -> Result<Option<ClientMessage>, SyncError> {
    current.validate()?;
    let message = if let Some(old) = confirmed {
        Patch::between(old, current).map(|patch| ClientMessage::Patch {
            base_revision: revision,
            patch,
        })
    } else {
        Some(ClientMessage::Load {
            project: current.clone(),
        })
    };
    if let Some(message) = &message
        && serde_json::to_vec(&Envelope::new(0, message))?.len() + 64 > MAX_MESSAGE_BYTES
    {
        return Err(SyncError::TooLarge);
    }
    Ok(message)
}
pub fn acknowledge(
    expected_id: u64,
    received_id: u64,
    base_revision: u64,
    new_revision: u64,
) -> Result<bool, SyncError> {
    if expected_id != received_id {
        return Ok(false);
    }
    if base_revision.checked_add(1) != Some(new_revision) {
        return Err(SyncError::Revision);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_ack_does_not_drop_edits_made_while_a_patch_was_in_flight() {
        let confirmed = Project::default();
        let mut first = confirmed.clone();
        first.objects[0].effect.radius = 3.0;
        let mut latest = first.clone();
        latest.objects[0].effect.radius = 4.0;
        let Some(ClientMessage::Patch {
            base_revision,
            patch,
        }) = plan_update(Some(&confirmed), &first, 8).unwrap()
        else {
            panic!()
        };
        assert_eq!(base_revision, 8);
        let acknowledged = patch.apply(&confirmed).unwrap();
        assert!(!acknowledge(5, 4, 8, 9).unwrap());
        assert!(acknowledge(5, 5, 8, 9).unwrap());
        let Some(ClientMessage::Patch {
            base_revision,
            patch,
        }) = plan_update(Some(&acknowledged), &latest, 9).unwrap()
        else {
            panic!()
        };
        assert_eq!(base_revision, 9);
        assert_eq!(patch.apply(&acknowledged).unwrap(), latest);
    }
    #[test]
    fn rejects_wrong_revisions_and_oversized_payloads() {
        assert!(acknowledge(5, 5, 8, 8).is_err());
        assert!(acknowledge(5, 5, 8, 10).is_err());
        let mut p = Project::default();
        for i in 2..=128 {
            let mut object = p.objects[0].clone();
            object.id = i;
            for k in 0..1024 {
                object.keyframes.push(lava_core::Keyframe {
                    time: k as f32 / 100.0,
                    transform: object.transform,
                    interpolation: lava_core::Interpolation::Linear,
                });
            }
            p.objects.push(object);
        }
        assert!(matches!(plan_update(None, &p, 0), Err(SyncError::TooLarge)));
    }
}
