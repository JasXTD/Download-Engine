//! Opt-in Microsoft Store browser transport. No OS-wide host registration.
use crate::{browser_relay::host::PairedPort, native, store::Store};
use aes_gcm::{
    Aes256Gcm, KeyInit,
    aead::{Aead, Payload},
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::Write,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;
use zeroize::Zeroizing;

mod http;
#[cfg(test)]
mod tests;
const CONFIG_ID: Uuid = Uuid::from_u128(0x7663834ab93c4f09a5c5d04d69b34615);
const MAX_CLIENTS: usize = 12;
const INVITE_TIME: Duration = Duration::from_secs(300);
const TICKET_TIME: Duration = Duration::from_secs(20);
const PORT_IDLE: Duration = Duration::from_secs(45);

#[derive(Clone, Serialize, Deserialize)]
struct Peer {
    origin: String,
    key: [u8; 32],
}
#[derive(Serialize, Deserialize, Default)]
struct Config {
    port: u16,
    peers: HashMap<Uuid, Peer>,
}
struct Invite {
    id: Uuid,
    key: [u8; 32],
    expires: Instant,
}
struct Ticket {
    who: Uuid,
    origin: String,
    issued: Instant,
}
struct Port {
    owner: Uuid,
    used: Instant,
    connection: Arc<PairedPort>,
}
struct State {
    config: Config,
    invite: Option<Invite>,
    tickets: HashMap<Uuid, Ticket>,
    ports: HashMap<Uuid, Port>,
}
type Shared = Arc<Mutex<State>>;

fn key() -> Result<[u8; 32]> {
    let mut key = [0; 32];
    getrandom::fill(&mut key)
        .map_err(|_| anyhow::anyhow!("Windows random generator unavailable"))?;
    Ok(key)
}
fn config_path(store: &Store) -> PathBuf {
    store.paths.data.join("store-browser.dpapi")
}
fn load(path: &Path) -> Result<Config> {
    match std::fs::read(path) {
        Ok(bytes) => {
            ensure!(bytes.len() <= 16384, "Invalid Store browser settings");
            let cfg: Config =
                serde_json::from_slice(&crate::protected_data::open(CONFIG_ID, &bytes)?)?;
            ensure!(
                (cfg.peers.is_empty() || cfg.port != 0) && cfg.peers.len() <= MAX_CLIENTS,
                "Invalid Store browser settings"
            );
            Ok(cfg)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e.into()),
    }
}
fn save(path: &Path, config: &Config) -> Result<()> {
    let mut plain = Zeroizing::new(serde_json::to_vec(config)?);
    let sealed = crate::protected_data::seal(CONFIG_ID, &mut plain)?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Missing Store profile")?)?;
    tmp.write_all(&sealed)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

/// The desktop owns the listener. A fresh install opens no socket until the user creates a code.
pub struct Connection {
    state: Shared,
    listener: Option<(CancellationToken, std::thread::JoinHandle<()>)>,
    store: Store,
}
impl Connection {
    pub fn new(store: Store) -> Result<Self> {
        let config = load(&config_path(&store))?;
        let paired = !config.peers.is_empty();
        let mut this = Self {
            store,
            listener: None,
            state: Arc::new(Mutex::new(State {
                config,
                invite: None,
                tickets: HashMap::new(),
                ports: HashMap::new(),
            })),
        };
        if paired {
            this.listen()?;
        }
        Ok(this)
    }
    pub fn reset(store: Store) -> Result<Self> {
        save(&config_path(&store), &Config::default())?;
        Self::new(store)
    }
    fn listen(&mut self) -> Result<()> {
        if self.listener.is_some() {
            return Ok(());
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("Browser connection unavailable"))?;
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, state.config.port)).context(
            "The paired local port is unavailable. Close the app using it and reconnect",
        )?;
        socket.set_nonblocking(true)?;
        state.config.port = socket.local_addr()?.port();
        let stop = CancellationToken::new();
        let thread = http::start(socket, self.store.clone(), self.state.clone(), stop.clone())?;
        self.listener = Some((stop, thread));
        Ok(())
    }
    pub fn invite(&mut self) -> Result<Zeroizing<String>> {
        self.listen()?;
        let mut s = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("Browser connection unavailable"))?;
        let invite = Invite {
            id: Uuid::new_v4(),
            key: key()?,
            expires: Instant::now() + INVITE_TIME,
        };
        let code = Zeroizing::new(format!(
            "DE1.{}.{}.{}",
            s.config.port,
            invite.id,
            URL_SAFE_NO_PAD.encode(invite.key)
        ));
        s.invite = Some(invite);
        Ok(code)
    }
    pub fn paired_count(&self) -> usize {
        self.state.lock().map(|s| s.config.peers.len()).unwrap_or(0)
    }
    pub fn disconnect(&mut self) -> Result<()> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("Browser connection unavailable"))?;
        let cleared = Config {
            port: s.config.port,
            peers: HashMap::new(),
        };
        save(&config_path(&self.store), &cleared)?;
        s.config = Config::default();
        s.invite = None;
        s.tickets.clear();
        for (_, port) in s.ports.drain() {
            port.connection.close()
        }
        drop(s);
        self.stop_listening();
        Ok(())
    }
}
impl Connection {
    fn stop_listening(&mut self) {
        if let Some((stop, thread)) = self.listener.take() {
            stop.cancel();
            let _ = thread.join();
        }
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        self.stop_listening();
        if let Ok(mut state) = self.state.lock() {
            for (_, port) in state.ports.drain() {
                port.connection.close();
            }
        }
    }
}

