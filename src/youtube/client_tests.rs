use super::*;
use std::sync::Arc;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn player() -> Value {
    json!({"playabilityStatus":{"status":"OK"},"videoDetails":{"videoId":"YE7VzlLtp-4","title":"Big Buck Bunny","lengthSeconds":"597"},
        "streamingData":{"hlsManifestUrl":"https://manifest.googlevideo.com/api/manifest/hls_variant/id/123/file/index.m3u8"}})
}

fn kids_watch_player() -> Value {
    let mut watch = player();
    watch["videoDetails"]["isPrivate"] = json!(false);
    watch["playabilityStatus"]["miniplayer"]["miniplayerRenderer"]["minimizedEndpoint"]["openPopupAction"]
        ["popup"]["notificationActionRenderer"]["responseText"]["simpleText"] =
        json!("Miniplayer is off for videos made for kids.");
    watch["streamingData"] = json!({});
    watch
}

fn rejected_player() -> Value {
    json!({"playabilityStatus":{"status":"UNPLAYABLE","reason":"This video is not available"},
           "videoDetails":{"videoId":"YE7VzlLtp-4"}})
}

#[test]
fn player_validation_rejects_wrong_video_live_login_drm_and_missing_formats() {
    assert_eq!(
        parse_player(&player(), "YE7VzlLtp-4").unwrap().title,
        "Big Buck Bunny"
    );
    for status in [
        "LOGIN_REQUIRED",
        "AGE_CHECK_REQUIRED",
        "AGE_VERIFICATION_REQUIRED",
        "LIVE_STREAM_OFFLINE",
        "UNPLAYABLE",
        "ERROR",
        "NEW_STATUS",
    ] {
        let mut value = player();
        value["playabilityStatus"]["status"] = json!(status);
        assert!(parse_player(&value, "YE7VzlLtp-4").is_err());
    }
    for case in 0..6 {
        let mut value = player();
        match case {
            0 => value["videoDetails"]["videoId"] = json!("abcdefghijk"),
            1 => value["videoDetails"]["isLive"] = json!(true),
            2 => value["videoDetails"]["isUpcoming"] = json!(true),
            3 => value["videoDetails"]["lengthSeconds"] = json!("0"),
            4 => value["streamingData"]["licenseInfos"] = json!([{}]),
            _ => value["streamingData"]
                .as_object_mut()
                .unwrap()
                .remove("hlsManifestUrl")
                .map(|_| ())
                .unwrap(),
        }
        assert!(parse_player(&value, "YE7VzlLtp-4").is_err(), "case {case}");
    }
}

#[test]
fn embedded_json_handles_strings_braces_and_trailing_script_without_execution() {
    let html = "ytcfg.set(function(){bad()}); ytcfg.set({\"VISITOR_DATA\":\"a}b\\\"c\",\"nested\":{\"x\":1}});throw new Error('must not run')";
    let cfg = embedded(html, "ytcfg.set(").unwrap().unwrap();
    assert_eq!(cfg["VISITOR_DATA"], "a}b\"c");
    assert!(embedded("ytcfg.set({\"bad\":", "ytcfg.set(").is_err());
    assert!(embedded(&"x".repeat(MAX_BODY + 1), "ytcfg.set(").is_err());
    assert!(embedded("no data", "ytcfg.set(").unwrap().is_none());
}

