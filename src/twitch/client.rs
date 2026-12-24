//! Twitch's public GraphQL endpoint, called with the client ID of Twitch's own
//! web player. Anonymous only: no account cookies or OAuth tokens are sent.
use crate::{
    engine,
    site_client::{self, WEB_UA},
};
use anyhow::{Context, Result, ensure};
use reqwest::{Url, header};
use serde_json::Value;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const GQL: &str = "https://gql.twitch.tv/gql";
/// twitch.tv's own public web client ID (yt-dlp and streamlink use it too).
const CLIENT_ID: &str = "kimne78kx3ncx6brgo4mv6wki5h1ko";
const QUERY: &str = r#"query($id: ID!) { video(id: $id) { id title owner { displayName } } videoPlaybackAccessToken(id: $id, params: {platform: "web", playerBackend: "mediaplayer", playerType: "site"}) { value signature } }"#;
const MAX_BODY: usize = 1024 * 1024;

pub(super) async fn query(
    id: &str,
    cancel: &CancellationToken,
    route: &crate::proxy::Route,
) -> Result<Value> {
    let url = Url::parse(GQL)?;
    let client = site_client::client("Twitch", &url, cancel, route).await?;
    let body = serde_json::json!({ "query": QUERY, "variables": { "id": id } }).to_string();
    let read = async {
        let (client, request) = client
            .post(url)
            .header(header::USER_AGENT, WEB_UA)
            .header("Client-ID", CLIENT_ID)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT_ENCODING, "identity")
            .body(body)
            .build_split();
        let mut response = route.execute(&client, request?, None).await?;
        let status = response.status();
        ensure!(
            status == reqwest::StatusCode::OK,
            "Twitch returned HTTP {}",
            status.as_u16()
        );
        engine::identity(&response)?;
        let bytes =
            engine::read_reply(&mut response, MAX_BODY, "Twitch reply exceeds 1 MiB").await?;
        serde_json::from_slice(&bytes).context("Invalid Twitch reply")
    };
    site_client::within("Twitch", Duration::from_secs(25), cancel, read).await
}
