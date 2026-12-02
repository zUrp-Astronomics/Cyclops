// SOURCE: cyclops — 4_Firmware/lx200/src/spy.rs, the TCP spy of the trial E-3
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The spy: a TCP proxy that listens on a port, relays each connection to an address and a port,
//! and writes both ways in the journal, with their instants and the connection, in the server's
//! format ([`crate::journal`]): `rx`, what the client sent; `tx`, what came back to it.
//!
//! It changes nothing: each read is written whole to the other side, in order; a side that
//! closes its sending half has it closed on the other side too, and the connection ends when both
//! ways have ended. It serves in front of Cyclops's server and in front of the Wi-Fi relay of the
//! TeenAstro board (its ESP, port 9999), which takes one client at a time: the spy opens one
//! connection upstream per client connection, no more.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};

use crate::journal::{Journal, Way};

/// Relays every connection accepted on `listener` to `upstream`, until the listener fails.
pub async fn run(listener: TcpListener, upstream: String, journal: Journal) -> io::Result<()> {
    let port = listener.local_addr()?.port();
    journal.program(&format!(
        "cyclops-lx200-spy {} — listening on {}, relaying to {upstream}",
        env!("CARGO_PKG_VERSION"),
        listener.local_addr()?
    ));
    let upstream = Arc::new(upstream);
    let next = Arc::new(AtomicU64::new(1));
    loop {
        match listener.accept().await {
            Ok((client, peer)) => {
                let conn = next.fetch_add(1, Ordering::Relaxed);
                journal.open(port, conn, &peer.to_string());
                tokio::spawn(relay(
                    client,
                    Arc::clone(&upstream),
                    journal.clone(),
                    port,
                    conn,
                ));
            }
            Err(e) => {
                journal.program(&format!("accept on port {port}: {e}"));
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    }
}

async fn relay(client: TcpStream, upstream: Arc<String>, journal: Journal, port: u16, conn: u64) {
    let server = match TcpStream::connect(upstream.as_str()).await {
        Ok(s) => s,
        Err(e) => {
            journal.close(port, conn, &format!("cannot reach {upstream}: {e}"));
            return;
        }
    };
    let _ = client.set_nodelay(true);
    let _ = server.set_nodelay(true);
    journal.note(
        port,
        conn,
        &format!(
            "relayed to {upstream} ({})",
            server
                .peer_addr()
                .map_or_else(|e| e.to_string(), |a| a.to_string())
        ),
    );
    let (client_read, client_write) = client.into_split();
    let (server_read, server_write) = server.into_split();
    let up = tokio::spawn(pump(
        client_read,
        server_write,
        Way::Rx,
        journal.clone(),
        port,
        conn,
    ));
    let down = tokio::spawn(pump(
        server_read,
        client_write,
        Way::Tx,
        journal.clone(),
        port,
        conn,
    ));
    let up = up.await.unwrap_or_else(|e| format!("task: {e}"));
    let down = down.await.unwrap_or_else(|e| format!("task: {e}"));
    journal.close(
        port,
        conn,
        &format!("client to {upstream}: {up}; {upstream} to client: {down}"),
    );
}

/// Copies one way until its end, writing each read in the journal before passing it on; then
/// closes the sending half of the other side. Returns how that way ended.
async fn pump(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    way: Way,
    journal: Journal,
    port: u16,
    conn: u64,
) -> String {
    let mut buf = vec![0u8; 4096];
    let end = loop {
        let n = match from.read(&mut buf).await {
            Ok(0) => break "closed".to_string(),
            Ok(n) => n,
            Err(e) => break format!("read: {e}"),
        };
        match way {
            Way::Rx => journal.rx(port, conn, &buf[..n]),
            Way::Tx => journal.tx(port, conn, &buf[..n]),
        }
        if let Err(e) = to.write_all(&buf[..n]).await {
            break format!("write: {e}");
        }
    };
    let _ = to.shutdown().await;
    end
}
