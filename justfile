set dotenv-load := true

_default:
    @just --list

setup:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -e .env ]; then
        echo ".env already exists — skipping"
        exit 0
    fi
    cp .env.example .env
    echo "created .env from .env.example — fill in values"

build:
    cargo build --release

install:
    cargo install --path .

install-cron: install
    #!/usr/bin/env bash
    set -euo pipefail
    REPO="$(pwd)"
    BIN="$HOME/.cargo/bin/token-leaderboard"
    LOG="$HOME/.token-leaderboard.log"
    LINE="*/30 * * * * cd $REPO && $BIN sync >> $LOG 2>&1"
    # Drop any existing token-leaderboard line, then append the current one.
    EXISTING="$(crontab -l 2>/dev/null || true)"
    FILTERED="$(printf '%s\n' "$EXISTING" | grep -Fv "$BIN sync" || true)"
    printf '%s\n%s\n' "$FILTERED" "$LINE" | sed '/^$/d' | crontab -
    echo "cron entry set: $LINE"
    echo "tail the log:   tail -f $LOG"
    echo "check status:   just cron-status"

cron-status:
    #!/usr/bin/env bash
    BIN="$HOME/.cargo/bin/token-leaderboard"
    LOG="$HOME/.token-leaderboard.log"

    echo "== crontab entry =="
    if crontab -l 2>/dev/null | grep -F "$BIN sync"; then
        :
    else
        echo "(no entry — run 'just install-cron')"
        exit 1
    fi

    echo
    echo "== log file =="
    if [ -f "$LOG" ]; then
        MOD="$(stat -f '%Sm' "$LOG" 2>/dev/null || stat -c '%y' "$LOG")"
        echo "path:          $LOG"
        echo "last modified: $MOD"
        echo "lines:         $(wc -l < "$LOG" | tr -d ' ')"
        echo
        echo "== last 20 log lines =="
        tail -n 20 "$LOG"
    else
        echo "(no log at $LOG yet — cron hasn't fired)"
    fi

    echo
    echo "== recent cron invocations (macOS unified log) =="
    log show --predicate 'process == "cron"' --last 2h 2>/dev/null \
        | grep -i token-leaderboard \
        || echo "(no matching cron invocations in the last 2h)"

test:
    cargo test

fmt:
    cargo fmt

lint:
    cargo clippy --all-targets -- -D warnings

run *ARGS:
    cargo run --release -- {{ARGS}}

migrate:
    cargo run --release -- migrate

ingest:
    cargo run --release -- ingest

push:
    cargo run --release -- push

sync:
    cargo run --release -- sync

report:
    cargo run --release -- report

config:
    cargo run --release -- config
