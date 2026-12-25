//! Signing in and out, for every account.

use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    api::{
        audit::{self, Event},
        extract::ClientIp,
    },
    auth::{
        Identity, ip,
        middleware::{self, SESSION_COOKIE},
        ratelimit::{self, Reserved},
        secrets,
    },
    db::repo::{self, audit::Action},
    error::{AppError, AppResult, Throttle},
    state::AppState,
};

/// The socket a request came from, when the listener said: what a trusted
/// proxy's word about the scheme is believed by.
pub(crate) type Peer = Option<Extension<ConnectInfo<SocketAddr>>>;

/// How long a session lasts. Long enough not to interrupt a curation session,
/// short enough that a forgotten browser tab stops working.
const SESSION_TTL_HOURS: i64 = 12;

/// The longest a username or password may be, in bytes.
///
/// Generous for anything a person would type or a password manager would make,
/// and short enough that the work of hashing it and recording the attempt is
/// bounded. The body limit alone is a megabyte, which is not a bound at all.
pub(crate) const MAX_CREDENTIAL: usize = 256;

/// The tag every route here is filed under in the documentation.
pub const TAG: &str = "Session";

/// Reachable without a credential — nothing else could ever obtain one.
pub fn public_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(login))
}

pub fn authenticated_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(logout))
        .routes(routes!(change_password))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    pub username: String,
    pub expires_at: String,
    pub role: repo::user::Role,
    /// Whether the account may maintain the catalogue, which decides where the
    /// interface takes it next.
    pub can_write: bool,
}

/// Sign in and receive a session cookie.
///
/// A wrong username and a wrong password are indistinguishable, by design: the
/// password is verified either way so the two take the same time.
#[utoipa::path(
    post, path = "/auth/login", tag = TAG,
    operation_id = "auth_login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Signed in; a session cookie is set", body = LoginResponse),
        (status = 401, description = "Those credentials were not accepted"),
        (status = 403, description = "The account is waiting for approval, or disabled"),
    ),
    security(),
)]
async fn login(
    State(state): State<AppState>,
    ip: ClientIp,
    peer: Peer,
    headers: HeaderMap,
    Json(request): Json<LoginRequest>,
) -> AppResult<impl IntoResponse> {
    // Refused before anything is looked up or hashed. Nobody's credentials are
    // this long, so the only thing that sends them is something trying to make
    // this server do expensive work — a megabyte of username is a megabyte of
    // log line and a megabyte of audit row, and neither needs a credential.
    if request.username.len() > MAX_CREDENTIAL || request.password.len() > MAX_CREDENTIAL {
        return Err(AppError::Unauthorized);
    }

    // The attempt is counted before anything is looked up or hashed, and
    // refused there when the account has taken as many from this address as
    // it takes lately — or, from addresses it has not been signed in from,
    // as many from everywhere. Told when the window closes: the failures
    // are no quota of requests, so that alone.
    let attempt = begin_attempt(&state, &request.username, &ip, None).await?;

    // Passwords switched off: the identity provider signs people in, and only
    // the account the environment names keeps a door — the way back in when
    // the provider is down, and only while it is an active administrator.
    // Every refusal then reads the same, a wrong password on that door
    // included, so nobody learns which name it is — and takes as long: the
    // password is checked against the dummy, as the door's would be.
    let passwords_off = !state.password_login();
    let refused = || AppError::Refused {
        code: "password_login_off",
        message: "this server signs people in through its identity provider".into(),
    };
    if passwords_off && !state.is_break_glass_name(&request.username) {
        check_password(
            &state,
            attempt,
            request.password.clone(),
            DUMMY_HASH.to_string(),
        )
        .await?;
        return Err(refused());
    }

    let found = repo::user::find_by_username(&state.db, request.username.trim()).await?;

    // Verify even when the user does not exist, so a wrong username and a wrong
    // password take the same time and cannot be told apart. A burst that keeps
    // every hashing slot busy is told to come back (429) before anything is
    // recorded: nothing was checked.
    let (user, ok) = match found {
        // An account an identity provider made has no password: checked
        // against the dummy all the same, so it takes as long as any other.
        Some(creds) if creds.password_hash == repo::user::NO_PASSWORD => {
            check_password(
                &state,
                attempt,
                request.password.clone(),
                DUMMY_HASH.to_string(),
            )
            .await?;
            (Some(creds.user), false)
        }
        Some(creds) => {
            let ok = check_password(
                &state,
                attempt,
                request.password.clone(),
                creds.password_hash,
            )
            .await?;
            (Some(creds.user), ok)
        }
        None => {
            check_password(
                &state,
                attempt,
                request.password.clone(),
                DUMMY_HASH.to_string(),
            )
            .await?;
            (None, false)
        }
    };

    let (Some(user), true) = (user, ok) else {
        // Counted already, before the password was looked at. Debug-formatted:
        // quoted, its line breaks and control characters escaped, so a name
        // typed into the form cannot write a line of its own into the log.
        tracing::warn!(username = ?request.username, "failed sign-in attempt");

        // Recorded deliberately: a run of these is the one thing in this log
        // worth alerting on. The attempted username is kept; the password is
        // not. A run from one network is one row at once and one that counts
        // the rest — anybody can send these with no credential at all.
        audit::record_failure(
            &state,
            audit::Failure::Password,
            &ip,
            Some(request.username.trim()),
            None,
        )
        .await;

        return Err(if passwords_off {
            refused()
        } else {
            AppError::Unauthorized
        });
    };

    state.limiter.sign_in_succeeded(attempt).await;

    if passwords_off
        && !(user.role == repo::user::Role::Admin && user.status == repo::user::Status::Active)
    {
        return Err(refused());
    }

    // Told only to whoever proved the password: the account exists, and why it
    // may not come in yet.
    match user.status {
        repo::user::Status::Active => {}
        repo::user::Status::Pending => {
            return Err(AppError::Refused {
                code: "account_pending",
                message: "this account is waiting for an administrator to approve it".into(),
            });
        }
        repo::user::Status::Disabled => {
            return Err(AppError::Refused {
                code: "account_disabled",
                message: "this account has been disabled".into(),
            });
        }
    }

    let secure = served_securely(&state, &headers, &peer);
    let (cookie, answer) = open_session(&state, user, &headers, &ip, secure).await?;

    Ok((StatusCode::OK, [(header::SET_COOKIE, cookie)], Json(answer)))
}

