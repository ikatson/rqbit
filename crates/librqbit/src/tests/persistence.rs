use std::{net::Ipv4Addr, time::Duration};

use anyhow::{Context, bail};
use tempfile::TempDir;
use tokio::time::timeout;

use crate::{
    AddTorrent, AddTorrentOptions, CreateTorrentOptions, ListenerOptions, Session, SessionOptions,
    SessionPersistenceConfig, create_torrent,
    spawn_utils::BlockingSpawner,
    tests::{
        fake_peer::{BLOCK, FakePeer, PIECE_LEN, peer_id, run},
        test_util::{create_default_random_dir_with_torrents, wait_until},
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn test_uploaded_bytes_persisted_across_pause_and_restart() -> anyhow::Result<()> {
    run(async {
        let data_dir =
            create_default_random_dir_with_torrents(1, (PIECE_LEN * 4) as usize, Some("rqbit_up"));
        let persistence_dir = TempDir::with_prefix("rqbit_up_persist")?;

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

        let make_opts = || SessionOptions {
            dht: None,
            persistence: Some(SessionPersistenceConfig::Json {
                folder: Some(persistence_dir.path().to_path_buf()),
            }),
            fastresume: true,
            listen: Some(ListenerOptions {
                listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
                ipv4_only: true,
                ..Default::default()
            }),
            ipv4_only: true,
            disable_local_service_discovery: true,
            ..Default::default()
        };

        let session = Session::new_with_opts(data_dir.path().to_path_buf(), make_opts()).await?;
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

        timeout(Duration::from_secs(20), handle.wait_until_completed()).await??;
        let addr = session.listen_addr().context("missing listen_addr")?;

        // 1. Download 1 block from the seeder.
        let mut peer1 = FakePeer::connect(addr, info_hash, &peer_id(b"-FK0001-")).await?;
        peer1.interested().await?;
        peer1.request(0, 0, BLOCK).await?;
        let pieces = peer1.expect_pieces(1, Duration::from_secs(10)).await?;
        assert_eq!(pieces.len(), 1);
        drop(peer1);

        let block_u64 = u64::from(BLOCK);
        wait_until(
            || {
                let got = handle.stats().uploaded_bytes;
                if got != block_u64 {
                    bail!("expected uploaded_bytes={block_u64}, got {got}");
                }
                Ok(())
            },
            Duration::from_secs(2),
        )
        .await?;
        assert_eq!(handle.live().unwrap().get_uploaded_bytes(), block_u64);
        assert_eq!(
            handle.live().unwrap().get_session_uploaded_bytes(),
            block_u64
        );

        // 2. Pause: cumulative uploaded_bytes remains reported while paused.
        session.pause(&handle).await?;
        assert_eq!(handle.stats().uploaded_bytes, block_u64);

        // 3. Unpause: cumulative total preserved, session delta starts at 0.
        session.unpause(&handle).await?;
        timeout(Duration::from_secs(20), handle.wait_until_completed()).await??;
        assert_eq!(handle.stats().uploaded_bytes, block_u64);
        assert_eq!(handle.live().unwrap().get_session_uploaded_bytes(), 0);

        // 4. Download a 2nd block after unpause.
        let mut peer2 = FakePeer::connect(addr, info_hash, &peer_id(b"-FK0002-")).await?;
        peer2.interested().await?;
        peer2.request(1, 0, BLOCK).await?;
        let pieces = peer2.expect_pieces(1, Duration::from_secs(10)).await?;
        assert_eq!(pieces.len(), 1);
        drop(peer2);

        wait_until(
            || {
                let got = handle.stats().uploaded_bytes;
                if got != 2 * block_u64 {
                    bail!("expected uploaded_bytes={}, got {got}", 2 * block_u64);
                }
                Ok(())
            },
            Duration::from_secs(2),
        )
        .await?;
        assert_eq!(handle.live().unwrap().get_uploaded_bytes(), 2 * block_u64);
        assert_eq!(
            handle.live().unwrap().get_session_uploaded_bytes(),
            block_u64
        );

        // 5. Stop and drop the session, then restore from the same persistence folder.
        session.stop().await;
        drop(handle);
        drop(session);

        let session2 = Session::new_with_opts(data_dir.path().to_path_buf(), make_opts()).await?;
        let restored = session2
            .get(id.into())
            .context("restored torrent missing from session")?;
        assert!(
            !restored.is_paused(),
            "running torrent should not be persisted as paused on stop"
        );
        timeout(Duration::from_secs(20), restored.wait_until_completed()).await??;

        assert_eq!(restored.stats().uploaded_bytes, 2 * block_u64);
        assert_eq!(restored.live().unwrap().get_uploaded_bytes(), 2 * block_u64);
        assert_eq!(restored.live().unwrap().get_session_uploaded_bytes(), 0);

        // 6. Download a 3rd block after restart.
        let addr2 = session2.listen_addr().context("missing listen_addr2")?;
        let mut peer3 = FakePeer::connect(addr2, info_hash, &peer_id(b"-FK0003-")).await?;
        peer3.interested().await?;
        peer3.request(2, 0, BLOCK).await?;
        let pieces = peer3.expect_pieces(1, Duration::from_secs(10)).await?;
        assert_eq!(pieces.len(), 1);
        drop(peer3);

        wait_until(
            || {
                let got = restored.stats().uploaded_bytes;
                if got != 3 * block_u64 {
                    bail!("expected uploaded_bytes={}, got {got}", 3 * block_u64);
                }
                Ok(())
            },
            Duration::from_secs(2),
        )
        .await?;
        assert_eq!(restored.live().unwrap().get_uploaded_bytes(), 3 * block_u64);
        assert_eq!(
            restored.live().unwrap().get_session_uploaded_bytes(),
            block_u64
        );

        session2.stop().await;
        Ok(())
    })
    .await
}
