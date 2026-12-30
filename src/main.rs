use reqwest::Client;
use reqwest::Url;
use reqwest::header::{AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use tracing::{Level, event};
use tracing_subscriber::{EnvFilter, fmt, fmt::format};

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

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter_layer = EnvFilter::try_from_default_env().or_else(|_| EnvFilter::try_new("info"))?;
    let subscriber = fmt()
        .with_env_filter(filter_layer)
        .compact()
        .with_file(true)
        .with_line_number(true)
        .finish();
    let _ = tracing::subscriber::set_global_default(subscriber)
        .map_err(|_err| eprintln!("Unable to set global subscriber"));

    let apod_date = "261228";
    let apod_token = match env::var("APOD_TOKEN") {
        Ok(token) => token,
        Err(cause) => {
            tracing::warn!(%cause, "failed to retrieve token, falling back to DEMO_KEY");
            "DEMO_KEY".into()
        }
    };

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

    Ok(())
}
