"""One loop that keeps Probity running: every hour, right after the close,
settle the round that just closed and publish the forecast for the next one.

    uv run python -m probity_engine.keeper
"""

import asyncio
import time

from solana.rpc.async_api import AsyncClient

from . import chain, publisher, resolver

WAKE_AFTER_CLOSE_SECS = 20  # give Pyth a few seconds to publish past the close


async def tick(client: AsyncClient) -> None:
    print(f"\n=== {time.strftime('%Y-%m-%d %H:%M:%S UTC', time.gmtime())} ===")
    try:
        await resolver.resolve_due(client)
    except Exception as e:
        print(f"resolver error: {e!r}")
    try:
        await publisher.publish_once(client, dry_run=False)
    except Exception as e:
        print(f"publisher error: {e!r}")


async def main() -> None:
    async with AsyncClient(chain.DEVNET_RPC) as client:
        while True:
            await tick(client)
            await publisher.sleep_until(publisher.next_hour(WAKE_AFTER_CLOSE_SECS))


if __name__ == "__main__":
    asyncio.run(main())
