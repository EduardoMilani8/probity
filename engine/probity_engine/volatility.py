"""Volatility models. Each takes past prices and returns the expected
volatility (std. dev. of log returns) for the NEXT period."""

from math import log, sqrt

# RiskMetrics default: weight of the past variance vs. today's squared return.
DEFAULT_LAMBDA = 0.94

# Number of initial returns averaged to seed the EWMA variance.
SEED_WINDOW = 20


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
    if not returns:
        raise ValueError("need at least one return")
    if not 0 < lam < 1:
        raise ValueError("lam must be in (0, 1)")

    # Seed with the mean squared return of the first SEED_WINDOW returns
    # (zero-mean assumption, standard for short-horizon returns). More stable
    # than a single squared return when the first period was unusual.
    seed = returns[:SEED_WINDOW]
    var = sum(r * r for r in seed) / len(seed)
    for r in returns[SEED_WINDOW:]:
        var = lam * var + (1 - lam) * r * r
    return sqrt(var)


def scale_to_horizon(sigma_per_period: float, periods: int) -> float:
    """Volatility grows with the square root of time (independent returns).
    E.g. hourly sigma -> daily sigma: scale_to_horizon(s, 24)."""
    return sigma_per_period * sqrt(periods)


def ewma_path(returns: list[float], lam: float = DEFAULT_LAMBDA) -> list[float]:
    """EWMA sigma forecast in force BEFORE each return, same seed as
    `ewma_volatility`. Used to standardize past returns (z = r / sigma)."""
    if not returns:
        raise ValueError("need at least one return")
    seed = returns[:SEED_WINDOW]
    var = sum(r * r for r in seed) / len(seed)
    path = []
    for r in returns:
        path.append(sqrt(var))
        var = lam * var + (1 - lam) * r * r
    return path


def garch_volatility(returns: list[float]) -> float:
    """GARCH(1,1) one-step-ahead sigma, zero mean, normal errors.

    var_t = omega + alpha * r_{t-1}^2 + beta * var_{t-1}

    Unlike EWMA (which is GARCH with omega = 0 and alpha + beta = 1), the
    variance is pulled back toward its long-run level omega / (1 - alpha - beta),
    so a shock fades instead of persisting forever. Falls back to EWMA if the
    optimizer fails to converge.
    """
    from arch import arch_model  # heavy import, only when used

    scaled = [r * 100 for r in returns]  # arch's optimizer prefers percent returns
    try:
        res = arch_model(scaled, mean="Zero", vol="GARCH", p=1, q=1, dist="normal", rescale=False).fit(disp="off")
        if res.convergence_flag != 0:
            raise RuntimeError("GARCH did not converge")
        var = float(res.forecast(horizon=1, reindex=False).variance.values[-1, 0])
        return sqrt(var) / 100
    except Exception:
        return ewma_volatility(returns)
