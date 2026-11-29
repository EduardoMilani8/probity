# Demo video script (target about 1:50, hard limit under 3:00)

Record the screen at 1080p. Speak over it; no slides needed. Times are cumulative.

## 0:00 – 0:15 · The problem

*Screen: the web app, top of the page.*

> Crypto price predictions can't be checked. People delete the wrong calls.
> Probity makes forecasts that can't be edited, with a public track record.

## 0:15 – 0:40 · The forecast

*Screen: the price ladder. Point at the bands, then the brass line.*

> Every hour, Probity forecasts where SOL will close: five price bands, each
> with a probability. The brass line is the live Pyth price. The numbers come
> from three volatility models averaged together.

## 0:40 – 1:00 · Locked on-chain

*Screen: click "Inspect the account" → Solana Explorer.*

> The forecast is written to a Solana program 15 minutes before the close.
> There is no update instruction, so nobody can change it. Not even me.

## 1:00 – 1:25 · Settlement

*Screen: terminal with `tail engine/keeper.log`, then the "Every round" table.*

> After the close, the program settles the round. It reads Pyth and needs a
> second price source that agrees within half a percent. If they disagree,
> the round is marked disputed, and we show it.

## 1:25 – 1:50 · The score

*Screen: the Track record section.*

> Each round gets a Brier score, on-chain. Lower is better. After 29 rounds,
> Probity scores 0.269, against 0.290 for a fixed bell curve. An optional AI
> layer, Gemini, reads the news and adjusts the forecast. It scores 0.252.
>
> Probity: forecasts you can verify. Open source, live on Solana devnet.

---

## Checklist before recording

- [ ] `engine/keeper.log` shows a recent `resolved at` line.
- [ ] The app open at the top, browser zoom 110–125%.
- [ ] If the scoreboard shows a different number of rounds, read what is on screen.
- [ ] Time the take: under 2:50. The limit is strict.
