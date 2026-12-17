//! The audit log's routes: the entries and one entry. Each asks the application through
//! [`AuditViewer::may_read_audit`] first and answers `404` to someone who may not read the log.
//!
//! A client that asks for JSON gets the entries as [`AuditEntry`](crate::AuditEntry) values. Without the `ui` feature
//! every client gets JSON. With it, a browser gets the page, with every action, kind and column in the reader's words.

use std::marker::PhantomData;

use laravel::http::{Middleware, Next};
#[cfg(feature = "ui")]
use laravel::pagination::CursorPaginator;
use laravel::prelude::*;
#[cfg(feature = "ui")]
use serde::Serialize;

use crate::listing::{self, AuditFilter};
#[cfg(feature = "ui")]
use crate::shown::{self, Choice, ShownEntry};
use crate::viewer::{AuditViewer, allowed};

/// Lets only someone who may read the log through, before a route reads its input: `404` for everyone else. Behind
/// the framework's `Authenticate`, which sends a guest to the login.
pub(crate) struct MayRead<U>(PhantomData<fn() -> U>);

impl<U> MayRead<U> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U: AuditViewer> Middleware for MayRead<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let viewer = request.user::<U>().await?.or_abort(404)?;
        allowed(&viewer).await?;
        Ok(next.run(request).await)
    }
}

/// `GET /audit`: the entries, newest first, [`PER_PAGE`](crate::PER_PAGE) to a page, narrowed down as [`AuditFilter`]
/// reads the query.
///
/// # Errors
///
/// `404` to someone who may not read the log.
pub async fn index<U: AuditViewer>(
    viewer: Authenticated<U>,
    Query(filter): Query<AuditFilter>,
    request: Request,
) -> laravel::Result<Response> {
    let found = listing::list(&*viewer, &filter).await?.with_query_string();
    #[cfg(feature = "ui")]
    if !request.wants_json() {
        let page = IndexPage::of(&*viewer, found, &filter).await?;
        return Ok(page.render().into_response());
    }
    #[cfg(not(feature = "ui"))]
    let _ = request;
    Ok(Json(found).into_response())
}

/// `GET /audit/{audit_entry}`: one entry with the old and new value of each column.
///
/// # Errors
///
/// `404` to someone who may not read the log, and for an entry that isn't there.
pub async fn show<U: AuditViewer>(
    viewer: Authenticated<U>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let entry = listing::find(&*viewer, id).await?;
    #[cfg(feature = "ui")]
    if !request.wants_json() {
        let page = ShowPage {
            entry: ShownEntry::of(&*viewer, entry, Some(route!(show::<U>, id)?)),
            index: route!(index::<U>)?,
        };
        return Ok(page.render().into_response());
    }
    #[cfg(not(feature = "ui"))]
    let _ = request;
    Ok(Json(entry).into_response())
}

/// The links to the page before and after, from the cursor.
#[cfg(feature = "ui")]
#[derive(Debug, Serialize, ts_rs::TS)]
#[ts(rename = "AuditPages")]
struct Pages {
    /// The page of newer entries; none on the first.
    previous: Option<String>,
    /// The page of older entries; none on the last.
    next: Option<String>,
}

/// The entries, newest first, as the filters narrow them down.
#[cfg(feature = "ui")]
#[derive(laravel_rust_wayfinder::Page)]
#[page("vendor/audit/Index")]
struct IndexPage {
    /// The entries of this page, in the reader's words.
    entries: Vec<ShownEntry>,
    /// The links to the pages before and after.
    pages: Pages,
    /// The filters as the server understood them.
    query: listing::Understood,
    /// The actions to filter by, in the reader's words.
    actions: Vec<Choice>,
    /// The list without filters.
    index: String,
}

#[cfg(feature = "ui")]
impl IndexPage {
    async fn of<U: AuditViewer>(
        viewer: &U,
        found: CursorPaginator<crate::AuditEntry>,
        filter: &AuditFilter,
    ) -> laravel::Result<Self> {
        let pages = Pages {
            previous: found.previous_page_url(),
            next: found.next_page_url(),
        };
        Ok(Self {
            entries: found
                .into_items()
                .into_iter()
                .map(|entry| {
                    let href = route!(show::<U>, entry.id)?;
                    Ok(ShownEntry::of(viewer, entry, Some(href)))
                })
                .collect::<laravel::Result<_>>()?,
            pages,
            query: filter.understood(),
            actions: shown::actions(viewer).await?,
            index: route!(index::<U>)?,
        })
    }
}

/// One entry with the old and new value of each column.
#[cfg(feature = "ui")]
#[derive(laravel_rust_wayfinder::Page)]
#[page("vendor/audit/Show")]
struct ShowPage {
    /// The entry, in the reader's words.
    entry: ShownEntry,
    /// The list of all entries.
    index: String,
}
