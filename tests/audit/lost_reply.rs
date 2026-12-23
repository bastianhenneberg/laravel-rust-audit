//! An entry whose reply the database lost stays one entry. laravel-rust 0.5 runs a statement once more on a new
//! connection when the old one drops; an insert the database had already written would then leave a second entry.
//!
//! A proxy between the application and PostgreSQL passes everything through until the test arms it. Armed, it lets the
//! next insert reach the database, waits for the database to finish it, and cuts the connection instead of passing the
//! reply on. PostgreSQL only: the proxy reads its wire protocol.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use laravel::db::{self, AssertSqlSafe, Driver};
use laravel::testing::prelude::*;
use laravel_rust_audit::{Subject, audit};

use crate::common::{self, MODULE_SWITCHED, written};

/// The address the test's application connects to, and the switch that arms the cut.
struct Proxy {
    url: String,
    armed: Arc<AtomicBool>,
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

        let server = server.to_owned();
        let arming = Arc::clone(&armed);
        thread::spawn(move || {
            for client in listener.incoming().flatten() {
                let database = TcpStream::connect(&server).expect("the database");
                relay(client, database, Arc::clone(&arming));
            }
        });

        Self {
            url: format!("{scheme}://{credentials}@127.0.0.1:{port}/{path}"),
            armed,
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
fn relay(client: TcpStream, database: TcpStream, armed: Arc<AtomicBool>) {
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
            if sent.windows(6).any(|word| word.eq_ignore_ascii_case(b"INSERT")) && armed.swap(false, Ordering::SeqCst) {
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

/// The application at `DATABASE_URL`, which only makes and drops the test's database.
fn beside_the_test_database() -> Application {
    common::committing(common::provider).create()
}

#[laravel::test(app = beside_the_test_database)]
async fn an_entry_whose_reply_was_lost_is_written_once_at_most(_app: Application) -> laravel::Result<()> {
    let url = std::env::var("DATABASE_URL").unwrap_or_default();
    if db::default_connection()?.driver() != Driver::Postgres {
        // Past the harness's capture, so that a run on another database doesn't pass without anyone seeing it.
        writeln!(
            std::io::stderr(),
            "skipped {}: it runs on PostgreSQL only",
            module_path!()
        )?;
        return Ok(());
    }
    // The other tests run in a transaction that never commits, where a statement is never run again. This one needs
    // each statement to commit, on a database of its own, named for the process.
    let name = format!("audit_lost_reply_{}", std::process::id());
    run(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")).await?;
    run(&format!("CREATE DATABASE {name}")).await?;
    let proxy = Proxy::in_front_of(&database_url_named(&url, &name));
    let app = common::committing(common::provider)
        .with_env("DATABASE_URL", &proxy.url)
        .create();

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
    run(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")).await?;

    let (result, entries) = outcome?;
    assert!(entries.len() <= 1, "the entry was written twice: {entries:?}");
    assert_eq!(
        entries.len(),
        usize::from(result.is_ok()),
        "an entry exactly when the call says so: {result:?}"
    );

    Ok(())
}

/// `url` with the database `name` in place of its own; what follows the path stays.
fn database_url_named(url: &str, name: &str) -> String {
    let (address, parameters) = url.split_at(url.find('?').unwrap_or(url.len()));
    let server = address.rsplit_once('/').map_or(address, |(server, _)| server);

    format!("{server}/{name}{parameters}")
}

/// Runs `sql`, a statement on a database's name, which no query can bind.
async fn run(sql: &str) -> laravel::Result<()> {
    db::default_connection()?
        .query(AssertSqlSafe(sql.to_owned()))
        .statement()
        .await?;

    Ok(())
}