/// Count an attempt at `username`'s password from this caller's network
/// before the password is looked at, and refuse it when it is not to be.
/// Refused: when the network has made as many attempts on the account as a
/// window allows, whatever it sends; and when the account has taken more
/// than its bar from every network together and this one has not been signed
/// in to it lately ([`ratelimit::address_known`]), so that guessing from
/// many addresses runs out while the account's owner, from theirs, still
/// gets in. A refused attempt costs nothing: no password is hashed for it.
///
/// `user` is the account's id when it is known; otherwise the account is
/// looked up by its name, and only once the bar is passed.
pub(crate) async fn begin_attempt(
    state: &AppState,
    username: &str,
    ip: &ClientIp,
    user: Option<&str>,
) -> AppResult<Reserved> {
    let network = ratelimit::network_of(ip.0);
    let reserved = match state.limiter.sign_in_begin(username, network).await {
        Ok(reserved) => reserved,
        Err(wait) => {
            tracing::warn!(
                username = ?username,
                "sign-in refused: too many failed attempts on this account from this address lately"
            );
            return Err(AppError::RateLimited(Throttle::after(wait)));
        }
    };

    let Some(wait) = reserved.over_account_bar() else {
        return Ok(reserved);
    };
    let known = match user {
        Some(id) => ratelimit::address_known(&state.db, id, network).await,
        None => match repo::user::find_by_username(&state.db, username.trim()).await? {
            Some(found) => ratelimit::address_known(&state.db, &found.user.id, network).await,
            None => false,
        },
    };
    if known {
        return Ok(reserved);
    }

    state.limiter.sign_in_given_back(reserved).await;
    tracing::warn!(
        username = ?username,
        "sign-in refused: too many failed attempts on this account lately, from addresses it has \
         not been signed in from"
    );
    Err(AppError::RateLimited(Throttle::after(wait)))
}

/// A password checked within an attempt counted by [`begin_attempt`]: whether
/// it is right. When every hashing slot stayed taken nothing was checked, and
/// the attempt is given back; the caller is told to come back.
pub(crate) async fn check_password(
    state: &AppState,
    attempt: Reserved,
    password: String,
    hash: String,
) -> AppResult<bool> {
    match secrets::verify_password_async(password, hash).await {
        Ok(ok) => Ok(ok),
        Err(busy @ secrets::HashError::Busy) => {
            state.limiter.sign_in_given_back(attempt).await;
            Err(busy.into())
        }
        Err(other) => Err(other.into()),
    }
}

