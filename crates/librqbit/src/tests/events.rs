use std::{any::TypeId, path::Path, time::Duration};

use anyhow::{Context, bail};
use tempfile::TempDir;
use tokio::sync::broadcast;
use tokio::time::timeout;

use crate::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, CreateTorrentOptions,
    Session, SessionOptions, TorrentEvent, TorrentEventKind, create_torrent,
    spawn_utils::BlockingSpawner,
    storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage},
    tests::{
        fake_peer::{PIECE_LEN, SeederOpts, run, start_seeder},
        test_util::create_default_random_dir_with_torrents,
    },
    torrent_state::{ManagedTorrentShared, TorrentMetadata},
};

fn test_session_opts() -> SessionOptions {
    SessionOptions {
        dht: None,
        persistence: None,
        connect: Some(ConnectionOptions::default()),
        ipv4_only: true,
        disable_local_service_discovery: true,
        ..Default::default()
    }
}

async fn recv_event(rx: &mut broadcast::Receiver<TorrentEvent>) -> anyhow::Result<TorrentEvent> {
    timeout(Duration::from_secs(10), rx.recv())
        .await
        .context("timed out waiting for torrent event")?
        .context("event channel closed unexpectedly")
}

async fn assert_no_event(rx: &mut broadcast::Receiver<TorrentEvent>, dur: Duration) {
    match timeout(dur, rx.recv()).await {
        Err(_) => {}
        Ok(Ok(ev)) => panic!("unexpected torrent event: {ev:?}"),
        Ok(Err(e)) => panic!("unexpected event channel error: {e:?}"),
    }
}

#[derive(Clone, Copy)]
enum FailMode {
    FailTake,
    FailWrite,
}

#[derive(Clone)]
struct FailingStorageFactory(FailMode);

struct FailingStorage(FailMode);

impl StorageFactory for FailingStorageFactory {
    type Storage = FailingStorage;

