"""Build one forecast: band edges, base probabilities, AI-adjusted probabilities.

Why two volatilities:
- The band EDGES come from the long-run volatility (all history). They are a
  stable ruler: "a normal move" vs "a big move" for this asset.
- The PROBABILITIES come from short-run models (EWMA, GARCH, bootstrap; see
  ensemble.py), averaged. On a calm day the middle band gets more than 68%;
  on a turbulent day, less.
If both used the same sigma, every forecast would be 2.3/13.6/68.3/13.6/2.3%
and the scoreboard would measure nothing.
"""

from dataclasses import dataclass
from math import exp, sqrt
from statistics import pstdev

from . import ensemble
from .bands import EDGE_SIGMAS, to_basis_points
from .volatility import log_returns

PRICE_SCALE = 10**8  # on-chain integers with expo -8

# AI risk class -> volatility multiplier (0 = AI off).
AI_MULTIPLIERS = {0: 1.0, 1: 0.9, 2: 1.2, 3: 1.5}


@dataclass(frozen=True)
class Forecast:
    close_ts: int
    open_price: float
    sigma_short: float  # EWMA, for the horizon
    sigma_long: float  # long-run, for the horizon
    edges: list[float]
    probs_base: list[int]  # basis points, ensemble
    probs_adjusted: list[int]
    ai_class: int
    sigma_garch: float = 0.0  # GARCH(1,1), for the horizon
    models: dict | None = None  # per-model probabilities (bps), for audit

    def onchain_edges(self) -> list[int]:
        return [round(e * PRICE_SCALE) for e in self.edges]

    def onchain_open(self) -> int:
        return round(self.open_price * PRICE_SCALE)


def build_forecast(
    hourly_closes: list[float],
    open_price: float,
    now_ts: int,
    close_ts: int,
    ai_class: int = 0,
) -> Forecast:
    if close_ts <= now_ts:
        raise ValueError("close must be in the future")
    if ai_class not in AI_MULTIPLIERS:
        raise ValueError("ai_class must be 0..3")

    returns = log_returns(hourly_closes)
    hours = (close_ts - now_ts) / 3600
    sigma_long = pstdev(returns) * sqrt(hours)
    edges = [open_price * exp(k * sigma_long) for k in EDGE_SIGMAS]

    fitted = ensemble.fit(returns)
    base = ensemble.model_probabilities(open_price, hours, edges, fitted, seed=close_ts)
    if ai_class == 0:
        adjusted = base
    else:
        mult = AI_MULTIPLIERS[ai_class]
        adjusted = ensemble.model_probabilities(open_price, hours, edges, fitted, seed=close_ts, multiplier=mult)

    return Forecast(
        close_ts=close_ts,
        open_price=open_price,
        sigma_short=fitted.ewma * sqrt(hours),
        sigma_long=sigma_long,
        edges=edges,
        probs_base=to_basis_points(base["ensemble"]),
        probs_adjusted=to_basis_points(adjusted["ensemble"]),
        ai_class=ai_class,
        sigma_garch=fitted.garch * sqrt(hours),
        models={k: to_basis_points(v) for k, v in base.items() if k != "ensemble"},
    )


def next_close(now_ts: int, min_lead_secs: int, period_secs: int = 3600, margin_secs: int = 120) -> int:
    """First period boundary at least `min_lead_secs + margin` from now."""
    earliest = now_ts + min_lead_secs + margin_secs
    return -(-earliest // period_secs) * period_secs
