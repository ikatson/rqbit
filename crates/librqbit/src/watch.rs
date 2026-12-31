use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

use crate::Magnet;
use anyhow::{Context, bail};
use librqbit_core::{Id20, spawn_utils::spawn, torrent_metainfo::torrent_from_bytes};
use notify::Watcher;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tracing::{debug, debug_span, error, info, trace, warn};
use walkdir::WalkDir;

use crate::{AddTorrent, AddTorrentOptions, AddTorrentResponse, Session};

struct ThreadCancelEvent {
    mutex: parking_lot::Mutex<bool>,
    condvar: parking_lot::Condvar,
}

impl ThreadCancelEvent {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            mutex: parking_lot::Mutex::new(false),
            condvar: parking_lot::Condvar::new(),
        })
    }

    fn cancel(&self) {
        let mut g = self.mutex.lock();
        *g = true;
        self.condvar.notify_all();
    }

    fn wait_until_cancelled(&self) {
        let mut g = self.mutex.lock();
        while !*g {
            self.condvar.wait(&mut g);
        }
    }
}

struct WatchedFile {
    path: PathBuf,
    add_torrent: AddTorrent<'static>,
    // Set for magnets, whose metadata has to be resolved from peers.
    magnet_info_hash: Option<Id20>,
}

async fn watch_adder(session_w: Weak<Session>, mut rx: UnboundedReceiver<WatchedFile>) {
    async fn add_one(session: &Arc<Session>, file: WatchedFile) -> anyhow::Result<()> {
        let WatchedFile {
            path, add_torrent, ..
        } = file;
        let res = session
            .add_torrent(
                add_torrent,
                Some(AddTorrentOptions {
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await
            .with_context(|| format!("error adding torrent from {path:?}"))?;
        match res {
            AddTorrentResponse::Added(_, _) => {}
            AddTorrentResponse::AlreadyManaged(_, _) => {
                debug!(?path, "already managed");
            }
            AddTorrentResponse::ListOnly(..) => bail!("bug: unexpected list only"),
        }
        Ok(())
    }

    let resolving = Arc::new(parking_lot::Mutex::new(HashSet::new()));

    while let Some(file) = rx.recv().await {
        let Some(session) = session_w.upgrade() else {
            return;
        };

        let Some(info_hash) = file.magnet_info_hash else {
            if let Err(e) = add_one(&session, file).await {
                warn!("error adding torrent: {e:#}");
            }
            continue;
        };

        // Magnets stay in the folder, so after a restart they are usually managed already.
        // Check it here, as add_torrent() only does after resolving the magnet.
        if session.get(info_hash.into()).is_some() {
            debug!(path=?file.path, ?info_hash, "already managed");
            continue;
        }

        // Resolving a magnet can take forever if it has no peers, so it must not block
        // the files that come after it.
        if !resolving.lock().insert(info_hash) {
            debug!(path=?file.path, ?info_hash, "already resolving this magnet");
            continue;
        }
        info!(path=?file.path, ?info_hash, "resolving magnet");
        let resolving = resolving.clone();
        session.clone().spawn(
            debug_span!("watch_add_magnet", ?info_hash),
            "watch_add_magnet",
            async move {
                if let Err(e) = add_one(&session, file).await {
                    warn!("error adding torrent: {e:#}");
                }
                resolving.lock().remove(&info_hash);
                Ok(())
            },
        );
    }
}

fn watch_thread(
    folder: PathBuf,
    tx: UnboundedSender<WatchedFile>,
    cancel_event: &ThreadCancelEvent,
) -> anyhow::Result<()> {
    fn read_and_validate_magnet(path: &Path) -> anyhow::Result<WatchedFile> {
        let mut url = String::new();
        std::fs::File::open(path)
            .context("error opening")?
            .read_to_string(&mut url)
            .context("error reading")?;
        debug!("validating {url}");
        let magnet = Magnet::parse(&url)?;
        Ok(WatchedFile {
            path: path.to_owned(),
            add_torrent: AddTorrent::Url(url.into()),
            magnet_info_hash: magnet.as_id20(),
        })
    }

    fn read_and_validate_torrent(path: &Path) -> anyhow::Result<WatchedFile> {
        let mut buf = Vec::new();
        std::fs::File::open(path)
            .context("error opening")?
            .read_to_end(&mut buf)
            .context("error reading")?;
        torrent_from_bytes(&buf).context("invalid .torrent file")?;
        Ok(WatchedFile {
            path: path.to_owned(),
            add_torrent: AddTorrent::from_bytes(buf),
            magnet_info_hash: None,
        })
    }

    fn read_watched_file(path: &Path) -> Option<WatchedFile> {
        // Many programs create a file first and write to it later. The write is a separate event.
        if std::fs::metadata(path).is_ok_and(|m| m.len() == 0) {
            debug!(?path, "ignoring empty file");
            return None;
        }
        let file = match path.extension().and_then(|e| e.to_str()) {
            Some("torrent") => read_and_validate_torrent(path).context("torrent file invalid"),
            Some("magnet") => read_and_validate_magnet(path).context("magnet file invalid"),
            _ => {
                trace!(?path, "ignoring path");
                return None;
            }
        };
        file.inspect_err(|e| warn!(?path, "{e:#}")).ok()
    }

    fn watch_cb(
        ev: notify::Result<notify::Event>,
        tx: &UnboundedSender<WatchedFile>,
    ) -> anyhow::Result<()> {
        trace!(event=?ev, "watch event");
        let ev = ev.context("error event")?;
        match ev.kind {
            notify::EventKind::Create(_) | notify::EventKind::Modify(_) => {}
            other => {
                debug!(kind=?other, paths=?ev.paths, "ignoring event");
                return Ok(());
            }
        }

        ev.paths
            .iter()
            .filter_map(|path| read_watched_file(path))
            .for_each(|file| {
                if let Err(e) = tx.send(file) {
                    error!("watch thread couldn't send message: {e:#}");
                }
            });

        Ok(())
    }

    for entry in WalkDir::new(&folder)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let Some(file) = read_watched_file(entry.path()) else {
            continue;
        };
        if tx.send(file).is_err() {
            debug!(?folder, "watcher thread done");
            return Ok(());
        }
    }

    let mut watcher = notify::recommended_watcher(move |ev| {
        if let Err(e) = watch_cb(ev, &tx) {
            warn!("error processing watch event: {e:#}");
        }
    })
    .context("error creating watcher")?;
    watcher
        .watch(&folder, notify::RecursiveMode::Recursive)
        .context("error watching")?;
    cancel_event.wait_until_cancelled();
    debug!(?folder, "watcher thread done");
    Ok(())
}

impl Session {
    pub fn watch_folder(self: &Arc<Self>, watch_folder: &Path) {
        let session_w = Arc::downgrade(self);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.spawn(
            debug_span!("watch_adder", ?watch_folder),
            "watch_adder",
            async move {
                watch_adder(session_w, rx).await;
                Ok(())
            },
        );

        let cancel_event = ThreadCancelEvent::new();
        let cancel_event_2 = cancel_event.clone();
        let cancel_token = self.cancellation_token().clone();
        spawn(
            debug_span!("watch_cancel", ?watch_folder),
            "watch_cancel",
            async move {
                cancel_token.cancelled().await;
                trace!("canceling watcher");
                cancel_event.cancel();
                Ok::<_, &'static str>(())
            },
        );

        let watch_folder = PathBuf::from(watch_folder);
        let session_span = self.rs();
        std::thread::spawn(move || {
            let span = debug_span!(parent: session_span, "watcher", folder=?watch_folder);
            span.in_scope(move || {
                if let Err(e) = watch_thread(watch_folder, tx, &cancel_event_2) {
                    error!("error in watcher thread: {e:#}");
                }
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use std::{net::Ipv4Addr, time::Duration};

    use tempfile::TempDir;
    use tokio::{net::TcpListener, time::timeout};

    use super::*;
    use crate::{
        CreateTorrentOptions, SessionOptions, create_torrent,
        spawn_utils::BlockingSpawner,
        tests::test_util::{create_default_random_dir_with_torrents, setup_test_logging},
    };

    const TIMEOUT: Duration = Duration::from_secs(20);

    async fn start_session(output: &TempDir) -> anyhow::Result<Arc<Session>> {
        Session::new_with_opts(
            output.path().to_owned(),
            SessionOptions {
                dht: None,
                disable_local_service_discovery: true,
                ..Default::default()
            },
        )
        .await
    }

    /// A magnet that never resolves: its only source of peers is a tracker that accepts
    /// connections, but never replies.
    async fn stuck_magnet() -> anyhow::Result<(TcpListener, String)> {
        let tracker = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let url = format!(
            "magnet:?xt=urn:btih:{}&tr=http://{}/announce",
            "ab".repeat(20),
            tracker.local_addr()?
        );
        Ok((tracker, url))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_stuck_magnet_does_not_block_next_files() -> anyhow::Result<()> {
        setup_test_logging();

        let content = create_default_random_dir_with_torrents(1, 1000, Some("rqbit_watch"));
        let torrent = create_torrent(
            content.path(),
            CreateTorrentOptions::default(),
            &BlockingSpawner::new(1),
        )
        .await?;

        let output = TempDir::with_prefix("rqbit_watch_output")?;
        let session = start_session(&output).await?;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(watch_adder(Arc::downgrade(&session), rx));

        let (tracker, url) = stuck_magnet().await?;
        let magnet_info_hash = Magnet::parse(&url)?.as_id20();
        // Files are often seen twice: when created and when written to.
        for _ in 0..2 {
            tx.send(WatchedFile {
                path: "stuck.magnet".into(),
                add_torrent: AddTorrent::from_url(url.clone()),
                magnet_info_hash,
            })?;
        }
        let _conn = timeout(TIMEOUT, tracker.accept())
            .await
            .context("the magnet isn't being resolved")??;

        tx.send(WatchedFile {
            path: "good.torrent".into(),
            add_torrent: AddTorrent::from_bytes(torrent.as_bytes()?),
            magnet_info_hash: None,
        })?;
        timeout(TIMEOUT, async {
            while session.get(torrent.info_hash().into()).is_none() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .context("the torrent after the stuck magnet wasn't added")?;

        // The second copy of the magnet was dropped, not resolved at the same time.
        assert!(
            timeout(Duration::from_millis(500), tracker.accept())
                .await
                .is_err()
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_existing_magnets_are_added_on_start() -> anyhow::Result<()> {
        setup_test_logging();

        let output = TempDir::with_prefix("rqbit_watch_output")?;
        let session = start_session(&output).await?;

        let watched = TempDir::with_prefix("rqbit_watch")?;
        let (tracker, url) = stuck_magnet().await?;
        std::fs::write(watched.path().join("existing.magnet"), url)?;
        session.watch_folder(watched.path());

        timeout(TIMEOUT, tracker.accept())
            .await
            .context("the magnet isn't being resolved")??;
        Ok(())
    }
}