fn valid_origin(s: &str) -> bool {
    if let Some(id) = s.strip_prefix("chrome-extension://") {
        return id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b));
    }
    s.strip_prefix("moz-extension://")
        .is_some_and(|id| Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id))
}
impl State {
    fn prune(&mut self) {
        if self
            .invite
            .as_ref()
            .is_some_and(|i| i.expires <= Instant::now())
        {
            self.invite = None;
        }
        self.tickets.retain(|_, t| t.issued.elapsed() < TICKET_TIME);
        self.ports.retain(|_, p| {
            let live = p.used.elapsed() < PORT_IDLE;
            if !live {
                p.connection.close()
            }
            live
        });
    }
    fn secret(&self, who: Uuid, origin: &str) -> Result<[u8; 32]> {
        if let Some(i) = &self.invite
            && i.id == who
            && i.expires > Instant::now()
        {
            return Ok(i.key);
        }
        Ok(self
            .config
            .peers
            .get(&who)
            .filter(|p| p.origin == origin)
            .context("Unknown browser")?
            .key)
    }
    fn challenge(&mut self, who: Uuid, origin: &str) -> Result<Uuid> {
        self.prune();
        self.secret(who, origin)?;
        ensure!(
            self.tickets.len() < 256,
            "Too many pending browser requests"
        );
        let id = Uuid::new_v4();
        self.tickets.insert(
            id,
            Ticket {
                who,
                origin: origin.to_owned(),
                issued: Instant::now(),
            },
        );
        Ok(id)
    }
    fn consume(&mut self, who: Uuid, origin: &str, id: Uuid) -> Result<[u8; 32]> {
        let t = self
            .tickets
            .remove(&id)
            .context("Expired browser request")?;
        ensure!(
            t.who == who && t.origin == origin && t.issued.elapsed() < TICKET_TIME,
            "Expired browser request"
        );
        self.secret(who, origin)
    }
}

