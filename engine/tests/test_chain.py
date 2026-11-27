import struct

from probity_engine.chain import (
    PROGRAM_ID,
    asset_pda,
    discriminator,
    ix_initialize,
    ix_publish_forecast,
    round_pda,
)
from solders.pubkey import Pubkey


def test_discriminator_is_8_bytes():
    assert len(discriminator("initialize")) == 8
    assert discriminator("initialize") != discriminator("add_asset")


def test_initialize_encoding():
    ix = ix_initialize(Pubkey.new_unique())
    assert ix.program_id == PROGRAM_ID
    assert ix.data[8:] == struct.pack("<Hq", 50, 900)


def test_publish_forecast_layout_matches_program_args():
    # ForecastArgs: i64 + u64 + i32 + 4*u64 + 5*u16 + 5*u16 + u8
    ix = ix_publish_forecast(
        Pubkey.new_unique(), "SOL", 1_800_000_000, 7_300_000_000,
        [1, 2, 3, 4], [2000] * 5, [2000] * 5, 0,
    )
    assert len(ix.data) == 8 + 8 + 8 + 4 + 32 + 10 + 10 + 1
    asset = asset_pda("SOL")
    assert ix.accounts[3].pubkey == round_pda(asset, 1_800_000_000)
