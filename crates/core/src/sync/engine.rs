use std::collections::{BTreeSet, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use base64::prelude::{Engine, BASE64_STANDARD};
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch, Notify, Semaphore};
use tokio::time::{interval, timeout, Instant};
use tokio_rustls::{TlsAcceptor, TlsConnector};

use super::merge;
use super::pairing::PendingPair;
use super::tls::{self, Identity};
use super::wire::{self, Closed, Message, SecretMap, Who, SYNC_VERSION};
use crate::db;
use crate::diary::keys;
use crate::error::{AppError, AppResult};
use crate::service::CoreService;
use crate::settings::{SyncProblem, SyncState, SyncStatus};

pub const REPLY_LIMIT: Duration = Duration::from_secs(10);
const DIAL_LIMIT: Duration = Duration::from_secs(3);
const DIAL_EVERY: Duration = Duration::from_secs(5);
const PING_EVERY: Duration = Duration::from_secs(15);
const SILENCE_LIMIT: Duration = Duration::from_secs(45);
const MAX_CLOCK_DIFFERENCE_MS: i64 = 3_600_000;
const PORT_META: &str = "sync_port";

pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

struct Connection {
    id: u64,
    opener: String,
    close: Arc<Notify>,
    in_sync: bool,
}

#[derive(Default)]
struct Inner {
    port: u16,
    started: bool,
    next_id: u64,
    connections: HashMap<String, Connection>,
    found: HashMap<String, Vec<SocketAddr>>,
    problems: HashMap<String, SyncProblem>,
    last_status: Option<SyncStatus>,
    offers: HashMap<String, i64>,
    pending: HashMap<String, PendingPair>,
}

pub struct SyncEngine {
    svc: Weak<CoreService>,
    pub(super) identity: Identity,
    inner: Mutex<Inner>,
    wake: Notify,
    stop: watch::Sender<bool>,
}

#[derive(Debug, Clone)]
pub struct Peer {
    pub device_id: String,
    pub fingerprint: String,
    received_seq: i64,
}

/// BR-21: only addresses that cannot lie on the internet.
pub fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_link_local() || a.is_loopback(),
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => is_local(v4.into()),
            None => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
        },
    }
}

fn problem_of(code: &str) -> Option<SyncProblem> {
    match code {
        "version" => Some(SyncProblem::VersionMismatch),
        "clock" => Some(SyncProblem::ClockSkew),
        _ => None,
    }
}

/// A peer that stopped reading must not hold the connection forever.
async fn send_soon<W: AsyncWrite + Unpin>(w: &mut W, m: &Message) -> Result<(), Closed> {
    timeout(SILENCE_LIMIT, wire::send(w, m)).await.unwrap_or(Err(Closed))
}

async fn refuse<S: Stream>(stream: &mut S, code: &str) {
    let _ = timeout(REPLY_LIMIT, wire::send(stream, &Message::Error { code: code.into() })).await;
}

impl SyncEngine {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn offers<T>(&self, f: impl FnOnce(&mut HashMap<String, i64>) -> T) -> T {
        f(&mut self.inner().offers)
    }

    pub(super) fn pending<T>(&self, f: impl FnOnce(&mut HashMap<String, PendingPair>) -> T) -> T {
        f(&mut self.inner().pending)
    }

    pub fn port(&self) -> u16 {
        self.inner().port
    }

    pub fn dial_soon(&self) {
        self.wake.notify_one();
    }

