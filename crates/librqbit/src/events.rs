use librqbit_core::Id20;
use serde::{Serialize, Serializer};
use tokio::sync::broadcast;

use crate::session::TorrentId;

const EVENT_CHANNEL_CAPACITY: usize = 256;

fn serialize_info_hash<S>(id: &Id20, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    id.as_string().serialize(serializer)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TorrentEvent {
    pub id: TorrentId,
    #[serde(serialize_with = "serialize_info_hash")]
    pub info_hash: Id20,
    #[serde(flatten)]
    pub kind: TorrentEventKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum TorrentEventKind {
    Added,
    Started,
    Paused,
    Completed,
    Deleted { delete_files: bool },
    Error { message: String },
}

impl TorrentEventKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Started => "started",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Deleted { .. } => "deleted",
            Self::Error { .. } => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SessionEventBus {
    event_tx: broadcast::Sender<TorrentEvent>,
}

impl SessionEventBus {
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        Self { event_tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TorrentEvent> {
        self.event_tx.subscribe()
    }

    pub(crate) fn new_torrent_bus(&self, id: TorrentId, info_hash: Id20) -> TorrentEventBus {
        TorrentEventBus {
            id,
            info_hash,
            session_bus: self.clone(),
        }
    }
}

impl Default for SessionEventBus {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TorrentEventBus {
    id: TorrentId,
    info_hash: Id20,
    session_bus: SessionEventBus,
}

impl TorrentEventBus {
    pub(crate) fn emit(&self, kind: TorrentEventKind) {
        let _ = self.session_bus.event_tx.send(TorrentEvent {
            id: self.id,
            info_hash: self.info_hash,
            kind,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn sample_hash() -> Id20 {
        Id20::from_str("08ada5a7a6183aae1e09d831df6748d566095a10").unwrap()
    }

    #[test]
    fn test_torrent_event_json_serialization() {
        let hash = sample_hash();
        let cases = vec![
            (
                TorrentEventKind::Added,
                "added",
                serde_json::json!({
                    "id": 7,
                    "info_hash": "08ada5a7a6183aae1e09d831df6748d566095a10",
                    "event": "added",
                }),
            ),
            (
                TorrentEventKind::Started,
                "started",
                serde_json::json!({
                    "id": 7,
                    "info_hash": "08ada5a7a6183aae1e09d831df6748d566095a10",
                    "event": "started",
                }),
            ),
            (
                TorrentEventKind::Paused,
                "paused",
                serde_json::json!({
                    "id": 7,
                    "info_hash": "08ada5a7a6183aae1e09d831df6748d566095a10",
                    "event": "paused",
                }),
            ),
            (
                TorrentEventKind::Completed,
                "completed",
                serde_json::json!({
                    "id": 7,
                    "info_hash": "08ada5a7a6183aae1e09d831df6748d566095a10",
                    "event": "completed",
                }),
            ),
            (
                TorrentEventKind::Deleted { delete_files: true },
                "deleted",
                serde_json::json!({
                    "id": 7,
                    "info_hash": "08ada5a7a6183aae1e09d831df6748d566095a10",
                    "event": "deleted",
                    "delete_files": true,
                }),
            ),
            (
                TorrentEventKind::Error {
                    message: "disk full".to_owned(),
                },
                "error",
                serde_json::json!({
                    "id": 7,
                    "info_hash": "08ada5a7a6183aae1e09d831df6748d566095a10",
                    "event": "error",
                    "message": "disk full",
                }),
            ),
        ];

        for (kind, expected_name, expected_json) in cases {
            assert_eq!(kind.as_str(), expected_name);
            let ev = TorrentEvent {
                id: 7,
                info_hash: hash,
                kind,
            };
            let actual = serde_json::to_value(&ev).unwrap();
            assert_eq!(actual, expected_json);
            assert!(actual["info_hash"].as_str().unwrap().len() == 40);
        }
    }
}
