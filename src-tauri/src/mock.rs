use crate::{api::*, types::*};
use serde_json::{json, Value};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::oneshot,
    time::{timeout, Duration},
};

fn provider(url: &str) -> Endpoint {
    Endpoint {
        key: String::new(),
        key_id: None,
        input: ProviderInput {
            id: None,
            kind: Api::Openai,
            name: url.into(),
            base_url: url.into(),
            model: "fake".into(),
            enabled: true,
            key_mode: UseMode::Fixed,
        },
    }
}
async fn mock(replies: Vec<(u16, &'static str)>) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/", listener.local_addr().unwrap());
    let handle = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (status, data) in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 2048];
            loop {
                let count = socket.read(&mut buffer).await.unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&buffer[..count]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
                    let length = headers
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .unwrap()
                        .parse::<usize>()
                        .unwrap();
                    if bytes.len() >= end + 4 + length {
                        let request: Value = serde_json::from_slice(&bytes[end + 4..]).unwrap();
                        requests.push(request);
                        break;
                    }
                }
            }
            let msg=format!("HTTP/1.1 {status} Mock\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",data.len());
            socket.write_all(msg.as_bytes()).await.unwrap();
        }
        requests
    });
    (url, handle)
}
const OK:&str="data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"kind\\\":\\\"open\\\",\\\"answers\\\":[{\\\"text\\\":\\\"ok\\\"}],\\\"title\\\":\\\"t\\\",\\\"subject\\\":\\\"s\\\",\\\"explanation\\\":\\\"e\\\"}\"}}]}\n\ndata: [DONE]\n\n";
#[tokio::test]
async fn degrade_and_remember() {
    let (url, server) = mock(vec![
        (400, "unsupported reasoning_effort"),
        (400, "unsupported json_schema"),
        (422, "unsupported response_format"),
        (200, OK),
        (200, OK),
    ])
    .await;
    let service = Service::new().unwrap();
    for _ in 0..2 {
        let s = service
            .solve(
                vec![provider(&url)],
                &Settings::default(),
                b"fake",
                |_, _| {},
                || {},
            )
            .await
            .unwrap();
        assert_eq!(s.answers[0].text, "ok");
    }
    let requests = server.await.unwrap();
    assert_eq!(requests[0]["response_format"]["type"], "json_schema");
    assert_eq!(requests[0]["reasoning_effort"], "medium");
    assert_eq!(requests[1]["reasoning_effort"], Value::Null);
    assert_eq!(requests[2]["response_format"]["type"], "json_object");
    for request in &requests[3..] {
        assert!(request["response_format"].is_null() && request["reasoning_effort"].is_null());
    }
}
#[tokio::test]
async fn fallback_until_first_answer() {
    let (url, server) = mock(vec![(401, "invalid"), (200, OK)]).await;
    let mut shown = Vec::new();
    Service::new()
        .unwrap()
        .solve(
            vec![provider(&url), provider(&url)],
            &Settings::default(),
            b"fake",
            |_, s| {
                if !s.answers.is_empty() {
                    shown.push(s)
                }
            },
            || {},
        )
        .await
        .unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(server.await.unwrap().len(), 2);
    let data="data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"answers\\\":[{\\\"text\\\":\\\"ok\\\"}],\"}}]}\n\n";
    let (url, server) = mock(vec![(200, data)]).await;
    let mut visited = 0;
    let error = Service::new()
        .unwrap()
        .solve(
            vec![provider(&url), provider(&url)],
            &Settings::default(),
            b"fake",
            |_, s| {
                if s.answers.is_empty() {
                    visited += 1
                }
            },
            || {},
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "bad_response");
    assert_eq!(visited, 1);
    server.await.unwrap();
}
#[tokio::test]
async fn gemini_effort() {
    let (url,server)=mock(vec![(400,"thinking_level not supported"),(200,"event: step.delta\ndata: {\"delta\":{\"type\":\"text\",\"text\":\"{\\\"kind\\\":\\\"none\\\",\\\"answers\\\":[],\\\"title\\\":\\\"\\\",\\\"subject\\\":\\\"\\\"}\"}}\n\nevent: interaction.completed\ndata: {\"interaction\":{\"status\":\"completed\"}}\n\n")]).await;
    let mut e = provider(&url);
    e.input.kind = Api::Gemini;
    let settings = Settings {
        answer_only: true,
        effort: Effort::Fast,
        ..Settings::default()
    };
    Service::new()
        .unwrap()
        .solve(vec![e], &settings, b"fake", |_, _| {}, || {})
        .await
        .unwrap();
    let requests = server.await.unwrap();
    assert_eq!(
        requests[0]["generation_config"]["thinking_level"],
        "minimal"
    );
    assert_eq!(requests[0]["store"], json!(false));
    assert!(!requests[0].to_string().contains("explanation"));
    assert!(requests[1]["generation_config"].is_null());
}

