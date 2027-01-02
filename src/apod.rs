use std::str::FromStr;

use jiff::ToSpan;
use regex::Regex;
use tracing::instrument;

use crate::*;

pub const BRIEF_LENGTH: usize = 200;

#[derive(Deserialize, Debug)]
pub struct Explanation {
    pub full_string: String,
    pub brief_string: String,
    pub length: usize,
}

impl Explanation {
    // Gets the maximum number of number of words without exceeding max_chars.
    // If None, uses BRIEF_LENGTH value
    pub fn get_brief(full_string: &String, characters: Option<usize>) -> String {
        let characters = characters.unwrap_or(BRIEF_LENGTH);
        let mut out = String::new();
        let mut used = 0;

        for word in full_string.split_whitespace() {
            let word_len = word.chars().count();
            let extra = if out.is_empty() {
                word_len
            } else {
                1 + word_len
            };

            if used + extra > characters {
                break;
            }
            if !out.is_empty() {
                out.push(' ');
                used += 1;
            }
            out.push_str(word);
            used += word_len;
        }

        out
    }

    #[instrument]
    pub fn format_apod_explanation(text: &String) -> Result<String, anyhow::Error> {
        let tags = match Regex::new(r"<[^>]*>") {
            Ok(re) => re,
            Err(error) => {
                event!(Level::ERROR, "malformed regex: {}", error);
                return Err(anyhow!("malformed regex"));
            }
        };

        Ok(tags.replace_all(text, "").to_string())
    }
}

impl FromStr for Explanation {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let full_string = Explanation::format_apod_explanation(&s.into())?;
        let brief_string = Explanation::get_brief(&full_string, None);
        let length = &full_string.len();

        Ok(Explanation {
            full_string: full_string,
            brief_string: brief_string,
            length: *length,
        })
    }
}

impl TryFrom<&APODResponse> for Explanation {
    type Error = anyhow::Error;
    fn try_from(value: &APODResponse) -> Result<Self, Self::Error> {
        let full_string = &value.explanation;
        Explanation::from_str(full_string.as_str())
    }
}

#[derive(Deserialize, Debug)]
pub struct APODResponse {
    pub date: String,
    pub post_id: u32,
    pub title: String,
    pub permalink: String,
    pub explanation: String,
    pub credit: String,
    pub copyright: String,
    pub alt: String,
    pub hdurl: String,
}

// Assumes url includes all required API tokens.
// TODO create global API handling function that builds a url/request
// that includes all required tokens.
#[tracing::instrument]
pub async fn download(url: &str, path: &str) -> Result<(), BoxError> {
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
pub fn get_apod_date() -> Result<String, BoxError> {
    // APOD released at 00:00 EST
    // 10 minute offset to account for any delays
    let now = Timestamp::now().in_tz("US/Eastern")?;
    let delay = now.checked_sub(10.minutes())?;

    event!(Level::DEBUG, ?delay);

    Ok(delay.strftime("%y%m%d").to_string())
}

#[tracing::instrument]
fn get_apod_url(apod_date: &String, apod_token: &String) -> String {
    format!(
        "https://science.nasa.gov/wp-json/wp/v2/apod-basic/{date}/?api_key={token}",
        date = apod_date,
        token = apod_token
    )
}

#[tracing::instrument]
pub async fn get_apod_meta(
    apod_date: &String,
    apod_token: &String,
) -> Result<APODResponse, BoxError> {
    let url = get_apod_url(apod_date, apod_token);

    event!(
        Level::INFO,
        "retrieving APOD metadata using generated URL {}",
        url
    );

    let client = match Client::new()
        .get(url)
        .header(USER_AGENT, CHRYSANTHEMUM_AGENT)
        .send()
        .await
    {
        Ok(response) => Ok(response),
        Err(cause) => {
            tracing::error!(%cause, "failed to get response");
            Err(cause)
        }
    }?;

    let out: APODResponse = client.json().await?;

    Ok(out)
}
