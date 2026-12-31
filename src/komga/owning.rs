//! Who holds Komga's administrator, and claiming it. A fresh Komga holds no account, and
//! the first caller to ask makes the administrator: claiming it makes that administrator
//! the one lemonfiber minted.

use async_trait::async_trait;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::Reasoned;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Claim, Failure, Owner, Ownership, Unheld};
use serde::Deserialize;

use super::Komga;

const CLAIM: &str = "/api/v1/claim";

const CLAIMED_ITSELF: &str =
    "Komga is claimed with the administrator lemonfiber minted for this plugin, which no outside service holds";

const UNDESCRIBED: &str = "the account Komga signed in could not be read";

const NOT_SIGNED_IN: &str =
    "Komga took the administrator lemonfiber minted and does not sign it in";

/// Each operation of `owner.claim` this adapter refuses whatever is asked.
pub(crate) const WITHHELD: &[Reasoned] = &[
    Reasoned {
        operation: claim::claimed_by::OPERATION,
        why: CLAIMED_ITSELF,
    },
    Reasoned {
        operation: claim::opt_out::OPERATION,
        why: CLAIMED_ITSELF,
    },
];

const EMAIL: &str = "X-Komga-Email";

const PASSWORD: &str = "X-Komga-Password";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Claimed {
    is_claimed: bool,
}

impl Komga {
    /// Whether Komga holds an administrator yet, or nothing where it does not answer.
    async fn claimed(&self) -> Result<Option<bool>, Failure> {
        let Ok(response) = self
            .endpoint
            .send(&self.request(Method::Get, CLAIM, None, Vec::new()))
            .await
        else {
            return Ok(None);
        };
        if response.status >= 500 {
            return Ok(None);
        }
        let claimed: Claimed = self.endpoint.decode(
            &response,
            "whether Komga holds an administrator could not be read",
        )?;
        Ok(Some(claimed.is_claimed))
    }

    /// `Ours` where Komga signs the account this adapter holds in now and it administers Komga, and
    /// `Theirs` otherwise.
    async fn held_by(&self) -> Result<Owner, Failure> {
        self.session.end().await;
        match self.signed(None).await {
            Ok(signed) => match signed.administers {
                Some(true) => Ok(Owner::Ours),
                Some(false) => Ok(Owner::Theirs),
                None => Err(self.endpoint.refused_itself(UNDESCRIBED)),
            },
            Err(failure) if failure.is_unauthorised() => Ok(Owner::Theirs),
            Err(failure) => Err(failure),
        }
    }

    /// Claim Komga where nobody holds it, and say who holds it then.
    async fn claiming(&self) -> Result<Owner, Failure> {
        match self.claimed().await? {
            None => return Ok(Owner::Settling),
            Some(true) => return self.held_by().await,
            Some(false) => {}
        }
        let account = self.minted()?;
        let answer = self
            .endpoint
            .hand(&self.request(
                Method::Post,
                CLAIM,
                None,
                vec![
                    (EMAIL.to_owned(), account.username),
                    (PASSWORD.to_owned(), account.password),
                ],
            ))
            .await?;
        if !answer.is_success() {
            return match self.claimed().await? {
                Some(true) => self.held_by().await,
                _ => Err(self.endpoint.refusal(&answer)),
            };
        }
        let owner = self.held_by().await?;
        if owner != Owner::Ours {
            return Err(self.endpoint.refused_itself(NOT_SIGNED_IN));
        }
        Ok(Owner::Ours)
    }
}

#[async_trait]
impl Ownership for Komga {
    async fn owner(&self) -> Result<Owner, Failure> {
        match self.claimed().await? {
            None => Ok(Owner::Settling),
            Some(false) => Ok(Owner::Open),
            Some(true) => self.held_by().await,
        }
    }

    async fn claim(&self) -> Result<Claim, Failure> {
        self.claiming().await.map(Claim::Held)
    }

    async fn claimed_by(&self) -> Result<Option<String>, Failure> {
        Err(Failure::withheld())
    }

    async fn opt_out(&self) -> Result<Vec<Unheld>, Failure> {
        Err(Failure::withheld())
    }
}
