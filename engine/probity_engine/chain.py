"""Minimal client for the Probity program: builds instructions by hand
(Anchor discriminator + Borsh args) so the engine needs no IDL tooling.

CLI:
    uv run python -m probity_engine.chain setup     # initialize + register SOL
    uv run python -m probity_engine.chain status    # show config, asset, scoreboard
"""

import asyncio
import hashlib
import json
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

from solana.rpc.async_api import AsyncClient
from solana.rpc.commitment import Confirmed
from solders.instruction import AccountMeta, Instruction
from solders.keypair import Keypair
from solders.message import Message
from solders.pubkey import Pubkey
from solders.system_program import ID as SYSTEM_PROGRAM_ID
from solders.transaction import Transaction

PROGRAM_ID = Pubkey.from_string("GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob")
DEVNET_RPC = "https://api.devnet.solana.com"

# Oracle feeds on devnet for SOL/USD.
# Pyth sponsored PriceUpdateV2 (feed id ef0d8b6f…, kept fresh by Pyth).
PYTH_SOL_USD = Pubkey.from_string("7UVimffxr9ow1uXYxsr4LHAcV58mLzhmwaeKvJ1pjLiE")
# Switchboard On-Demand pull feed; must be cranked before each resolve.
SWITCHBOARD_SOL_USD = Pubkey.from_string("HXSrzJb8yiumcFpXTU2bBYptd1ZimUnwpqzzCQB2am19")

# Program settings written once by `initialize`.
MAX_DIVERGENCE_BPS = 50  # 0.5% between sources -> disputed
MIN_LEAD_SECS = 900  # publish at least 15 min before the close (hourly demo mode)

PRICE_EXPO = -8  # prices on-chain are integers scaled by 10^-8 (Pyth convention)


def discriminator(name: str) -> bytes:
    return hashlib.sha256(f"global:{name}".encode()).digest()[:8]


def pda(*seeds: bytes) -> Pubkey:
    return Pubkey.find_program_address(list(seeds), PROGRAM_ID)[0]


def config_pda() -> Pubkey:
    return pda(b"config")


def asset_pda(symbol: str) -> Pubkey:
    return pda(b"asset", symbol.encode())


def scoreboard_pda(asset: Pubkey) -> Pubkey:
    return pda(b"score", bytes(asset))


def round_pda(asset: Pubkey, close_ts: int) -> Pubkey:
    return pda(b"round", bytes(asset), struct.pack("<q", close_ts))


def _meta(key: Pubkey, signer: bool = False, writable: bool = False) -> AccountMeta:
    return AccountMeta(key, is_signer=signer, is_writable=writable)


def ix_initialize(authority: Pubkey) -> Instruction:
    data = discriminator("initialize") + struct.pack("<Hq", MAX_DIVERGENCE_BPS, MIN_LEAD_SECS)
    accounts = [
        _meta(authority, signer=True, writable=True),
        _meta(config_pda(), writable=True),
        _meta(SYSTEM_PROGRAM_ID),
    ]
    return Instruction(PROGRAM_ID, data, accounts)


def ix_add_asset(authority: Pubkey, symbol: str, pyth: Pubkey, switchboard: Pubkey) -> Instruction:
    sym = symbol.encode()
    data = discriminator("add_asset") + struct.pack("<I", len(sym)) + sym + bytes(pyth) + bytes(switchboard)
    asset = asset_pda(symbol)
    accounts = [
        _meta(authority, signer=True, writable=True),
        _meta(config_pda()),
        _meta(asset, writable=True),
        _meta(scoreboard_pda(asset), writable=True),
        _meta(SYSTEM_PROGRAM_ID),
    ]
    return Instruction(PROGRAM_ID, data, accounts)


def ix_publish_forecast(
    authority: Pubkey,
    symbol: str,
    close_ts: int,
    open_price: int,
    edges: list[int],
    probs_base: list[int],
    probs_adjusted: list[int],
    ai_class: int,
) -> Instruction:
    assert len(edges) == 4 and len(probs_base) == 5 and len(probs_adjusted) == 5
    data = (
        discriminator("publish_forecast")
        + struct.pack("<qQi", close_ts, open_price, PRICE_EXPO)
        + struct.pack("<4Q", *edges)
        + struct.pack("<5H", *probs_base)
        + struct.pack("<5H", *probs_adjusted)
        + struct.pack("<B", ai_class)
    )
    asset = asset_pda(symbol)
    accounts = [
        _meta(authority, signer=True, writable=True),
        _meta(config_pda()),
        _meta(asset),
        _meta(round_pda(asset, close_ts), writable=True),
        _meta(SYSTEM_PROGRAM_ID),
    ]
    return Instruction(PROGRAM_ID, data, accounts)


