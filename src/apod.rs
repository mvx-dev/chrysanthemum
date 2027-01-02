use crate::*;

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
