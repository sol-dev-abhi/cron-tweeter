#!/usr/bin/env bash
set -euo pipefail

# Load Cargo into PATH if installed via rustup
if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1090
  . "$HOME/.cargo/env"
fi

# Load env vars if present
if [ -f .env ]; then
  # shellcheck disable=SC1090
  . ./.env
fi

# Run the binary
exec "$(dirname "$0")/../target/release/cron-tweeter" \
  --tweets_file "$(dirname "$0")/../tweets.txt" \
  --state_file  "$(dirname "$0")/../tweet_state.json"