import pytest

from probity_engine.bands import (
    BPS_TOTAL,
    band_edges,
    band_probabilities,
    brier_score,
    to_basis_points,
)


def test_probabilities_sum_to_one():
    probs = band_probabilities(s0=180.0, sigma=0.04)
    assert len(probs) == 5
    assert sum(probs) == pytest.approx(1.0)


def test_middle_band_is_about_68_percent():
    # ±1σ in log space holds ~68% of a normal distribution
    probs = band_probabilities(s0=180.0, sigma=0.04)
    assert probs[2] == pytest.approx(0.68, abs=0.01)


def test_edges_are_increasing_and_straddle_open():
    edges = band_edges(180.0, 0.04)
    assert edges == sorted(edges)
    assert edges[1] < 180.0 < edges[2]


def test_basis_points_sum_exactly():
    for sigma in (0.01, 0.03, 0.07, 0.2):
        bps = to_basis_points(band_probabilities(100.0, sigma))
        assert sum(bps) == BPS_TOTAL
        assert all(b >= 0 for b in bps)


def test_brier_perfect_and_worst():
    assert brier_score([0, 0, 1, 0, 0], 2) == 0
    assert brier_score([1, 0, 0, 0, 0], 4) == 2


def test_rejects_bad_inputs():
    with pytest.raises(ValueError):
        band_probabilities(0, 0.04)
    with pytest.raises(ValueError):
        band_probabilities(100, 0)
