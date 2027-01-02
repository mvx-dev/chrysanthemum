use anyhow::anyhow;
use futures_util::TryStreamExt;
use jiff::{Timestamp, civil::date};
use reqwest::Client;
use reqwest::StatusCode;
use reqwest::header::{CONTENT_LENGTH, HeaderValue, USER_AGENT};
use serde::Deserialize;
use std::env;
use tokio::fs::File as tokioFile;
use tokio::io::AsyncWriteExt;
use tracing::{Level, event};
use tracing_subscriber::{EnvFilter, fmt};

pub type BoxError = std::boxed::Box<dyn std::error::Error + Send + Sync>;

#[derive(Deserialize, Debug)]
pub struct APODResponse {
    date: String,
    post_id: u32,
    title: String,
    permalink: String,
    explanation: String,
    credit: String,
    copyright: String,
    alt: String,
    hdurl: String,
}

#[derive(Debug)]
struct PartialRangeIter {
    start: u64,
    end: u64,
    buffer_size: u32,
}

impl PartialRangeIter {
    pub fn new(start: u64, end: u64, buffer_size: u32) -> Result<Self, anyhow::Error> {
        if buffer_size == 0 {
            tracing::error!("invalid buffer_size");
            return Err(anyhow!("invalid buffer_size, must be greater than zero"));
        }
        Ok(PartialRangeIter {
            start,
            end,
            buffer_size,
        })
    }
}

impl Iterator for PartialRangeIter {
    type Item = HeaderValue;
    fn next(&mut self) -> Option<Self::Item> {
        if self.start > self.end {
            None
        } else {
            let prev_start = self.start;
            self.start += std::cmp::min(self.buffer_size as u64, self.end - self.start + 1);
            Some(
                HeaderValue::from_str(&format!("bytes={}-{}", prev_start, self.start - 1))
                    .expect("string provided by format!"),
            )
        }
    }
}

// Assumes url includes all required API tokens.
// TODO create global API handling function that builds a url/request
// that includes all required tokens.
#[tracing::instrument]
async fn download(url: &str, path: &str) -> Result<(), BoxError> {
    event!(Level::INFO, "starting download");

    let mut file = tokioFile::create(path).await?;

    let mut stream = reqwest::get(url).await?.bytes_stream();

    while let Some(chunk) = stream.try_next().await? {
        file.write_all(&chunk).await?;
    }

    file.flush().await?;

    Ok(())
}

#[tracing::instrument]
fn get_apod_date() -> Result<String, BoxError> {
    // APOD released at 00:00 EST
    let now = Timestamp::now();
    let now_est = now.in_tz("US/Eastern")?.strftime("%y%m%d");

    Ok(now_est.to_string())
}

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    let filter_layer = EnvFilter::try_from_default_env().or_else(|_| EnvFilter::try_new("info"))?;
    let subscriber = fmt()
        .with_env_filter(filter_layer)
        .compact()
        .with_file(true)
        .with_line_number(true)
        .finish();
    let _ = tracing::subscriber::set_global_default(subscriber)
        .map_err(|_err| eprintln!("Unable to set global subscriber"));

    let apod_date = get_apod_date()?;
    let apod_token = match env::var("APOD_TOKEN") {
        Ok(token) => token,
        Err(cause) => {
            tracing::warn!(%cause, "failed to retrieve token, falling back to DEMO_KEY");
            "DEMO_KEY".into()
        }
    };

    event!(Level::INFO, "retrieving with APOD ID {}", apod_date);

    let user_agent = "chrysanthemum/1.0";

    let request_url = format!(
        "https://science.nasa.gov/wp-json/wp/v2/apod-basic/{date}/?api_key={token}",
        date = apod_date,
        token = apod_token
    );

    let client = match Client::new()
        .get(request_url)
        .header(USER_AGENT, user_agent)
        .send()
        .await
    {
        Ok(response) => Ok(response),
        Err(cause) => {
            tracing::error!(%cause, "failed to get response");
            Err(cause)
        }
    }?;

    let headers = client.headers().clone();
    let out: APODResponse = client.json().await?;

    event!(Level::DEBUG, output = ?out);
    event!(Level::DEBUG, headers = ?headers);

    let url = out.hdurl.as_str();

    let path = "out.jpg";

    event!(
        Level::INFO,
        "attempting download from {} to {}",
        &url,
        &path
    );

    download(url, path).await?;

    Ok(())
}
