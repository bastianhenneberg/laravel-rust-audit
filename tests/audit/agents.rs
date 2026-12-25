//! Agents of a server the application trusts, which call without a token: what they change is written as theirs, and
//! they read the log only where the application lets them.

use std::sync::Arc;

use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_api_tokens::{Abilities, Ability, ApiTokensServiceProvider, HasApiTokens};
use laravel_rust_audit::mcp::{AuditHolder, CalledBy};
use laravel_rust_audit::{Actor, AuditFilter, Subject};
use laravel_rust_mcp_access::{
    Access, Caller, McpAccessServiceProvider, McpEntrance, McpHolder, Reach, Tool, entrance_routes,
};
use serde_json::Value;

use crate::common::mcp::{Audit, call, call_as_agent, configure_mcp, create_mcp, named, writing_token};
use crate::common::{self, User};

const NOT_FOUND: &str = "[mcp-access.not_found] Not found.";
const KEPT_OUT: &str = "Agents may not read the audit log here.";

/// Who acted in each entry of `action`, newest first, as `reader` reads them.
async fn actors(reader: &User, action: &str) -> laravel::Result<Vec<Actor>> {
    let filter = AuditFilter {
        action: Some(action.to_owned()),
        ..AuditFilter::default()
    };
    let entries = laravel_rust_audit::list(reader, &filter).await?.into_items();
    Ok(entries.into_iter().map(|entry| entry.actor).collect())
}

