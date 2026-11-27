import math
import random

import pytest

from probity_engine.bands import BPS_TOTAL
from probity_engine.data import PYTH_DISC, parse_pyth_account
from probity_engine.forecast import build_forecast, next_close


def walk(n: int, vol: float, seed: int = 1, start: float = 100.0) -> list[float]:
    rng = random.Random(seed)
    prices = [start]
    for _ in range(n):
        prices.append(prices[-1] * math.exp(rng.gauss(0, vol)))
    return prices


def test_probabilities_sum_and_edges_ordered():
    f = build_forecast(walk(500, 0.01), 100.0, now_ts=0, close_ts=3600)
    assert sum(f.probs_base) == BPS_TOTAL
    assert sum(f.probs_adjusted) == BPS_TOTAL
    assert f.edges == sorted(f.edges)
    assert f.onchain_edges() == sorted(f.onchain_edges())


def test_calm_recent_period_puts_more_weight_in_middle_band():
    # Long turbulent history, then a calm last stretch -> EWMA < long-run vol.
    turbulent = walk(400, 0.02)
    calm = [turbulent[-1] * p for p in walk(200, 0.004, seed=2, start=1.0)[1:]]
    prices = turbulent + calm
    f = build_forecast(prices, prices[-1], now_ts=0, close_ts=3600)
    assert f.sigma_short < f.sigma_long
    assert f.probs_base[2] > 6_827  # more than the textbook 68.27%


def test_ai_critical_widens_distribution():
    closes = walk(500, 0.01)
    f = build_forecast(closes, 100.0, now_ts=0, close_ts=3600, ai_class=3)
    assert f.probs_adjusted[2] < f.probs_base[2]
    off = build_forecast(closes, 100.0, now_ts=0, close_ts=3600, ai_class=0)
    assert off.probs_adjusted == off.probs_base


def test_longer_horizon_widens_edges():
    closes = walk(500, 0.01)
    one = build_forecast(closes, 100.0, now_ts=0, close_ts=3600)
    four = build_forecast(closes, 100.0, now_ts=0, close_ts=4 * 3600)
    assert four.edges[3] - four.edges[0] > one.edges[3] - one.edges[0]


def test_rejects_past_close():
    with pytest.raises(ValueError):
        build_forecast(walk(100, 0.01), 100.0, now_ts=10, close_ts=10)


def test_next_close_respects_lead_time():
    now = 1_800_000_000 + 1_234  # 20m34s past an hour boundary
    close = next_close(now, min_lead_secs=900)
    assert close % 3600 == 0
    assert close - now >= 900 + 120


def test_parse_pyth_account():
    import struct

    d = PYTH_DISC + bytes(32) + bytes([1]) + bytes(32) + struct.pack("<qQiq", 7_314_795_040, 0, -8, 1_795_781_764)
    d += bytes(32)
    p = parse_pyth_account(d)
    assert p.price == pytest.approx(73.1479504)
    assert p.publish_time == 1_795_781_764


def test_ensemble_models_each_sum_and_are_reproducible():
    closes = walk(800, 0.01)
    f1 = build_forecast(closes, 100.0, now_ts=0, close_ts=3600)
    f2 = build_forecast(closes, 100.0, now_ts=0, close_ts=3600)
    assert set(f1.models) == {"ewma", "garch", "bootstrap"}
    for probs in f1.models.values():
        assert sum(probs) == BPS_TOTAL
    assert f1.probs_base == f2.probs_base  # bootstrap seeded by close_ts
    assert f1.sigma_garch > 0


def test_bootstrap_sees_fat_tails():
    # Same variance as a Gaussian, but mostly calm with rare big jumps:
    # more mass near the center AND beyond 3 sigma than the log-normal gives.
    from probity_engine.bands import band_probabilities
    from probity_engine.ensemble import bootstrap_probabilities

    rng = random.Random(7)
    z = tuple(rng.gauss(0, 1) if rng.random() > 0.05 else rng.gauss(0, 4) for _ in range(5000))
    s = 0.01
    edges = [100 * math.exp(k * s) for k in (-3, -0.5, 0.5, 3)]
    boot = bootstrap_probabilities(100.0, s, 1.0, edges, z, seed=1)
    normal = band_probabilities(100.0, s, edges)
    assert boot[2] > normal[2]
    assert boot[0] + boot[4] > 2 * (normal[0] + normal[4])
