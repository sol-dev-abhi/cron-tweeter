use anyhow::{anyhow, Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Split a text file into tweets using a line with only `---` as a separator.
pub fn parse_tweets(input: &str) -> Vec<String> {
    // Separator: a line containing only `---` (allowing surrounding whitespace)
    let re = Regex::new(r"(?m)^\s*---\s*$").expect("valid regex");
    let _ = input
        .split(|_| false) // placeholder, replaced below using replace_all logic
        .collect::<Vec<&str>>();
    // We can't use regex directly in split, so do manual split:
    let mut tweets = Vec::new();
    let mut start = 0usize;
    for m in re.find_iter(input) {
        let end = m.start();
        let chunk = input[start..end].trim();
        if !chunk.is_empty() {
            tweets.push(chunk.to_string());
        }
        start = m.end();
    }
    let last = input[start..].trim();
    if !last.is_empty() {
        tweets.push(last.to_string());
    }
    tweets
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct State {
    /// Index of the next tweet to post (0-based)
    pub next_index: usize,
}

impl State {
    pub fn load(path: &Path) -> Result<State> {
        if !path.exists() {
            return Ok(State::default());
        }
        let mut f = File::open(path).with_context(|| format!("open state: {}", path.display()))?;
        let mut s = String::new();
        f.read_to_string(&mut s)?;
        Ok(serde_json::from_str(&s).with_context(|| "parse state json".to_string())?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let mut f =
            File::create(&tmp).with_context(|| format!("create temp: {}", tmp.display()))?;
        let s = serde_json::to_string_pretty(self)?;
        f.write_all(s.as_bytes())?;
        f.sync_all()?;
        fs::rename(tmp, path)?;
        Ok(())
    }
}

/// A simple file-based lock living alongside the state file.
pub fn with_lock<F, T>(state_path: &Path, f: F) -> Result<T>
where
    F: FnOnce() -> Result<T>,
{
    use fd_lock::RwLock;
    let lock_path = lock_path_for(state_path);
    if let Some(parent) = lock_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::options()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
        .with_context(|| format!("open lock file: {}", lock_path.display()))?;
    let mut lock = RwLock::new(file);
    let _guard = lock.write()?; // exclusive lock for the duration
    f()
}

fn lock_path_for(state_path: &Path) -> PathBuf {
    state_path.with_extension("lock")
}

/// API boundary for posting tweets (facilitates testing)
#[async_trait::async_trait]
pub trait Publisher: Send + Sync {
    async fn publish(&self, text: &str) -> Result<()>;
}

/// Does nothing but log – great for tests or dry runs
pub struct DryRunPublisher;

#[async_trait::async_trait]
impl Publisher for DryRunPublisher {
    async fn publish(&self, text: &str) -> Result<()> {
        println!("[dry-run] Would tweet: {}", text);
        Ok(())
    }
}

/// Real Twitter/X publisher using a user-context OAuth2 Bearer token
pub struct TwitterPublisher {
    client: reqwest::Client,
    bearer: String,
}

impl TwitterPublisher {
    pub fn new(bearer: String) -> Result<Self> {
        if bearer.trim().is_empty() {
            return Err(anyhow!("Empty bearer token"));
        }
        Ok(Self {
            client: reqwest::Client::new(),
            bearer,
        })
    }
}

#[derive(Serialize)]
struct TweetReq<'a> {
    text: &'a str,
}

#[derive(Deserialize)]
struct TweetResp {
    data: Option<TweetData>,
}

#[derive(Deserialize)]
struct TweetData {
    id: String,
}

#[async_trait::async_trait]
impl Publisher for TwitterPublisher {
    async fn publish(&self, text: &str) -> Result<()> {
        // POST https://api.twitter.com/2/tweets with {"text": "..."}
        let resp = self
            .client
            .post("https://api.twitter.com/2/tweets")
            .bearer_auth(&self.bearer)
            .json(&TweetReq { text })
            .send()
            .await
            .context("send tweet")?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("Twitter API error: {} — {}", status, body));
        }
        let _parsed: TweetResp = serde_json::from_str(&body).unwrap_or(TweetResp { data: None });
        Ok(())
    }
}

/// Returns an error if the tweet seems too long for classic tweets.
pub fn validate_tweet_len(text: &str) -> Result<()> {
    // Default conservative check – X supports 280 chars for standard accounts.
    if text.chars().count() > 280 {
        return Err(anyhow!(
            "tweet exceeds 280 characters ({} chars)",
            text.chars().count()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn it_parses_with_separator() {
        let s = "Hello world\n---\nSecond tweet\n\n---\n Third block with spaces \n";
        let out = parse_tweets(s);
        assert_eq!(
            out,
            vec!["Hello world", "Second tweet", "Third block with spaces"]
        );
    }

    #[test]
    fn state_round_trip() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("state.json");
        let s = State { next_index: 3 };
        s.save(&p).unwrap();
        let loaded = State::load(&p).unwrap();
        assert_eq!(loaded, s);
    }

    #[test]
    fn validate_length() {
        assert!(validate_tweet_len("a".repeat(280).as_str()).is_ok());
        assert!(validate_tweet_len("a".repeat(281).as_str()).is_err());
    }
}
