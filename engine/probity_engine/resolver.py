"""Settle rounds after their close.

    uv run python -m probity_engine.resolver             # settle every round that is due
    uv run python -m probity_engine.resolver --dry-run   # show what would be sent

Sources the program accepts (it needs at least two):
  1. Pyth, read on-chain by the program itself.
  2. Switchboard, read on-chain when its pull feed is fresh (skipped otherwise).
  3. An exchange price attested by the authority: the median of Binance,
     Coinbase and Kraken spot, taken right after the close. The program checks
     it against Pyth and disputes the round if they differ by more than 0.5%.

A round left open past close + 10 min can only be marked disputed; this bot
does that too, so missed rounds don't stay open forever.
"""

import argparse
import asyncio
import json
import time
from pathlib import Path

from solana.rpc.async_api import AsyncClient

from . import chain, data
from .chain import RoundInfo

SYMBOL = "SOL"
PRICE_WINDOW_SECS = 300  # Pyth must be published in [close, close + 300]
RESOLVE_WINDOW_SECS = 600  # after this the program can only dispute
MIN_EXCHANGES = 2
POLL_SECS = 5
LOG_FILE = Path(__file__).resolve().parent.parent / "resolutions.jsonl"
ROUND_SIZE = 132  # bytes, discriminator included


async def all_rounds(client: AsyncClient) -> list[RoundInfo]:
    resp = await client.get_program_accounts(chain.PROGRAM_ID, encoding="base64", filters=[ROUND_SIZE])
    rounds = []
    for acc in resp.value:
        try:
            rounds.append(chain.parse_round(acc.pubkey, bytes(acc.account.data)))
        except ValueError:
            continue
    return sorted(rounds, key=lambda r: r.close_ts)


def attested_price() -> tuple[int, dict[str, float]]:
    """Median exchange price scaled to 1e-8, plus the raw quotes for the log."""
    quotes = data.exchange_prices()
    if len(quotes) < MIN_EXCHANGES:
        raise RuntimeError(f"only {len(quotes)} exchange(s) answered: {quotes}")
    return round(data.median(list(quotes.values())) * 10**-chain.PRICE_EXPO), quotes


async def wait_for_pyth_after(client: AsyncClient, close_ts: int) -> data.PythPrice:
    """The program wants a Pyth price published at or after the close."""
    while True:
        pyth = await data.pyth_price(client, chain.PYTH_SOL_USD)
        if pyth.publish_time >= close_ts:
            return pyth
        if time.time() > close_ts + PRICE_WINDOW_SECS:
            raise RuntimeError("Pyth did not publish inside the price window")
        await asyncio.sleep(POLL_SECS)


def band_name(band: int) -> str:
    return ["< e1", "e1-e2", "e2-e3", "e3-e4", "> e4"][band]


async def settle(client: AsyncClient, r: RoundInfo, dry_run: bool) -> None:
    now = int(time.time())
    when = time.strftime("%H:%M UTC", time.gmtime(r.close_ts))
    payer = chain.load_keypair()
    record: dict = {"round": str(r.key), "close_ts": r.close_ts}

    if now > r.close_ts + RESOLVE_WINDOW_SECS:
        print(f"round {when} missed its window -> marking disputed")
        ix = chain.ix_resolve(payer.pubkey(), SYMBOL, r.close_ts)
    else:
        pyth = await wait_for_pyth_after(client, r.close_ts)
        price, quotes = await asyncio.to_thread(attested_price)
        spread = abs(price / 1e8 - pyth.price) / pyth.price * 10_000
        print(f"round {when}: Pyth ${pyth.price:,.4f}  exchanges {quotes}  attested ${price / 1e8:,.4f}  ({spread:.1f} bps)")
        record.update(pyth=pyth.price, pyth_publish_time=pyth.publish_time, quotes=quotes, attested=price)
        ix = chain.ix_resolve(payer.pubkey(), SYMBOL, r.close_ts, price)

    if dry_run:
        print("dry run: not sent")
        return
    sig = await chain.send(client, payer, ix)
    after = await chain.fetch_round(client, r.key)
    if after.status == "resolved":
        print(f"  -> resolved at ${after.final_price / 1e8:,.4f}, band {band_name(after.winning_band)}")
    else:
        print(f"  -> {after.status}")
    print(f"  tx {sig}")
    record.update(tx=sig, status=after.status, final_price=after.final_price, winning_band=after.winning_band)
    with LOG_FILE.open("a") as log:
        log.write(json.dumps(record) + "\n")


async def resolve_due(client: AsyncClient, dry_run: bool = False) -> int:
    """Settle every open round whose close has passed. Returns how many were tried."""
    now = int(time.time())
    due = [r for r in await all_rounds(client) if r.status == "open" and r.close_ts <= now]
    failed = 0
    for r in due:
        try:
            await settle(client, r, dry_run)
        except Exception as e:  # one bad round must not block the others
            failed += 1
            print(f"round {r.key} failed: {e!r}")
    if failed:
        raise RuntimeError(f"{failed} of {len(due)} round(s) failed to settle")
    return len(due)


async def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--dry-run", action="store_true")
    args = p.parse_args()
    async with AsyncClient(chain.DEVNET_RPC) as client:
        if not await resolve_due(client, args.dry_run):
            print("no rounds due")


if __name__ == "__main__":
    asyncio.run(main())
