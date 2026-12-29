use reqwest::Client;
use reqwest::Url;
use reqwest::header::{AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use std::collections::HashMap;
use std::env;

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
    let apod_date = "261228";
    let apod_token = env::var("APOD_TOKEN").unwrap_or("DEMO_KEY".into());

    let user_agent = "chrysanthemum/1.0";

    let request_url = format!(
        "https://science.nasa.gov/wp-json/wp/v2/apod-basic/{date}/?api_key={token}",
        date = apod_date,
        token = apod_token
    );

    let client = Client::new()
        .get(request_url)
        .header(USER_AGENT, user_agent)
        .send()
        .await?;

    let headers = client.headers().clone();
    let out: APODResponse = client.json().await?;
    println!("{:#?}\n", out);

    println!("{:#?}", headers);

    Ok(())
}
