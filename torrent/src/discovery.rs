//! Finds peers through trackers and the DHT, using the copied crates.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::Result;
use futures_util::StreamExt;
use librqbit_core::hash_id::Id20;
use librqbit_core::network::is_public_endpoint;
use librqbit_dht::{Dht, DhtBuilder, DhtConfig, DhtPersistenceConfig, PersistentDht};
use librqbit_tracker_comms::{
    TorrentStatsProvider, TrackerComms, TrackerObserver, UdpTrackerClient, is_local_address,
};
use parking_lot::Mutex;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use tokio::sync::{OnceCell, mpsc};
use tokio_util::sync::CancellationToken;
use url::{Host, Url};

use crate::debug_log;
use crate::details::TrackerBoard;
use crate::torrent::{MAX_KNOWN_PEERS, can_reach};

/// Trackers refuse an announce without a port, even when nothing is listening on it.
const PORT_WHEN_NOT_LISTENING: u16 = 6881;
const TRACKER_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const TRACKER_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_PENDING_PEERS: usize = 128;

/// One shared budget for trackers, DHT and peer exchange, including already known peers.
#[derive(Clone)]
pub struct PeerCandidates {
    gate: Arc<crate::peer_gate::PeerGate>,
    tx: mpsc::Sender<SocketAddr>,
    seen: Arc<Mutex<HashSet<SocketAddr>>>,
    limit: usize,
    allow_local: bool,
    /// Counts the new addresses that came through this copy, for the status window.
    counter: Option<Arc<AtomicUsize>>,
}

impl PeerCandidates {
    pub(crate) fn channel(
        known: impl Iterator<Item = SocketAddr>,
        allow_local: bool,
        gate: Arc<crate::peer_gate::PeerGate>,
    ) -> (Self, mpsc::Receiver<SocketAddr>) {
        let (tx, rx) = mpsc::channel(MAX_PENDING_PEERS);
        let mut remaining = MAX_KNOWN_PEERS;
        let seen: HashSet<_> = known
            .take(MAX_KNOWN_PEERS)
            .map(|addr| {
                remaining -= 1;
                canonical(addr)
            })
            .collect();
        // Explicit aliases can occupy separate book entries but share one canonical key.
        let limit = seen.len() + remaining;
        (
            Self {
                gate,
                tx,
                seen: Arc::new(Mutex::new(seen)),
                limit,
                allow_local,
                counter: None,
            },
            rx,
        )
    }

    /// A copy that adds one to `counter` for each new address it delivers.
    pub(crate) fn counted(&self, counter: Arc<AtomicUsize>) -> Self {
        Self {
            counter: Some(counter),
            ..self.clone()
        }
    }

    fn accepts(&self, addr: SocketAddr) -> bool {
        if self.gate.blocks(addr.ip())
            || !can_reach(addr)
            || (!self.allow_local && !is_public_endpoint(addr))
        {
            return false;
        }
        let seen = self.seen.lock();
        seen.len() < self.limit && !seen.contains(&addr)
    }

