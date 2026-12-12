//! A headless browser driven over the Chrome DevTools protocol, for scenes
//! that run a web page in the lab (`crate::tab`): open a page, run script in
//! it, take a picture of it at a given width.
//!
//! The browser (Chromium's headless shell) listens for the protocol on its own
//! namespace's loopback, so this runs in the same namespace as the browser:
//! the scene starts it there as `n333-lab tab-drive` ([`crate::tab::drive`]).

use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::{self, Message, WebSocket};

/// The port the browser listens for the protocol on, on loopback.
const PORT: u16 = 9222;

/// A running browser and the protocol connection to it.
pub(crate) struct Browser {
    child: Child,
    ws: WebSocket<TcpStream>,
    next: u64,
}

fn other(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

/// The browser-wide protocol address, once the browser answers.
fn browser_url() -> io::Result<String> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(30) {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", PORT)) {
            s.write_all(b"GET /json/version HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")?;
            // The browser may keep the connection open: read what came within a moment.
            s.set_read_timeout(Some(Duration::from_millis(500)))?;
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while let Ok(n) = s.read(&mut buf) {
                let Some(more) = buf.get(..n).filter(|m| !m.is_empty()) else { break };
                got.extend_from_slice(more);
            }
            let text = String::from_utf8_lossy(&got);
            let body = text.split("\r\n\r\n").nth(1).unwrap_or_default();
            if let Some(url) = serde_json::from_str::<Value>(body).ok().and_then(|v| v.get("webSocketDebuggerUrl").and_then(Value::as_str).map(str::to_string))
            {
                return Ok(url);
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(other("the browser did not answer"))
}

impl Browser {
    /// Starts `chrome` (a headless shell) with its profile in `profile`.
    ///
    /// # Errors
    /// When it cannot start or does not answer.
    pub(crate) fn start(chrome: &str, profile: &Path) -> io::Result<Self> {
        let child = Command::new(chrome)
            .args(["--no-sandbox", "--disable-gpu", "--no-first-run", "--hide-scrollbars", "--font-render-hinting=none"])
            .arg(format!("--remote-debugging-port={PORT}"))
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            // Nothing of the desktop's session: no bus, no screen.
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let url = browser_url()?;
        let stream = TcpStream::connect(("127.0.0.1", PORT))?;
        let (ws, _) = tungstenite::client(url.as_str(), stream).map_err(other)?;
        Ok(Self { child, ws, next: 1 })
    }

    /// Calls `method` (in `session`, a page's, or the browser's) and returns
    /// its result.
    ///
    /// # Errors
    /// When the connection breaks or the browser answers with an error.
    pub(crate) fn call(&mut self, session: Option<&str>, method: &str, params: Value) -> io::Result<Value> {
        let id = self.next;
        self.next += 1;
        let mut ask = json!({ "id": id, "method": method, "params": params });
        if let (Some(s), Some(o)) = (session, ask.as_object_mut()) {
            o.insert("sessionId".into(), json!(s));
        }
        self.ws.send(Message::text(ask.to_string())).map_err(other)?;
        loop {
            let Message::Text(text) = self.ws.read().map_err(other)? else { continue };
            let v: Value = serde_json::from_str(&text).map_err(other)?;
            if v.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(e) = v.get("error") {
                return Err(other(format!("{method}: {e}")));
            }
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// Opens `url` in a new page; returns its target and session.
    ///
    /// # Errors
    /// When the browser refuses.
    pub(crate) fn open(&mut self, url: &str) -> io::Result<(String, String)> {
        let target = self.call(None, "Target.createTarget", json!({ "url": url }))?;
        let target = target.get("targetId").and_then(Value::as_str).unwrap_or_default().to_string();
        let attached = self.call(None, "Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?;
        let session = attached.get("sessionId").and_then(Value::as_str).unwrap_or_default().to_string();
        Ok((target, session))
    }

    /// Loads `url` in a page.
    ///
    /// # Errors
    /// When the browser refuses.
    pub(crate) fn navigate(&mut self, session: &str, url: &str) -> io::Result<()> {
        self.call(Some(session), "Page.navigate", json!({ "url": url })).map(drop)
    }

    /// Closes a page, as a person closes a tab.
    ///
    /// # Errors
    /// When the browser refuses.
    pub(crate) fn close(&mut self, target: &str) -> io::Result<()> {
        self.call(None, "Target.closeTarget", json!({ "targetId": target })).map(drop)
    }

    /// The value of `expression` in the page (awaited when a promise).
    ///
    /// # Errors
    /// When the call fails.
    pub(crate) fn eval(&mut self, session: &str, expression: &str) -> io::Result<Value> {
        let r = self.call(Some(session), "Runtime.evaluate", json!({ "expression": expression, "returnByValue": true, "awaitPromise": true }))?;
        Ok(r.get("result").and_then(|r| r.get("value")).cloned().unwrap_or(Value::Null))
    }

    /// Waits until `expression` is true in the page, for at most `seconds`.
    pub(crate) fn wait(&mut self, session: &str, expression: &str, seconds: u64) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(seconds) {
            if self.eval(session, expression).ok().and_then(|v| v.as_bool()) == Some(true) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        false
    }

    /// A picture of the whole page at `width` CSS pixels (a phone's layout
    /// below 600), in `scheme` (`light` or `dark`), written to `path`.
    ///
    /// # Errors
    /// When the browser or the file refuses.
    pub(crate) fn shot(&mut self, session: &str, width: u32, scheme: &str, path: &Path) -> io::Result<()> {
        self.view(session, width, 900, scheme)?;
        std::thread::sleep(Duration::from_millis(400));
        let height = self.eval(session, "document.documentElement.scrollHeight")?.as_u64().unwrap_or(900);
        self.view(session, width, height, scheme)?;
        std::thread::sleep(Duration::from_millis(300));
        self.frame(session, path)
    }

    /// Lays the page out at `width` by `height` CSS pixels (a phone's layout
    /// below 600 wide), in `scheme` (`light` or `dark`).
    ///
    /// # Errors
    /// When the browser refuses.
    pub(crate) fn view(&mut self, session: &str, width: u32, height: u64, scheme: &str) -> io::Result<()> {
        let metrics = json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": width < 600 });
        self.call(Some(session), "Emulation.setDeviceMetricsOverride", metrics)?;
        self.call(Some(session), "Emulation.setEmulatedMedia", json!({ "features": [{ "name": "prefers-color-scheme", "value": scheme }] }))?;
        Ok(())
    }

    /// A picture of what the page shows now, as it is laid out, written to
    /// `path` (frames of a motion: no waiting).
    ///
    /// # Errors
    /// When the browser or the file refuses.
    pub(crate) fn frame(&mut self, session: &str, path: &Path) -> io::Result<()> {
        let png = self.call(Some(session), "Page.captureScreenshot", json!({ "format": "png" }))?;
        let data = png.get("data").and_then(Value::as_str).unwrap_or_default();
        let bytes = data_encoding::BASE64.decode(data.as_bytes()).map_err(other)?;
        std::fs::write(path, bytes)
    }

    /// Stops the browser.
    pub(crate) fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