    async fn start(self: &Arc<Self>, svc: &CoreService) -> AppResult<()> {
        if self.inner().started {
            return Ok(());
        }
        let failed = |_| AppError::network("Không mở được kết nối mạng nội bộ", "listen_failed");
        // The same port as last time lets a paired device redial without discovery.
        let mut tx = svc.pool.begin().await?;
        let last: u16 =
            db::get_meta(&mut tx, PORT_META).await?.and_then(|p| p.parse().ok()).unwrap_or(0);
        drop(tx);
        let listener = match TcpListener::bind((Ipv4Addr::UNSPECIFIED, last)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await.map_err(failed)?,
        };
        let port = listener.local_addr().map_err(failed)?.port();
        {
            let _guard = svc.write_lock.lock().await;
            let mut tx = svc.pool.begin().await?;
            db::set_meta(&mut tx, PORT_META, &port.to_string()).await?;
            tx.commit().await?;
        }
        let acceptor = TlsAcceptor::from(self.identity.server_config()?);
        {
            let mut inner = self.inner();
            if inner.started {
                return Ok(());
            }
            inner.started = true;
            inner.port = port;
        }

        let weak = Arc::downgrade(self);
        let id: String = self.identity.fingerprint.chars().take(16).collect();
        let found = Box::new(move |id: String, addresses: Vec<SocketAddr>| {
            if let Some(engine) = weak.upgrade() {
                let local = addresses.into_iter().filter(|a| is_local(a.ip())).collect();
                engine.inner().found.insert(id, local);
                engine.dial_soon();
            }
        });
        // Without discovery, the addresses of the last connection still work.
        let _ = svc.plat.discovery.start(&id, port, found);

        tokio::spawn(Self::accept_loop(Arc::downgrade(self), listener, acceptor, self.stop.subscribe()));
        tokio::spawn(Self::dial_loop(Arc::downgrade(self), self.stop.subscribe()));
        Ok(())
    }