    fn publish(&self, addr: SocketAddr, slot: mpsc::Permit<'_, SocketAddr>) {
        let mut seen = self.seen.lock();
        // Another producer may have queued this address while we waited for space.
        if seen.len() < self.limit && seen.insert(addr) {
            slot.send(addr);
            if let Some(counter) = &self.counter {
                counter.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Backpressure the searches, but keep tracker announcements alive after the book fills.
    async fn send(&self, addr: SocketAddr) -> bool {
        if self.tx.is_closed() {
            return false;
        }
        let addr = canonical(addr);
        if !self.accepts(addr) {
            return true;
        }
        let Ok(slot) = self.tx.reserve().await else {
            return false;
        };
        self.publish(addr, slot);
        true
    }

    /// Peer exchange must not block a connection's reader on discovery backpressure.
    pub(crate) fn try_send(&self, addr: SocketAddr) {
        let addr = canonical(addr);
        if self.accepts(addr)
            && let Ok(slot) = self.tx.try_reserve()
        {
            self.publish(addr, slot);
        }
    }
}

fn canonical(addr: SocketAddr) -> SocketAddr {
    SocketAddr::new(addr.ip().to_canonical(), addr.port())
}

async fn drain_addresses<S>(mut stream: S, found: PeerCandidates)
where
    S: futures_util::Stream<Item = SocketAddr> + Unpin,
{
    while let Some(addr) = stream.next().await {
        if !found.send(addr).await {
            break;
        }
    }
}

pub struct DiscoveryOptions {
    pub binding: Option<Arc<librqbit_dualstack_sockets::BindDevice>>,
    pub peer_id: Id20,
    pub listen_port: Option<u16>,
    pub use_trackers: bool,
    pub use_dht: bool,
    pub dht_bootstrap: Option<Vec<String>>,
    pub state_dir: Option<PathBuf>,
    /// Whether trackers may be on this computer or its network. Only for local testing.
    pub allow_local_trackers: bool,
}

pub struct Discovery {
    bound_http: Option<Arc<crate::network::BoundHttp>>,
    options: DiscoveryOptions,
    http: reqwest::Client,
    udp: OnceCell<Option<UdpTrackerClient>>,
    dht: OnceCell<Option<Dht>>,
    cancel: CancellationToken,
}

/// One torrent's request for peers.
pub struct Search {
    pub info_hash: Id20,
    pub trackers: Vec<Url>,
    /// None until magnet metadata has been fetched and hash-checked.
    pub private: Option<bool>,
    pub stats: Box<dyn TorrentStatsProvider>,
    pub found: PeerCandidates,
    pub cancel: CancellationToken,
    /// Whether to ask the DHT as well, when the torrent allows it.
    pub ask_dht: bool,
    /// A magnet the person agreed to look up: the DHT may be asked before the details are
    /// known, without announcing this computer.
    pub search_only: bool,
    /// Where each tracker's answers are written down for the status window.
    pub board: Option<Arc<TrackerBoard>>,
    /// Counts the new peers the DHT finds.
    pub dht_found: Option<Arc<AtomicUsize>>,
}

/// Whether an address leads to this computer or its own network. A tracker address comes
/// from a stranger, and must not make us send requests to a router or a local service.
pub(crate) fn stays_local(url: &Url) -> bool {
    // Only web addresses have their hosts read as numbers. A udp:// one keeps plain text,
    // which the system would still read as a number, so read every host as a web address.
    let Some(web) = url
        .host_str()
        .and_then(|host| Url::parse(&format!("http://{host}/")).ok())
    else {
        return true;
    };
    match web.host() {
        Some(Host::Ipv4(ip)) => is_local_address(ip.into()),
        Some(Host::Ipv6(ip)) => is_local_address(ip.into()),
        Some(Host::Domain(name)) => {
            let name = name.trim_end_matches('.');
            name == "localhost" || name.ends_with(".localhost") || name.ends_with(".local")
        }
        None => true,
    }
}

/// Looks up tracker names and keeps only public addresses. The address in a tracker's URL
/// isn't enough to go on, because any name can point anywhere.
pub(crate) struct PublicNames;

impl Resolve for PublicNames {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let public: Vec<SocketAddr> = found
                .filter(|address| !is_local_address(address.ip()))
                .collect();
            if public.is_empty() {
                return Err(format!("{} has no public address", name.as_str()).into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

impl Discovery {
    pub fn new(options: DiscoveryOptions, cancel: CancellationToken) -> Result<Arc<Self>> {
        let bound_http = options
            .binding
            .as_ref()
            .map(|device| {
                crate::network::BoundHttp::new(device.clone(), options.allow_local_trackers)
                    .map(Arc::new)
            })
            .transpose()?;
        // A tracker comes from a stranger, so it gets no say in where this client goes next.
        let mut http = reqwest::Client::builder()
            .user_agent(crate::peer::CLIENT_NAME)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(TRACKER_CONNECT_TIMEOUT)
            .timeout(TRACKER_TIMEOUT);
        if !options.allow_local_trackers {
            http = http.dns_resolver(Arc::new(PublicNames));
        }
        let http = http.build()?;
        Ok(Arc::new(Self {
            bound_http,
            options,
            http,
            udp: OnceCell::new(),
            dht: OnceCell::new(),
            cancel,
        }))
    }

    async fn udp_client(&self) -> Option<UdpTrackerClient> {
        self.udp
            .get_or_init(|| async {
                UdpTrackerClient::new(
                    self.cancel.clone(),
                    self.options.binding.as_deref(),
                    !self.options.allow_local_trackers,
                )
                .await
                .inspect_err(|error| debug_log!("UDP trackers are off: {error:#}"))
                .ok()
            })
            .await
            .clone()
    }

    async fn dht(&self) -> Option<Dht> {
        self.dht
            .get_or_init(|| async {
                let cancel = Some(self.cancel.clone());
                let bootstrap = self.options.dht_bootstrap.clone();
                let dht = match &self.options.state_dir {
                    Some(state_dir) => {
                        let config = DhtPersistenceConfig {
                            dump_interval: None,
                            config_filename: state_dir.join("dht.json"),
                            allow_local_addresses: self.options.allow_local_trackers,
                        };
                        PersistentDht::create(
                            config,
                            None,
                            false,
                            bootstrap,
                            cancel,
                            self.options.binding.as_deref(),
                        )
                        .await
                    }
                    None => DhtBuilder::with_config(DhtConfig {
                        bind_device: self.options.binding.as_deref(),
                        bootstrap_addrs: bootstrap,
                        cancellation_token: cancel,
                        allow_local_addresses: self.options.allow_local_trackers,
                        ..Default::default()
                    })
                    .await
                    .map_err(anyhow::Error::from),
                };
                dht.inspect_err(|error| debug_log!("the DHT is off: {error:#}"))
                    .ok()
            })
            .await
            .clone()
    }

    pub fn uses_trackers(&self) -> bool {
        self.options.use_trackers
    }

    pub fn uses_dht(&self) -> bool {
        self.options.use_dht
    }

    /// Whether a tracker would be asked, or is refused because it leads to this computer or
    /// its network.
    pub(crate) fn allows_tracker(&self, url: &Url) -> bool {
        self.options.allow_local_trackers || !stays_local(url)
    }

    /// Starts looking. Peers arrive on `found` until `cancel` fires.
    pub fn start(self: &Arc<Self>, search: Search) {
        let Search {
            info_hash,
            trackers,
            private,
            stats,
            found,
            cancel,
            ask_dht,
            search_only,
            board,
            dht_found,
        } = search;
        if self.options.use_trackers && !trackers.is_empty() {
            let this = self.clone();
            let (found, cancel) = (found.clone(), cancel.clone());
            tokio::spawn(async move {
                let Some(udp) = this.udp_client().await else {
                    return;
                };
                let trackers: HashSet<Url> = trackers
                    .into_iter()
                    .filter(|url| {
                        let allowed = this.allows_tracker(url);
                        if let (false, Some(board)) = (allowed, &board) {
                            board.refuse(url);
                        }
                        allowed
                    })
                    .collect();
                let port = this.options.listen_port.unwrap_or(PORT_WHEN_NOT_LISTENING);
                let observer = board.map(|board| board as Arc<dyn TrackerObserver>);
                let stream = TrackerComms::start(
                    info_hash,
                    this.options.peer_id,
                    trackers,
                    stats,
                    None,
                    port,
                    this.http.clone(),
                    udp,
                    observer,
                    this.bound_http
                        .clone()
                        .map(|http| http as Arc<dyn librqbit_tracker_comms::HttpTransport>),
                );
                if let Some(stream) = stream {
                    tokio::select! {
                        _ = cancel.cancelled() => {}
                        _ = drain_addresses(stream, found) => {}
                    }
                }
            });
        }
        // A private torrent's peers may only come from its own trackers.
        let plan = dht_plan(private, search_only, self.options.listen_port);
        if ask_dht
            && self.options.use_dht
            && let Some(announce) = plan
        {
            let this = self.clone();
            let found = match dht_found {
                Some(counter) => found.counted(counter),
                None => found,
            };
            tokio::spawn(async move {
                let Some(dht) = this.dht().await else {
                    return;
                };
                let stream = dht.get_peers(info_hash, announce);
                tokio::select! {
                    _ = cancel.cancelled() => {}
                    _ = drain_addresses(stream, found) => {}
                }
            });
        }
    }
}

fn permits_dht(private: Option<bool>) -> bool {
    private == Some(false)
}

/// Whether to ask the DHT, and the port to announce there, if any. A public torrent may
/// announce. A magnet the person agreed to look up may only ask, until its details say
/// public. Everything else stays off the DHT.
fn dht_plan(
    private: Option<bool>,
    search_only: bool,
    listen_port: Option<u16>,
) -> Option<Option<u16>> {
    if permits_dht(private) {
        Some(listen_port)
    } else if search_only && private.is_none() {
        Some(None)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn discovery_backpressures_before_draining_a_large_source() {
        let (found, mut received) =
            PeerCandidates::channel(std::iter::empty(), false, Arc::default());
        let polled = AtomicUsize::new(0);
        // Ports stay above the service ports, which are never queued at all.
        let source = futures_util::stream::iter((1..1000).map(|port| {
            polled.fetch_add(1, Ordering::Relaxed);
            SocketAddr::from(([1, 2, 3, 4], 10_000 + port))
        }));
        let mut pumping = Box::pin(drain_addresses(source, found));
        assert!(pumping.as_mut().now_or_never().is_none());
        tokio::task::yield_now().await;
        assert!(pumping.as_mut().now_or_never().is_none());
        assert_eq!(received.len(), 128);
        assert_eq!(polled.load(Ordering::Relaxed), 129);
        received.recv().await.unwrap();
        assert!(pumping.as_mut().now_or_never().is_none());
        assert_eq!(received.len(), 128);
        assert_eq!(polled.load(Ordering::Relaxed), 130);
        drop(received);
        pumping.await;
        assert_eq!(polled.load(Ordering::Relaxed), 130);
    }

    #[tokio::test]
    async fn discovery_budget_is_shared_and_ignores_duplicates_and_rejected_addresses() {
        let known = (1..=4998).map(|port| SocketAddr::from(([9, 9, 9, 9], port)));
        let (found, mut received) = PeerCandidates::channel(known, false, Arc::default());
        assert!(found.send("[::ffff:9.9.9.9]:1".parse().unwrap()).await);
        assert!(found.send("10.0.0.1:80".parse().unwrap()).await);
        assert!(
            found
                .send("[64:ff9b:1::c0a8:101]:80".parse().unwrap())
                .await
        );
        assert!(found.send("8.8.8.8:0".parse().unwrap()).await);
        let other = found.clone();
        let one = "1.2.3.4:6881".parse().unwrap();
        let two = "1.2.3.5:6881".parse().unwrap();
        assert_eq!(tokio::join!(found.send(one), other.send(one)), (true, true));
        other.try_send(two);
        assert!(found.send("1.2.3.6:6881".parse().unwrap()).await);
        assert_eq!(received.try_recv().unwrap(), one);
        assert_eq!(received.try_recv().unwrap(), two);
        assert!(received.try_recv().is_err());

        // Announcements must keep running when their peer results are no longer needed.
        let updates = AtomicUsize::new(0);
        let source = futures_util::stream::iter((0..3).map(|_| {
            updates.fetch_add(1, Ordering::Relaxed);
            "1.2.3.7:6881".parse().unwrap()
        }));
        drain_addresses(source, found).await;
        assert_eq!(updates.load(Ordering::Relaxed), 3);
        assert!(received.try_recv().is_err());
    }

    #[tokio::test]
    async fn peer_exchange_drops_overflow_without_spending_the_search_budget() {
        let (found, mut received) =
            PeerCandidates::channel(std::iter::empty(), false, Arc::default());
        for port in 10_001..=10_129 {
            found.try_send(([1, 2, 3, 4], port).into());
        }
        assert_eq!(received.len(), 128);
        assert_eq!(received.recv().await.unwrap().port(), 10_001);
        found.try_send(([1, 2, 3, 4], 10_129).into());
        let mut ports = Vec::new();
        while let Ok(addr) = received.try_recv() {
            ports.push(addr.port());
        }
        assert_eq!(ports, (10_002..=10_129).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn searches_waiting_for_space_still_deduplicate_against_each_other() {
        let (found, mut received) =
            PeerCandidates::channel(std::iter::empty(), false, Arc::default());
        for port in 10_001..=10_128 {
            found.try_send(([1, 2, 3, 4], port).into());
        }
        let peer = SocketAddr::from(([1, 2, 3, 4], 10_129));
        let other = found.clone();
        let mut one = Box::pin(found.send(peer));
        let mut two = Box::pin(other.send(peer));
        assert!(one.as_mut().now_or_never().is_none());
        assert!(two.as_mut().now_or_never().is_none());
        received.recv().await.unwrap();
        received.recv().await.unwrap();
        assert_eq!(tokio::join!(one, two), (true, true));
        let mut peers = Vec::new();
        while let Ok(addr) = received.try_recv() {
            peers.push(addr);
        }
        assert_eq!(peers.len(), 127);
        assert_eq!(peers.iter().filter(|addr| **addr == peer).count(), 1);
    }

    #[tokio::test]
    async fn explicit_address_aliases_do_not_create_more_book_capacity() {
        let known = (1..=2500).flat_map(|port| {
            [
                SocketAddr::from(([1, 2, 3, 4], port)),
                format!("[::ffff:1.2.3.4]:{port}").parse().unwrap(),
            ]
        });
        let (found, mut received) = PeerCandidates::channel(known, false, Arc::default());
        assert!(found.send("1.2.3.5:6881".parse().unwrap()).await);
        assert!(received.try_recv().is_err());
    }

    #[tokio::test]
    async fn peers_on_service_ports_are_never_queued() {
        let (found, mut received) =
            PeerCandidates::channel(std::iter::empty(), false, Arc::default());
        // An internet-phone server, a web server and a name server, as poisoned lists name them.
        for addr in ["66.205.236.7:5060", "93.184.216.34:80", "93.184.216.34:53"] {
            assert!(found.send(addr.parse().unwrap()).await, "{addr}");
            found.try_send(addr.parse().unwrap());
        }
        assert!(received.try_recv().is_err(), "none of them was queued");
        // A peer on an ordinary port still is.
        assert!(found.send("94.228.209.182:3491".parse().unwrap()).await);
        assert_eq!(received.try_recv().unwrap().port(), 3491);
    }

    #[tokio::test]
    async fn a_counted_copy_counts_only_the_new_addresses_it_delivers() {
        let (found, mut received) =
            PeerCandidates::channel(std::iter::empty(), false, Arc::default());
        let counter = Arc::new(AtomicUsize::new(0));
        let counted = found.counted(counter.clone());
        counted.try_send("1.2.3.4:6881".parse().unwrap());
        counted.try_send("1.2.3.4:6881".parse().unwrap());
        counted.try_send("10.0.0.1:6881".parse().unwrap());
        assert!(found.send("1.2.3.5:6881".parse().unwrap()).await);
        assert!(counted.send("1.2.3.6:6881".parse().unwrap()).await);
        assert_eq!(counter.load(Ordering::Relaxed), 2);
        assert_eq!(received.len(), 3);
        received.close();
    }

    #[test]
    fn dht_requires_metadata_confirming_a_public_torrent() {
        assert!(!permits_dht(None));
        assert!(!permits_dht(Some(true)));
        assert!(permits_dht(Some(false)));
    }

    #[test]
    fn a_searched_magnet_only_asks_and_a_private_torrent_never_uses_the_dht() {
        // Without a yes, an unknown hash stays off the DHT.
        assert_eq!(dht_plan(None, false, Some(6881)), None);
        // With one, the DHT is asked, but this computer is announced nowhere.
        assert_eq!(dht_plan(None, true, Some(6881)), Some(None));
        // Private details end any search, with or without a yes.
        assert_eq!(dht_plan(Some(true), true, Some(6881)), None);
        assert_eq!(dht_plan(Some(true), false, None), None);
        // A public torrent announces its port, when it listens.
        assert_eq!(dht_plan(Some(false), true, Some(6881)), Some(Some(6881)));
        assert_eq!(dht_plan(Some(false), false, None), Some(None));
    }

    #[test]
    fn test_a_tracker_cannot_lead_to_this_computer_or_its_network() {
        for address in [
            "http://127.0.0.1:8080/announce",
            "http://127.9.9.9/announce",
            "http://10.0.0.1/announce",
            "http://172.16.0.1/announce",
            "http://192.168.1.1/announce",
            "http://169.254.169.254/latest",
            "http://0.0.0.0/announce",
            "http://255.255.255.255/announce",
            "http://[::1]/announce",
            "http://[::]/announce",
            "http://[fc00::1]/announce",
            "http://[fe80::1]/announce",
            "http://[::ffff:192.168.1.1]/announce",
            "http://[64:ff9b:1::c0a8:101]/announce",
            "http://localhost/announce",
            "http://LOCALHOST./announce",
            "http://router.local/announce",
            "http://printer.localhost/announce",
            "udp://192.168.1.1:80/announce",
            "udp://127.0.0.1:80/announce",
            "udp://2130706433:80/announce",
            "udp://0x7f.1:80/announce",
            "udp://[::1]:80/announce",
            "udp://[64:ff9b:1::a00:1]:80/announce",
            "udp://LOCALHOST:80/announce",
        ] {
            assert!(stays_local(&Url::parse(address).unwrap()), "{address}");
        }
    }

    #[tokio::test]
    async fn test_a_name_that_leads_here_is_not_used() {
        let name = "localhost".parse().unwrap();
        assert!(PublicNames.resolve(name).await.is_err());
    }

    #[test]
    fn test_public_trackers_are_left_alone() {
        for address in [
            "http://bttracker.debian.org:6969/announce",
            "https://tracker.example.org/announce",
            "udp://tracker.example.org:1337/announce",
            "http://93.184.216.34/announce",
            "http://[2606:2800:220:1::1]/announce",
            "http://local.example.org/announce",
        ] {
            assert!(!stays_local(&Url::parse(address).unwrap()), "{address}");
        }
    }
}
