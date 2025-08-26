#!/usr/bin/env bash
set -euo pipefail

APP_DIR="${1:-$HOME/cron-tweeter}"
LOG_FILE="/var/log/cron-tweeter.log"

# Ensure log file exists and is writable by current user
sudo touch "$LOG_FILE" || true
sudo chown "$USER":"$USER" "$LOG_FILE" || true

CRON_LINE="*/30 * * * * cd $APP_DIR && [ -f $HOME/.cargo/env ] && . $HOME/.cargo/env && . ./.env 2>/dev/null || true && PATH=\"$HOME/.cargo/bin:$PATH\" $APP_DIR/target/release/cron-tweeter --tweets_file $APP_DIR/tweets.txt --state_file $APP_DIR/tweet_state.json >> $LOG_FILE 2>&1"

# Install/replace the line idempotently
( crontab -l 2>/dev/null | grep -v "cron-tweeter"; echo "$CRON_LINE # cron-tweeter" ) | crontab -

echo "Installed cron to run every 30 minutes. Logs -> $LOG_FILE"