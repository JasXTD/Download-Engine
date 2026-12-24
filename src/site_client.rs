//! What the built-in readers for YouTube, TikTok, Twitch and Bilibili share: a client that only
//! reaches the site's checked public addresses, and one time limit for the whole lookup.
use crate::{
    engine,
    network_scope::{NetworkScope, network_scope},
    proxy::Route,
    website_grabber::pinned_resolution,
};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, Url};
use std::{future::Future, time::Duration};
use tokio_util::sync::CancellationToken;

pub(crate) const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

pub(crate) async fn client(
    site: &str,
    url: &Url,
    cancel: &CancellationToken,
    route: &Route,
) -> Result<Client> {
    let (host, addresses) = tokio::select! { biased;
        _ = cancel.cancelled() => bail!("{site} lookup cancelled"),
        result = tokio::time::timeout(Duration::from_secs(10), pinned_resolution(url)) =>
            result.with_context(|| format!("{site} DNS lookup timed out"))??,
    }
    .with_context(|| format!("{site} hostname did not resolve"))?;
    for address in &addresses {
        ensure!(
            network_scope(address.ip())? == NetworkScope::Public,
            "{site} resolved to a non-public server"
        );
    }
    Ok(route
        .configure(engine::client_builder())?
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(&host, &addresses)
        .build()?)
}

/// Runs a request and reads its reply, until `cancel` fires or `limit` is over.
pub(crate) async fn within<T>(
    site: &str,
    limit: Duration,
    cancel: &CancellationToken,
    lookup: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! { biased;
        _ = cancel.cancelled() => bail!("{site} lookup cancelled"),
        result = tokio::time::timeout(limit, lookup) =>
            result.with_context(|| format!("{site} request timed out"))?,
    }
}
