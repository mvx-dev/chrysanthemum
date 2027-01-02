mod apod;

use apod::*;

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

const CHRYSANTHEMUM_AGENT: &str = "chrysanthemum/1.0";

pub type BoxError = std::boxed::Box<dyn std::error::Error + Send + Sync>;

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

    let apod_date = apod::get_apod_date()?;
    let apod_token = match env::var("APOD_TOKEN") {
        Ok(token) => token,
        Err(cause) => {
            tracing::warn!(%cause, "failed to retrieve token, falling back to DEMO_KEY");
            "DEMO_KEY".into()
        }
    };

    event!(Level::INFO, "retrieving with APOD ID {}", apod_date);

    let out: APODResponse = get_apod_meta(&apod_date, &apod_token).await?;

    event!(Level::DEBUG, output = ?out);

    let url = out.hdurl.as_str();
    let path = "out.jpg";

    event!(
        Level::INFO,
        "attempting download from {} to {}",
        &url,
        &path
    );

    let explanation = Explanation::try_from(&out);

    event!(Level::INFO, "formatted explanation {:?}", explanation);

    download(url, path).await?;

    Ok(())
}
