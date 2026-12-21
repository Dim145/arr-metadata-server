//! Authentication and access control.
//!
//! Policy is set per API surface rather than globally, because the clients
//! differ in what they are able to send. See [`crate::config::SurfacePolicy`].

pub mod csrf;
pub mod ip;
pub mod middleware;
pub mod naming;
pub mod oidc;
pub mod ratelimit;
pub mod secrets;

use crate::{
    db::repo::{
        client::ApiClient,
        user::{Role, User},
    },
    error::{AppError, AppResult},
};

/// Who made a request. Inserted into the request extensions by the guards.
#[derive(Clone, Debug)]
pub enum Identity {
    /// A named API key.
    Client(Box<ApiClient>),
    /// A signed-in person, whatever their role.
    User(Box<User>),
    /// Allowed by network policy, with no credential presented. Carries the
    /// rule that let it through, which is what per-client settings hang off:
    /// Sonarr and Radarr send nothing that tells them apart except the address
    /// they call from.
    Network(Option<String>),
    /// Someone browsing the catalogue with no credential, when public browsing
    /// is switched on. Reads a fixed set of paths and nothing else.
    Visitor,
    /// Authentication is switched off for this surface.
    Anonymous,
}

impl Identity {
    pub fn label(&self) -> String {
        match self {
            // Owned keys read as whose they are: two people may each call
            // theirs "Sonarr".
            Self::Client(c) => match &c.owner_name {
                Some(owner) => format!("client:{owner}/{}", c.name),
                None => format!("client:{}", c.name),
            },
            // The role at the time, so the journal says who could do what:
            // `admin:alice`, `editor:bob`, `member:carol`.
            Self::User(u) => format!("{}:{}", u.role.as_str(), u.username),
            Self::Network(Some(rule)) => format!("peer:{rule}"),
            Self::Network(None) => "network".to_string(),
            Self::Visitor => "visitor".to_string(),
            Self::Anonymous => "anonymous".to_string(),
        }
    }

    /// Whether this identity may perform writes through the native API.
    ///
    /// An editor or an administrator may. A key must carry the `write` scope —
    /// and an owned key carries no more than its owner's role grants. A caller
    /// that presented nothing may only when authentication is off entirely.
    pub fn can_write(&self) -> bool {
        match self {
            Self::User(u) => u.role >= Role::Editor,
            Self::Anonymous => true,
            Self::Client(c) => c.scopes.iter().any(|s| s == "write" || s == "admin"),
            Self::Network(_) | Self::Visitor => false,
        }
    }

    /// Whether this identity may read what is kept from readers — a selection
    /// left private, the corrections locked on the works — as against change
    /// it: whoever may write, and a key limited to the `read` scope that
    /// belongs to an editor or an administrator. A tool that only reads —
    /// Kometa, an import list — is given its key in the address it fetches,
    /// and is not to be handed one that could edit the catalogue. A key that
    /// belongs to nobody has no role to read by, and needs the `write` scope.
    pub fn can_read_private(&self) -> bool {
        self.can_write()
            || matches!(
                self,
                Self::Client(c)
                    if c.scopes.iter().any(|s| s == "read")
                        && c.owner.is_some_and(|(role, _)| role >= Role::Editor)
            )
    }

    /// Whether this identity may manage clients, users and settings.
    pub fn is_admin(&self) -> bool {
        match self {
            Self::User(u) => u.role == Role::Admin,
            Self::Anonymous => true,
            Self::Client(c) => c.scopes.iter().any(|s| s == "admin"),
            Self::Network(_) | Self::Visitor => false,
        }
    }

    /// Whether this identity may read what the server counts about itself,
    /// `/admin/metrics`: whoever manages it, and a key with the `metrics`
    /// scope — a scraper's, made for that and, given no other scope, able to
    /// do nothing else ([`Self::only_scrapes`]).
    pub fn can_scrape(&self) -> bool {
        self.is_admin()
            || matches!(self, Self::Client(c) if c.scopes.iter().any(|s| s == "metrics"))
    }

    /// Whether this is a scraper's key: one given the `metrics` scope and no
    /// other. A key reads the catalogue by existing at all, and this one is
    /// not to: it sits in a scraper's configuration file, read by more eyes
    /// than a person's key ever is, and what it opens is the figures alone.
    pub fn only_scrapes(&self) -> bool {
        match self {
            Self::Client(c) => {
                c.scopes.iter().any(|s| s == "metrics")
                    && !c
                        .scopes
                        .iter()
                        .any(|s| matches!(s.as_str(), "read" | "write" | "admin"))
            }
            _ => false,
        }
    }

    /// Whether this identity may call the MCP server, `/mcp`: a key with the
    /// `mcp` scope or the `mcp:write` one, and nothing else — the door takes
    /// no session and no address, only a key made for it (see `crate::mcp`).
    pub fn can_use_mcp(&self) -> bool {
        matches!(
            self,
            Self::Client(c)
                if c.scopes
                    .iter()
                    .any(|s| s == crate::mcp::SCOPE || s == crate::mcp::WRITE_SCOPE)
        )
    }