async fn exchange(
    watch: Option<&Value>,
    players: &[Value],
    via_proxy: bool,
    short_redirect: bool,
) -> (Result<Player>, Vec<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let mut requests = Vec::new();
    let server = async {
        let mut responses = Vec::new();
        if short_redirect {
            responses.push("HTTP/1.1 303 See Other\r\nLocation: https://www.youtube.com/shorts/YE7VzlLtp-4?hl=en\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned());
        }
        let config = r#"ytcfg.set({"VISITOR_DATA":"visitor-fixture"});"#;
        let page = match watch {
            Some(watch) => {
                format!("<script>{config}var ytInitialPlayerResponse = {watch};</script>")
            }
            None => format!("<script>{config}</script>"),
        };
        for body in std::iter::once(page).chain(players.iter().map(Value::to_string)) {
            responses.push(format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ));
        }
        let mut responses = responses.into_iter();
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            loop {
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).await.unwrap();
                assert!(n > 0);
                request.extend_from_slice(&buf[..n]);
                if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&request[..end]).to_ascii_lowercase();
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:").map(str::trim))
                        .unwrap_or("0")
                        .parse::<usize>()
                        .unwrap();
                    if request.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            requests.push(String::from_utf8(request).unwrap());
            let response = responses.next().expect("unexpected YouTube request");
            stream.write_all(response.as_bytes()).await.unwrap();
        }
    };
    let route = if via_proxy {
        crate::proxy::Route {
            settings: crate::proxy::Settings {
                mode: crate::proxy::Mode::Custom,
                endpoint: base.clone(),
                ..Default::default()
            },
            login: Some(Arc::new(crate::proxy::Login::new(
                "fixture-proxy".into(),
                "fixture-secret".into(),
            ))),
        }
    } else {
        crate::proxy::Route::direct()
    };
    let client = route
        .configure(
            Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none()),
        )
        .unwrap()
        .build()
        .unwrap();
    let watch_url = format!("{base}/watch");
    let endpoint = format!("{base}/player");
    let cancel = CancellationToken::new();
    let result = tokio::select! {
        result = extract_with(&client,&watch_url,&endpoint,"YE7VzlLtp-4",&cancel,&route,None) => result,
        () = server => unreachable!(),
    };
    if via_proxy {
        assert!(requests[0].starts_with(&format!("GET {base}/watch ")));
    }
    (result, requests)
}

#[tokio::test]
async fn watch_visitor_is_sent_to_each_player_without_cookies() {
    for (via_proxy, short_redirect, fallback) in [
        (false, false, false),
        (true, false, false),
        (true, true, false),
        (false, false, true),
        (true, false, true),
    ] {
        let mut players = Vec::new();
        if fallback {
            players.push(rejected_player());
        }
        players.push(player());
        let started = tokio::time::Instant::now();
        let watch = fallback.then(kids_watch_player);
        let (result, requests) =
            exchange(watch.as_ref(), &players, via_proxy, short_redirect).await;
        assert_eq!(result.unwrap().title, "Big Buck Bunny");
        assert_eq!(
            requests.len(),
            2 + usize::from(short_redirect) + usize::from(fallback)
        );
        if short_redirect {
            assert!(started.elapsed() >= Duration::from_secs(2));
            assert_eq!(requests[0], requests[1]);
        }
        for (index, request) in requests[1 + usize::from(short_redirect)..]
            .iter()
            .enumerate()
        {
            let (name, number, version) = if index == 0 {
                ("VISIONOS", "101", "1.02")
            } else {
                ("IOS_PRODUCER", "92", "0.147.945")
            };
            let (headers, body) = request.split_once("\r\n\r\n").unwrap();
            let headers = headers.to_ascii_lowercase();
            assert!(headers.contains("x-goog-visitor-id: visitor-fixture"));
            assert!(headers.contains(&format!("x-youtube-client-name: {number}")));
            assert!(headers.contains(&format!("x-youtube-client-version: {version}")));
            assert!(
                !headers.contains("cookie:")
                    && !headers
                        .lines()
                        .any(|line| line.starts_with("authorization:"))
            );
            assert_eq!(headers.contains("proxy-authorization: basic "), via_proxy);
            assert_eq!(headers.starts_with("post http://"), via_proxy);
            let body: Value = serde_json::from_str(body).unwrap();
            assert_eq!(body["videoId"], "YE7VzlLtp-4");
            assert_eq!(body["context"]["client"]["visitorData"], "visitor-fixture");
            let context = &body["context"]["client"];
            assert_eq!(context["clientName"], name);
            assert_eq!(context["clientVersion"], version);
            let agent = context["userAgent"].as_str().unwrap().to_ascii_lowercase();
            assert!(headers.contains(&format!("user-agent: {agent}")));
            assert_eq!(
                body["playbackContext"]["contentPlaybackContext"]["html5Preference"],
                "HTML5_PREF_WANTS"
            );
        }
    }
}

