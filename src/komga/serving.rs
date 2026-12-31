//! Looking over Komga's libraries again, and reading one series or book afresh. Komga
//! holds neither films nor television, keeps no list of proxies or origins anybody but its
//! own configuration sets, and is never the household's identity source, so the rest is
//! unsupported.

use async_trait::async_trait;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::media::TitleKind;
use lemonfiber_ports::service::{
    Allowing, Applied, Channel, Declared, Declaring, Encrypting, Failure, Fronted, Heard, Library,
    Listing, Recounting, SeriesHeld, Tuned, Tuning, Upkeep,
};

use super::{an_id, Komga, ABSENT, BOOKS, LIBRARIES, SERIES};

const NOTHING_THERE: &str = "Komga holds no series or book under that id";

#[async_trait]
impl Library for Komga {
    async fn has_item(&self, kind: TitleKind, term: &str) -> Result<bool, Failure> {
        if matches!(kind, TitleKind::Books | TitleKind::Comics) {
            self.has_series(term).await
        } else {
            Ok(false)
        }
    }

    async fn rescan(&self) -> Result<(), Failure> {
        for library in self.libraries().await? {
            self.done(
                Method::Post,
                &format!("{LIBRARIES}/{}/scan", library.id),
                None,
            )
            .await?;
        }
        Ok(())
    }
}

#[async_trait]
impl Upkeep for Komga {
    async fn series_held(&self, _most: u32) -> Result<Vec<SeriesHeld>, Failure> {
        Err(Failure::withheld())
    }

    async fn refresh(&self, id: &str) -> Result<(), Failure> {
        if !an_id(id) {
            return Err(self.endpoint.refused_itself(NOTHING_THERE));
        }
        for held in [SERIES, BOOKS] {
            let response = self
                .as_admin(Method::Post, &format!("{held}/{id}/metadata/refresh"), None)
                .await?;
            if response.status != ABSENT {
                return self.endpoint.expect_success(&response);
            }
        }
        Err(self.endpoint.refused_itself(NOTHING_THERE))
    }
}

#[async_trait]
impl Fronted for Komga {
    async fn known_proxies(&self) -> Result<Vec<String>, Failure> {
        Err(Failure::withheld())
    }

    async fn trust_only(&self, _address: &str) -> Result<(), Failure> {
        Err(Failure::withheld())
    }

    async fn allowed_origins(&self) -> Result<Vec<String>, Failure> {
        Err(Failure::withheld())
    }

    async fn allow_only(&self, _origin: &str) -> Result<(), Failure> {
        Err(Failure::withheld())
    }

    async fn restart(&self) -> Result<(), Failure> {
        Err(Failure::withheld())
    }
}

#[async_trait]
impl Allowing for Komga {
    async fn allow_origins(&self, _origins: &[String]) -> Result<(), Failure> {
        Err(Failure::withheld())
    }
}

#[async_trait]
impl Recounting for Komga {
    async fn events(
        &self,
        _address: Option<&str>,
        _pin: Option<&str>,
        _key: Option<&str>,
        _every: Option<u32>,
    ) -> Result<Option<Heard>, Failure> {
        Err(Failure::withheld())
    }
}

#[async_trait]
impl Tuning for Komga {
    async fn channels(&self, _member: &str) -> Result<Vec<Channel>, Failure> {
        Err(Failure::withheld())
    }

    async fn guide(&self, _member: &str, _hours: u32) -> Result<Vec<Listing>, Failure> {
        Err(Failure::withheld())
    }

    async fn tune(&self, _member: &str, _channel: &str) -> Result<Option<Tuned>, Failure> {
        Err(Failure::withheld())
    }

    async fn untune(&self, _closes_by: &str) -> Result<(), Failure> {
        Err(Failure::withheld())
    }
}

#[async_trait]
impl Declaring for Komga {
    async fn declared(&self) -> Result<Declared, Failure> {
        Err(Failure::withheld())
    }
}

#[async_trait]
impl Encrypting for Komga {
    async fn serve_tls(&self, _path: &str, _pin: &str) -> Result<Applied, Failure> {
        Err(Failure::withheld())
    }
}
