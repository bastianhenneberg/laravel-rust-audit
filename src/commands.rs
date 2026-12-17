//! The audit log's console commands.

use laravel::console::{Console, command};
use laravel::db::{self, col};
use laravel::model::Model as _;
use laravel::time::Timestamp;

use crate::entry::{AuditEntry, AuditRecord};
use crate::settings::Settings;
use crate::{Actor, switch};

/// How many entries one delete removes, so that pruning a big table never holds a long lock.
const PRUNE_BATCH: u64 = 1000;

/// List the newest entries, narrowed down as asked.
#[command("audit:list")]
pub async fn list(
    /// Only what happened to this record, as `kind:key` such as `user:5`.
    #[arg(long)]
    subject: Option<String>,
    /// Only what this one did, as `kind:id` such as `user:5`, or `guest`, `console`, `schedule` or `system`.
    #[arg(long)]
    actor: Option<String>,
    /// Only this action, such as `updated`.
    #[arg(long)]
    action: Option<String>,
    /// Only the entries of one change of many records, by its batch id.
    #[arg(long)]
    batch: Option<String>,
    /// How many to show.
    #[arg(long, default_value_t = 25)]
    limit: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    let filter = crate::AuditFilter {
        actor,
        subject,
        action,
        batch,
        ..crate::AuditFilter::default()
    };
    let entries: Vec<AuditEntry> = crate::listing::newest(&filter, limit)
        .await?
        .into_iter()
        .map(AuditEntry::from)
        .collect();
    if entries.is_empty() {
        console.info("No entries.");
        return Ok(());
    }
    console.table(
        ["Id", "When", "Who", "Action", "What", "Changed"],
        entries.iter().map(|entry| {
            [
                entry.id.to_string(),
                entry.occurred_at.to_string(),
                who(&entry.actor),
                entry.action.clone(),
                format!("{} ({})", entry.subject.label, entry.subject.reference()),
                entry
                    .changes
                    .iter()
                    .map(|change| change.field.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ]
        }),
    );
    Ok(())
}

fn who(actor: &Actor) -> String {
    match actor {
        Actor::Account { kind, id, name } => format!("{name} ({kind}:{id})"),
        Actor::Token {
            kind,
            id,
            name,
            token_name,
            ..
        } => format!("{name} ({kind}:{id}) with {token_name}"),
        Actor::Guest => "guest".to_owned(),
        Actor::Console { command: Some(command) } => format!("console ({command})"),
        Actor::Schedule { task } => format!("schedule ({task})"),
        Actor::Console { command: None } => "console".to_owned(),
        Actor::System => "system".to_owned(),
    }
}

/// Switch the audit log on: it records again, and its pages are there.
#[command("audit:enable")]
pub async fn enable(console: &mut Console) -> laravel::Result<()> {
    crate::act_as(&Actor::console("audit:enable"));
    switch::activate().await?;
    console.success("The audit log is on.");
    Ok(())
}

/// Switch the audit log off: nothing is recorded, and its pages are gone. The entries written stay.
#[command("audit:disable")]
pub async fn disable(console: &mut Console) -> laravel::Result<()> {
    crate::act_as(&Actor::console("audit:disable"));
    switch::deactivate().await?;
    console.success("The audit log is off: nothing is recorded until it is on again.");
    Ok(())
}

/// Delete the entries past the time the log keeps them. Scheduled daily by the log.
#[command("audit:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let deleted = in_own_task(prune_old).await?;
    console.success(format!("Deleted {deleted} old entries."));
    Ok(())
}

/// Deletes the entries past the time the log keeps them and says how many it deleted.
async fn prune_old() -> laravel::Result<u64> {
    let keep_for = laravel::resolve::<Settings>().await?.keep_for;
    let before = laravel::now().timestamp().checked_sub(keep_for)?;
    let deleted = prune_before(before).await?;
    tracing::info!(deleted, "the audit log deleted the entries older than it keeps");
    Ok(deleted)
}

/// Deletes the entries from before `before` and says how many it deleted. Only the command calls it, with the time
/// the application keeps entries for: nothing else deletes from the log.
///
/// It deletes oldest first, about a thousand at a time: each batch ends at the time of its last entry, which
/// works on every database, as a delete with a limit doesn't.
async fn prune_before(before: Timestamp) -> laravel::Result<u64> {
    let old = || col("occurred_at").lt(before);
    let mut deleted = 0;
    loop {
        let last: Option<Timestamp> = db::table(AuditRecord::META.table)
            .filter(old())
            .order_by(col("occurred_at"))
            .offset(PRUNE_BATCH - 1)
            .value("occurred_at")
            .await?;
        let batch = match last {
            Some(last) => old() & col("occurred_at").le(last),
            None => old(),
        };
        deleted += db::table(AuditRecord::META.table).filter(batch).delete().await?;
        if last.is_none() {
            return Ok(deleted);
        }
    }
}

/// Starts `work` in a task of its own, which begins at the foot of a thread's stack, and waits for it. The scheduler
/// runs a command deep in its own frames, which in a debug build of laravel-rust 0.4 take most of the 2 MiB of a
/// runtime's or a test's thread. The work's future is made and boxed only in the new task: made here, it would take a
/// frame of its size on the deep stack first.
async fn in_own_task<T, Work>(work: impl FnOnce() -> Work + Send + 'static) -> laravel::Result<T>
where
    T: Send + 'static,
    Work: Future<Output = laravel::Result<T>> + Send + 'static,
{
    laravel::task::spawn(async move { Box::pin(work()).await }).await?
}
