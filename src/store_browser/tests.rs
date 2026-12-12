use super::*;
use reqwest::{Client, StatusCode};

const ORIGIN: &str = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct ClientKey {
    id: Uuid,
    key: [u8; 32],
}

fn decode_key(raw: &str) -> [u8; 32] {
    URL_SAFE_NO_PAD.decode(raw).unwrap().try_into().unwrap()
}

async fn challenge(client: &Client, base: &str, id: Uuid) -> Uuid {
    let response = client
        .post(format!("{base}/challenge"))
        .header("x-de-extension", ORIGIN)
        .header("x-de-client", id.to_string())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    response.text().await.unwrap().parse().unwrap()
}

async fn exchange(client: &Client, base: &str, who: &ClientKey, value: Value) -> Value {
    let t = challenge(client, base, who.id).await;
    let mut nonce = [0; 12];
    getrandom::fill(&mut nonce).unwrap();
    let encrypted = cipher(&who.key)
        .encrypt(
            (&nonce).into(),
            Payload {
                msg: &serde_json::to_vec(&value).unwrap(),
                aad: format!("DE1/request/{t}").as_bytes(),
            },
        )
        .unwrap();
    let mut frame = nonce.to_vec();
    frame.extend(encrypted);
    let send = || {
        client
            .post(format!("{base}/message"))
            .header("Content-Type", "application/octet-stream")
            .header("origin", ORIGIN)
            .header("x-de-extension", ORIGIN)
            .header("x-de-client", who.id.to_string())
            .header("x-de-ticket", t.to_string())
            .body(frame.clone())
            .send()
    };
    let reply = send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(
        send().await.unwrap().status(),
        StatusCode::FORBIDDEN,
        "A replay was accepted"
    );
    let reply_nonce: &[u8; 12] = reply[..12].try_into().unwrap();
    let plain = cipher(&who.key)
        .decrypt(
            reply_nonce.into(),
            Payload {
                msg: &reply[12..],
                aad: format!("DE1/reply/{t}").as_bytes(),
            },
        )
        .unwrap();
    serde_json::from_slice(&plain).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pairing_survives_restart_and_refuses_websites_replays_and_revoked_clients() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(crate::paths::AppPaths {
        data: temp.path().join("profile"),
        downloads: temp.path().join("files"),
    })
    .unwrap();
    let mut connection = Connection::new(store.clone()).unwrap();
    let code = connection.invite().unwrap();
    let fields: Vec<_> = code.split('.').collect();
    let base = format!("http://127.0.0.1:{}/de/v1", fields[1]);
    let invite = ClientKey {
        id: fields[2].parse().unwrap(),
        key: decode_key(fields[3]),
    };
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let endpoint = format!("{base}/challenge");
    for (header, value) in [("origin", "https://example.org"), ("host", "example.org")] {
        let response = client
            .post(&endpoint)
            .header("x-de-extension", ORIGIN)
            .header("x-de-client", invite.id.to_string())
            .header(header, value)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    assert_eq!(
        exchange(
            &client,
            &base,
            &invite,
            json!({"op":"request","message":{"action":"ping"}})
        )
        .await["ok"],
        false
    );
    let result = exchange(&client, &base, &invite, json!({"op":"pair"})).await;
    assert_eq!(result["ok"], true);
    let value = &result["value"];
    let peer = ClientKey {
        id: value["id"].as_str().unwrap().parse().unwrap(),
        key: decode_key(value["key"].as_str().unwrap()),
    };
    assert_eq!(
        client
            .post(&endpoint)
            .header("x-de-extension", ORIGIN)
            .header("x-de-client", invite.id.to_string())
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    drop(connection);
    let mut reopened = Connection::new(store.clone()).unwrap();
    assert_eq!(reopened.paired_count(), 1);
    assert_eq!(
        client
            .post(&endpoint)
            .header(
                "x-de-extension",
                "chrome-extension://bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            )
            .header("x-de-client", peer.id.to_string())
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let ping = exchange(
        &client,
        &base,
        &peer,
        json!({"op":"request","message":{"action":"ping"}}),
    )
    .await;
    assert_eq!(ping["value"]["ok"], true);
    let token = challenge(&client, &base, peer.id).await;
    assert_eq!(
        client
            .post(format!("{base}/message"))
            .header("content-type", "application/octet-stream")
            .header("x-de-extension", ORIGIN)
            .header("x-de-client", peer.id.to_string())
            .header("x-de-ticket", token.to_string())
            .body(vec![0u8; 32])
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    reopened.disconnect().unwrap();
    assert_eq!(reopened.paired_count(), 0);
    assert!(Connection::new(store.clone()).unwrap().listener.is_none());
    assert!(
        client
            .post(endpoint)
            .header("x-de-extension", ORIGIN)
            .header("x-de-client", peer.id.to_string())
            .send()
            .await
            .is_err()
    );
    assert!(store.list().unwrap().is_empty());
}