#[tokio::test]
async fn fallback_requires_a_playable_public_watch_page_and_matching_rejection() {
    let watch = kids_watch_player();
    let mut ordinary = player();
    ordinary["videoDetails"]["isPrivate"] = json!(false);
    ordinary["videoDetails"]["title"] = json!("Miniplayer is off for videos made for kids.");
    for page in [None, Some(&ordinary)] {
        let (result, requests) = exchange(page, &[rejected_player()], false, false).await;
        assert!(result.is_err());
        assert_eq!(requests.len(), 2);
    }
    let (ok, requests) = exchange(Some(&watch), &[player()], false, false).await;
    assert!(ok.is_ok());
    assert_eq!(requests.len(), 2);

    for (key, value) in [
        ("/videoDetails/videoId", json!("abcdefghijk")),
        ("/videoDetails/isPrivate", json!(true)),
        ("/videoDetails/isLive", json!(true)),
        ("/videoDetails/isUpcoming", json!(true)),
        ("/streamingData/licenseInfos", json!([{}])),
        ("/playabilityStatus/status", json!("LOGIN_REQUIRED")),
        ("/playabilityStatus/status", json!("AGE_CHECK_REQUIRED")),
        (
            "/playabilityStatus/status",
            json!("AGE_VERIFICATION_REQUIRED"),
        ),
    ] {
        let (parent, field) = key.rsplit_once('/').unwrap();
        let mut denied = watch.clone();
        denied.pointer_mut(parent).unwrap()[field] = value.clone();
        let (result, requests) = exchange(Some(&denied), &[], false, false).await;
        assert!(result.is_err(), "{key}");
        assert_eq!(requests.len(), 1);

        let mut first = rejected_player();
        first["streamingData"] = json!({});
        first.pointer_mut(parent).unwrap()[field] = value;
        let (result, requests) = exchange(Some(&watch), &[first], false, false).await;
        assert!(result.is_err(), "{key}");
        assert_eq!(requests.len(), 2);
    }
}

#[tokio::test]
async fn alternative_player_is_checked_and_never_retried() {
    let mut first = rejected_player();
    first["playabilityStatus"]["status"] = json!("ERROR");
    let (result, requests) =
        exchange(Some(&kids_watch_player()), &[first, player()], false, false).await;
    assert!(result.is_ok());
    assert_eq!(requests.len(), 3);
    let mut wrong = player();
    wrong["videoDetails"]["videoId"] = json!("abcdefghijk");
    let mut outside = player();
    outside["streamingData"]["hlsManifestUrl"] = json!("https://unrelated.test/master.m3u8");
    for response in [rejected_player(), wrong, outside] {
        let (result, requests) = exchange(
            Some(&kids_watch_player()),
            &[rejected_player(), response],
            false,
            false,
        )
        .await;
        assert!(result.is_err());
        assert_eq!(requests.len(), 3);
    }
}