/// A signed-in person's password, asked for again as proof that it is them
/// at the keyboard and not whoever holds a session left open: counted and
/// checked as a sign-in is, so that guessing it from a session that is not
/// theirs runs out as guessing it at the form does. A wrong one is
/// `Unauthorized`.
pub(crate) async fn prove_password(
    state: &AppState,
    user: &repo::user::User,
    hash: String,
    typed: &str,
    ip: &ClientIp,
) -> AppResult<()> {
    let attempt = begin_attempt(state, &user.username, ip, Some(&user.id)).await?;
    if !check_password(state, attempt, typed.to_string(), hash).await? {
        return Err(AppError::Unauthorized);
    }
    state.limiter.sign_in_succeeded(attempt).await;
    Ok(())
}

/// Open a session for someone who has shown who they are — by their password,
/// by signing up, or through the identity provider — and say so in the
/// journal. Returns the cookie to set and what the interface is told;
/// `secure` is [`served_securely`]'s answer for the request.
pub(crate) async fn open_session(
    state: &AppState,
    user: repo::user::User,
    headers: &HeaderMap,
    ip: &ClientIp,
    secure: bool,
) -> AppResult<(String, LoginResponse)> {
    let (token, token_hash) = secrets::generate_session_token()?;

    let expires_at = repo::user::create_session(
        &state.db,
        &token_hash,
        &user.id,
        chrono::Duration::hours(SESSION_TTL_HOURS),
        headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok()),
        ip.as_text().as_deref(),
    )
    .await?;

    repo::user::mark_login(&state.db, &user.id).await?;

    // However they came in: the address a person signs in from is one the
    // account's own, which what is tried against it from elsewhere does not
    // shut out ([`begin_attempt`]).
    ratelimit::remember_address(&state.db, &user.id, ratelimit::network_of(ip.0)).await;

    let identity = Identity::User(Box::new(user.clone()));
    audit::record(
        state,
        Event {
            identity: Some(&identity),
            ip,
            action: Action::SignedIn,
            target: Some(&user.username),
            detail: None,
        },
    )
    .await;

    let cookie = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict{}; Max-Age={}",
        if secure { "; Secure" } else { "" },
        SESSION_TTL_HOURS * 3600
    );

    Ok((
        cookie,
        LoginResponse {
            can_write: identity.can_write(),
            role: user.role,
            username: user.username,
            expires_at,
        },
    ))
}

/// Whether this request can only have arrived over TLS, and so whether a
/// cookie set in answer may be `Secure`.
///
/// Not unconditional: plenty of these run as plain HTTP on a home network, and
/// a `Secure` cookie there is a cookie the browser never sends back — an admin
/// who can sign in and is then immediately signed out again, with nothing to
/// explain it. Set where it can be honoured: this server terminating TLS
/// itself, a public URL that says `https` because something in front of it
/// does, or a trusted proxy saying the request reached it in `https`.
pub(crate) fn served_securely(state: &AppState, headers: &HeaderMap, peer: &Peer) -> bool {
    let server = &state.config.server;
    let published_over_tls = server
        .public_url
        .as_deref()
        .is_some_and(|url| url.starts_with("https://"));
    let peer = peer.as_ref().map(|Extension(ConnectInfo(addr))| *addr);

    published_over_tls
        || ip::scheme(peer, headers, &server.trusted_proxies, server.tls.is_some()) == Some("https")
}

/// An argon2id hash of a value nobody knows, used to equalise timing on the
/// unknown-user path. Verifying against it costs the same as a real check.
const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHR2YWx1ZQ$\
                          YQqCqZ1bQZ3vLQ4mJ0Xz0xKZ8p1n3sVQ1kJ2m9Y7bWc";

/// Sign out, invalidating this session server-side.
#[utoipa::path(
    post, path = "/auth/logout", tag = TAG,
    operation_id = "auth_logout",
    responses((status = 204, description = "Signed out")),
)]
async fn logout(
    State(state): State<AppState>,
    identity: Option<Extension<Identity>>,
    ip: ClientIp,
    headers: HeaderMap,
) -> AppResult<impl IntoResponse> {
    // The session the guard let this request in by, read the way it read it.
    if let Some(token) = middleware::session_token(&headers) {
        state.caches.forget_sessions();
        repo::user::delete_session(&state.db, &secrets::hash_api_key(&token)).await?;
        state.caches.forget_sessions();
    }

    audit::record(
        &state,
        Event {
            identity: identity.as_ref().map(|Extension(i)| i),
            ip: &ip,
            action: Action::SignedOut,
            target: None,
            detail: None,
        },
    )
    .await;

    let cookie = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0");

    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]))
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    pub identity: String,
    pub can_write: bool,
    pub is_admin: bool,
    /// The signed-in person, when this is a session rather than a key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<MeUser>,
    /// Whether a reader with no credential may browse the catalogue — and so
    /// whether an address handed to a calendar app or a feed reader, which
    /// carries none, will answer.
    pub public_browse: bool,
    /// The country this caller is answered for, ISO 3166-1 alpha-2: the
    /// `tmdb.watchRegion` setting as it stands for it, else its language's.
    /// What a work's page dates and rates it by, and where it is watched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Whether that country was chosen — set for this key or this address,
    /// or changed on the server from the one its language gave it. Where it
    /// was not, it is no more than a guess made from the server's language,
    /// and a page may go by its reader's own instead.
    pub region_chosen: bool,
}

