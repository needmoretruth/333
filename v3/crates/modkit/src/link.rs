//! The module's side of the link, and the threads both sides use to carry it.
//!
//! `333-nano` starts a module with two pipes: the module reads the node's frames
//! on its standard input and writes its own on its standard output; its standard
//! error goes to its log. No socket file, so no other user of the machine can
//! reach it and nothing is left behind; when the node ends, the pipe closes and
//! the module ends with it. Pipes rather than a socket pair because every system
//! has them the same way, Windows included. A module sends Hello, gets its Setup,
//! sends its State whenever it changes, answers Ask with its State, and ends on
//! Stop or when the pipe closes. Because its standard output carries frames, a
//! module writes what it has to say for its log to standard error.

use crate::frame::{self, ASK, HELLO, Message, PROTOCOL, SETUP, STATE, STOP};
use std::io::{self, IsTerminal, Read, Write};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// Carries frames over a pair of byte streams on two threads of their own: what
/// is sent on the first channel is written to `writer`; each frame read from
/// `reader` comes out of the second, which closes when the stream ends or breaks.
/// Plain threads rather than the runtime's, so a module that returns from `main`
/// is never held by a read that cannot be cancelled.
pub fn attach<R, W>(mut reader: R, mut writer: W) -> (UnboundedSender<Message>, UnboundedReceiver<Message>)
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    let (to, mut out) = unbounded_channel::<Message>();
    let (tx, from) = unbounded_channel();
    std::thread::spawn(move || {
        while let Some(m) = out.blocking_recv() {
            if frame::write(&mut writer, &m).is_err() {
                return;
            }
        }
    });
    std::thread::spawn(move || {
        while let Ok(Some(m)) = frame::read(&mut reader) {
            if tx.send(m).is_err() {
                return;
            }
        }
    });
    (to, from)
}

/// What the node told the module.
#[derive(Debug)]
pub enum Order {
    /// Send the state now.
    Ask,
    /// Stop: the node is stopping, or the module is being removed or replaced.
    Stop,
}

/// The module's link to its node.
#[derive(Debug)]
pub struct Link {
    to: UnboundedSender<Message>,
    rx: UnboundedReceiver<Message>,
}

impl Link {
    /// The pipes the node gave as standard input and output.
    ///
    /// # Errors
    /// When standard input is a terminal (the program was not started by a node).
    pub fn from_stdio() -> io::Result<Self> {
        if io::stdin().is_terminal() {
            return Err(io::Error::other("standard input is a terminal: a module is started by 333-nano"));
        }
        Ok(Self::over(io::stdin(), io::stdout()))
    }

    /// A link over `reader` and `writer` (tests use a pipe pair).
    #[must_use]
    pub fn over<R: Read + Send + 'static, W: Write + Send + 'static>(reader: R, writer: W) -> Self {
        let (to, rx) = attach(reader, writer);
        Self { to, rx }
    }

    /// Says who the module is and waits for its Setup.
    ///
    /// # Errors
    /// When the link closes before the Setup comes.
    pub async fn hello(&mut self, name: &str, version: &str, provides: &[&str]) -> io::Result<Message> {
        let mut m = Message::new(HELLO).with("module", name).with("version", version).with("protocol", PROTOCOL);
        for p in provides {
            m.push("provides", p);
        }
        self.send(&m).await?;
        loop {
            match self.rx.recv().await {
                Some(s) if s.kind == SETUP => return Ok(s),
                Some(_) => {}
                None => return Err(io::ErrorKind::UnexpectedEof.into()),
            }
        }
    }

    /// Sends a frame (the link's own thread writes it).
    ///
    /// # Errors
    /// When the link is closed.
    #[allow(clippy::unused_async)] // async so callers keep awaiting it as they did over a socket
    pub async fn send(&mut self, m: &Message) -> io::Result<()> {
        self.to.send(m.clone()).map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    /// Sends the state `lines` as a State frame.
    ///
    /// # Errors
    /// When the link is closed.
    pub async fn state(&mut self, lines: &[(&str, &str)]) -> io::Result<()> {
        let mut m = Message::new(STATE);
        for (k, v) in lines {
            m.push(k, v);
        }
        self.send(&m).await
    }

    /// The next order; [`Order::Stop`] also when the link closed. Cancel-safe,
    /// so it can wait in a `select!` beside the module's own work.
    pub async fn order(&mut self) -> Order {
        loop {
            match self.rx.recv().await {
                Some(m) if m.kind == ASK => return Order::Ask,
                Some(m) if m.kind == STOP => return Order::Stop,
                Some(_) => {}
                None => return Order::Stop,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn a_module_says_hello_and_takes_orders() {
        let (from_node, to_module) = std::io::pipe().unwrap();
        let (from_module, to_node) = std::io::pipe().unwrap();
        let module = tokio::spawn(async move {
            let mut link = Link::over(from_node, to_node);
            let setup = link.hello("meet", "0.1.0", &["meet"]).await.unwrap();
            assert_eq!(setup.get("listen"), Some("10.0.0.1:3330"));
            link.state(&[("ready", "1")]).await.unwrap();
            assert!(matches!(link.order().await, Order::Ask));
            assert!(matches!(link.order().await, Order::Stop));
        });
        let (node, mut seen) = attach(from_module, to_module);
        let hello = seen.recv().await.unwrap();
        assert_eq!((hello.kind, hello.get("module"), hello.get("protocol")), (HELLO, Some("meet"), Some("1")));
        node.send(Message::new(SETUP).with("listen", "10.0.0.1:3330")).unwrap();
        let state = seen.recv().await.unwrap();
        assert_eq!((state.kind, state.get("ready")), (STATE, Some("1")));
        for kind in [99, ASK, STOP] {
            node.send(Message::new(kind)).unwrap();
        }
        module.await.unwrap();
    }
}