    /// Whether this identity may call the MCP tools that write, while the
    /// server lets agents: a key with the `mcp:write` scope. Not one with
    /// `write` or `admin` beside `mcp`: what a key may do on the native API
    /// says nothing of what an agent was meant to be handed.
    pub fn can_write_through_mcp(&self) -> bool {
        matches!(self, Self::Client(c) if c.scopes.iter().any(|s| s == crate::mcp::WRITE_SCOPE))
    }

    /// Whether this is an agent's key: one given the MCP server's scopes and
    /// no other. It opens `/mcp` and nothing else, as a scraper's opens the
    /// figures: it sits in an agent's configuration, and what the agent does
    /// with it goes through that door's tools.
    pub fn only_mcp(&self) -> bool {
        match self {
            Self::Client(c) => {
                self.can_use_mcp()
                    && !c
                        .scopes
                        .iter()
                        .any(|s| matches!(s.as_str(), "read" | "write" | "admin" | "metrics"))
            }
            _ => false,
        }
    }

    /// The API key this is, if it is one. Settings resolve against it.
    pub fn client_id(&self) -> Option<&str> {
        match self {
            Self::Client(c) => Some(&c.id),
            _ => None,
        }
    }

    /// The person whose rights this request carries: the one signed in, or
    /// the owner of the key it came with. An administrator's own key must not
    /// do to them what they could not do to themselves.
    pub fn person_id(&self) -> Option<&str> {
        match self {
            Self::User(u) => Some(&u.id),
            Self::Client(c) => c.owner_id.as_deref(),
            _ => None,
        }
    }

    /// Whether this is a member, in person or through their key. A member
    /// reads what a visitor may, and keeps their own account.
    pub fn is_member(&self) -> bool {
        match self {
            Self::User(u) => u.role == Role::Member,
            Self::Client(c) => c.owner.is_some_and(|(role, _)| role == Role::Member),
            _ => false,
        }
    }

    /// The signed-in person, when there is one.
    pub fn user(&self) -> Option<&User> {
        match self {
            Self::User(u) => Some(u),
            _ => None,
        }
    }

    /// The signed-in person, or a refusal: what a person does for themselves
    /// — their profile, their keys — a key cannot do in their name.
    pub fn require_user(&self) -> AppResult<&User> {
        match self {
            Self::User(u) => Ok(u),
            Self::Visitor | Self::Network(_) => Err(AppError::Unauthorized),
            Self::Client(_) | Self::Anonymous => Err(AppError::Forbidden),
        }
    }

    /// A refusal, unless this identity may write ([`Self::can_write`]). What
    /// every handler that writes opens with, rather than a check of its own,
    /// so that all of them refuse alike.
    pub fn require_write(&self) -> AppResult<()> {
        self.can_write().then_some(()).ok_or(AppError::Forbidden)
    }

    /// A refusal, unless this identity may manage clients, users and settings
    /// ([`Self::is_admin`]); see [`Self::require_write`].
    pub fn require_admin(&self) -> AppResult<()> {
        self.is_admin().then_some(()).ok_or(AppError::Forbidden)
    }

    /// A refusal, unless this identity may read the server's own figures
    /// ([`Self::can_scrape`]); see [`Self::require_write`].
    pub fn require_scrape(&self) -> AppResult<()> {
        self.can_scrape().then_some(()).ok_or(AppError::Forbidden)
    }

    /// The allowlist rule this came through, if any.
    pub fn peer_id(&self) -> Option<&str> {
        match self {
            Self::Network(rule) => rule.as_deref(),
            _ => None,
        }
    }
}

