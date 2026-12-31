//! Komga, the comics server, asked through its own API as the administrator lemonfiber
//! minted for this adapter, signed in once and carried on the session Komga opens.

use std::sync::Arc;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use lemonfiber_adapter_kit::credential::{Account, AccountHolding};
use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_adapter_kit::guarding::own;
use lemonfiber_adapter_kit::presented;
use lemonfiber_adapter_kit::signing::Session;
use lemonfiber_ports::http::{Fetched, Http, Method, Request, Response, JSON};
use lemonfiber_ports::service::Failure;
use serde::Deserialize;

mod furnishing;
mod keys;
pub(crate) mod owning;
mod screening;
mod serving;
pub(crate) mod withholding;

/// What every failure is blamed on.
pub const SERVICE: &str = "komga";

const HEALTH: &str = "/actuator/health";

const ME: &str = "/api/v2/users/me";

const LIBRARIES: &str = "/api/v1/libraries";

const LIBRARIES_UNREAD: &str = "the libraries Komga holds could not be read";

const SERIES: &str = "/api/v1/series";

const BOOKS: &str = "/api/v1/books";

const SESSION: &str = "KOMGA-SESSION";

const SET_COOKIE: &str = "set-cookie";

const COOKIE: &str = "Cookie";

const AUTHORIZATION: &str = "Authorization";

const CONTENT_TYPE: &str = "Content-Type";

const REFUSED: u16 = 401;

const ABSENT: u16 = 404;

const ID_LENGTH: usize = 13;

const NO_SESSION: &str = "Komga signed the administrator in and opened no session";

/// The role of an account that administers Komga.
const ADMINISTRATOR: &str = "ADMIN";

const NO_ADMIN: &str =
    "this adapter could not read the administrator lemonfiber keeps for Komga in upstream.json";

/// A client for one Komga, signed in as the administrator `account` supplies,
/// holding the session it opened until Komga refuses it.
pub struct Komga {
    http: Arc<dyn Http>,
    endpoint: Endpoint,
    account: Arc<dyn AccountHolding>,
    session: Session<Signed>,
}

/// What signing an account in came to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Signed {
    /// The session Komga opened for it.
    session: String,
    /// Whether it administers Komga, nothing where Komga's description of it did not read.
    administers: Option<bool>,
}

/// An account, as Komga describes the one it signed in.
#[derive(Deserialize)]
struct Described {
    roles: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct LibraryHeld {
    id: String,
}

impl Komga {
    /// The Komga reached at `base` over `http`, signed in as the administrator `account`
    /// supplies.
    #[must_use]
    pub fn new(
        http: Arc<dyn Http>,
        base: impl Into<String>,
        account: Arc<dyn AccountHolding>,
    ) -> Self {
        Self {
            endpoint: Endpoint::new(Arc::clone(&http), base, SERVICE),
            http,
            account,
            session: Session::default(),
        }
    }

    /// Whether Komga says it is up, which it says to anybody.
    pub async fn answers(&self) -> bool {
        self.endpoint
            .send(&self.request(Method::Get, HEALTH, None, Vec::new()))
            .await
            .is_ok_and(|response| response.is_success())
    }

    fn minted(&self) -> Result<Account, Failure> {
        self.account
            .account()
            .map_err(|_| self.endpoint.refused_itself(NO_ADMIN))
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
        mut headers: Vec<(String, String)>,
    ) -> Request {
        if body.is_some() {
            headers.push((CONTENT_TYPE.to_owned(), JSON.to_owned()));
        }
        Request {
            method,
            url: self.endpoint.url(path),
            headers,
            body,
            pinned: None,
            deadline: None,
        }
    }

