use std::net::SocketAddr;

use anyhow::Context;
use librqbit_core::spawn_utils::spawn;
use mdns_sd::{DaemonEvent, ServiceDaemon, ServiceInfo};
use tracing::{debug, debug_span, info, warn};

/// RAII guard: dropping it shuts down the daemon, sending mDNS "goodbye" packets.
pub struct MdnsAdvertisement {
    daemon: ServiceDaemon,
}

impl Drop for MdnsAdvertisement {
    fn drop(&mut self) {
        if let Err(e) = self.daemon.shutdown() {
            warn!("error shutting down mDNS daemon: {e:#}");
        }
    }
}

/// Advertise the HTTP API over mDNS/DNS-SD as `rqbit.local`, so the Web UI is
/// reachable at `http://rqbit.local:<port>` from other LAN devices.
///
/// Keep the returned guard alive for as long as the advertisement should be
/// published. `listen_addr` must not be loopback, it's up to the caller to check.
pub fn advertise_http_api(listen_addr: SocketAddr) -> anyhow::Result<MdnsAdvertisement> {
    // mDNS names are fully-qualified and must end with a dot.
    const SERVICE_TYPE: &str = "_http._tcp.local.";
    const INSTANCE_NAME: &str = "rqbit";
    const HOSTNAME: &str = "rqbit.local.";

    let ip = listen_addr.ip();

    // Advertise the bound address. For a wildcard bind, addr_auto instead makes
    // the daemon publish (and keep updated) every host address.
    let addr_auto = ip.is_unspecified();
    let addr = if addr_auto {
        String::new()
    } else {
        ip.to_string()
    };
    let port = listen_addr.port();
    let properties = [("path", "/")];

    let mut service_info = ServiceInfo::new(
        SERVICE_TYPE,
        INSTANCE_NAME,
        HOSTNAME,
        addr.as_str(),
        port,
        &properties[..],
    )
    .context("error building mDNS service info")?;
    if addr_auto {
        service_info = service_info.enable_addr_auto();
    }

    let daemon = ServiceDaemon::new().context("error creating mDNS daemon")?;

    // Probing/conflict resolution runs asynchronously after register(), so log
    // the names the daemon actually settles on as it reports them.
    let monitor = daemon.monitor().context("error monitoring mDNS daemon")?;
    spawn(
        debug_span!("mdns_monitor"),
        "mdns_monitor",
        mdns_monitor(monitor),
    );

    daemon
        .register(service_info)
        .context("error registering mDNS service")?;

    info!(
        "advertising HTTP API over mDNS on port {port} (requested hostname {})",
        HOSTNAME.trim_end_matches('.')
    );

    Ok(MdnsAdvertisement { daemon })
}

/// Logs the hostnames the mDNS daemon settles on (including conflict renames)
/// and any daemon errors, until it shuts down and closes the channel.
async fn mdns_monitor(monitor: mdns_sd::Receiver<DaemonEvent>) -> anyhow::Result<()> {
    while let Ok(event) = monitor.recv_async().await {
        match event {
            DaemonEvent::NameChange(c) => warn!(
                "mDNS name {:?} is already taken on the LAN; advertising as {:?} instead",
                c.original.trim_end_matches('.'),
                c.new_name.trim_end_matches('.'),
            ),
            DaemonEvent::Error(e) => warn!("mDNS daemon error: {e:#}"),
            DaemonEvent::Announce(fullname, host_intf) => {
                debug!("mDNS announced {fullname} on {host_intf}")
            }
            _ => {}
        }
    }
    Ok(())
}
