"""Turn a volatility estimate into probabilities for five price bands.

The close is modelled as log-normal around the opening price S0 with daily
volatility sigma (standard deviation of log returns):

    P(S_T < K) = Phi( (ln(K / S0) + sigma^2 / 2) / sigma )

The +sigma^2/2 term makes the expected price equal S0 (no drift assumed).
"""

from math import erf, exp, log, sqrt

# Band edges in units of sigma (log space). Five bands:
#   below -2σ | -2σ..-1σ | -1σ..+1σ | +1σ..+2σ | above +2σ
EDGE_SIGMAS = (-2.0, -1.0, 1.0, 2.0)

BPS_TOTAL = 10_000  # probabilities are stored on-chain as basis points


def normal_cdf(x: float) -> float:
    return 0.5 * (1.0 + erf(x / sqrt(2.0)))


def band_edges(s0: float, sigma: float) -> list[float]:
    """Price levels separating the five bands."""
    return [s0 * exp(k * sigma) for k in EDGE_SIGMAS]


def prob_below(k: float, s0: float, sigma: float) -> float:
    """Probability that the close ends below price k."""
    return normal_cdf((log(k / s0) + sigma**2 / 2.0) / sigma)


def band_probabilities(s0: float, sigma: float, edges: list[float] | None = None) -> list[float]:
    """Probability of closing inside each band. Always sums to 1."""
    if s0 <= 0 or sigma <= 0:
        raise ValueError("s0 and sigma must be positive")
    edges = edges if edges is not None else band_edges(s0, sigma)
    cdf = [0.0] + [prob_below(k, s0, sigma) for k in edges] + [1.0]
    return [cdf[i + 1] - cdf[i] for i in range(len(cdf) - 1)]


def to_basis_points(probs: list[float]) -> list[int]:
    """Round probabilities to integer basis points that sum to exactly 10,000.

    Uses the largest-remainder method, so the on-chain check
    `sum(probs) == 10_000` always passes.
    """
    raw = [p * BPS_TOTAL for p in probs]
    floors = [int(r) for r in raw]
    missing = BPS_TOTAL - sum(floors)
    by_remainder = sorted(range(len(raw)), key=lambda i: raw[i] - floors[i], reverse=True)
    for i in by_remainder[:missing]:
        floors[i] += 1
    return floors


def brier_score(probs: list[float], winning_band: int) -> float:
    """Multi-class Brier score: 0 is perfect, 2 is the worst possible."""
    return sum((p - (1.0 if i == winning_band else 0.0)) ** 2 for i, p in enumerate(probs))