    async fn accept_loop(
        engine: Weak<Self>,
        listener: TcpListener,
        acceptor: TlsAcceptor,
        mut stop: watch::Receiver<bool>,
    ) {
        // Strangers on the network can hold at most this many half-open connections.
        let strangers = Arc::new(Semaphore::new(16));
        loop {
            let accepted = tokio::select! {
                _ = stop.changed() => return,
                a = listener.accept() => a,
            };
            let Ok((socket, address)) = accepted else {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            };
            if !is_local(address.ip()) {
                continue;
            }
            let (Some(engine), Ok(permit)) = (engine.upgrade(), strangers.clone().try_acquire_owned())
            else {
                continue;
            };
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let Ok(Ok(mut stream)) = timeout(REPLY_LIMIT, acceptor.accept(socket)).await else {
                    return;
                };
                let Some(print) = stream
                    .get_ref()
                    .1
                    .peer_certificates()
                    .and_then(|c| c.first())
                    .map(tls::fingerprint)
                else {
                    return;
                };
                match timeout(REPLY_LIMIT, wire::receive(&mut stream)).await {
                    Ok(Ok(Message::Hello { who, clock, received_seq })) => {
                        drop(permit);
                        engine.answer_hello(stream, address, &print, (who, clock, received_seq)).await;
                    }
                    Ok(Ok(Message::PairRequest { who, token })) => {
                        engine.answer_pairing(stream, address, &print, who, &token).await;
                    }
                    _ => {}
                }
            });
        }
    }

    async fn dial_loop(engine: Weak<Self>, mut stop: watch::Receiver<bool>) {
        loop {
            let Some(me) = engine.upgrade() else { return };
            me.dial_all().await;
            me.publish_status().await;
            tokio::select! {
                _ = stop.changed() => return,
                _ = me.wake.notified() => {}
                _ = tokio::time::sleep(DIAL_EVERY) => {}
            }
        }
    }

    async fn peers(&self) -> AppResult<Vec<Peer>> {
        let Some(svc) = self.svc.upgrade() else { return Ok(Vec::new()) };
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT device_id, fingerprint, received_seq FROM paired_device WHERE revoked_at IS NULL",
        )
        .fetch_all(&svc.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(device_id, fingerprint, received_seq)| Peer { device_id, fingerprint, received_seq })
            .collect())
    }

    async fn dial_all(self: &Arc<Self>) {
        let now = self.svc.upgrade().map_or(0, |s| s.plat.clock.now_ms());
        self.pending(|p| p.retain(|_, v| v.expires_at > now));
        self.offers(|o| o.retain(|_, expires| *expires > now));
        let peers = self.peers().await.unwrap_or_default();
        let mut tasks = tokio::task::JoinSet::new();
        for peer in peers {
            if self.inner().connections.contains_key(&peer.device_id) {
                continue;
            }
            let me = self.clone();
            tasks.spawn(async move { me.dial(peer).await });
        }
        while tasks.join_next().await.is_some() {}
    }

    async fn addresses_of(&self, peer: &Peer) -> Vec<SocketAddr> {
        let prefix: String = peer.fingerprint.chars().take(16).collect();
        let mut out = self.inner().found.get(&prefix).cloned().unwrap_or_default();
        if let Some(svc) = self.svc.upgrade() {
            if let Ok(mut tx) = svc.pool.begin().await {
                let saved = db::get_meta(&mut tx, &address_meta(&peer.device_id)).await;
                out.extend(saved.ok().flatten().and_then(|a| a.parse::<SocketAddr>().ok()));
            }
        }
        let mut seen = BTreeSet::new();
        out.retain(|a| is_local(a.ip()) && seen.insert(*a));
        out
    }

    pub(super) async fn connect(
        &self,
        addresses: &[SocketAddr],
        fingerprint: &str,
    ) -> Option<(tokio_rustls::client::TlsStream<TcpStream>, SocketAddr)> {
        let connector = TlsConnector::from(self.identity.client_config(fingerprint).ok()?);
        let name = ServerName::try_from("selfmanager.local").ok()?;
        for address in addresses.iter().filter(|a| is_local(a.ip())) {
            let open = async {
                let socket = TcpStream::connect(address).await.ok()?;
                let _ = socket.set_nodelay(true);
                connector.connect(name.clone(), socket).await.ok()
            };
            if let Ok(Some(stream)) = timeout(DIAL_LIMIT, open).await {
                return Some((stream, *address));
            }
        }
        None
    }

    async fn dial(self: Arc<Self>, peer: Peer) {
        let addresses = self.addresses_of(&peer).await;
        let Some((mut stream, address)) = self.connect(&addresses, &peer.fingerprint).await else {
            let reachable = self
                .svc
                .upgrade()
                .is_some_and(|s| s.plat.discovery.local_addresses().iter().any(|a| is_local(*a)));
            let problem =
                if reachable { SyncProblem::PeerUnreachable } else { SyncProblem::NoNetwork };
            self.inner().problems.insert(peer.device_id, problem);
            return;
        };
        let Some(hello) = self.hello(&peer).await else { return };
        if wire::send(&mut stream, &hello).await.is_err() {
            return;
        }
        match timeout(REPLY_LIMIT, wire::receive(&mut stream)).await {
            Ok(Ok(Message::Hello { who, clock, received_seq })) => {
                let me = self.clone();
                // Lives as long as the connection, so the dial loop must not wait for it.
                tokio::spawn(async move {
                    me.session(stream, peer, true, address, (who, clock, received_seq)).await;
                });
            }
            Ok(Ok(Message::Error { code })) => {
                let problem = problem_of(&code).unwrap_or(SyncProblem::PeerUnreachable);
                self.inner().problems.insert(peer.device_id, problem);
            }
            _ => {}
        }
    }

    pub(super) async fn who(&self) -> Option<Who> {
        let svc = self.svc.upgrade()?;
        let mut tx = svc.pool.begin().await.ok()?;
        Some(Who {
            sync_version: SYNC_VERSION,
            device_id: db::device_id(&mut tx).await.ok()?,
            name: db::device_name(&mut tx).await.ok()?,
            kind: if svc.plat.platform_name == "android" { "phone" } else { "computer" }.into(),
            port: self.port(),
        })
    }

    async fn hello(&self, peer: &Peer) -> Option<Message> {
        let svc = self.svc.upgrade()?;
        Some(Message::Hello {
            who: self.who().await?,
            clock: svc.plat.clock.now_ms(),
            received_seq: peer.received_seq,
        })
    }

    async fn answer_hello<S: Stream + 'static>(
        self: Arc<Self>,
        mut stream: S,
        address: SocketAddr,
        fingerprint: &str,
        theirs: (Who, i64, i64),
    ) {
        let known = self.peers().await.unwrap_or_default();
        let Some(peer) = known
            .into_iter()
            .find(|p| p.fingerprint == fingerprint && p.device_id == theirs.0.device_id)
        else {
            refuse(&mut stream, "untrusted").await;
            return;
        };
        let Some(hello) = self.hello(&peer).await else { return };
        if wire::send(&mut stream, &hello).await.is_err() {
            return;
        }
        let back = SocketAddr::new(address.ip(), theirs.0.port);
        self.session(stream, peer, false, back, theirs).await;
    }

    /// Registers a connection. Of two simultaneous ones, both sides keep the one opened by the
    /// smaller device id.
    fn register(&self, peer: &str, me: &str, i_opened: bool) -> Option<(u64, Arc<Notify>)> {
        let opener = if i_opened { me } else { peer };
        let mut inner = self.inner();
        // A handshake that was under way when `sync_stop` closed the connections.
        if *self.stop.borrow() {
            return None;
        }
        if let Some(old) = inner.connections.get(peer) {
            if old.opener != opener && old.opener < opener.to_string() {
                return None;
            }
            old.close.notify_one();
        }
        inner.next_id += 1;
        let id = inner.next_id;
        let close = Arc::new(Notify::new());
        inner.connections.insert(
            peer.to_string(),
            Connection { id, opener: opener.to_string(), close: close.clone(), in_sync: false },
        );
        inner.problems.remove(peer);
        Some((id, close))
    }

    async fn session<S: Stream + 'static>(
        self: Arc<Self>,
        mut stream: S,
        peer: Peer,
        i_opened: bool,
        address: SocketAddr,
        (who, clock, their_received): (Who, i64, i64),
    ) {
        let Some(svc) = self.svc.upgrade() else { return };
        let skew = (clock - svc.plat.clock.now_ms()).abs() > MAX_CLOCK_DIFFERENCE_MS;
        let refusal = if who.sync_version != SYNC_VERSION {
            Some(("version", SyncProblem::VersionMismatch))
        } else if skew {
            Some(("clock", SyncProblem::ClockSkew))
        } else {
            None
        };
        if let Some((code, problem)) = refusal {
            self.inner().problems.insert(peer.device_id.clone(), problem);
            refuse(&mut stream, code).await;
            self.publish_status().await;
            return;
        }
        let Some(me) = self.who().await else { return };
        let Some((id, close)) = self.register(&peer.device_id, &me.device_id, i_opened) else {
            return;
        };
        let _ = svc.sync_note_peer(&peer.device_id, &who.name, address).await;
        self.publish_status().await;
        drop(svc);

        let problem = self.exchange(stream, &peer, id, their_received, &close).await;

        {
            let mut inner = self.inner();
            if inner.connections.get(&peer.device_id).is_some_and(|c| c.id == id) {
                inner.connections.remove(&peer.device_id);
                if let Some(p) = problem {
                    inner.problems.insert(peer.device_id.clone(), p);
                }
            }
        }
        self.publish_status().await;
    }

    fn set_in_sync(&self, peer: &str, id: u64, value: bool) -> bool {
        let mut inner = self.inner();
        match inner.connections.get_mut(peer) {
            Some(c) if c.id == id && c.in_sync != value => {
                c.in_sync = value;
                true
            }
            _ => false,
        }
    }

    /// Sends local changes and merges remote ones until the connection ends.
    ///
    /// `close` is only looked at between steps. Dropping this future halfway would leave a
    /// database transaction open, or skip the rules that follow a merge.
    async fn exchange<S: Stream + 'static>(
        &self,
        stream: S,
        peer: &Peer,
        id: u64,
        their_received: i64,
        close: &Notify,
    ) -> Option<SyncProblem> {
        let mut changes = self.svc.upgrade()?.changes.subscribe();
        let (mut reader, mut writer) = tokio::io::split(stream);
        // Reading never waits for writing, so two devices sending at once cannot block.
        let (queue, mut incoming) = mpsc::unbounded_channel();
        let reading = tokio::spawn(async move {
            while let Ok(m) = wire::receive(&mut reader).await {
                if queue.send(m).is_err() {
                    break;
                }
            }
        });
        let _reading = AbortOnDrop(reading);

        let mut sent = their_received;
        let mut acknowledged = their_received;
        let mut first = true;
        let mut secrets_sent = SecretMap::new();
        let mut secrets_seen = SecretMap::new();
        let mut partial = Vec::new();
        let mut ping = interval(PING_EVERY);
        let mut heard = Instant::now();
        changes.mark_changed();
        loop {
            tokio::select! {
                // Closing comes first: a change made after `sync_stop` must not be sent.
                biased;
                _ = close.notified() => return None,
                changed = changes.changed() => {
                    changed.ok()?;
                    let svc = self.svc.upgrade()?;
                    let mine = svc.sync_secrets().await.ok()?;
                    if mine != secrets_sent {
                        send_soon(&mut writer, &Message::Secrets { secrets: mine.clone() }).await.ok()?;
                        secrets_sent = mine;
                    }
                    let (rows, up_to) = svc.sync_export(sent).await.ok()?;
                    drop(svc);
                    if !rows.is_empty() || first {
                        first = false;
                        if self.set_in_sync(&peer.device_id, id, false) {
                            self.publish_status().await;
                        }
                        for batch in wire::batches(rows, up_to) {
                            send_soon(&mut writer, &batch).await.ok()?;
                        }
                        sent = up_to;
                    }
                }
                message = incoming.recv() => {
                    heard = Instant::now();
                    match message? {
                        Message::Secrets { secrets } => {
                            secrets_seen = secrets;
                            self.svc.upgrade()?.sync_take_secrets(&secrets_seen).await.ok()?;
                        }
                        Message::Batch { rows, up_to_seq, last } => {
                            partial.extend(rows);
                            if last {
                                let svc = self.svc.upgrade()?;
                                let rows = std::mem::take(&mut partial);
                                if svc.sync_merge(&peer.device_id, rows, up_to_seq).await.is_err() {
                                    let _ = send_soon(&mut writer, &Message::Error { code: "rows".into() }).await;
                                    return None;
                                }
                                svc.sync_take_secrets(&secrets_seen).await.ok()?;
                                send_soon(&mut writer, &Message::Ack { seq: up_to_seq }).await.ok()?;
                            }
                        }
                        Message::Ack { seq } => {
                            acknowledged = acknowledged.max(seq);
                            self.svc.upgrade()?.sync_note_ack(&peer.device_id, seq).await.ok()?;
                            if acknowledged >= sent && self.set_in_sync(&peer.device_id, id, true) {
                                self.publish_status().await;
                            }
                        }
                        Message::Ping => {}
                        Message::Error { code } => return problem_of(&code),
                        _ => return None,
                    }
                }
                _ = ping.tick() => {
                    if heard.elapsed() > SILENCE_LIMIT {
                        return Some(SyncProblem::PeerUnreachable);
                    }
                    send_soon(&mut writer, &Message::Ping).await.ok()?;
                }
            }
        }
    }

    pub(super) fn disconnect(&self, device_id: &str) {
        let mut inner = self.inner();
        if let Some(c) = inner.connections.remove(device_id) {
            c.close.notify_one();
        }
        inner.problems.remove(device_id);
    }

    fn describe(&self, status: &mut SyncStatus) {
        if status.devices.is_empty() {
            return;
        }
        let inner = self.inner();
        let (mut any, mut all) = (false, true);
        for d in &mut status.devices {
            if let Some(c) = inner.connections.get(&d.id) {
                d.connected = true;
                any = true;
                all &= c.in_sync;
            }
        }
        status.state = match (any, all) {
            (false, _) => SyncState::Disconnected,
            (true, false) => SyncState::Syncing,
            (true, true) => SyncState::Synced,
        };
        let worst = status
            .devices
            .iter()
            .filter(|d| !d.connected)
            .filter_map(|d| Some((d.id.clone(), inner.problems.get(&d.id)?.clone())))
            .find(|(_, p)| !any || !matches!(p, SyncProblem::PeerUnreachable | SyncProblem::NoNetwork));
        if let Some((id, problem)) = worst {
            status.problem = problem;
            status.problem_device_id = Some(id);
        }
    }

    pub(super) async fn publish_status(&self) {
        let Some(svc) = self.svc.upgrade() else { return };
        let Ok(status) = svc.sync_status().await else { return };
        {
            let mut inner = self.inner();
            if inner.last_status.as_ref() == Some(&status) {
                return;
            }
            inner.last_status = Some(status.clone());
        }
        svc.plat.events.emit("sync_status_changed", serde_json::json!({ "status": status }));
    }

    pub(super) fn service(&self) -> Option<Arc<CoreService>> {
        self.svc.upgrade()
    }
}

