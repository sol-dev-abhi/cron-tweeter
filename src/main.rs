use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;

use cron_tweeter::*; // bring lib.rs symbols in

#[derive(Parser, Debug)]
#[command(version, about = "Post the next tweet from a file, then advance state")]
struct Args {
    /// Path to the input file containing tweets separated by a line with only `---`
    #[arg(long, default_value = "tweets.txt")]
    tweets_file: PathBuf,

    /// Path to the JSON state file that keeps the next index to tweet
    #[arg(long, default_value = "tweet_state.json")]
    state_file: PathBuf,

    /// Run without posting to Twitter (or set DRY_RUN=true)
    #[arg(long, default_value_t = false)]
    dry_run: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    with_lock(&args.state_file, || run_once(&args))
}

fn read_file(p: &PathBuf) -> Result<String> {
    let s = std::fs::read_to_string(p).with_context(|| format!("read {}", p.display()))?;
    Ok(s)
}

fn choose_publisher(dry: bool) -> Result<Box<dyn Publisher>> {
    if dry || std::env::var("DRY_RUN").unwrap_or_default() == "true" {
        return Ok(Box::new(DryRunPublisher));
    }
    let bearer = std::env::var("TWITTER_USER_BEARER_TOKEN")
        .context("TWITTER_USER_BEARER_TOKEN env var is required for live posting")?;
    Ok(Box::new(TwitterPublisher::new(bearer)?))
}

fn run_once(args: &Args) -> Result<()> {
    // Load state
    let mut state = State::load(&args.state_file)?;

    // Load tweets
    let input = read_file(&args.tweets_file)?;
    let tweets = parse_tweets(&input);
    if tweets.is_empty() {
        println!("No tweets found in {}", args.tweets_file.display());
        return Ok(());
    }

    // Determine next tweet
    if state.next_index >= tweets.len() {
        println!(
            "All {} tweets have been posted. Nothing to do.",
            tweets.len()
        );
        return Ok(());
    }

    let tweet = tweets[state.next_index].clone();
    // Validate length (conservative 280-char check)
    validate_tweet_len(&tweet)?;

    // Publisher
    let rt = tokio::runtime::Handle::current();
    let publisher = choose_publisher(args.dry_run)?;

    rt.block_on(async { publisher.publish(&tweet).await })?;

    // Advance and persist state
    state.next_index += 1;
    state.save(&args.state_file)?;
    println!("Posted index {} successfully.", state.next_index - 1);

    Ok(())
}