/// The signed-in person, as the interface needs them on every page.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MeUser {
    pub id: String,
    pub username: String,
    /// What to call them: the name they gave, or their username.
    pub name: String,
    pub role: repo::user::Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    pub has_password: bool,
}

/// Who this request is authenticated as, and what it may do.
#[utoipa::path(
    get, path = "/auth/me", tag = TAG,
    operation_id = "auth_me",
    responses(
        (status = 200, body = MeResponse),
        (status = 401, description = "No valid credential was presented"),
    ),
)]
async fn me(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
) -> Json<MeResponse> {
    Json(MeResponse {
        identity: identity.label(),
        can_write: identity.can_write(),
        is_admin: identity.is_admin(),
        user: identity.user().map(|u| MeUser {
            id: u.id.clone(),
            username: u.username.clone(),
            name: u.name().to_string(),
            role: u.role,
            locale: u.locale.clone(),
            has_password: u.has_password,
        }),
        public_browse: state.public_site(),
        region: state.watch_region(identity.client_id(), identity.peer_id()),
        region_chosen: state.settings.chosen(
            "tmdb.watchRegion",
            identity.client_id(),
            identity.peer_id(),
        ),
    })
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

/// Change the signed-in person's password.
///
/// Every existing session is invalidated: they were all authorised under the
/// old password.
#[utoipa::path(
    post, path = "/auth/password", tag = TAG,
    operation_id = "auth_change_password",
    request_body = ChangePasswordRequest,
    responses(
        (status = 204, description = "Changed; sign in again"),
        (status = 400, description = "The new password was rejected"),
        (status = 401, description = "The current password was wrong"),
        (status = 403, description = "An API key, or an account an identity provider made, has no password to change"),
    ),
)]
async fn change_password(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    ip: ClientIp,
    Json(request): Json<ChangePasswordRequest>,
) -> AppResult<StatusCode> {
    // An API key cannot change a password: it has no password to change, and
    // letting it set one would be a privilege escalation.
    let user = identity.require_user()?;

    let Some(creds) = repo::user::credentials(&state.db, &user.id).await? else {
        return Err(AppError::NotFound);
    };

    // One the identity provider vouches for has no password to prove.
    if creds.password_hash == repo::user::NO_PASSWORD {
        return Err(AppError::Refused {
            code: "no_password",
            message: "this account signs in through its identity provider and has no password"
                .into(),
        });
    }

    if request.current_password.len() > MAX_CREDENTIAL
        || request.new_password.len() > MAX_CREDENTIAL
    {
        return Err(AppError::BadRequest("that password is too long".into()));
    }

    // Asked as a sign-in is: a session is not the password, and guessing the
    // password through it is counted as guessing it at the form.
    prove_password(
        &state,
        user,
        creds.password_hash,
        &request.current_password,
        &ip,
    )
    .await?;

    let hash = secrets::hash_password_async(request.new_password.clone()).await?;

    // Every existing session was authorised under the old password. Both
    // written before the sessions remembered are forgotten for the last
    // time: a request read in between would otherwise put a session back
    // into the cache after its row was gone, for the cache's lifetime.
    state.caches.forget_sessions();
    repo::user::set_password(&state.db, &user.id, &hash).await?;
    repo::user::delete_sessions_for_user(&state.db, &user.id).await?;
    state.caches.forget_sessions();

    audit::record(
        &state,
        Event {
            identity: Some(&identity),
            ip: &ip,
            action: Action::PasswordChanged,
            target: Some(&user.username),
            detail: Some("all sessions invalidated"),
        },
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::testing::{client_at, server},
        db::repo::user::{NewUser, Role, Status, User},
    };

    /// A password, drawn at random: the tests need none in particular, and one
    /// written in the code reads as a secret kept there to whoever scans it.
    fn password() -> String {
        secrets::generate_session_token().unwrap().0
    }

    async fn account(state: &AppState, name: &str, password: &str) -> User {
        repo::user::create(
            &state.db,
            NewUser {
                username: name,
                password_hash: &secrets::hash_password(password).unwrap(),
                role: Role::Member,
                status: Status::Active,
                display_name: None,
                email: None,
                invited_by: None,
                oidc: None,
            },
        )
        .await
        .expect("an account")
    }

    /// The sign-in form, filled in from an address.
    async fn sign_in(
        state: &AppState,
        from: &str,
        username: &str,
        password: &str,
    ) -> Result<StatusCode, AppError> {
        let ip = client_at(state, from).await;
        login(
            State(state.clone()),
            ip,
            None,
            HeaderMap::new(),
            Json(LoginRequest {
                username: username.into(),
                password: password.into(),
            }),
        )
        .await
        .map(|answer| answer.into_response().status())
    }

    /// What the lock-out is for is that a burst is held to its limit. Every
    /// password of a burst was checked, once, when the count was made after
    /// the check: all of them found it at nothing, and went on to be checked.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_burst_of_wrong_passwords_is_checked_no_more_than_the_limit_allows() {
        let state = server(3).await;
        account(&state, "alice", &password()).await;
        let wrong = password();

        let attempts: Vec<_> = (0..12)
            .map(|_| {
                let (state, wrong) = (state.clone(), wrong.clone());
                tokio::spawn(async move { sign_in(&state, "198.51.100.9", "alice", &wrong).await })
            })
            .collect();
        let (mut checked, mut turned_away) = (0, 0);
        for attempt in attempts {
            match attempt.await.unwrap() {
                Err(AppError::Unauthorized) => checked += 1,
                Err(AppError::RateLimited(_)) => turned_away += 1,
                other => panic!("{other:?}"),
            }
        }
        assert_eq!((checked, turned_away), (3, 9));
    }

    /// Somebody guessing at an account from their own addresses shuts those
    /// addresses out, and — past a bar for the account as a whole — every
    /// address that has not signed in to it. Its owner's usual address is not
    /// one of them: with the right password it gets in, and the guessing
    /// that was turned away cost nothing to check.
    #[tokio::test]
    async fn guessing_at_an_account_shuts_out_the_guessers_and_not_its_owner() {
        let state = server(1).await;
        let right = password();
        account(&state, "alice", &right).await;
        let (home, away) = ("203.0.113.7", "203.0.113.99");

        // Their usual address, signed in from once: known to the account.
        assert_eq!(
            sign_in(&state, home, "alice", &right).await.unwrap(),
            StatusCode::OK
        );

        // Five addresses, each its one failure — the account's bar is five
        // times an address's — and the sixth is turned away unchecked.
        let wrong = password();
        for n in 1..=5 {
            let from = format!("198.51.100.{n}");
            assert!(matches!(
                sign_in(&state, &from, "alice", &wrong).await,
                Err(AppError::Unauthorized)
            ));
        }
        assert!(matches!(
            sign_in(&state, "198.51.100.6", "alice", &wrong).await,
            Err(AppError::RateLimited(_))
        ));
        // One address, again: its own count is spent.
        assert!(matches!(
            sign_in(&state, "198.51.100.1", "alice", &wrong).await,
            Err(AppError::RateLimited(_))
        ));

        // The owner, from where they have signed in, gets through; from
        // somewhere they have not, they wait with the rest.
        assert_eq!(
            sign_in(&state, home, "alice", &right).await.unwrap(),
            StatusCode::OK
        );
        assert!(matches!(
            sign_in(&state, away, "alice", &right).await,
            Err(AppError::RateLimited(_))
        ));
    }

    /// A session is not the password: asking for it again is counted, so that
    /// guessing it through a session that is not its owner's runs out as at
    /// the form.
    #[tokio::test]
    async fn the_current_password_asked_for_again_is_counted_as_at_the_form() {
        let state = server(1).await;
        let right = password();
        let alice = account(&state, "alice", &right).await;
        let hash = repo::user::credentials(&state.db, &alice.id)
            .await
            .unwrap()
            .unwrap()
            .password_hash;
        let ip = client_at(&state, "198.51.100.9").await;

        let wrong = password();
        assert!(matches!(
            prove_password(&state, &alice, hash.clone(), &wrong, &ip).await,
            Err(AppError::Unauthorized)
        ));
        // Spent: not even the right one is looked at now.
        assert!(matches!(
            prove_password(&state, &alice, hash, &right, &ip).await,
            Err(AppError::RateLimited(_))
        ));
    }
}
