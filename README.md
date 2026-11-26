# Probity

**Verifiable crypto forecasts on Solana.**

Probity publishes, before the daily close, the probability that a crypto asset
(SOL, BTC, ETH) closes inside each of five price bands. Every forecast is written
on-chain with a timestamp and can never be edited. After the close, the program
reads independent oracles (Pyth, Switchboard), settles the forecast and updates a
public scoreboard (Brier score). Anyone can audit the track record.

Probity never claims an exact price. It says things like *"68% chance SOL closes
between $180 and $195 today"*, which can be measured and proven over time.

Built for the [Dev3pack Global Hackathon](https://hack.dev3pack.xyz/) (Nov 27–29, 2026).

## How it works

| Part | Folder | Status |
|---|---|---|
| Forecast engine (EWMA, GARCH, bootstrap → 5 probability bands) | `engine/` | In progress |
| Solana program (Anchor): `publish_forecast`, `resolve`, scoreboard | `programs/` | Planned |
| Optional AI layer (news → risk class → volatility multiplier) | `engine/` | Planned |
| Front-end (Next.js): forecast, scoreboard, audit | `app/` | Planned |

The core is pure statistics. The AI layer only widens or narrows the bands based on
the day's news, and both forecasts (base and AI-adjusted) go on-chain so the
scoreboard shows whether the AI actually helps.

## Running the engine

```bash
cd engine
uv run pytest
```

## Built before vs. during the hackathon

The hackathon rules allow starting early as long as at least one feature is built
during the event. To be transparent:

| Built before Nov 27 | Built during Nov 27–29 |
|---|---|
| Repository setup, README | Solana program (`publish_forecast`, `resolve`, scoreboard) |
| Band probability math (`engine/probity_engine/bands.py`) | Oracle integration (Pyth, Switchboard) |
| EWMA volatility | GARCH, bootstrap, ensemble, AI layer, front-end |

## License

MIT