#[tokio::test]
async fn cancelling_closes_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (ready, connected) = oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0; 8192];
        assert!(socket.read(&mut buffer).await.unwrap() > 0);
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n: waiting\n\n")
            .await
            .unwrap();
        ready.send(()).unwrap();
        while let Ok(n) = socket.read(&mut buffer).await {
            if n == 0 {
                break;
            }
        }
    });
    let task = tokio::spawn(async move {
        Service::new()
            .unwrap()
            .solve(
                vec![provider(&url)],
                &Settings::default(),
                b"fake",
                |_, _| {},
                || {},
            )
            .await
    });
    timeout(Duration::from_secs(5), connected)
        .await
        .unwrap()
        .unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    timeout(Duration::from_secs(3), server)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn auth_and_rate_limit_move_to_next_key_other_error_skips_provider() {
    let make_ep = |id: &str, key: &str, url: &str| Endpoint {
        key: key.into(),
        key_id: Some(format!("{id}-{key}")),
        input: ProviderInput {
            id: Some(id.into()),
            kind: Api::Openai,
            name: id.into(),
            base_url: url.into(),
            model: "fake".into(),
            enabled: true,
            key_mode: UseMode::Fixed,
        },
    };
    let (url, server) = mock(vec![(401, "invalid"), (429, "rate limit"), (200, OK)]).await;
    let mut status_events = 0;
    let s = Service::new()
        .unwrap()
        .solve(
            vec![
                make_ep("p1", "k1", &url),
                make_ep("p1", "k2", &url),
                make_ep("p1", "k3", &url),
            ],
            &Settings::default(),
            b"fake",
            |_, _| {},
            || status_events += 1,
        )
        .await
        .unwrap();
    assert_eq!(s.answers[0].text, "ok");
    assert_eq!(status_events, 2);
    assert_eq!(server.await.unwrap().len(), 3);

    // model_not_found skips remaining keys of p1 and moves straight to p2.
    let (url2, server2) = mock(vec![(404, "model_not_found"), (200, OK)]).await;
    let mut visited = Vec::new();
    let s2 = Service::new()
        .unwrap()
        .solve(
            vec![
                make_ep("p1", "k1", &url2),
                make_ep("p1", "k2", &url2),
                make_ep("p2", "k1", &url2),
            ],
            &Settings::default(),
            b"fake",
            |p, s| {
                if s.answers.is_empty() {
                    visited.push(p.name.clone());
                }
            },
            || {},
        )
        .await
        .unwrap();
    assert_eq!(s2.answers[0].text, "ok");
    assert_eq!(visited, vec!["p1", "p2"]);
    assert_eq!(server2.await.unwrap().len(), 2);
}

#[test]
fn test_answer_matching() {
    let make = |kind: Option<Kind>, text: &str| Solution {
        kind,
        answers: if text.is_empty() {
            vec![]
        } else {
            vec![Answer {
                label: None,
                choice: None,
                text: text.into(),
            }]
        },
        title: String::new(),
        subject: String::new(),
        explanation: String::new(),
    };
    assert!(matches_test_answer(&make(Some(Kind::Open), "7")));
    assert!(matches_test_answer(&make(Some(Kind::Open), "3 + 4 = 7.")));
    assert!(matches_test_answer(&make(
        Some(Kind::Blank),
        "The answer is 7"
    )));
    assert!(!matches_test_answer(&make(Some(Kind::Open), "17")));
    assert!(!matches_test_answer(&make(Some(Kind::Open), "3")));
    assert!(!matches_test_answer(&make(Some(Kind::None), "7")));
    assert!(!matches_test_answer(&make(Some(Kind::Open), "")));
}
