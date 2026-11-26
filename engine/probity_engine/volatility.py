"""Volatility models. Each takes past prices and returns the expected
volatility (std. dev. of log returns) for the NEXT period."""

from math import log, sqrt

# RiskMetrics default: weight of the past variance vs. today's squared return.
DEFAULT_LAMBDA = 0.94


def log_returns(prices: list[float]) -> list[float]:
    """r_t = ln(P_t / P_{t-1}). Returns one fewer element than prices."""
    return [log(b / a) for a, b in zip(prices, prices[1:])]


def ewma_volatility(returns: list[float], lam: float = DEFAULT_LAMBDA) -> float:
    """Exponentially weighted volatility forecast for the next period.

    Recurrence (variance):
        var_t = lam * var_{t-1} + (1 - lam) * r_{t-1}^2

    Recent returns weigh more than old ones; lam close to 1 = slow to react,
    lam lower = reacts fast to shocks.

    Args:
        returns: log returns, oldest first.
        lam: decay factor, 0 < lam < 1.

    Returns:
        sqrt of the final variance (the forecast for the next period).
    """
    # TODO(you): implement the EWMA recurrence (5-10 lines).
    #  - Decide how to seed the first variance (first squared return? the
    #    sample variance of the first N returns?). The seed matters most when
    #    the history is short.
    #  - Validate inputs: empty list, lam outside (0, 1).
    raise NotImplementedError


def scale_to_horizon(sigma_per_period: float, periods: int) -> float:
    """Volatility grows with the square root of time (independent returns).
    E.g. hourly sigma -> daily sigma: scale_to_horizon(s, 24)."""
    return sigma_per_period * sqrt(periods)
