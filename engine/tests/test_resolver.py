import struct

from solders.pubkey import Pubkey

from probity_engine import chain
from probity_engine.data import median


def test_ix_resolve_encodes_option():
    caller = Pubkey.new_unique()
    none = chain.ix_resolve(caller, "SOL", 1_800_000_000)
    assert bytes(none.data) == chain.discriminator("resolve") + b"\x00"
    some = chain.ix_resolve(caller, "SOL", 1_800_000_000, 7_172_000_000)
    assert bytes(some.data) == chain.discriminator("resolve") + b"\x01" + struct.pack("<Q", 7_172_000_000)
    # caller, config, asset, round (mut), scoreboard (mut), pyth, switchboard
    assert [m.is_writable for m in some.accounts] == [False, False, False, True, True, False, False]
    assert some.accounts[3].pubkey == chain.round_pda(chain.asset_pda("SOL"), 1_800_000_000)


def test_parse_round_matches_state_layout():
    asset = Pubkey.new_unique()
    raw = (
        chain.account_discriminator("Round")
        + bytes(asset)
        + struct.pack("<qqQi", 1_800_000_000, 1_799_996_000, 7_200_000_000, -8)
        + struct.pack("<4Q", 1, 2, 3, 4)
        + struct.pack("<5H", 200, 1400, 6800, 1400, 200)
        + struct.pack("<5H", 300, 1500, 6400, 1500, 300)
        + struct.pack("<BBQBB", 2, 1, 7_190_000_000, 2, 255)
    )
    assert len(raw) == 132
    r = chain.parse_round(Pubkey.new_unique(), raw)
    assert (r.asset, r.close_ts, r.open_price) == (asset, 1_800_000_000, 7_200_000_000)
    assert r.edges == (1, 2, 3, 4)
    assert r.probs_adjusted[2] == 6400
    assert (r.status, r.final_price, r.winning_band) == ("resolved", 7_190_000_000, 2)


def test_median():
    assert median([3.0, 1.0, 2.0]) == 2.0
    assert median([1.0, 4.0]) == 2.5