    /// What signing `account` in comes to.
    async fn signing_in(&self, account: &Account) -> Result<Signed, Failure> {
        let basic = STANDARD.encode(format!("{}:{}", account.username, account.password));
        let response = self
            .endpoint
            .hand(&self.request(
                Method::Get,
                ME,
                None,
                vec![(AUTHORIZATION.to_owned(), format!("Basic {basic}"))],
            ))
            .await?;
        self.endpoint.expect_success(&response)?;
        let session = session_in(&response.headers)
            .ok_or_else(|| self.endpoint.refused_itself(NO_SESSION))?;
        let described: Option<Described> = serde_json::from_str(&response.body).ok();
        Ok(Signed {
            session,
            administers: described
                .map(|described| described.roles.iter().any(|role| role == ADMINISTRATOR)),
        })
    }

    /// What the account held now is signed in as: the session held for it, or a new one where that
    /// is `stale` or there is none.
    async fn signed(&self, stale: Option<&Signed>) -> Result<Signed, Failure> {
        let account = self.minted()?;
        self.session
            .open(
                &[&account.username, &account.password],
                stale,
                self.signing_in(&account),
            )
            .await
    }

    fn carrying(signed: &Signed) -> Vec<(String, String)> {
        vec![(COOKIE.to_owned(), format!("{SESSION}={}", signed.session))]
    }

    async fn as_admin(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
    ) -> Result<Response, Failure> {
        let signed = self.signed(None).await?;
        let response = self
            .endpoint
            .send(&self.request(method, path, body.clone(), Self::carrying(&signed)))
            .await?;
        if response.status != REFUSED {
            return Ok(response);
        }
        let signed = self.signed(Some(&signed)).await?;
        self.endpoint
            .send(&self.request(method, path, body, Self::carrying(&signed)))
            .await
    }

    async fn fetched_as_admin(&self, path: &str, most: usize) -> Result<Fetched, Failure> {
        let signed = self.signed(None).await?;
        let fetched = self.fetched(path, &signed, most).await?;
        if fetched.status != REFUSED {
            return Ok(fetched);
        }
        let signed = self.signed(Some(&signed)).await?;
        self.fetched(path, &signed, most).await
    }

    async fn fetched(&self, path: &str, signed: &Signed, most: usize) -> Result<Fetched, Failure> {
        presented(&signed.session);
        self.http
            .fetch(
                &self.request(Method::Get, path, None, Self::carrying(signed)),
                most,
            )
            .await
            .map_err(|_| Failure::Unavailable {
                service: SERVICE.to_owned(),
            })
    }

    async fn read<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        what: &str,
    ) -> Result<T, Failure> {
        let response = self.as_admin(Method::Get, path, None).await?;
        self.endpoint.decode(&response, what)
    }

    async fn done(&self, method: Method, path: &str, body: Option<String>) -> Result<(), Failure> {
        let response = self.as_admin(method, path, body).await?;
        self.endpoint.expect_success(&response)
    }

    async fn libraries(&self) -> Result<Vec<LibraryHeld>, Failure> {
        let held: Vec<LibraryHeld> = self.read(LIBRARIES, LIBRARIES_UNREAD).await?;
        Ok(held
            .into_iter()
            .filter(|library| an_id(&library.id))
            .collect())
    }

    fn unsupported(why: &'static str) -> Failure {
        Failure::Unsupported {
            service: SERVICE.to_owned(),
            detail: own(why),
            behind: None,
        }
    }
}

/// The session a response sets, where it sets one that is not empty.
fn session_in(headers: &[(String, String)]) -> Option<String> {
    headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(SET_COOKIE))
        .filter_map(|(_, cookie)| cookie.split(';').next())
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == SESSION && !value.is_empty())
        .map(|(_, value)| value.to_owned())
}

/// Whether `id` is spelled as the identifiers Komga assigns are: thirteen upper-case
/// letters and digits.
fn an_id(id: &str) -> bool {
    id.len() == ID_LENGTH
        && id
            .bytes()
            .all(|mark| mark.is_ascii_uppercase() || mark.is_ascii_digit())
}

#[cfg(test)]
mod tests;
