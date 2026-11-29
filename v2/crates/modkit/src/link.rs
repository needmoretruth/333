//! The module's side of the socket.
//!
//! `333-nano` starts a module with one end of a Unix socket pair as its standard
//! input. No socket file, so no other user of the machine can reach it and nothing
//! is left behind; and when the node ends, the socket closes and the module ends
//! with it. A module sends Hello, gets its Setup, sends its State whenever it
//! changes, answers Ask with its State, and ends on Stop or when the socket closes.

use crate::frame::{self, ASK, HELLO, Message, PROTOCOL, SETUP, STATE, STOP};
use std::io;
use std::os::fd::AsFd;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

/// What the node told the module.
#[derive(Debug)]
pub enum Order {
    /// Send the state now.
    Ask,
    /// Stop: the node is stopping, or the module is being removed or replaced.
    Stop,
}

/// The module's socket to its node.
#[derive(Debug)]
pub struct Link {
    w: OwnedWriteHalf,
    rx: UnboundedReceiver<Message>,
}

impl Link {
    /// The socket the node gave as standard input. Call inside a tokio runtime.
    ///
    /// # Errors
    /// When standard input is not a socket (the program was not started by a node).
    pub fn from_stdin() -> io::Result<Self> {
        let fd = io::stdin().as_fd().try_clone_to_owned()?;
        let s = std::os::unix::net::UnixStream::from(fd);
        // A terminal or a file is not a socket: say so before anything else.
        s.local_addr()?;
        s.set_nonblocking(true)?;
        Ok(Self::over(tokio::net::UnixStream::from_std(s)?))
    }

    /// A link over `stream` (the node's tests use a socket pair).
    #[must_use]
    pub fn over(stream: tokio::net::UnixStream) -> Self {
        let (mut r, w) = stream.into_split();
        let (tx, rx) = unbounded_channel();
        tokio::spawn(async move {
            while let Ok(Some(m)) = frame::read(&mut r).await {
                if tx.send(m).is_err() {
                    return;
                }
            }
        });
        Self { w, rx }
    }

    /// Says who the module is and waits for its Setup.
    ///
    /// # Errors
    /// When the socket fails or closes before the Setup comes.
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

    /// Sends a frame.
    ///
    /// # Errors
    /// When the socket fails.
    pub async fn send(&mut self, m: &Message) -> io::Result<()> {
        frame::write(&mut self.w, m).await
    }

    /// Sends the state `lines` as a State frame.
    ///
    /// # Errors
    /// When the socket fails.
    pub async fn state(&mut self, lines: &[(&str, &str)]) -> io::Result<()> {
        let mut m = Message::new(STATE);
        for (k, v) in lines {
            m.push(k, v);
        }
        self.send(&m).await
    }

    /// The next order; [`Order::Stop`] also when the socket closed. Cancel-safe,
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
        let (mine, mut node) = tokio::net::UnixStream::pair().unwrap();
        let module = tokio::spawn(async move {
            let mut link = Link::over(mine);
            let setup = link.hello("meet", "0.1.0", &["meet"]).await.unwrap();
            assert_eq!(setup.get("listen"), Some("10.0.0.1:3330"));
            link.state(&[("ready", "1")]).await.unwrap();
            assert!(matches!(link.order().await, Order::Ask));
            assert!(matches!(link.order().await, Order::Stop));
        });
        let hello = frame::read(&mut node).await.unwrap().unwrap();
        assert_eq!((hello.kind, hello.get("module"), hello.get("protocol")), (HELLO, Some("meet"), Some("1")));
        frame::write(&mut node, &Message::new(SETUP).with("listen", "10.0.0.1:3330")).await.unwrap();
        let state = frame::read(&mut node).await.unwrap().unwrap();
        assert_eq!((state.kind, state.get("ready")), (STATE, Some("1")));
        frame::write(&mut node, &Message::new(99)).await.unwrap();
        frame::write(&mut node, &Message::new(ASK)).await.unwrap();
        frame::write(&mut node, &Message::new(STOP)).await.unwrap();
        module.await.unwrap();
    }
}
