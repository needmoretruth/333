#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// A node stand-in: echoes what it reads and tells which address each
/// connection came from, as the node's listener sees it.
async fn echo(at: &str) -> (SocketAddr, tokio::sync::mpsc::UnboundedReceiver<SocketAddr>) {
    let l = TcpListener::bind(at).await.unwrap();
    let addr = l.local_addr().unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut s, peer)) = l.accept().await {
            let _ = tx.send(real(peer));
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                while let Ok(n) = s.read(&mut buf).await {
                    if n == 0 || s.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    (addr, rx)
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build().unwrap()
}

/// A plain request is told the node behind the gateway, readable by any page.
#[test]
fn a_plain_request_is_told_the_node() {
    runtime().block_on(async {
        let (node, _) = echo("127.0.0.1:0").await;
        let told = answer("333abc@10.0.0.1:3333", 20, Some(n333_wire::Identity([7; 32])));
        let at = start("127.0.0.1:0".parse().unwrap(), node, told).await.unwrap();
        let mut s = TcpStream::connect(at).await.unwrap();
        s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").await.unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).await.unwrap();
        assert!(got.starts_with("HTTP/1.1 200 OK\r\n"), "{got}");
        assert!(got.contains("Access-Control-Allow-Origin: *"));
        let genesis = n333_wire::Identity([7; 32]).text();
        assert!(got.ends_with(&format!("\r\n\r\n333abc@10.0.0.1:3333\nnet 20\ngenesis {genesis}\n")), "{got}");
    });
}

/// A WebSocket's binary messages reach the node as a byte stream and come
/// back; the node sees the address a proxy on this machine named.
#[test]
fn a_websocket_carries_bytes_and_the_forwarded_address() {
    for bound in ["127.0.0.1:0", "0.0.0.0:0", "[::]:0"] {
        carries(bound);
    }
}

/// A tab's bytes reach a node bound to `bound` and come back, and the node
/// knows the tab by the address its proxy named.
fn carries(bound: &str) {
    runtime().block_on(async {
        let (node, mut seen) = echo(bound).await;
        let at = start("127.0.0.1:0".parse().unwrap(), node, "333abc@10.0.0.1:3333".into()).await.unwrap();
        let mut req = format!("ws://{at}/").into_client_request().unwrap();
        req.headers_mut().insert("X-Forwarded-For", "198.51.100.7, 203.0.113.5".parse().unwrap());
        let (mut ws, _) = tokio_tungstenite::client_async(req, TcpStream::connect(at).await.unwrap()).await.unwrap();
        ws.send(Message::binary(b"333 frame".to_vec())).await.unwrap();
        let mut back = Vec::new();
        while back.len() < 9 {
            if let Some(Ok(Message::Binary(b))) = ws.next().await {
                back.extend_from_slice(&b);
            }
        }
        assert_eq!(back, b"333 frame");
        assert_eq!(seen.recv().await.unwrap(), "203.0.113.5:0".parse().unwrap());
    });
}

#[test]
fn only_a_proxy_nearby_may_name_the_address() {
    let header = |name: &str| (name == "x-forwarded-for").then(|| "203.0.113.5".to_string());
    let near: SocketAddr = "10.42.0.9:5000".parse().unwrap();
    let far: SocketAddr = "198.51.100.1:5000".parse().unwrap();
    assert_eq!(forwarded(near, header), "203.0.113.5:0".parse().unwrap());
    assert_eq!(forwarded(far, header), far);
    assert_eq!(forwarded(near, |_| None), near);
}