/// What the tests of the guards, and of the routes behind them, build an
/// identity from.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::{api::extract::ClientIp, db::repo::user::Status, state::AppState};

    /// The whole server, as [`crate::api::native::testing::server`] makes it,
    /// with these things its test is about: how many attempts an account takes
    /// from one address — a password checked is seconds of argon2 in a debug
    /// build, so a test of the lock-out wants the limit low — and the public
    /// address a provider sends a browser back to.
    pub async fn server(sign_in_failures: u32) -> AppState {
        use crate::config;

        let mut config = config::Config::from_env().expect("a configuration");
        config.mode = config::Mode::Single;
        config.database = crate::db::testing::database().await;
        config.security.bootstrap_admin = None;
        config.cache.redis_url = None;
        config.media.storage = config::MediaStorage::Off;
        config.clients = None;
        config.tmdb.api_key = None;
        config.tmdb.include_adult = false;
        config.tvdb.api_key = None;
        config.tvdb.enabled = false;
        config.security.sign_in_failures_per_account = sign_in_failures;
        config.server.public_url = Some("http://meta.test".into());

        AppState::bootstrap(config).await.expect("a server")
    }

    /// A caller at an address, as the extractor reads one of a request from
    /// a peer that is no proxy.
    pub async fn client_at(state: &AppState, address: &str) -> ClientIp {
        use axum::extract::{ConnectInfo, FromRequestParts as _};

        let mut request = axum::http::Request::new(());
        request
            .extensions_mut()
            .insert(ConnectInfo::<std::net::SocketAddr>(
                format!("{address}:4000").parse().unwrap(),
            ));
        let (mut parts, ()) = request.into_parts();
        ClientIp::from_request_parts(&mut parts, state)
            .await
            .expect("an address")
    }

    /// A key with these scopes — as they stand once its owner's role has
    /// capped them — and, when it is a person's, that person's role.
    pub fn key(scopes: &[&str], owner: Option<Role>) -> Identity {
        Identity::Client(Box::new(ApiClient {
            id: "key".into(),
            name: "Kometa".into(),
            key_prefix: "ams_test".into(),
            scopes: scopes.iter().map(|s| (*s).to_string()).collect(),
            is_enabled: true,
            expires_at: None,
            created_at: "2026-10-16T00:00:00.000Z".into(),
            last_used_at: None,
            last_used_ip: None,
            note: None,
            owner_id: owner.map(|_| "owner".to_string()),
            owner_name: owner.map(|_| "alice".to_string()),
            owner: owner.map(|role| (role, Status::Active)),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{testing::key, *};

    #[test]
    fn a_key_that_only_reads_reads_what_its_editor_or_administrator_does() {
        // An editor's or an administrator's key limited to reading: what a
        // tool that fetches an address is given, and it reads what is kept
        // from readers without being able to change any of it.
        for role in [Role::Editor, Role::Admin] {
            let reads = key(&["read"], Some(role));
            assert!(reads.can_read_private(), "{role}");
            assert!(!reads.can_write(), "{role}");
        }

        // A member's has no such reading to lend; nor has one that belongs to
        // nobody, with no role to read by.
        assert!(!key(&["read"], Some(Role::Member)).can_read_private());
        assert!(!key(&["read"], None).can_read_private());
        // A key whose owner's role took every scope from it is none either.
        assert!(!key(&[], Some(Role::Editor)).can_read_private());

        // As before, a key that may write reads, owned or not.
        assert!(key(&["read", "write"], None).can_read_private());
        assert!(key(&["read", "write"], Some(Role::Editor)).can_read_private());
        assert!(key(&["write"], Some(Role::Editor)).can_read_private());

        // Nobody who presented nothing reads it, unless authentication is off.
        assert!(!Identity::Visitor.can_read_private());
        assert!(!Identity::Network(Some("lan".into())).can_read_private());
        assert!(Identity::Anonymous.can_read_private());
    }

    #[test]
    fn an_agents_key_opens_mcp_and_nothing_else() {
        // What Claude Code is given: MCP, and no say over anything.
        let agent = key(&["mcp"], None);
        assert!(agent.can_use_mcp());
        assert!(agent.only_mcp());
        assert!(!agent.can_write());
        assert!(!agent.is_admin());
        assert!(!agent.can_read_private());
        assert!(!agent.only_scrapes());

        // One that writes there, and no more elsewhere.
        assert!(!agent.can_write_through_mcp());
        let writing = key(&["mcp:write"], None);
        assert!(writing.can_use_mcp() && writing.can_write_through_mcp());
        assert!(writing.only_mcp());
        assert!(!writing.can_write() && !writing.is_admin());
        assert!(!key(&["mcp", "admin", "write"], None).can_write_through_mcp());

        // Beside another scope, a key does what that scope says too.
        for both in [&["read", "mcp"][..], &["admin", "mcp"], &["metrics", "mcp"]] {
            let key = key(both, None);
            assert!(key.can_use_mcp(), "{both:?}");
            assert!(!key.only_mcp(), "{both:?}");
        }

        // Nobody else calls MCP: not the interface's session, nor a key made
        // for anything else, nor a caller let in by address.
        assert!(!key(&["read", "write", "admin"], None).can_use_mcp());
        for other in [
            Identity::Anonymous,
            Identity::Visitor,
            Identity::Network(Some("lan".into())),
        ] {
            assert!(!other.can_use_mcp());
            assert!(!other.only_mcp());
        }
    }

    #[test]
    fn a_scrapers_key_reads_the_figures_and_nothing_else() {
        // What a Prometheus is given: the figures, and no say over anything.
        let scraper = key(&["metrics"], None);
        assert!(scraper.can_scrape());
        assert!(scraper.only_scrapes());
        assert!(!scraper.can_write());
        assert!(!scraper.is_admin());
        assert!(!scraper.can_read_private());

        // With a scope beside it, a key that reads as any key does and
        // scrapes too; an administrator's scrapes as it does everything.
        let reads = key(&["read", "metrics"], None);
        assert!(reads.can_scrape() && !reads.only_scrapes());
        let admin = key(&["admin"], None);
        assert!(admin.can_scrape() && !admin.only_scrapes());
        assert!(
            key(&["read", "write"], Some(Role::Admin))
                .require_scrape()
                .is_err()
        );

        // The people: whoever manages the server, and nobody else.
        assert!(Identity::Anonymous.can_scrape());
        for other in [Identity::Visitor, Identity::Network(None)] {
            assert!(!other.can_scrape());
            assert!(!other.only_scrapes());
        }
    }
}