#[laravel::test(app = create_mcp)]
async fn a_change_through_an_agent_names_the_account_whom_it_acted_for_and_its_session(
    app: Application,
) -> laravel::Result<()> {
    let bob = User::member().await?;

    for agent in ["Bob;job:42;support", "Bob;person"] {
        let answer = call_as_agent(&app, agent, "users_promote_self", json!({})).await;
        assert_eq!(answer["isError"], json!(false), "{answer}");
        let mut bob = User::find_or_fail(bob.id).await?;
        assert!(bob.is_admin);
        laravel::model::update!(bob { is_admin: false }).await?;
    }

    let ada = User::admin().await?;
    let by_agents: Vec<Actor> = actors(&ada, "updated")
        .await?
        .into_iter()
        .filter(|actor| matches!(actor, Actor::Agent { .. }))
        .collect();
    assert_eq!(
        by_agents,
        [
            Actor::agent("user", bob.id, "Bob", "person", None),
            Actor::agent("user", bob.id, "Bob", "job:42", Some("support".to_owned())),
        ]
    );
    assert_eq!(by_agents[0].reference(), Some(format!("user:{}", bob.id)));

    app.command("audit:list --action updated")
        .await
        .assert_successful()
        .assert_output_contains(format!("Bob (user:{}) through an agent for job:42 (support)", bob.id).as_str());

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_job_an_agent_dispatched_acts_as_the_agent(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;

    let answer = call_as_agent(&app, "Ada;job:42;support", "users_rename_later", json!({})).await;
    assert_eq!(answer["isError"], json!(false), "{answer}");

    assert_eq!(
        actors(&ada, "updated").await?,
        [Actor::agent(
            "user",
            ada.id,
            "Ada",
            "job:42",
            Some("support".to_owned())
        )]
    );

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn whom_an_agent_acts_for_is_kept_as_long_as_its_column_and_steers_no_terminal(
    app: Application,
) -> laravel::Result<()> {
    let ada = User::admin().await?;
    let whole = "p".repeat(256);
    let too_long = "j\u{1b}".to_owned() + &"x".repeat(300);
    for name in [&whole, &too_long] {
        laravel_rust_audit::act_as(&Actor::agent("user", ada.id, "Ada", name.as_str(), Some(name.clone())));
        create!(User {
            name: "Bob",
            email: format!("{}@example.com", &name[..1]),
            password: "secret",
            is_admin: false
        })
        .await?;
    }
    drop(app);

    let shortened = format!("j\u{FFFD}{}…", "x".repeat(253));
    assert_eq!(shortened.chars().count(), 256);
    assert_eq!(
        actors(&ada, "created").await?[..2],
        [&shortened, &whole].map(|name| Actor::agent("user", ada.id, "Ada", name.as_str(), Some(name.clone())))
    );

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn an_agent_the_application_keeps_out_is_told_so_before_its_arguments_are_read(
    app: Application,
) -> laravel::Result<()> {
    User::admin().await?;
    User::member().await?;

    for (tool, arguments) in [
        ("audit_entries_list", json!({})),
        ("audit_entries_list", json!({ "action": "x".repeat(65) })),
        ("audit_entry_show", json!({})),
    ] {
        let refused = call_as_agent(&app, "Ada;job:42", tool, arguments.clone()).await;
        assert_eq!(refused["isError"], json!(true), "{refused}");
        assert_eq!(refused["content"][0]["text"], json!(KEPT_OUT), "{tool}");
        assert_eq!(refused["structuredContent"], Value::Null, "{tool}");

        // Someone who may not read the log learns nothing about it through an agent either.
        for agent in ["Bob;job:42", "Bob;person"] {
            let refused = call_as_agent(&app, agent, tool, arguments.clone()).await;
            assert_eq!(refused["content"][0]["text"], json!(NOT_FOUND), "{agent} {tool}");
        }
    }

    Ok(())
}

#[laravel::test(app = in_german)]
async fn an_agent_is_kept_out_in_the_language_of_the_application(app: Application) -> laravel::Result<()> {
    User::admin().await?;

    let refused = call_as_agent(&app, "Ada;job:42", "audit_entries_list", json!({})).await;
    assert_eq!(
        refused["content"][0]["text"],
        json!("Agenten dürfen das Änderungsprotokoll hier nicht lesen.")
    );

    Ok(())
}

fn in_german() -> Application {
    configure_mcp().with_env("APP_LOCALE", "de").create()
}

// The application lets an agent acting for the person read, and keeps from it what it keeps from an everyday token:
// the other administrators and the modules.
#[laravel::test(app = create_mcp)]
async fn an_agent_let_in_reads_what_the_application_shows_it(app: Application) -> laravel::Result<()> {
    let ada = User::admin().await?;
    create!(User {
        name: "Bea",
        email: "bea@example.com",
        password: "secret",
        is_admin: true
    })
    .await?;
    let subjects = |listed: &Value| -> Vec<Value> {
        listed["structuredContent"]["entries"]
            .as_array()
            .map_or_default(|entries| entries.iter().map(|entry| entry["subject"]["label"].clone()).collect())
    };
    let answer = call_as_agent(&app, "Ada;person;chat", "users_promote_self", json!({})).await;
    assert_eq!(answer["isError"], json!(false), "{answer}");
    laravel_rust_audit::audit(common::MODULE_SWITCHED)
        .on(Subject::named("module", "crm"))
        .await?;
    let about_bea: i64 = db::table("audit_entries")
        .filter(db::col("subject_label").eq("Bea"))
        .value("id")
        .await?
        .unwrap_or_default();

    let listed = call_as_agent(&app, "Ada;person;chat", "audit_entries_list", json!({})).await;
    assert_eq!(subjects(&listed), [json!("Ada")], "{listed}");
    let hidden = call_as_agent(&app, "Ada;person", "audit_entry_show", json!({ "id": about_bea })).await;
    assert_eq!(hidden["content"][0]["text"], json!(NOT_FOUND));

    let writing = writing_token(&ada).await?;
    let listed = call(&app, &writing, "audit_entries_list", json!({})).await;
    assert_eq!(
        subjects(&listed),
        [json!("crm"), json!("Bea"), json!("Ada")],
        "{listed}"
    );

    Ok(())
}

/// The account behind an agent, in an application that says nothing about agents reading its log.
struct Clerk(User);

impl HasApiTokens for Clerk {
    type Key = i64;

    async fn find_token_holder(kind: &str, id: i64) -> laravel::Result<Option<Self>> {
        Ok(User::find_token_holder(kind, id).await?.map(Self))
    }

    fn token_holder_id(&self) -> i64 {
        self.0.id
    }

    fn may_use_tokens(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }

    fn may_grant(&self, _: &Ability) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

impl McpHolder for Clerk {
    type Area = Audit;

    fn holder_name(&self) -> String {
        self.0.name.clone()
    }

    fn may_use_mcp(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }

    fn may_reach(&self, _: Audit, _: Reach<'_>) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

impl AuditHolder for Clerk {
    type Viewer = User;

    fn audit_viewer(&self) -> Option<&User> {
        Some(&self.0)
    }

    fn hidden_through(&self, _: CalledBy<'_>) -> impl Future<Output = laravel::Result<Vec<Subject>>> + Send {
        std::future::ready(Ok(Vec::new()))
    }
}

struct Clerks;

impl McpEntrance for Clerks {
    type Holder = Clerk;

    const NAME: &'static str = "clerks";

    fn tools() -> Vec<Arc<dyn Tool<Clerk>>> {
        laravel_rust_audit::mcp::tools(Audit)
    }

    async fn caller(request: &Request) -> laravel::Result<Option<Caller<Clerk>>> {
        let caller = named(request).await?;
        Ok(caller.map(|(user, agent)| Caller::new(Clerk(user), agent, Access::ReadWrite)))
    }
}

fn create_undecided() -> Application {
    common::configure()
        .with_providers(|providers| {
            providers.add(
                ApiTokensServiceProvider::new::<User>()
                    .prefix("aud")
                    .abilities(Abilities::new(laravel_rust_mcp_access::abilities::<Audit>())),
            );
            providers.add(McpAccessServiceProvider::<Clerk>::new(Vec::new()).entrance::<Clerks>());
        })
        .with_routing(|routing, _| {
            routing
                .api(|route| entrance_routes::<Clerks>(route, "/agents/mcp"))
                .api_prefix("");
        })
        .create()
}

#[laravel::test(app = create_undecided)]
async fn agents_read_nothing_until_the_application_lets_them(app: Application) -> laravel::Result<()> {
    User::admin().await?;
    let entry: i64 = db::table("audit_entries").value("id").await?.unwrap_or_default();

    for (tool, arguments) in [
        ("audit_entries_list", json!({})),
        ("audit_entry_show", json!({ "id": entry })),
    ] {
        let refused = call_as_agent(&app, "Ada;person", tool, arguments).await;
        assert_eq!(refused["isError"], json!(true), "{refused}");
        assert_eq!(refused["content"][0]["text"], json!(KEPT_OUT), "{tool}");
        assert!(!refused.to_string().contains("Ada"), "{refused}");
    }

    Ok(())
}

// A change an agent makes and the log can't record doesn't happen: the entry is written in the call's transaction.
#[laravel::test(app = create_mcp)]
async fn a_change_through_an_agent_that_the_log_refuses_is_undone(app: Application) -> laravel::Result<()> {
    if db::default_connection()?.driver() != db::Driver::Postgres {
        return Ok(());
    }
    let bob = User::member().await?;
    db::query!(
        "CREATE FUNCTION refuse_audit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$"
    )
    .statement()
    .await?;
    db::query!(
        "CREATE TRIGGER refuse_audit BEFORE INSERT ON audit_entries FOR EACH ROW EXECUTE FUNCTION refuse_audit()"
    )
    .statement()
    .await?;

    let answer = call_as_agent(&app, "Bob;person;chat", "users_promote_self", json!({})).await;

    assert_eq!(answer["isError"], json!(true), "{answer}");
    assert!(!User::find_or_fail(bob.id).await?.is_admin);
    Ok(())
}
