use crate::context::Context;
use crate::shazam::ShazamTrack;
use anyhow::{anyhow, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use dyn_fmt::AsStrFormatExt;
use serde::{Deserialize, Serialize};
use std::env;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time::sleep;

pub(crate) const SHAZAM_WEBHOOK_HEADER: &str = "X-Dnbradio-Webhook-Secret";
pub(crate) const SHAZAM_WEBHOOK_EVENT: &str = "shazam.track_recognized";

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Song {
    pub(crate) id: String,
    pub(crate) text: String,
    pub(crate) artist: String,
    pub(crate) title: String,
    pub(crate) album: String,
    pub(crate) genre: String,
    pub(crate) isrc: String,
    pub(crate) lyrics: String,
    pub(crate) art: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Listeners {
    pub(crate) total: u64,
    pub(crate) unique: u64,
    pub(crate) current: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Station {
    #[serde(default)]
    pub(crate) id: Option<u64>,
    #[serde(default)]
    pub(crate) shortcode: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Live {
    pub(crate) is_live: bool,
    pub(crate) streamer_name: String,
    #[serde(default)]
    pub(crate) broadcast_start: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct LiveShowSnapshot {
    pub(crate) station_shortcode: String,
    pub(crate) is_live: bool,
    pub(crate) streamer: String,
    pub(crate) broadcast_start: Option<u64>,
    pub(crate) sh_id: u64,
    pub(crate) show_artist: String,
    pub(crate) show_title: String,
    pub(crate) played_at: u64,
    pub(crate) listener_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShazamWebhookConfig {
    pub(crate) url: String,
    pub(crate) secret: String,
}

impl ShazamWebhookConfig {
    pub(crate) fn from_env() -> Option<Self> {
        let secret = env::var("DNBRADIO_WEBHOOK_SECRET").ok();
        let explicit_url = env::var("DNBRADIO_WEBHOOK_URL").ok();
        let api_url = env::var("DNBRADIO_API_URL").ok();
        Self::from_values(secret.as_deref(), explicit_url.as_deref(), api_url.as_deref())
    }

    pub(crate) fn from_values(
        secret: Option<&str>,
        explicit_url: Option<&str>,
        api_url: Option<&str>,
    ) -> Option<Self> {
        let secret = secret.map(str::trim).filter(|s| !s.is_empty())?.to_string();
        let url = build_webhook_url(explicit_url, api_url)?;
        Some(Self { url, secret })
    }
}

pub(crate) fn build_webhook_url(explicit_url: Option<&str>, api_url: Option<&str>) -> Option<String> {
    if let Some(url) = explicit_url.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(url.to_string());
    }
    let base = api_url.map(str::trim).filter(|s| !s.is_empty())?;
    Some(format!("{}/webhooks/dnbradio_bot", base.trim_end_matches('/')))
}

#[derive(Debug, Serialize)]
pub(crate) struct ShazamWebhookPayload<'a> {
    pub(crate) event: &'static str,
    pub(crate) detected_at: String,
    pub(crate) detected_at_unix: i64,
    pub(crate) track: &'a ShazamTrack,
    pub(crate) show: LiveShowSnapshot,
}

impl<'a> ShazamWebhookPayload<'a> {
    pub(crate) fn new(track: &'a ShazamTrack, show: LiveShowSnapshot, now: DateTime<Utc>) -> Self {
        Self {
            event: SHAZAM_WEBHOOK_EVENT,
            detected_at: now.to_rfc3339_opts(SecondsFormat::Secs, true),
            detected_at_unix: now.timestamp(),
            track,
            show,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct NowPlaying {
    pub(crate) sh_id: u64,
    pub(crate) played_at: u64,
    pub(crate) duration: u64,
    pub(crate) playlist: String,
    pub(crate) streamer: String,
    pub(crate) is_request: bool,
    pub(crate) song: Song,
    pub(crate) elapsed: u64,
    pub(crate) remaining: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct NowPlayingResponse {
    #[serde(default)]
    pub(crate) station: Option<Station>,
    pub(crate) now_playing: NowPlaying,
    pub(crate) listeners: Listeners,
    pub(crate) live: Live,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ScheduleResponse {
    pub(crate) id: u64,
    #[serde(rename = "type")]
    pub(crate) type_: String,
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) start_timestamp: u64,
    pub(crate) start: String,
    pub(crate) end_timestamp: u64,
    pub(crate) end: String,
    pub(crate) is_now: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct QueueItem {
    pub(crate) song: Song,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Rating {
    pub(crate) media_id: String,
    pub(crate) media_type: char,
    pub(crate) user_id: usize,
    pub(crate) rating: f32,
    pub(crate) channel: String,
    pub(crate) nick: String,
    pub(crate) comment: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct RateResponse {
    pub(crate) status: String,
    pub(crate) message: String,
    pub(crate) average_rating: f32,
    pub(crate) comment: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct RatingsResponse {
    pub(crate) average_rating: f32,
    pub(crate) ratings: Vec<Rating>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Comment {
    pub(crate) media_id: String,
    pub(crate) media_type: char,
    pub(crate) user_id: usize,
    pub(crate) channel: String,
    pub(crate) comment: String,
    pub(crate) nick: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct CommentResponse {
    pub(crate) status: String,
    pub(crate) message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct CommentsResponse {
    pub(crate) comments: Vec<Comment>,
}

pub(crate) async fn get_dnbradio_api_response<T>(path: &str) -> Result<T>
where
    for<'de> T: Deserialize<'de>,
{
    let mut url = env::var("DNBRADIO_API_URL").expect("DNBRADIO_API_URL must be set");
    url.push_str(path);
    let client = reqwest::Client::new();
    let response_text = client.get(&url).send().await?.text().await?;
    log::debug!("API response: {}", response_text);
    Ok(serde_json::from_str(&response_text)?)
}

pub(crate) async fn post_dnbradio_api_response<T1, T2>(path: &str, body: T1) -> Result<T2>
where
    T1: Serialize,
    for<'de> T2: Deserialize<'de>,
{
    let mut url = env::var("DNBRADIO_API_URL").expect("DNBRADIO_AZURACAST_API_URL must be set");
    url.push_str(path);
    let client = reqwest::Client::new();
    let response_text = client.post(&url).json(&body).send().await?.text().await?;
    log::debug!("API response: {}", response_text);
    Ok(serde_json::from_str(&response_text)?)
}

pub(crate) async fn post_shazam_webhook(
    client: &reqwest::Client,
    config: &ShazamWebhookConfig,
    track: &ShazamTrack,
    show: LiveShowSnapshot,
) -> Result<()> {
    let payload = ShazamWebhookPayload::new(track, show, Utc::now());
    let response = client
        .post(&config.url)
        .header(SHAZAM_WEBHOOK_HEADER, &config.secret)
        .json(&payload)
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(anyhow!(
            "Shazam webhook returned HTTP {}: {}",
            status.as_u16(),
            body.chars().take(200).collect::<String>()
        ));
    }

    Ok(())
}

pub(crate) async fn get_azuracast_api_response<T>(path: &str) -> Result<T>
where
    for<'de> T: Deserialize<'de>,
{
    let mut url =
        env::var("DNBRADIO_AZURACAST_API_URL").expect("DNBRADIO_AZURACAST_API_URL must be set");
    let api_key =
        env::var("DNBRADIO_AZURACAST_API_KEY").expect("DNBRADIO_AZURACAST_API_KEY must be set");
    url.push_str(path);
    let client = reqwest::Client::new();
    let response_text = client
        .get(&url)
        .header("X-API-Key", api_key)
        .send()
        .await?
        .text()
        .await?;
    log::debug!("API response: {}", response_text);
    Ok(serde_json::from_str(&response_text)?)
}

pub(crate) async fn get_now_playing() -> Result<NowPlayingResponse> {
    let now_playing_response =
        get_azuracast_api_response::<NowPlayingResponse>("nowplaying/dnbradio").await?;
    log::debug!("Now playing response: {:?}", now_playing_response);
    let is_live = now_playing_response.live.is_live;
    let media_id = if is_live {
        // media_id is not unique for live shows, so we use an MD5 hash of sh_id instead.
        let sh_id = now_playing_response.now_playing.sh_id;
        format!("{:x}", md5::compute(sh_id.to_ne_bytes()))
    } else {
        now_playing_response.now_playing.song.id
    };

    // Replace media_id in the response.
    Ok(NowPlayingResponse {
        now_playing: NowPlaying {
            song: Song {
                id: media_id,
                ..now_playing_response.now_playing.song
            },
            ..now_playing_response.now_playing
        },
        ..now_playing_response
    })
}

pub(crate) async fn get_schedule() -> Result<Vec<(DateTime<Utc>, DateTime<Utc>, String)>> {
    let api_response =
        get_azuracast_api_response::<Vec<ScheduleResponse>>("station/dnbradio/schedule").await?;
    Ok(api_response
        .into_iter()
        .map(|schedule| {
            (
                DateTime::from_timestamp(schedule.start_timestamp as i64, 0).unwrap(),
                DateTime::from_timestamp(schedule.end_timestamp as i64, 0).unwrap(),
                schedule.title,
            )
        })
        .collect())
}

pub(crate) async fn get_queue() -> Result<Vec<(String, String)>> {
    let api_response =
        get_azuracast_api_response::<Vec<QueueItem>>("station/dnbradio/queue").await?;
    Ok(api_response
        .into_iter()
        .map(|song| (song.song.artist, song.song.title))
        .collect())
}

pub(crate) async fn set_rating(
    media_id: String,
    media_type: char,
    user_id: usize,
    rating: f32,
    channel: String,
    nick: String,
    comment: Option<String>,
) -> Result<RateResponse> {
    let api_response = post_dnbradio_api_response::<Rating, RateResponse>(
        &format!("media/{}/rating", media_id),
        Rating {
            media_id,
            media_type,
            user_id,
            rating,
            channel,
            nick,
            comment,
        },
    )
    .await?;
    Ok(api_response)
}

pub(crate) async fn get_ratings(song_id: String) -> Result<RatingsResponse> {
    let api_response =
        get_dnbradio_api_response::<RatingsResponse>(&format!("media/{}/rating", song_id)).await?;
    Ok(api_response)
}

pub(crate) async fn add_comment(
    media_id: String,
    media_type: char,
    user_id: usize,
    channel: String,
    nick: String,
    comment: String,
) -> Result<CommentResponse> {
    let api_response = post_dnbradio_api_response::<Comment, CommentResponse>(
        &format!("media/{}/comment", media_id),
        Comment {
            media_id,
            media_type,
            user_id,
            channel,
            nick,
            comment,
        },
    )
    .await?;
    Ok(api_response)
}

pub(crate) async fn get_comments(song_id: String) -> Result<CommentsResponse> {
    let api_response =
        get_dnbradio_api_response::<CommentsResponse>(&format!("media/{}/comment", song_id))
            .await?;
    Ok(api_response)
}

pub(crate) async fn now_playing_loop(context: Context) {
    let now_playing_check_interval = env::var("NOW_PLAYING_CHECK_INTERVAL")
        .expect("NOW_PLAYING_CHECK_INTERVAL must be set")
        .parse()
        .expect("NOW_PLAYING_CHECK_INTERVAL must be a number");
    let now_playing_live_interval = env::var("NOW_PLAYING_LIVE_INTERVAL")
        .expect("NOW_PLAYING_LIVE_INTERVAL must be set")
        .parse()
        .expect("NOW_PLAYING_LIVE_INTERVAL must be a number");

    let irc_default_topic = env::var("IRC_DEFAULT_TOPIC").expect("IRC_DEFAULT_TOPIC must be set");
    let irc_live_topic = env::var("IRC_LIVE_TOPIC").expect("IRC_LIVE_TOPIC must be set");

    let mut last_time_sent = DateTime::from_timestamp(0, 0).unwrap();
    let mut last_track_id: Option<String> = None;

    log::info!("Starting now playing loop");
    loop {
        log::debug!("Sleeping for {} seconds", now_playing_check_interval);
        sleep(Duration::from_secs(now_playing_check_interval)).await;
        match get_now_playing().await {
            Ok(now_playing_response) => {
                let NowPlayingResponse {
                    station,
                    now_playing:
                        NowPlaying {
                            sh_id,
                            played_at,
                            streamer: np_streamer,
                            song: Song { artist, title, .. },
                            duration,
                            ..
                        },
                    listeners:
                        Listeners {
                            current: listeners, ..
                        },
                    live,
                } = now_playing_response;

                let is_live = live.is_live;
                let station_shortcode = station
                    .map(|s| s.shortcode)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "dnbradio".to_string());
                let streamer = if !live.streamer_name.trim().is_empty() {
                    live.streamer_name.clone()
                } else {
                    np_streamer
                };
                context.set_live_show(LiveShowSnapshot {
                    station_shortcode,
                    is_live,
                    streamer,
                    broadcast_start: live.broadcast_start,
                    sh_id,
                    show_artist: artist.clone(),
                    show_title: title.clone(),
                    played_at,
                    listener_count: listeners,
                });
                context
                    .shazam_active
                    .store(is_live || duration > 1200, Ordering::Relaxed);
                let track_id = format!("{} - {}", artist, title);
                let streamer_prefix = if is_live
                    && !live.streamer_name.is_empty()
                    && !artist
                        .to_lowercase()
                        .contains(&live.streamer_name.to_lowercase())
                {
                    format!("{} - ", live.streamer_name)
                } else {
                    String::new()
                };
                let now_playing_string = format!(
                    "np: {}{}{}",
                    streamer_prefix,
                    track_id,
                    if is_live { " **LIVE**" } else { "" }
                );

                log::debug!("Now playing: {}", now_playing_string);

                let track_changed = match &last_track_id {
                    Some(last) => track_id != *last,
                    None => true,
                };

                let send_message = track_changed
                    || (is_live
                        && chrono::Utc::now() - last_time_sent
                            > chrono::Duration::seconds(now_playing_live_interval));

                if track_changed && !is_live && duration <= 1200 {
                    context.send_shazam(&track_id, false).await;
                }

                if send_message {
                    log::debug!("Sending now playing message: {}", now_playing_string);
                    last_time_sent = chrono::Utc::now();
                    last_track_id = Some(track_id);
                    context
                        .send_np_action(
                            &format!("{} (Tuned: {})", now_playing_string, listeners),
                            is_live,
                        )
                        .await;
                    _ = context
                        .set_irc_topic(if is_live {
                            let topic_artist = if !live.streamer_name.is_empty()
                                && !artist
                                    .to_lowercase()
                                    .contains(&live.streamer_name.to_lowercase())
                            {
                                format!("{} - {}", live.streamer_name, artist)
                            } else {
                                artist.clone()
                            };
                            irc_live_topic.format(&[topic_artist, title])
                        } else {
                            irc_default_topic.clone()
                        })
                        .await;
                }
            }
            Err(e) => {
                log::error!("Error getting now playing: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shazam::{ShazamMetadataSection, ShazamSection};

    #[test]
    fn build_webhook_url_handles_api_trailing_slashes_and_override() {
        assert_eq!(
            build_webhook_url(None, Some("https://dnbradio.com/api/")).as_deref(),
            Some("https://dnbradio.com/api/webhooks/dnbradio_bot")
        );
        assert_eq!(
            build_webhook_url(None, Some("https://dnbradio.com/api")).as_deref(),
            Some("https://dnbradio.com/api/webhooks/dnbradio_bot")
        );
        assert_eq!(
            build_webhook_url(
                Some("https://staging.dnbradio.com/api/webhooks/dnbradio_bot"),
                Some("https://dnbradio.com/api/")
            )
            .as_deref(),
            Some("https://staging.dnbradio.com/api/webhooks/dnbradio_bot")
        );
        assert_eq!(build_webhook_url(Some("  "), Some("")), None);
    }

    #[test]
    fn webhook_config_is_disabled_when_secret_is_unset_or_empty() {
        assert!(ShazamWebhookConfig::from_values(None, None, Some("https://dnbradio.com/api/")).is_none());
        assert!(
            ShazamWebhookConfig::from_values(Some("   "), None, Some("https://dnbradio.com/api/"))
                .is_none()
        );
        let cfg = ShazamWebhookConfig::from_values(
            Some("test-secret"),
            None,
            Some("https://dnbradio.com/api/"),
        )
        .expect("config should be enabled when secret and api url are set");
        assert_eq!(cfg.url, "https://dnbradio.com/api/webhooks/dnbradio_bot");
        assert_eq!(cfg.secret, "test-secret");
    }

    #[test]
    fn now_playing_response_deserializes_with_and_without_optional_station_and_broadcast_start() {
        let minimal = r#"{
            "now_playing": {
                "sh_id": 1223164,
                "played_at": 1798830172,
                "duration": 0,
                "playlist": "",
                "streamer": "Teknical and Shape",
                "is_request": false,
                "song": {
                    "id": "abc",
                    "text": "DJ - Show",
                    "artist": "DJ",
                    "title": "Show",
                    "album": "",
                    "genre": "",
                    "isrc": "",
                    "lyrics": "",
                    "art": ""
                },
                "elapsed": 120,
                "remaining": 0
            },
            "listeners": { "total": 40, "unique": 31, "current": 40 },
            "live": { "is_live": true, "streamer_name": "Teknical and Shape" }
        }"#;
        let parsed: NowPlayingResponse = serde_json::from_str(minimal).unwrap();
        assert!(parsed.station.is_none());
        assert!(parsed.live.broadcast_start.is_none());

        let rich = r#"{
            "station": { "id": 1, "shortcode": "dnbradio" },
            "now_playing": {
                "sh_id": 1223164,
                "played_at": 1798830172,
                "duration": 0,
                "playlist": "",
                "streamer": "Teknical and Shape",
                "is_request": false,
                "song": {
                    "id": "abc",
                    "text": "DJ - Show",
                    "artist": "DJ",
                    "title": "Show",
                    "album": "",
                    "genre": "",
                    "isrc": "",
                    "lyrics": "",
                    "art": ""
                },
                "elapsed": 120,
                "remaining": 0
            },
            "listeners": { "total": 40, "unique": 31, "current": 40 },
            "live": { "is_live": true, "streamer_name": "Teknical and Shape", "broadcast_start": 1798830140 }
        }"#;
        let parsed_rich: NowPlayingResponse = serde_json::from_str(rich).unwrap();
        assert_eq!(parsed_rich.station.unwrap().shortcode, "dnbradio");
        assert_eq!(parsed_rich.live.broadcast_start, Some(1798830140));
    }

    #[test]
    fn shazam_webhook_payload_serializes_expected_structure() {
        let track = ShazamTrack {
            albumadamid: None,
            artists: None,
            genres: None,
            images: None,
            isrc: None,
            key: "54321".to_string(),
            sections: vec![ShazamSection::MetaSection {
                metadata: vec![ShazamMetadataSection {
                    title: "Label".to_string(),
                    text: "Signature Recordings".to_string(),
                }],
            }],
            title: "Even If".to_string(),
            subtitle: "Calibre".to_string(),
            url: "https://www.shazam.com/track/54321/even-if".to_string(),
        };
        let show = LiveShowSnapshot {
            station_shortcode: "dnbradio".to_string(),
            is_live: true,
            streamer: "Teknical and Shape".to_string(),
            broadcast_start: Some(1798830140),
            sh_id: 1223164,
            show_artist: "Teknical and Shape".to_string(),
            show_title: "The Shape Of Things To Come".to_string(),
            played_at: 1798830172,
            listener_count: 42,
        };
        let now = DateTime::from_timestamp(1798831000, 0).unwrap();
        let payload = ShazamWebhookPayload::new(&track, show, now);
        let json = serde_json::to_value(&payload).unwrap();

        assert_eq!(json["event"], "shazam.track_recognized");
        assert_eq!(json["detected_at"], "2027-01-01T19:16:40Z");
        assert_eq!(json["detected_at_unix"], 1798831000);
        assert_eq!(json["track"]["subtitle"], "Calibre");
        assert_eq!(json["track"]["title"], "Even If");
        assert_eq!(json["track"]["isrc"], serde_json::Value::Null);
        assert_eq!(json["show"]["station_shortcode"], "dnbradio");
        assert_eq!(json["show"]["is_live"], true);
        assert_eq!(json["show"]["broadcast_start"], 1798830140);
        assert_eq!(json["show"]["sh_id"], 1223164);
    }

    #[tokio::test]
    async fn post_shazam_webhook_sends_secret_header_and_handles_http_errors() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap();
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            let response = "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"stored\":true}";
            socket.write_all(response.as_bytes()).await.unwrap();
            request
        });

        let client = reqwest::Client::new();
        let config = ShazamWebhookConfig {
            url: format!("http://{addr}/api/webhooks/dnbradio_bot"),
            secret: "super-secret-value".to_string(),
        };
        let track = ShazamTrack {
            albumadamid: None,
            artists: None,
            genres: None,
            images: None,
            isrc: None,
            key: "999".to_string(),
            sections: vec![],
            title: "Even If".to_string(),
            subtitle: "Calibre".to_string(),
            url: "https://www.shazam.com/track/999/even-if".to_string(),
        };
        let show = LiveShowSnapshot {
            station_shortcode: "dnbradio".to_string(),
            is_live: true,
            streamer: "DJ Test".to_string(),
            broadcast_start: Some(1798830140),
            sh_id: 1223164,
            show_artist: "DJ Test".to_string(),
            show_title: "Live Session".to_string(),
            played_at: 1798830172,
            listener_count: 15,
        };

        post_shazam_webhook(&client, &config, &track, show.clone())
            .await
            .expect("webhook POST should succeed on 201");

        let raw_request = server.await.unwrap();
        assert!(raw_request.to_lowercase().contains("x-dnbradio-webhook-secret: super-secret-value"));
        assert!(raw_request.contains("\"event\":\"shazam.track_recognized\""));
        assert!(raw_request.contains("\"subtitle\":\"Calibre\""));

        // Verify non-2xx returns Err cleanly without exposing the secret.
        let err_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let err_addr = err_listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = err_listener.accept().await {
                let mut buf = vec![0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let response = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\n\r\nUnauthorized";
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });
        let err_config = ShazamWebhookConfig {
            url: format!("http://{err_addr}/api/webhooks/dnbradio_bot"),
            secret: "super-secret-value".to_string(),
        };
        let err = post_shazam_webhook(&client, &err_config, &track, show)
            .await
            .expect_err("401 should return an error");
        let err_msg = err.to_string();
        assert!(err_msg.contains("401"));
        assert!(!err_msg.contains("super-secret-value"));
    }
}
