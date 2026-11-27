"""Publish forecasts to devnet.

    uv run python -m probity_engine.publisher --dry-run   # compute, print, don't send
    uv run python -m probity_engine.publisher             # publish one forecast
    uv run python -m probity_engine.publisher --loop      # publish every hour
"""

import argparse
import asyncio
import json
import time
from pathlib import Path

from solana.rpc.async_api import AsyncClient

from . import ai, chain, data
from .forecast import Forecast, build_forecast, next_close

SYMBOL = "SOL"
BINANCE_SYMBOL = "SOLUSDT"
MAX_PYTH_AGE_SECS = 120
LOG_FILE = Path(__file__).resolve().parent.parent / "forecasts.jsonl"


def describe(f: Forecast) -> str:
    names = ["< e1", "e1-e2", "e2-e3", "e3-e4", "> e4"]
    lines = [
        f"close {time.strftime('%Y-%m-%d %H:%M UTC', time.gmtime(f.close_ts))}  open ${f.open_price:,.4f}",
        f"sigma ewma {f.sigma_short:.4%}  garch {f.sigma_garch:.4%}  long {f.sigma_long:.4%}  ai_class {f.ai_class}",
        "edges " + "  ".join(f"${e:,.2f}" for e in f.edges),
    ]
    models = f.models or {}
    header = "  band    " + "".join(f"{k:>10}" for k in models) + "  ensemble  adjusted"
    lines.append(header)
    for i, (n, b, a) in enumerate(zip(names, f.probs_base, f.probs_adjusted)):
        per = "".join(f"{v[i] / 100:9.2f}%" for v in models.values())
        lines.append(f"  {n:6}  {per}  {b / 100:7.2f}%  {a / 100:7.2f}%")
    return "\n".join(lines)


async def publish_once(client: AsyncClient, dry_run: bool, use_ai: bool = True) -> None:
    now = int(time.time())
    close_ts = next_close(now, chain.MIN_LEAD_SECS)
    round_key = chain.round_pda(chain.asset_pda(SYMBOL), close_ts)
    if (await client.get_account_info(round_key)).value is not None:
        print(f"round for {close_ts} already published: {round_key}")
        return

    pyth = await data.pyth_price(client, chain.PYTH_SOL_USD)
    if now - pyth.publish_time > MAX_PYTH_AGE_SECS:
        raise RuntimeError(f"Pyth price is {now - pyth.publish_time}s old, refusing to publish")

    closes = await asyncio.to_thread(data.hourly_closes, BINANCE_SYMBOL)
    assessment = await asyncio.to_thread(ai.assess) if use_ai else ai.Assessment(0, "disabled with --no-ai")
    f = build_forecast(closes, pyth.price, now, close_ts, assessment.risk_class)
    print(describe(f))
    print(f"AI class {assessment.risk_class}: {assessment.reason}")
    if dry_run:
        print("dry run: not sent")
        return

    payer = chain.load_keypair()
    ix = chain.ix_publish_forecast(
        payer.pubkey(), SYMBOL, f.close_ts, f.onchain_open(), f.onchain_edges(),
        f.probs_base, f.probs_adjusted, f.ai_class,
    )
    sig = await chain.send(client, payer, ix)
    print(f"published round {round_key}\n  tx {sig}")
    with LOG_FILE.open("a") as log:
        record = {"round": str(round_key), "tx": sig, "published_at": now, **f.__dict__}
        record["ai"] = assessment.__dict__
        log.write(json.dumps(record) + "\n")


async def sleep_until(wall_ts: float) -> None:
    """Sleep until a wall-clock time. asyncio.sleep runs on the monotonic clock,
    which stops while the machine is suspended, so sleep in short steps and
    re-check the real time after each one."""
    while (left := wall_ts - time.time()) > 0:
        await asyncio.sleep(min(left, 30))


def next_hour(offset_secs: float) -> float:
    return time.time() - time.time() % 3600 + 3600 + offset_secs


async def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--dry-run", action="store_true")
    p.add_argument("--loop", action="store_true", help="publish every hour")
    p.add_argument("--no-ai", action="store_true", help="skip the AI risk class (class 0)")
    args = p.parse_args()

    async with AsyncClient(chain.DEVNET_RPC) as client:
        while True:
            try:
                await publish_once(client, args.dry_run, use_ai=not args.no_ai)
            except Exception as e:  # keep the loop alive through RPC/API hiccups
                if not args.loop:
                    raise
                print(f"error: {e!r}, retrying next cycle")
            if not args.loop:
                return
            await sleep_until(next_hour(60))  # 1 minute after the next hour


if __name__ == "__main__":
    asyncio.run(main())
