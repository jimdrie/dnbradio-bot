use crate::context::Context;
use anyhow::{anyhow, Result};
use log::debug;
use serde::{Deserialize, Serialize};
use std::env;
use std::sync::atomic::Ordering;

pub(crate) mod fingerprinting {
    pub mod algorithm;
    pub mod communication;
    mod hanning;
    pub mod signature_format;
    mod user_agent;
}

pub use fingerprinting::algorithm::SignatureGenerator;
pub use fingerprinting::communication::recognize_song_from_signature;
pub use fingerprinting::signature_format::DecodedSignature;

pub(crate) fn get_last_sent_track(context: &Context) -> Option<(chrono::NaiveDateTime, String)> {
    context.last_track.read().unwrap().clone()
}

pub(crate) fn set_last_sent_track(
    context: &Context,
    track: Option<(chrono::NaiveDateTime, String)>,
) {
    let mut last_track = context.last_track.write().unwrap();
    *last_track = track;
}

pub(crate) async fn start(context: Context) {
    let input_url = env::var("SHAZAM_INPUT_URL").expect("SHAZAM_INPUT_URL must be set");
    let mut last_track: Option<String> = None;
    loop {
        if !context.shazam_active.load(Ordering::Relaxed) {
            tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
            continue;
        }

        let track = match recognize_from_stream(&input_url).await {
            Ok(track) => track,
            Err(e) => {
                debug!("Error recognizing song: {e}");
                continue;
            }
        };

        let track_name = format!("{} - {}", track.subtitle, track.title);
        let last_sent_track = get_last_sent_track(&context);
        if let Some((_, last_sent_track)) = last_sent_track {
            if track_name == last_sent_track {
                continue;
            }
        }

        if let Some(last_track) = last_track {
            if track_name == last_track {
                set_last_sent_track(
                    &context,
                    Some((chrono::Utc::now().naive_utc(), track_name.clone())),
                );
                context.send_shazam(last_track.as_str(), true).await;
                context.post_shazam_webhook(track);
            }
        }
        last_track = Some(track_name);
    }
}

async fn recognize_from_stream(input_url: &str) -> Result<ShazamTrack> {
    match SignatureGenerator::make_signature_from_url(input_url).await {
        Ok(signature) => {
            let response = recognize_song_from_signature(&signature)
                .await
                .map_err(|e| anyhow!("{e:?}"))?;
            let response: ShazamResponse = serde_json::from_value(response)?;
            match response.track {
                Some(track) => Ok(track),
                None => Err(anyhow!("Shazam returned no matches!")),
            }
        }
        Err(e) => Err(anyhow!("Error making signature: {:?}", e)),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamResponse {
    pub timestamp: u64,
    pub tagid: String,
    pub track: Option<ShazamTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamTrack {
    pub albumadamid: Option<String>,
    pub artists: Option<Vec<ShazamSmall>>,
    pub genres: Option<ShazamGenres>,
    pub images: Option<ShazamImages>,
    pub isrc: Option<String>,
    pub key: String,
    pub sections: Vec<ShazamSection>,
    pub title: String,
    pub subtitle: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamSmall {
    pub adamid: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamGenres {
    pub primary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamImages {
    pub background: String,
    pub coverart: String,
    pub coverarthq: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ShazamSection {
    MetaSection {
        metadata: Vec<ShazamMetadataSection>,
    },
    ArtistSection {
        id: String,
        name: String,
        tabname: String,
        #[serde(rename = "type")]
        type_: String,
    },
    Other {},
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamMetadataSection {
    pub text: String,
    pub title: String,
}