impl Drop for SyncEngine {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(super) fn address_meta(device_id: &str) -> String {
    format!("peer_address:{device_id}")
}

impl From<Closed> for AppError {
    fn from(_: Closed) -> Self {
        AppError::network("Mất kết nối với máy kia", "connection_lost")
    }
}

impl CoreService {
    /// The running engine, started on first use so that an unpaired app never opens a port.
    pub(crate) async fn engine(self: &Arc<Self>) -> AppResult<Arc<SyncEngine>> {
        let engine = match self.sync.get() {
            Some(e) => e.clone(),
            None => {
                let engine = Arc::new(SyncEngine {
                    svc: Arc::downgrade(self),
                    identity: Identity::load_or_create(self.plat.secrets.as_ref())?,
                    inner: Mutex::default(),
                    wake: Notify::new(),
                    stop: watch::Sender::new(false),
                });
                self.sync.get_or_init(|| engine).clone()
            }
        };
        engine.start(self).await?;
        Ok(engine)
    }

    pub async fn paired_count(&self) -> AppResult<i64> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM paired_device WHERE revoked_at IS NULL")
            .fetch_one(&self.pool)
            .await?)
    }

    pub async fn sync_start(self: &Arc<Self>) -> AppResult<()> {
        if self.paired_count().await? > 0 {
            self.engine().await?;
        }
        Ok(())
    }

    pub fn sync_stop(&self) {
        if let Some(e) = self.sync.get() {
            e.stop.send_replace(true);
            self.plat.discovery.stop();
            let mut inner = e.inner();
            for (_, c) in inner.connections.drain() {
                c.close.notify_one();
            }
        }
    }

    pub async fn sync_status(&self) -> AppResult<SyncStatus> {
        let mut tx = self.pool.begin().await?;
        let mut status = crate::settings::get_sync_status(&mut tx).await?;
        drop(tx);
        if let Some(engine) = self.sync.get() {
            engine.describe(&mut status);
        }
        Ok(status)
    }

    async fn sync_export(&self, after: i64) -> AppResult<(Vec<merge::TableRow>, i64)> {
        // Under the lock, so that the counter and the rows belong together.
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let up_to = db::change_counter(&mut tx).await?;
        // A peer that knows more than this device ever wrote met an older copy of it.
        let after = if after > up_to { 0 } else { after };
        Ok((merge::export_rows(&mut tx, after).await?, up_to))
    }

    async fn sync_merge(
        &self,
        peer: &str,
        rows: Vec<merge::TableRow>,
        up_to: i64,
    ) -> AppResult<()> {
        let areas = {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            let areas = merge::merge_rows(&mut tx, &rows, &self.plat).await?;
            sqlx::query("UPDATE paired_device SET received_seq = ?, last_synced_at = ? WHERE device_id = ?")
                .bind(up_to)
                .bind(self.plat.clock.now_ms())
                .bind(peer)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            areas
        };
        self.after_merge(areas).await
    }

    async fn sync_note_ack(&self, peer: &str, seq: i64) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        sqlx::query(
            "UPDATE paired_device SET acked_seq = MAX(acked_seq, ?), last_synced_at = ? WHERE device_id = ?",
        )
        .bind(seq)
        .bind(self.plat.clock.now_ms())
        .bind(peer)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn sync_note_peer(&self, peer: &str, name: &str, at: SocketAddr) -> AppResult<()> {
        let name = crate::util::clean_required_text(name, 60, "name")?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE paired_device SET name = ? WHERE device_id = ?")
            .bind(name)
            .bind(peer)
            .execute(&mut *tx)
            .await?;
        db::set_meta(&mut tx, &address_meta(peer), &at.to_string()).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Device secrets of the diary keys in use, for paired devices only (BR-17).
    async fn sync_secrets(&self) -> AppResult<SecretMap> {
        let mut out = SecretMap::new();
        let mut tx = self.pool.begin().await?;
        for id in keys::live_ids(&mut tx).await? {
            let Some(key) = keys::get(&mut tx, &id).await? else { continue };
            if let Some(secret) = keys::device_secret(self.plat.secrets.as_ref(), &key)? {
                out.insert(id, BASE64_STANDARD.encode(secret));
            }
        }
        for (id, secret) in crate::ai::secrets_for_sync(&mut tx, self.plat.secrets.as_ref()).await? {
            out.insert(id, BASE64_STANDARD.encode(secret));
        }
        Ok(out)
    }

    async fn sync_take_secrets(&self, theirs: &SecretMap) -> AppResult<()> {
        let mut gained = false;
        let mut gained_ai = false;
        let mut tx = self.pool.begin().await?;
        for (id, secret) in theirs {
            if let Some(ai_id) = id.strip_prefix(crate::ai::SECRET_PREFIX) {
                let Ok(secret) = BASE64_STANDARD.decode(secret) else { continue };
                if crate::ai::take_secret(&mut tx, self.plat.secrets.as_ref(), ai_id, &secret).await? {
                    gained_ai = true;
                }
                continue;
            }
            let Some(key) = keys::get(&mut tx, id).await? else { continue };
            let Ok(secret) = BASE64_STANDARD.decode(secret) else { continue };
            if keys::secret_id(&secret) == key.kdf.secret_id
                && keys::device_secret(self.plat.secrets.as_ref(), &key)?.is_none()
            {
                self.plat.secrets.set_secret(&keys::secret_name(id), &secret)?;
                gained = true;
            }
        }
        drop(tx);
        if gained {
            self.emit_data_changed(&["diary"]);
        }
        if gained_ai {
            self.emit_data_changed(&["settings"]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::AsyncReadExt;

    use super::*;
    use crate::platform::Platform;

    async fn engine() -> (Arc<CoreService>, Arc<SyncEngine>) {
        let svc = Arc::new(CoreService::open_in_memory("A", Arc::new(Platform::fake_windows().0)).await.unwrap());
        let engine = svc.engine().await.unwrap();
        (svc, engine)
    }

    #[tokio::test]
    async fn no_connection_is_taken_after_stop() {
        let (svc, engine) = engine().await;
        assert!(engine.register("b", "a", true).is_some());
        svc.sync_stop();
        assert!(engine.register("b", "a", true).is_none());
    }

    #[tokio::test]
    async fn a_closed_connection_sends_nothing_more() {
        let (svc, engine) = engine().await;
        svc.task_create("Sau khi dừng").await.unwrap();
        let peer = Peer { device_id: "b".into(), fingerprint: String::new(), received_seq: 0 };
        // Changes are waiting too, so without an order this would send about half the time.
        for _ in 0..30 {
            let (ours, mut theirs) = tokio::io::duplex(1 << 20);
            let close = Notify::new();
            close.notify_one();
            assert!(engine.exchange(ours, &peer, 1, 0, &close).await.is_none());
            let mut sent = Vec::new();
            theirs.read_to_end(&mut sent).await.unwrap();
            assert!(sent.is_empty());
        }
    }
}
