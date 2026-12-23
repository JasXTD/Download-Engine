//! Revokes individual live streams when their peer becomes blocked.
use crate::{peer::BoxedStream, peer_filter::Blocklist};
use parking_lot::RwLock;
use std::{
    collections::HashMap,
    future::Future,
    io,
    net::IpAddr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};

#[derive(Default)]
pub(crate) struct PeerGate {
    state: RwLock<State>,
}

#[derive(Default)]
struct State {
    rules: Blocklist,
    next: u64,
    live: HashMap<u64, (IpAddr, CancellationToken)>,
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "This torrent peer is blocked by your peer rules",
    )
}

impl PeerGate {
    pub fn blocks(&self, ip: IpAddr) -> bool {
        self.state.read().rules.blocks(ip)
    }

    pub fn replace(&self, rules: Blocklist) {
        let mut state = self.state.write();
        state.rules = rules;
        for (ip, revoked) in state.live.values() {
            if state.rules.blocks(*ip) {
                revoked.cancel();
            }
        }
    }

    pub fn admit(self: &Arc<Self>, ip: IpAddr) -> io::Result<Permit> {
        let mut state = self.state.write();
        if state.rules.blocks(ip) {
            return Err(denied());
        }
        let id = state.next;
        state.next += 1;
        let token = CancellationToken::new();
        state.live.insert(id, (ip, token.clone()));
        Ok(Permit {
            gate: self.clone(),
            id,
            token,
        })
    }
}

pub(crate) struct Permit {
    gate: Arc<PeerGate>,
    id: u64,
    pub token: CancellationToken,
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.gate.state.write().live.remove(&self.id);
    }
}

impl Permit {
    pub fn guard(self, stream: BoxedStream) -> BoxedStream {
        Box::new(Guarded {
            read: Box::pin(self.token.clone().cancelled_owned()),
            write: Box::pin(self.token.clone().cancelled_owned()),
            _permit: self,
            stream,
        })
    }
}

struct Guarded {
    _permit: Permit,
    stream: BoxedStream,
    // The socket can be split between different tasks. Wake both halves on a rule change.
    read: Pin<Box<WaitForCancellationFutureOwned>>,
    write: Pin<Box<WaitForCancellationFutureOwned>>,
}

fn check_access(
    revoked: Pin<&mut WaitForCancellationFutureOwned>,
    cx: &mut Context<'_>,
) -> io::Result<()> {
    if revoked.poll(cx).is_ready() {
        return Err(denied());
    }
    Ok(())
}

impl AsyncRead for Guarded {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        check_access(self.read.as_mut(), cx)?;
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Guarded {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        check_access(self.write.as_mut(), cx)?;
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        check_access(self.write.as_mut(), cx)?;
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
