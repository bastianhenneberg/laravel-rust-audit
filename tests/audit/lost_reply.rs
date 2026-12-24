//! An entry whose reply the database lost stays one entry. laravel-rust 0.5 runs a statement once more on a new
//! connection when the old one drops; an insert the database had already written would then leave a second entry.
//!
//! A proxy between the application and PostgreSQL passes everything through until the test arms it. Armed, it lets the
//! next insert reach the database, waits for the database to finish it, and cuts the connection instead of passing the
//! reply on. PostgreSQL only: the proxy reads its wire protocol.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use laravel::testing::prelude::*;
use laravel_rust_audit::{Subject, audit};

use crate::common::{self, MODULE_SWITCHED, OwnDatabase, written};

/// The insert to cut: an entry's, not the one that stores the log's switch.
const ENTRY: &[u8] = br#"INSERT INTO "audit_entries""#;

/// The address the test's application connects to, the switch that arms the cut, and how many connections were cut.
struct Proxy {
    url: String,
    armed: Arc<AtomicBool>,
    cuts: Arc<AtomicUsize>,
}

impl Proxy {
    /// Listens on a port of its own and forwards each connection to the database of `url`.
    fn in_front_of(url: &str) -> Self {
        let (scheme, rest) = url.split_once("://").expect("a database URL");
        let (credentials, rest) = rest.rsplit_once('@').expect("a URL with credentials");
        let (server, path) = rest.split_once('/').expect("a URL with a database");
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let port = listener.local_addr().expect("the proxy's address").port();
        let armed = Arc::new(AtomicBool::new(false));
        let cuts = Arc::new(AtomicUsize::new(0));

        let server = server.to_owned();
        let (arming, counting) = (Arc::clone(&armed), Arc::clone(&cuts));
        thread::spawn(move || {
            for client in listener.incoming().flatten() {
                let database = TcpStream::connect(&server).expect("the database");
                relay(client, database, Arc::clone(&arming), Arc::clone(&counting));
            }
        });

        Self {
            url: format!("{scheme}://{credentials}@127.0.0.1:{port}/{path}"),
            armed,
            cuts,
        }
    }

    /// Cuts the connection that sends the next insert, once the database has finished it.
    fn cut_the_next_insert(&self) {
        self.armed.store(true, Ordering::SeqCst);
    }
}

/// Passes bytes both ways. The client's side notices an insert while armed. From then on the database's side passes on
/// its reply message by message, also those preparing the statement, until the database says the insert is done
/// (`CommandComplete`); at the end of that reply (`ReadyForQuery`) it closes both sockets instead.
fn relay(client: TcpStream, database: TcpStream, armed: Arc<AtomicBool>, cuts: Arc<AtomicUsize>) {
    let cutting = Arc::new(AtomicBool::new(false));

    let (mut from_client, mut to_database) = (
        client.try_clone().expect("a socket"),
        database.try_clone().expect("a socket"),
    );
    let noticed = Arc::clone(&cutting);
    thread::spawn(move || {
        let mut buffer = [0; 16 * 1024];
        while let Ok(read @ 1..) = from_client.read(&mut buffer) {
            let sent = &buffer[..read];
            if sent.windows(ENTRY.len()).any(|words| words.eq_ignore_ascii_case(ENTRY))
                && armed.swap(false, Ordering::SeqCst)
            {
                noticed.store(true, Ordering::SeqCst);
            }
            if to_database.write_all(sent).is_err() {
                break;
            }
        }
    });

    let (mut from_database, mut to_client) = (database, client);
    thread::spawn(move || {
        let mut held = Vec::new();
        let mut completed = false;
        let mut buffer = [0; 16 * 1024];
        while let Ok(read @ 1..) = from_database.read(&mut buffer) {
            if !cutting.load(Ordering::SeqCst) {
                if to_client.write_all(&buffer[..read]).is_err() {
                    break;
                }
                continue;
            }
            held.extend_from_slice(&buffer[..read]);
            while let Some(length) = whole_message(&held) {
                let message: Vec<u8> = held.drain(..length).collect();
                completed |= message[0] == b'C';
                if message[0] == b'Z' && completed {
                    cuts.fetch_add(1, Ordering::SeqCst);
                    let _ = to_client.shutdown(Shutdown::Both);
                    let _ = from_database.shutdown(Shutdown::Both);
                    return;
                }
                if to_client.write_all(&message).is_err() {
                    return;
                }
            }
        }
    });
}

/// The length of the database's message at the start of `bytes`, once it is there whole: its kind, then its length
/// with itself counted.
fn whole_message(bytes: &[u8]) -> Option<usize> {
    let [_, a, b, c, d, ..] = bytes else { return None };
    let length = 1 + u32::from_be_bytes([*a, *b, *c, *d]) as usize;
    (bytes.len() >= length).then_some(length)
}

#[laravel::test(app = common::beside_the_test_database)]
async fn an_entry_whose_reply_was_lost_is_written_once_at_most(_app: Application) -> laravel::Result<()> {
    if common::skipped_beside_postgres(module_path!())? {
        return Ok(());
    }
    let database = OwnDatabase::make("lost_reply").await?;
    let proxy = Proxy::in_front_of(&database.url);
    let app = common::application_at(&proxy.url);

    let outcome = Box::pin(app.scope(async || {
        app.command("migrate --force").await.assert_successful();
        proxy.cut_the_next_insert();
        let result = audit(MODULE_SWITCHED)
            .on(Subject::named("module", "crm"))
            .changed("active", false, true)
            .await;
        written().await.map(|entries| (result, entries))
    }))
    .await;
    drop(app);
    database.drop().await?;

    let (result, entries) = outcome?;
    assert_eq!(proxy.cuts.load(Ordering::SeqCst), 1, "the reply was lost");
    assert!(entries.len() <= 1, "the entry was written twice: {entries:?}");
    assert!(
        entries.is_empty(),
        "the lost connection's transaction didn't commit: {entries:?}"
    );
    assert!(result.is_err(), "the caller hears of it");

    Ok(())
}
