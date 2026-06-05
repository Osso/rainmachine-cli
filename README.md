# rainmachine

A small Rust CLI for the [RainMachine](https://www.rainmachine.com/) sprinkler
controller REST API (API 4.6).

## Configuration

Config lives at `~/.config/rainmachine/config.toml`:

```toml
url = "https://rainmachine.localdomain:8080"
password = "your-device-password"
```

The controller uses a self-signed TLS certificate over HTTPS; the client
accepts it automatically. On first use the CLI logs in and caches the
long-lived access token at `~/.config/rainmachine/token.json` (mode 600). It
re-logs in automatically when the token expires or is rejected with a 401.

## Usage

```bash
rainmachine zones                  # list zones (id, name, active, state)
rainmachine zone show <id>         # zone detail
rainmachine zone start <id> <min>  # water a zone for <min> minutes
rainmachine zone stop <id>         # stop a zone

rainmachine programs               # list programs (id, name, active, next run)
rainmachine program show <id>      # program detail: per-zone durations,
                                   #   frequency, weather adjustment
rainmachine program start <id>     # start a program now
rainmachine program stop <id>      # stop a running program

rainmachine queue                  # current watering queue
rainmachine log --days 7           # watering history: scheduled vs real duration
rainmachine restrictions           # global + currently-active restrictions
rainmachine mixer                  # weather mixer forecast data
rainmachine stats                  # daily watering stats
rainmachine stop-all               # emergency stop all watering
```

Add `--json` to any command for raw JSON passthrough:

```bash
rainmachine zones --json
rainmachine program show 1 --json
```

## Build

```bash
cargo build --release
# binary at target/release/rainmachine
```
