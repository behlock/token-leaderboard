# Token Leaderboard

Claude Code token usage leaderboard in a single rust binary.

## Prerequesites

- `cargo`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- `just`: `brew install just` or `cargo install just`

## Setup

```
just setup         # copies .env.example → .env
# edit .env: set TOKEN_LEADERBOARD_USER, DATABASE_URL, DATABASE_AUTH_TOKEN
just sync          # first ingest + push (auto-creates the table)
```

## Usage

```
just sync     # ingest + push (put on a cron)
just report   # stdout table of every teammate's totals
```

### Debugging

```
just ingest   # parse ~/.claude/projects/*.jsonl → local cache only
just push     # upload local cache to the database
just migrate  # idempotent schema apply (push/sync already do this)
just config   # show resolved settings
```

### Daily cron

```
just install-cron     # installs the binary and adds a */30 crontab entry
just cron-status      # verify the entry is installed + show recent runs
```
