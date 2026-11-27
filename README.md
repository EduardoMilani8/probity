# Probity

**Verifiable crypto forecasts on Solana.** Live: [eduardomilani8.github.io/probity](https://eduardomilani8.github.io/probity/)

Probity publishes, before the daily close, the probability that a crypto asset
(SOL, BTC, ETH) closes inside each of five price bands. Every forecast is written
on-chain with a timestamp and can never be edited. After the close, the program
checks the closing price against at least two independent sources (Pyth on-chain,
Switchboard when its feed is fresh, and an exchange median from Binance, Coinbase
and Kraken), settles the forecast and updates a public scoreboard (Brier score). Anyone can audit the track record.

Probity never claims an exact price. It says things like *"68% chance SOL closes
between $180 and $195 today"*, which can be measured and proven over time.

Built for the [Dev3pack Global Hackathon](https://hack.dev3pack.xyz/) (Nov 27–29, 2026).

## How it works

| Part | Folder | Status |
|---|---|---|
| Forecast engine: EWMA → 5 probability bands, hourly publisher | `engine/` | Live on devnet |
| Ensemble: EWMA, GARCH(1,1), filtered bootstrap | `engine/` | Live on devnet |
| Solana program (Anchor): `initialize`, `add_asset`, `publish_forecast` | `programs/` | Done, tested |
| Settlement: `resolve` with Pyth + Switchboard (when fresh) + attested exchange price, median, dispute, scoreboard | `programs/` | Live on devnet |
| Resolver + keeper loop (settle the closed round, publish the next) | `engine/` | Running hourly |
| Optional AI layer: headlines → LLM risk class (Gemini free tier, or Claude) → volatility multiplier (base forecast always published too) | `engine/` | Done, needs `GEMINI_API_KEY` (or `ANTHROPIC_API_KEY`) in `engine/.env` |
| Web app: live forecast ladder, track record vs. a fixed bell curve, every round with explorer links (reads devnet directly, no backend) | `app/` | Done |

The core is pure statistics. The AI layer only widens or narrows the bands based on
the day's news, and both forecasts (base and AI-adjusted) go on-chain so the
scoreboard shows whether the AI actually helps.

## Live on devnet

| What | Address |
|---|---|
| Program | [`GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob`](https://explorer.solana.com/address/GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob?cluster=devnet) |
| Config | `3fKFB4hhw6niM56WJGvVhC1JbS3tLjtcxyKxPvfsyuR1` |
| Asset SOL | `Ch4usE9pNKXXvxiJv9jzh2RvkY7p5PjM4aKBaXizmhpa` |
| Scoreboard SOL | `HXE5UVw3t9PXKsXB8ENYEdu2xTRCEmu5fJtcc1nh6QgD` |
| Pyth SOL/USD (PriceUpdateV2) | `7UVimffxr9ow1uXYxsr4LHAcV58mLzhmwaeKvJ1pjLiE` |
| Switchboard SOL/USD (pull feed) | `HXSrzJb8yiumcFpXTU2bBYptd1ZimUnwpqzzCQB2am19` |

Settings: disputes above 50 bps of spread between sources; forecasts must be
published at least 15 minutes before the close; at least two price sources are
required to settle.

**About Switchboard on devnet:** its On-Demand feeds use the pull model and must be
cranked through Switchboard's Crossbar service. On Nov 27 every classic pull feed on
devnet (5,092 accounts) was more than 80 days old and the public Crossbar host no
longer resolved, so the program treats Switchboard as optional: it is read when
fresh (as on mainnet) and skipped otherwise. The second source on devnet is an
exchange median signed by the authority; the program compares it with Pyth and
disputes the round if they differ by more than 0.5%, so it can't move the result
far on its own.

```bash
cd engine
uv run python -m probity_engine.chain status   # check on-chain accounts
```

## Web app

Live at **https://eduardomilani8.github.io/probity/**, deployed by `.github/workflows/pages.yml` on every push that touches `app/`.

```bash
cd app && npm install && npm run dev   # http://localhost:5173
npm run build                          # static files in app/dist, deploy anywhere
```

The page reads the program accounts, the scoreboard and the Pyth price straight
from devnet over JSON-RPC, so what it shows is exactly what is on-chain.

## Publishing forecasts

```bash
cd engine
uv run python -m probity_engine.publisher --dry-run   # compute and print only
uv run python -m probity_engine.publisher             # publish the next hourly round
uv run python -m probity_engine.publisher --loop      # keep publishing every hour
uv run python -m probity_engine.resolver              # settle every round that has closed
uv run python -m probity_engine.keeper                # both, every hour (what runs on devnet)
./run_keeper.sh                                       # same, detached, holding a sleep inhibitor
uv run python -m probity_engine.ai                    # show the AI risk class for the current headlines
```

Band edges come from the long-run volatility (a stable ruler); probabilities come
from the short-run EWMA volatility. On a calm hour the middle band gets more than
68%; on a turbulent hour, less.

## Running the engine

```bash
cd engine
uv run pytest
```

## Building and testing the program

Requires the Solana CLI and Anchor 1.2.x.

```bash
anchor build
cargo test   # unit tests + LiteSVM integration tests
```

## Built before vs. during the hackathon

The hackathon rules allow starting early as long as at least one feature is built
during the event. To be transparent:

| Built before Nov 27 | Built during Nov 27–29 |
|---|---|
| | Devnet deploy, Python chain client, SOL registered with real Pyth and Switchboard feeds (Nov 27) |
| | Hourly forecast publisher, first forecast on devnet (Nov 27) |
| | Resolver and keeper loop; Switchboard made optional, attested exchange price as second source (Nov 27) |
| | Ensemble (GARCH, bootstrap), AI risk layer, web app (Nov 27) |
| Repository setup, README | Solana program: accounts, `initialize`, `add_asset`, `publish_forecast`, scoring math (Nov 27) |
| Band probability math (`engine/probity_engine/bands.py`) | `resolve`: Pyth + Switchboard settlement, disputes, scoreboard (Nov 27) |
| EWMA volatility | GARCH, bootstrap, ensemble, AI layer, front-end |

## License

MIT
