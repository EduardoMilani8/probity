"""One loop that keeps Probity running: every hour, right after the close,
settle the round that just closed and publish the forecast for the next one.

    uv run python -m probity_engine.keeper
"""

import asyncio
import time

from solana.rpc.async_api import AsyncClient

from . import chain, publisher, resolver

WAKE_AFTER_CLOSE_SECS = 20  # give Pyth a few seconds to publish past the close
RETRY_SECS = 60


async def tick(client: AsyncClient) -> bool:
    """One pass. Returns False if anything failed, so the loop retries soon."""
    print(f"\n=== {time.strftime('%Y-%m-%d %H:%M:%S UTC', time.gmtime())} ===")
    ok = True
    try:
        await resolver.resolve_due(client)
    except Exception as e:
        print(f"resolver error: {e!r}")
        ok = False
    try:
        await publisher.publish_once(client, dry_run=False)
    except Exception as e:
        print(f"publisher error: {e!r}")
        ok = False
    return ok


async def main() -> None:
    async with AsyncClient(chain.DEVNET_RPC) as client:
        while True:
            ok = await tick(client)
            # After a failure (e.g. network still down right after a resume),
            # retry in a minute instead of losing the whole hour.
            wake = publisher.next_hour(WAKE_AFTER_CLOSE_SECS)
            if not ok:
                wake = min(wake, time.time() + RETRY_SECS)
            await publisher.sleep_until(wake)


if __name__ == "__main__":
    asyncio.run(main())
