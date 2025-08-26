
````markdown
# cron-tweeter

A small Rust CLI that tweets the next entry from `tweets.txt` (separated by lines containing only `---`) and stores progress in `tweet_state.json`.

## 1) Prereqs on an EC2 instance (Amazon Linux 2023)

```bash
# Update base system
sudo dnf -y update

# Build toolchain & libs
sudo dnf -y install git gcc gcc-c++ make pkgconfig openssl-devel

# Install Rust (rustup installs cargo & rustc)
curl https://sh.rustup.rs -sSf | sh -s -- -y
source "$HOME/.cargo/env"
rustup default stable

# Verify
rustc --version
cargo --version
````

> For Ubuntu, replace the `dnf` line with `sudo apt-get update && sudo apt-get install -y build-essential pkg-config libssl-dev git`.

## 2) Get the code

```bash
# Example
cd ~
git clone <your-repo-url> cron-tweeter
cd cron-tweeter
```

## 3) Configure credentials

To actually post, you need a **user-context OAuth2 bearer token** for the X/Twitter v2 API with the `tweet.write` scope. Export it as an env var or place it in a `.env` file.

```bash
# Safer: use a .env file in the project root
cat > .env << 'ENV'
TWITTER_USER_BEARER_TOKEN=your_user_context_bearer_token_here
# Set to true until you’re ready to post for real
DRY_RUN=true
ENV
```

> If you leave `DRY_RUN=true`, runs will log but not post.

## 4) Build & test

```bash
cargo test
cargo build --release
```

## 5) Prepare your `tweets.txt`

Create a file where tweets are separated by a line containing only `---`:

```text
First tweet
---
Second tweet
---
Third tweet spanning multiple lines
and that’s totally fine
```

## 6) Run once manually

```bash
./scripts/run_once.sh
```

Logs will print to stdout; on success the tool advances `tweet_state.json`.

## 7) Install the cron job (every 30 minutes)

```bash
# Adjust APP_DIR if you cloned elsewhere
chmod +x scripts/install_cron.sh
./scripts/install_cron.sh "$PWD"
```

This writes a crontab entry that:

* cd’s into your app directory
* loads Rust/cargo into PATH
* loads `.env` if present
* executes the prebuilt release binary
* appends logs to `/var/log/cron-tweeter.log`

## Operational notes

* Concurrency: A file lock next to the state file prevents overlapping runs from clobbering state.
* Idempotency: If all tweets are posted, the program exits cleanly without error.
* Length check: A conservative 280-character guard avoids classic over-length posts. Adjust or remove if your account supports longer tweets.
* Dry runs: Use `--dry-run` or `DRY_RUN=true` to verify parsing and state behavior without posting.

## CLI options

```text
--tweets_file <PATH>   # default: tweets.txt
--state_file  <PATH>   # default: tweet_state.json
--dry-run               # or set DRY_RUN=true
```

## Security & production tips

* Keep the bearer token in a `.env` readable only by your user: `chmod 600 .env`.
* Rotate tokens regularly; never commit `.env`.
* Consider systemd timers instead of cron for more control and journald logs.
* Add structured logging and retries w/ exponential backoff if desired.

---

## License

MIT

```

---

### Quickstart (TL;DR)

1) Install Rust & deps → build → `cargo build --release`  
2) Put your token in `.env` (or keep `DRY_RUN=true` for testing).  
3) Edit `tweets.txt`.  
4) Run `./scripts/run_once.sh`.  
5) `./scripts/install_cron.sh "$PWD"` to schedule every 30 min.

```