fn cipher(key: &[u8; 32]) -> Aes256Gcm {
    Aes256Gcm::new(key.into())
}
fn unseal(key: &[u8; 32], ticket: Uuid, body: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(body.len() >= 28, "Invalid encrypted browser frame");
    let nonce: &[u8; 12] = body[..12].try_into()?;
    let aad = format!("DE1/request/{ticket}");
    cipher(key)
        .decrypt(
            nonce.into(),
            Payload {
                msg: &body[12..],
                aad: aad.as_bytes(),
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| anyhow::anyhow!("Browser authentication failed"))
}
fn seal(key: &[u8; 32], ticket: Uuid, value: &Value) -> Result<Vec<u8>> {
    let mut nonce = [0; 12];
    getrandom::fill(&mut nonce)
        .map_err(|_| anyhow::anyhow!("Windows random generator unavailable"))?;
    let aad = format!("DE1/reply/{ticket}");
    let bytes = Zeroizing::new(serde_json::to_vec(value)?);
    let ciphertext = cipher(key)
        .encrypt(
            (&nonce).into(),
            Payload {
                msg: &bytes,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| anyhow::anyhow!("Browser encryption failed"))?;
    let mut frame = nonce.to_vec();
    frame.extend(ciphertext);
    Ok(frame)
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    Pair,
    Request { message: native::Request },
    Open { page: String, origins: Vec<String> },
    Send { port: Uuid, message: Value },
    Next { port: Uuid },
    Close { port: Uuid },
}
async fn dispatch(
    store: Store,
    shared: Shared,
    who: Uuid,
    origin: String,
    op: Operation,
) -> Result<Value> {
    {
        let mut s = shared
            .lock()
            .map_err(|_| anyhow::anyhow!("Browser connection unavailable"))?;
        s.prune();
        if let Operation::Pair = op {
            ensure!(
                s.invite.as_ref().is_some_and(|i| i.id == who),
                "Generate a new pairing code"
            );
            ensure!(
                s.config.peers.len() < MAX_CLIENTS,
                "Disconnect old browsers before adding another"
            );
            let id = Uuid::new_v4();
            let secret = key()?;
            s.config.peers.insert(
                id,
                Peer {
                    origin,
                    key: secret,
                },
            );
            if let Err(error) = save(&config_path(&store), &s.config) {
                s.config.peers.remove(&id);
                return Err(error);
            }
            s.invite = None;
            return Ok(json!({"id":id,"key":URL_SAFE_NO_PAD.encode(secret)}));
        }
        ensure!(
            s.config.peers.get(&who).is_some_and(|p| p.origin == origin),
            "Pair the browser first"
        );
    }
    match op {
        Operation::Pair => unreachable!(),
        Operation::Request { message } => {
            ensure!(
                !matches!(message, native::Request::OpenBrowserVideoRelay { .. }),
                "Open a video port first"
            );
            let status = matches!(
                &message,
                native::Request::Add { .. }
                    | native::Request::AddBrowserLogin { .. }
                    | native::Request::CaptureCommit { .. }
            );
            tokio::task::spawn_blocking(move || {
                let reply = native::handle_request(&store, message);
                if status
                    && reply.ok
                    && let Some(id) = &reply.job_id
                {
                    let _ = store.request_download_status(id);
                }
                Ok(serde_json::to_value(reply)?)
            })
            .await?
        }
        Operation::Open { page, origins } => {
            let p = Arc::new(PairedPort::open(page, origins).await?);
            let mut s = shared
                .lock()
                .map_err(|_| anyhow::anyhow!("Browser connection unavailable"))?;
            ensure!(
                s.config.peers.contains_key(&who)
                    && s.ports.len() < 16
                    && s.ports.values().filter(|p| p.owner == who).count() < 4,
                "Browser video limit reached or browser disconnected"
            );
            let id = Uuid::new_v4();
            let value = json!({"port":id,"session":p.session});
            s.ports.insert(
                id,
                Port {
                    owner: who,
                    used: Instant::now(),
                    connection: p,
                },
            );
            Ok(value)
        }
        Operation::Send { port, .. } | Operation::Next { port } | Operation::Close { port } => {
            let p = {
                let mut s = shared
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Browser connection unavailable"))?;
                let p = s
                    .ports
                    .get_mut(&port)
                    .filter(|p| p.owner == who)
                    .context("Browser video port closed")?;
                p.used = Instant::now();
                let connection = p.connection.clone();
                if matches!(op, Operation::Close { .. }) {
                    s.ports.remove(&port);
                    connection.close();
                }
                connection
            };
            match op {
                Operation::Send { message, .. } => {
                    p.send(message).await?;
                    Ok(Value::Null)
                }
                Operation::Next { .. } => Ok(p.next().await?.unwrap_or(Value::Null)),
                Operation::Close { .. } => Ok(Value::Null),
                _ => bail!("Invalid video port operation"),
            }
        }
    }
}
