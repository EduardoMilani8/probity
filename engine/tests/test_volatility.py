import pytest

from probity_engine.volatility import ewma_volatility, log_returns, scale_to_horizon


def test_log_returns_length():
    assert len(log_returns([100, 101, 99, 102])) == 3


def test_ewma_constant_returns():
    # If every return has the same size, volatility equals that size
    assert ewma_volatility([0.02, -0.02, 0.02, -0.02] * 10) == pytest.approx(0.02, rel=1e-6)


def test_ewma_reacts_to_recent_shock():
    calm = [0.01, -0.01] * 20
    shocked = calm + [0.10]
    assert ewma_volatility(shocked) > ewma_volatility(calm)


def test_ewma_rejects_bad_input():
    with pytest.raises(ValueError):
        ewma_volatility([])
    with pytest.raises(ValueError):
        ewma_volatility([0.01, 0.02], lam=1.5)


def test_scale_to_horizon():
    assert scale_to_horizon(0.01, 24) == pytest.approx(0.01 * 24**0.5)