    fn create(
        &self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<Self::Storage> {
        Ok(FailingStorage(self.0))
    }

    fn is_type_id(&self, _type_id: TypeId) -> bool {
        false
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

impl TorrentStorage for FailingStorage {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    fn pread_exact(&self, _file_id: usize, _offset: u64, _buf: &mut [u8]) -> anyhow::Result<()> {
        bail!("no local data")
    }

    fn pwrite_all(&self, _file_id: usize, _offset: u64, _buf: &[u8]) -> anyhow::Result<()> {
        match self.0 {
            FailMode::FailTake => Ok(()),
            FailMode::FailWrite => bail!("injected disk write failure"),
        }
    }

    fn remove_file(&self, _file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn remove_directory_if_empty(&self, _path: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn ensure_file_length(&self, _file_id: usize, _length: u64) -> anyhow::Result<()> {
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        match self.0 {
            FailMode::FailTake => bail!("injected check failure"),
            FailMode::FailWrite => Ok(Box::new(FailingStorage(self.0))),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn test_events_full_lifecycle() -> anyhow::Result<()> {
    run(async {
        let seed = start_seeder(SeederOpts::default()).await?;
        let dir = TempDir::with_prefix("rqbit_events_lifecycle")?;
        let session = Session::new_with_opts(dir.path().into(), test_session_opts()).await?;
        let mut rx = session.subscribe_events();

        let resp = session
            .add_torrent(
                AddTorrent::from_bytes(seed.torrent_bytes.clone()),
                Some(AddTorrentOptions {
                    paused: false,
                    initial_peers: Some(vec![seed.addr()]),
                    ..Default::default()
                }),
            )
            .await?;
        let id = resp.into_handle().context("into_handle")?.id();
        let handle = session.get(id.into()).context("get handle")?;

        let ev1 = recv_event(&mut rx).await?;
        let ev2 = recv_event(&mut rx).await?;
        let ev3 = recv_event(&mut rx).await?;
        assert_eq!(
            (ev1, ev2, ev3),
            (
                TorrentEvent {
                    id,
                    info_hash: seed.info_hash,
                    kind: TorrentEventKind::Added,
                },
                TorrentEvent {
                    id,
                    info_hash: seed.info_hash,
                    kind: TorrentEventKind::Started,
                },
                TorrentEvent {
                    id,
                    info_hash: seed.info_hash,
                    kind: TorrentEventKind::Completed,
                },
            )
        );

        timeout(Duration::from_secs(10), handle.wait_until_completed()).await??;
        // Verify Completed is emitted only once.
        assert_no_event(&mut rx, Duration::from_millis(100)).await;

        session.pause(&handle).await?;
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Paused,
            }
        );

        session.unpause(&handle).await?;
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Started,
            }
        );

        // Deleting a live torrent must emit only Deleted (no spurious Paused).
        session.delete(id.into(), false).await?;
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Deleted {
                    delete_files: false
                },
            }
        );
        assert_no_event(&mut rx, Duration::from_millis(50)).await;

        // Re-add and delete with delete_files = true.
        let id2 = session
            .add_torrent(
                AddTorrent::from_bytes(seed.torrent_bytes.clone()),
                Some(AddTorrentOptions {
                    paused: true,
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("into_handle")?
            .id();
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id: id2,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Added,
            }
        );
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id: id2,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Paused,
            }
        );

        session.delete(id2.into(), true).await?;
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id: id2,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Deleted { delete_files: true },
            }
        );
        assert_no_event(&mut rx, Duration::from_millis(50)).await;

        seed.session.stop().await;
        session.stop().await;
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn test_events_add_paused_and_already_managed() -> anyhow::Result<()> {
    run(async {
        let data_dir = create_default_random_dir_with_torrents(1, 32 * 1024, Some("rqbit_ev_p"));
        let torrent = create_torrent(
            data_dir.path(),
            CreateTorrentOptions {
                piece_length: Some(PIECE_LEN),
                ..Default::default()
            },
            &BlockingSpawner::new(1),
        )
        .await?;
        let torrent_bytes = torrent.as_bytes()?;
        let info_hash = torrent.info_hash();

        let out_dir = TempDir::with_prefix("rqbit_ev_p_out")?;
        let session = Session::new_with_opts(out_dir.path().into(), test_session_opts()).await?;
        let mut rx = session.subscribe_events();

        let handle = session
            .add_torrent(
                AddTorrent::from_bytes(torrent_bytes.clone()),
                Some(AddTorrentOptions {
                    paused: true,
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("into_handle")?;
        let id = handle.id();

        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash,
                kind: TorrentEventKind::Added,
            }
        );
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash,
                kind: TorrentEventKind::Paused,
            }
        );
        assert_no_event(&mut rx, Duration::from_millis(100)).await;

        // Re-adding the same info_hash returns AlreadyManaged and emits nothing.
        let second = session
            .add_torrent(
                AddTorrent::from_bytes(torrent_bytes),
                Some(AddTorrentOptions {
                    paused: false,
                    ..Default::default()
                }),
            )
            .await?;
        assert!(matches!(second, AddTorrentResponse::AlreadyManaged(eid, _) if eid == id));
        assert_no_event(&mut rx, Duration::from_millis(100)).await;

        session.stop().await;
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn test_events_already_complete_does_not_emit_completed() -> anyhow::Result<()> {
    run(async {
        let data_dir =
            create_default_random_dir_with_torrents(1, 64 * 1024, Some("rqbit_ev_complete"));
        let torrent = create_torrent(
            data_dir.path(),
            CreateTorrentOptions {
                piece_length: Some(PIECE_LEN),
                ..Default::default()
            },
            &BlockingSpawner::new(1),
        )
        .await?;
        let torrent_bytes = torrent.as_bytes()?;
        let info_hash = torrent.info_hash();

        let session = Session::new_with_opts(data_dir.path().into(), test_session_opts()).await?;
        let mut rx = session.subscribe_events();

        let handle = session
            .add_torrent(
                AddTorrent::from_bytes(torrent_bytes),
                Some(AddTorrentOptions {
                    paused: false,
                    output_folder: Some(data_dir.path().to_str().unwrap().to_owned()),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("into_handle")?;
        let id = handle.id();

        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash,
                kind: TorrentEventKind::Added,
            }
        );
        assert_eq!(
            recv_event(&mut rx).await?,
            TorrentEvent {
                id,
                info_hash,
                kind: TorrentEventKind::Started,
            }
        );

        timeout(Duration::from_secs(10), handle.wait_until_completed()).await??;
        assert_no_event(&mut rx, Duration::from_millis(150)).await;

        session.stop().await;
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn test_events_error_state() -> anyhow::Result<()> {
    run(async {
        let seed = start_seeder(SeederOpts::default()).await?;

        // 1. Initializing -> Error (storage.take() fails after initial check)
        let dir1 = TempDir::with_prefix("rqbit_ev_err_init")?;
        let session1 = Session::new_with_opts(dir1.path().into(), test_session_opts()).await?;
        let mut rx1 = session1.subscribe_events();

        let id1 = session1
            .add_torrent(
                AddTorrent::from_bytes(seed.torrent_bytes.clone()),
                Some(AddTorrentOptions {
                    paused: false,
                    storage_factory: Some(FailingStorageFactory(FailMode::FailTake).boxed()),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("into_handle")?
            .id();

        assert_eq!(
            recv_event(&mut rx1).await?,
            TorrentEvent {
                id: id1,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Added,
            }
        );
        let err_ev = recv_event(&mut rx1).await?;
        assert_eq!(err_ev.id, id1);
        assert_eq!(err_ev.info_hash, seed.info_hash);
        match err_ev.kind {
            TorrentEventKind::Error { message } => {
                assert!(
                    message.contains("injected check failure"),
                    "unexpected error message: {message}"
                );
            }
            other => panic!("expected Error event, got {other:?}"),
        }

        // 2. Live -> Error (storage.pwrite_all() fails when writing downloaded piece)
        let dir2 = TempDir::with_prefix("rqbit_ev_err_live")?;
        let session2 = Session::new_with_opts(dir2.path().into(), test_session_opts()).await?;
        let mut rx2 = session2.subscribe_events();

        let id2 = session2
            .add_torrent(
                AddTorrent::from_bytes(seed.torrent_bytes.clone()),
                Some(AddTorrentOptions {
                    paused: false,
                    initial_peers: Some(vec![seed.addr()]),
                    storage_factory: Some(FailingStorageFactory(FailMode::FailWrite).boxed()),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("into_handle")?
            .id();

        assert_eq!(
            recv_event(&mut rx2).await?,
            TorrentEvent {
                id: id2,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Added,
            }
        );
        assert_eq!(
            recv_event(&mut rx2).await?,
            TorrentEvent {
                id: id2,
                info_hash: seed.info_hash,
                kind: TorrentEventKind::Started,
            }
        );
        let live_err_ev = recv_event(&mut rx2).await?;
        assert_eq!(live_err_ev.id, id2);
        assert_eq!(live_err_ev.info_hash, seed.info_hash);
        match live_err_ev.kind {
            TorrentEventKind::Error { message } => {
                assert!(
                    message.contains("injected disk write failure"),
                    "unexpected error message: {message}"
                );
            }
            other => panic!("expected Error event, got {other:?}"),
        }

        seed.session.stop().await;
        session1.stop().await;
        session2.stop().await;
        Ok(())
    })
    .await
}

#[cfg(all(feature = "http-api", feature = "tracing-subscriber-utils"))]
#[tokio::test(flavor = "multi_thread")]
async fn test_http_sse_events_endpoint() -> anyhow::Result<()> {
    use std::net::Ipv4Addr;

    use futures::StreamExt;
    use librqbit_dualstack_sockets::TcpListener;

    use crate::{Api, http_api::HttpApi, tests::test_util::DropChecks};

    run(async {
        let drop_checks = DropChecks::default();
        let data_dir = create_default_random_dir_with_torrents(1, 32 * 1024, Some("rqbit_sse"));
        let torrent = create_torrent(
            data_dir.path(),
            CreateTorrentOptions {
                piece_length: Some(PIECE_LEN),
                ..Default::default()
            },
            &BlockingSpawner::new(1),
        )
        .await?;
        let torrent_bytes = torrent.as_bytes()?;
        let expected_hash = torrent.info_hash().as_string();

        let out_dir = TempDir::with_prefix("rqbit_sse_out")?;
        let session = Session::new_with_opts(out_dir.path().into(), test_session_opts()).await?;
        drop_checks.add(&session, "sse session");

        let listener = TcpListener::bind_tcp((Ipv4Addr::LOCALHOST, 0).into(), Default::default())?;
        let addr = listener.bind_addr();
        let api = Api::new(session.clone(), None, None);
        let http_task = tokio::spawn(HttpApi::new(api, None).make_http_api_and_run(listener, None));

        let resp = reqwest::Client::new()
            .get(format!("http://{addr}/events"))
            .send()
            .await?;
        assert_eq!(resp.status(), reqwest::StatusCode::OK);
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        assert!(
            content_type.contains("text/event-stream"),
            "unexpected content-type: {content_type}"
        );

        let mut stream = resp.bytes_stream();
        let mut buf = String::new();

        async fn next_sse_event(
            stream: &mut (impl futures::Stream<Item = reqwest::Result<bytes::Bytes>> + Unpin),
            buf: &mut String,
        ) -> anyhow::Result<(String, serde_json::Value)> {
            loop {
                if let Some(idx) = buf.find("\n\n") {
                    let frame = buf[..idx].to_owned();
                    buf.drain(..idx + 2);
                    let mut event_name = None;
                    let mut data_lines = Vec::new();
                    for line in frame.lines() {
                        if line.starts_with(':') || line.is_empty() {
                            continue;
                        }
                        if let Some(ev) = line.strip_prefix("event:") {
                            event_name = Some(ev.trim().to_owned());
                        } else if let Some(d) = line.strip_prefix("data:") {
                            data_lines.push(d.trim());
                        }
                    }
                    if let Some(event_name) = event_name {
                        let json: serde_json::Value = serde_json::from_str(&data_lines.join("\n"))?;
                        return Ok((event_name, json));
                    }
                    continue;
                }
                let chunk = timeout(Duration::from_secs(10), stream.next())
                    .await
                    .context("timed out reading SSE chunk")?
                    .context("SSE stream closed prematurely")??;
                buf.push_str(&String::from_utf8_lossy(&chunk));
            }
        }

        let handle = session
            .add_torrent(
                AddTorrent::from_bytes(torrent_bytes),
                Some(AddTorrentOptions {
                    paused: false,
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("into_handle")?;
        let id = handle.id();

        let (ev_name, data) = next_sse_event(&mut stream, &mut buf).await?;
        assert_eq!(ev_name, "added");
        assert_eq!(data["id"], id);
        assert_eq!(data["info_hash"], expected_hash);
        assert_eq!(data["event"], "added");

        let (ev_name, data) = next_sse_event(&mut stream, &mut buf).await?;
        assert_eq!(ev_name, "started");
        assert_eq!(data["id"], id);
        assert_eq!(data["event"], "started");

        session.pause(&handle).await?;
        let (ev_name, data) = next_sse_event(&mut stream, &mut buf).await?;
        assert_eq!(ev_name, "paused");
        assert_eq!(data["id"], id);
        assert_eq!(data["event"], "paused");

        drop(handle);
        session.delete(id.into(), false).await?;
        let (ev_name, data) = next_sse_event(&mut stream, &mut buf).await?;
        assert_eq!(ev_name, "deleted");
        assert_eq!(data["id"], id);
        assert_eq!(data["event"], "deleted");
        assert_eq!(data["delete_files"], false);

        // Shutting down the session must terminate the active SSE stream cleanly.
        session.stop().await;
        drop(session);
        let eof = timeout(Duration::from_secs(2), async {
            loop {
                match stream.next().await {
                    None => return Ok::<_, anyhow::Error>(()),
                    Some(Ok(bytes)) if bytes.is_empty() => continue,
                    Some(Ok(bytes)) => {
                        bail!("unexpected trailing SSE bytes: {:?}", bytes)
                    }
                    Some(Err(e)) => bail!("SSE stream error on shutdown: {e:#}"),
                }
            }
        })
        .await
        .context("SSE stream did not terminate after session.stop()")?;
        eof?;

        http_task.abort();
        let _ = http_task.await;
        drop_checks.check()?;
        Ok(())
    })
    .await
}