#[test]
fn only_temporary_redirects_to_the_same_short_can_retry() {
    let id = "cn1k-M5U5kc";
    let mut headers = header::HeaderMap::new();
    let check = |status, headers: &header::HeaderMap| {
        same_short_redirect(reqwest::StatusCode::from_u16(status).unwrap(), headers, id)
    };
    assert!(!check(303, &headers));
    for location in [
        "/shorts/cn1k-M5U5kc",
        "https://www.youtube.com/shorts/cn1k-M5U5kc/?hl=en",
    ] {
        headers.insert(header::LOCATION, location.parse().unwrap());
        for status in [302, 303, 307] {
            assert!(check(status, &headers));
        }
        for status in [200, 301, 308, 401, 403, 429] {
            assert!(!check(status, &headers));
        }
    }
    headers.insert(header::RETRY_AFTER, "60".parse().unwrap());
    assert!(!check(303, &headers));
    headers.remove(header::RETRY_AFTER);
    headers.append(header::LOCATION, "/other".parse().unwrap());
    assert!(!check(303, &headers));
    for location in [
        "/shorts/YE7VzlLtp-4",
        "/shorts/cn1k-M5U5kc/other",
        "/watch?v=cn1k-M5U5kc",
        "https://consent.youtube.com/shorts/cn1k-M5U5kc",
        "https://accounts.google.com/login",
        "https://www.youtube.com@other.test/shorts/cn1k-M5U5kc",
        "//other.test/shorts/cn1k-M5U5kc",
        "http://www.youtube.com/shorts/cn1k-M5U5kc",
    ] {
        headers.insert(header::LOCATION, location.parse().unwrap());
        assert!(!check(303, &headers), "{location}");
    }
}

#[tokio::test]
async fn shorts_retries_are_bounded_and_cancellable() {
    for cancel_during_wait in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/watch", listener.local_addr().unwrap());
        let cancel = CancellationToken::new();
        let token = cancel.clone();
        let server = tokio::spawn(async move {
            for _ in 0..4 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = [0; 4096];
                assert!(socket.read(&mut buf).await.unwrap() > 0);
                socket.write_all(b"HTTP/1.1 303 See Other\r\nLocation: /shorts/cn1k-M5U5kc\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                if cancel_during_wait {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    token.cancel();
                    break;
                }
            }
        });
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let started = tokio::time::Instant::now();
        let (progress, events) = std::sync::mpsc::channel();
        let error = text(
            client.get(url),
            Some("cn1k-M5U5kc"),
            &cancel,
            &crate::proxy::Route::direct(),
            Some(&progress),
        )
        .await
        .unwrap_err();
        if cancel_during_wait {
            let retry = events.try_recv().unwrap();
            assert_eq!((retry.attempt, retry.total), (1, 3));
            assert!(events.try_recv().is_err());
            assert!(error.to_string().contains("cancelled"));
            assert!(started.elapsed() < Duration::from_secs(2));
        } else {
            assert!(error.to_string().contains("kept redirecting"));
            assert!(started.elapsed() >= Duration::from_secs(17));
        }
        server.await.unwrap();
    }
}

#[tokio::test]
async fn requests_reject_redirects_oversized_bodies_and_cancel_during_a_body() {
    for (headers, expected) in [
        (
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/private\r\nContent-Length: 0\r\n\r\n",
            "redirected",
        ),
        (
            "HTTP/1.1 200 OK\r\nContent-Length: 8388609\r\n\r\n",
            "exceeds",
        ),
        (
            "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n",
            "refused",
        ),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0; 4096];
            assert!(socket.read(&mut buf).await.unwrap() > 0);
            socket.write_all(headers.as_bytes()).await.unwrap();
        });
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        assert!(
            text(
                client.get(url),
                None,
                &CancellationToken::new(),
                &crate::proxy::Route::direct(),
                None
            )
            .await
            .unwrap_err()
            .to_string()
            .contains(expected)
        );
        server.await.unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let cancel = CancellationToken::new();
    let token = cancel.clone();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0; 4096];
        assert!(socket.read(&mut buf).await.unwrap() > 0);
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n{")
            .await
            .unwrap();
        token.cancel();
        let _ = socket.read(&mut buf).await;
    });
    let client = Client::builder().no_proxy().build().unwrap();
    let error = tokio::time::timeout(
        Duration::from_secs(2),
        text(
            client.get(url),
            None,
            &cancel,
            &crate::proxy::Route::direct(),
            None,
        ),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert!(error.to_string().contains("cancelled"));
    server.await.unwrap();
}
