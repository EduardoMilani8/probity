# Demo video script (target 2:30, hard limit under 3:00)

Record the screen at 1080p. Speak over it; no slides needed. Times are cumulative.

## 0:00 – 0:20 · The problem

*Screen: the web app, top of the page.*

> Crypto is full of price predictions, and almost none of them can be checked.
> People delete the wrong calls and repost the right ones. Probity makes a
> forecast that can't be edited and a track record anyone can audit.

## 0:20 – 0:55 · The forecast

*Screen: the price ladder. Point at the bands, then the brass line.*

> Every hour Probity publishes where SOL will close: five price bands and the
> probability of each. Not "SOL goes to the moon". Instead, "54% chance it
> closes between $71.46 and $72.49". The brass line is the live Pyth price.
>
> The numbers come from three models averaged together. EWMA reacts fast. GARCH
> pulls volatility back toward its normal level. A bootstrap replays SOL's real
> past shocks, fat tails included. The bootstrap is seeded with the close
> time, so anyone can rerun it and get the same numbers.

## 0:55 – 1:30 · Written on-chain, locked

*Screen: click "Inspect the account" → Solana Explorer, the round account.*

> The forecast is written to a Solana program at least 15 minutes before the
> close. The account is created once and never changes. There is no update
> instruction. You can see the publish time right here on the explorer.

## 1:30 – 2:05 · Settlement with more than one source

*Screen: terminal with `tail engine/keeper.log` showing a resolved round, then the "Every round" table.*

> After the close, the resolve instruction settles the round. The program
> reads Pyth on-chain itself and needs a second source that agrees within
> half a percent. That's Switchboard when its feed is fresh, or here on
> devnet an exchange median from Binance, Coinbase and Kraken. If the sources
> disagree, or nobody settles in time, the round is marked disputed. You can
> see the disputed rounds in the table: we show them, we don't hide them.

## 2:05 – 2:30 · The score, and the optional AI layer

*Screen: the Track record section.*

> Each settled round is scored with the Brier score, on-chain. Lower is
> better. The question that matters is whether Probity beats a fixed bell
> curve, and that comparison is right here. After 29 settled rounds, Probity
> scores 0.269 against 0.290 for the bell curve. It's early, two days of
> data, but it's already ahead.
>
> There's an optional AI layer: an LLM, here Gemini, reads the latest
> headlines and can widen or narrow the distribution. Both forecasts are
> stored, and each gets its own score. So the chain itself shows whether the
> AI helps. So far it does: 0.252 with the AI.

## 2:30 – 2:45 · Close

> Probity: forecasts you can verify. The code is open source, and the program
> is live on devnet.

---

## Checklist before recording

- [ ] At least 10 resolved rounds on the scoreboard (keeper running since Friday).
- [ ] `engine/keeper.log` shows a recent `resolved at` line.
- [ ] The app open at the top, browser zoom 110–125%.
- [ ] If a round has ai_class > 0, the thin AI marks show on the ladder. Most hours are class 1 (calm), so the marks are often close to the bars.
- [ ] Time the take: under 2:50. The limit is strict.