def ix_resolve(
    caller: Pubkey, symbol: str, close_ts: int, attested_price: int | None = None,
    pyth: Pubkey = PYTH_SOL_USD, switchboard: Pubkey = SWITCHBOARD_SOL_USD,
) -> Instruction:
    opt = b"\x00" if attested_price is None else b"\x01" + struct.pack("<Q", attested_price)
    asset = asset_pda(symbol)
    accounts = [
        _meta(caller, signer=True),
        _meta(config_pda()),
        _meta(asset),
        _meta(round_pda(asset, close_ts), writable=True),
        _meta(scoreboard_pda(asset), writable=True),
        _meta(pyth),
        _meta(switchboard),
    ]
    return Instruction(PROGRAM_ID, discriminator("resolve") + opt, accounts)


# Round account layout (programs/probity/src/state.rs), after the 8-byte discriminator.
ROUND_STATUS = ("open", "resolved", "disputed")


@dataclass(frozen=True)
class RoundInfo:
    key: Pubkey
    asset: Pubkey
    close_ts: int
    open_price: int
    edges: tuple[int, ...]
    probs_base: tuple[int, ...]
    probs_adjusted: tuple[int, ...]
    status: str
    final_price: int
    winning_band: int


def account_discriminator(name: str) -> bytes:
    return hashlib.sha256(f"account:{name}".encode()).digest()[:8]


def parse_round(key: Pubkey, data: bytes) -> RoundInfo:
    if data[:8] != account_discriminator("Round"):
        raise ValueError("not a Round account")
    asset = Pubkey.from_bytes(data[8:40])
    close_ts, _published, open_price, _expo = struct.unpack_from("<qqQi", data, 40)
    edges = struct.unpack_from("<4Q", data, 68)
    base = struct.unpack_from("<5H", data, 100)
    adjusted = struct.unpack_from("<5H", data, 110)
    _ai, status, final_price, band = struct.unpack_from("<BBQB", data, 120)
    return RoundInfo(key, asset, close_ts, open_price, edges, base, adjusted, ROUND_STATUS[status], final_price, band)


async def fetch_round(client: AsyncClient, key: Pubkey) -> RoundInfo | None:
    info = (await client.get_account_info(key)).value
    return None if info is None else parse_round(key, bytes(info.data))


def load_keypair(path: str = "~/.config/solana/id.json") -> Keypair:
    return Keypair.from_bytes(bytes(json.loads(Path(path).expanduser().read_text())))


async def send(client: AsyncClient, payer: Keypair, *ixs: Instruction) -> str:
    blockhash = (await client.get_latest_blockhash()).value.blockhash
    tx = Transaction([payer], Message.new_with_blockhash(list(ixs), payer.pubkey(), blockhash), blockhash)
    sig = (await client.send_transaction(tx)).value
    await client.confirm_transaction(sig, commitment=Confirmed)
    return str(sig)


async def _exists(client: AsyncClient, key: Pubkey) -> bool:
    return (await client.get_account_info(key)).value is not None


async def setup(client: AsyncClient, payer: Keypair) -> None:
    if await _exists(client, config_pda()):
        print("config already initialized:", config_pda())
    else:
        print("initialize:", await send(client, payer, ix_initialize(payer.pubkey())))
    if await _exists(client, asset_pda("SOL")):
        print("SOL already registered:", asset_pda("SOL"))
    else:
        ix = ix_add_asset(payer.pubkey(), "SOL", PYTH_SOL_USD, SWITCHBOARD_SOL_USD)
        print("add_asset SOL:", await send(client, payer, ix))


async def status(client: AsyncClient) -> None:
    asset = asset_pda("SOL")
    for name, key in [("config", config_pda()), ("asset SOL", asset), ("scoreboard SOL", scoreboard_pda(asset))]:
        info = (await client.get_account_info(key)).value
        print(f"{name:15} {key}  {'exists, ' + str(len(info.data)) + ' bytes' if info else 'missing'}")


async def main(cmd: str) -> None:
    async with AsyncClient(DEVNET_RPC) as client:
        if cmd == "setup":
            await setup(client, load_keypair())
        await status(client)


if __name__ == "__main__":
    asyncio.run(main(sys.argv[1] if len(sys.argv) > 1 else "status"))
