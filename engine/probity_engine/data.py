"""Market data: hourly history (Binance public API) and the live Pyth price
read straight from its on-chain account (the same account `resolve` uses)."""

import base64
import json
import struct
import time
import urllib.request
from dataclasses import dataclass

BINANCE_KLINES = "https://api.binance.com/api/v3/klines"
HOUR_MS = 3_600_000

PYTH_DISC = bytes([34, 241, 35, 99, 157, 126, 244, 205])


def _get_json(url: str):
    req = urllib.request.Request(url, headers={"User-Agent": "probity-engine"})
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.load(resp)


def hourly_closes(symbol: str = "SOLUSDT", hours: int = 2160) -> list[float]:
    """Last `hours` hourly close prices, oldest first. Only closed candles."""
    end = (int(time.time() * 1000) // HOUR_MS) * HOUR_MS - 1  # end of last closed hour
    closes: list[tuple[int, float]] = []
    while len(closes) < hours:
        limit = min(1000, hours - len(closes))
        url = f"{BINANCE_KLINES}?symbol={symbol}&interval=1h&limit={limit}&endTime={end}"
        batch = _get_json(url)
        if not batch:
            break
        closes = [(k[0], float(k[4])) for k in batch] + closes
        end = batch[0][0] - 1
    return [c for _, c in sorted(closes)][-hours:]


@dataclass(frozen=True)
class PythPrice:
    price: float
    publish_time: int


def parse_pyth_account(data: bytes) -> PythPrice:
    """Same layout as programs/probity/src/oracles.rs::parse_pyth."""
    if data[:8] != PYTH_DISC:
        raise ValueError("not a Pyth PriceUpdateV2 account")
    msg = 41 if data[40] == 1 else 42
    price, _conf, expo, publish_time = struct.unpack_from("<qQiq", data, msg + 32)
    return PythPrice(price * 10.0**expo, publish_time)


async def pyth_price(client, account) -> PythPrice:
    info = (await client.get_account_info(account)).value
    if info is None:
        raise RuntimeError(f"Pyth account {account} not found")
    data = info.data if isinstance(info.data, bytes) else base64.b64decode(info.data[0])
    return parse_pyth_account(bytes(data))


# Spot prices for the attested second source. USDT is treated as USD; a depeg
# big enough to matter would push the spread past the dispute limit anyway.
EXCHANGES = {
    "binance": ("https://api.binance.com/api/v3/ticker/price?symbol=SOLUSDT", lambda j: j["price"]),
    "coinbase": ("https://api.coinbase.com/v2/prices/SOL-USD/spot", lambda j: j["data"]["amount"]),
    "kraken": ("https://api.kraken.com/0/public/Ticker?pair=SOLUSD", lambda j: next(iter(j["result"].values()))["c"][0]),
}


def median(values: list[float]) -> float:
    s = sorted(values)
    mid = len(s) // 2
    return s[mid] if len(s) % 2 else (s[mid - 1] + s[mid]) / 2


def exchange_prices() -> dict[str, float]:
    """Current SOL spot price per exchange; exchanges that fail are left out."""
    prices = {}
    for name, (url, pick) in EXCHANGES.items():
        try:
            p = float(pick(_get_json(url)))
        except Exception:
            continue
        if p > 0:
            prices[name] = p
    return prices
