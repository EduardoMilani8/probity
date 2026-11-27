"""Three models of the same question -> one probability per band.

1. EWMA + log-normal: fast-reacting volatility, Gaussian shape.
2. GARCH(1,1) + log-normal: volatility mean-reverts toward its long-run level.
3. Filtered historical simulation (bootstrap): past returns are divided by the
   volatility of their own time (z = r / sigma_then), resampled, and multiplied
   by today's volatility. Keeps the real fat tails and skew of the asset, which
   the log-normal misses.

The ensemble is the plain average: each model fails in different conditions,
and averaging probabilities can only lower the expected Brier score relative to
the average model (Brier is convex).
"""

from dataclasses import dataclass
from math import sqrt

import numpy as np

from .bands import band_probabilities
from .volatility import ewma_path, ewma_volatility, garch_volatility

BOOTSTRAP_PATHS = 20_000


@dataclass(frozen=True)
class ModelSigmas:
    """Per-hour volatility from each model."""

    ewma: float
    garch: float
    z: tuple[float, ...]  # standardized historical shocks for the bootstrap


def fit(returns: list[float]) -> ModelSigmas:
    path = ewma_path(returns)
    z = tuple(r / s for r, s in zip(returns, path) if s > 0)
    return ModelSigmas(ewma=ewma_volatility(returns), garch=garch_volatility(returns), z=z)


def bootstrap_probabilities(
    open_price: float, sigma_hour: float, hours: float, edges: list[float], z: tuple[float, ...], seed: int
) -> list[float]:
    """Simulate the log return to the close by summing ceil(hours) resampled
    shocks, each scaled so the total variance matches sigma_hour^2 * hours.
    The seed is the round's close time, so anyone can rerun it and get the
    same numbers."""
    rng = np.random.default_rng(seed)
    steps = max(1, int(np.ceil(hours)))
    shocks = np.asarray(z)
    shocks = shocks / shocks.std()  # unit variance, keep the shape
    draws = rng.choice(shocks, size=(BOOTSTRAP_PATHS, steps)).sum(axis=1)
    sigma = sigma_hour * sqrt(hours / steps)
    log_ret = draws * sigma - 0.5 * sigma * sigma * steps  # martingale, like the log-normal
    log_edges = np.log(np.asarray(edges) / open_price)
    counts = np.bincount(np.searchsorted(log_edges, log_ret, side="right"), minlength=len(edges) + 1)
    return list(counts / BOOTSTRAP_PATHS)


def model_probabilities(
    open_price: float, hours: float, edges: list[float], m: ModelSigmas, seed: int, multiplier: float = 1.0
) -> dict[str, list[float]]:
    h = sqrt(hours)
    out = {
        "ewma": band_probabilities(open_price, m.ewma * h * multiplier, edges),
        "garch": band_probabilities(open_price, m.garch * h * multiplier, edges),
        "bootstrap": bootstrap_probabilities(open_price, m.ewma * multiplier, hours, edges, m.z, seed),
    }
    out["ensemble"] = [sum(v) / 3 for v in zip(out["ewma"], out["garch"], out["bootstrap"])]
    return out
