import { useEffect, useState } from "react";
import {
  BPS,
  PROGRAM_ID,
  TEXTBOOK,
  brier,
  explorer,
  fetchPyth,
  fetchRounds,
  fetchScoreboard,
  type PythPrice,
  type Round,
  type Scoreboard,
} from "./chain";

const REFRESH_MS = 30_000;

const usd = (n: number, digits = 2) =>
  n.toLocaleString("en-US", { style: "currency", currency: "USD", minimumFractionDigits: digits, maximumFractionDigits: digits });
const pct = (bps: number) => `${(bps / 100).toFixed(1)}%`;
const utc = (ts: number) =>
  new Date(ts * 1000).toLocaleString("en-GB", { timeZone: "UTC", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) + " UTC";

function relative(ts: number, now: number): string {
  const mins = Math.round((ts - now) / 60);
  if (Math.abs(mins) < 1) return "now";
  const span = Math.abs(mins) >= 90 ? `${Math.round(Math.abs(mins) / 60)} h` : `${Math.abs(mins)} min`;
  return mins > 0 ? `in ${span}` : `${span} ago`;
}

type Data = { rounds: Round[]; board: Scoreboard; pyth: PythPrice };

function useProbity() {
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () =>
      Promise.all([fetchRounds(), fetchScoreboard(), fetchPyth()])
        .then(([rounds, board, pyth]) => {
          if (!alive) return;
          setData({ rounds, board, pyth });
          setError(null);
        })
        .catch((e: Error) => alive && setError(e.message));
    load();
    const id = setInterval(load, REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);
  return { data, error };
}

/** Bands top to bottom (highest price first), with their price ranges. */
function bandsOf(r: Round) {
  const [e1, e2, e3, e4] = r.edges;
  return [
    { i: 4, label: `above ${usd(e4)}` },
    { i: 3, label: `${usd(e3)} – ${usd(e4)}` },
    { i: 2, label: `${usd(e2)} – ${usd(e3)}` },
    { i: 1, label: `${usd(e1)} – ${usd(e2)}` },
    { i: 0, label: `below ${usd(e1)}` },
  ];
}

/** Where a price sits on the ladder, 0 = top edge, 5 = bottom edge (rows are equal height). */
function ladderPosition(price: number, edges: number[]): number {
  const [e1, e2, e3, e4] = edges;
  const inner = e3 - e2;
  const rows: [number, number][] = [
    [e4 + inner, e4],
    [e4, e3],
    [e3, e2],
    [e2, e1],
    [e1, e1 - inner],
  ];
  for (let k = 0; k < rows.length; k++) {
    const [hi, lo] = rows[k];
    if (price >= lo || k === rows.length - 1) {
      return Math.min(5, Math.max(0, k + (hi - price) / (hi - lo)));
    }
  }
  return 5;
}

function Ladder({ round, pyth, now }: { round: Round; pyth: PythPrice; now: number }) {
  const settled = round.status !== "open";
  const marker = settled ? round.finalPrice : pyth.price;
  const showMarker = marker > 0;
  const max = Math.max(...round.probsBase);
  const aiDiffers = round.aiClass !== 0 && round.probsAdjusted.some((p, i) => p !== round.probsBase[i]);
  return (
    <figure className="ladder" aria-label={`Forecast for SOL at ${utc(round.closeTs)}`}>
      <div className="rows">
        {bandsOf(round).map(({ i, label }) => (
          <div key={i} className={`row ${settled && round.winningBand === i && round.status === "resolved" ? "hit" : ""}`}>
            <span className="range">{label}</span>
            <span className="track">
              <span className="bar" style={{ width: `${(round.probsBase[i] / max) * 100}%` }} />
              {aiDiffers && <span className="tick" style={{ left: `${(round.probsAdjusted[i] / max) * 100}%` }} />}
            </span>
            <span className="prob">{pct(round.probsBase[i])}</span>
          </div>
        ))}
        {showMarker && (
          <div className="marker" style={{ top: `${(ladderPosition(marker, round.edges) / 5) * 100}%` }}>
            <span>
              {settled ? "settled at" : "now"} {usd(marker, 3)}
            </span>
          </div>
        )}
      </div>
      <figcaption>
        {round.status === "open" ? (
          <>
            Closes {relative(round.closeTs, now)}, at {utc(round.closeTs)}. Opened at {usd(round.openPrice, 3)}.
          </>
        ) : round.status === "resolved" ? (
          <>Settled at {utc(round.closeTs)}.</>
        ) : (
          <>Disputed: the price sources disagreed or the settlement window passed.</>
        )}{" "}
        Written on-chain {relative(round.publishedAt, now)} and locked since.{" "}
        <a href={explorer(round.address)}>Inspect the account</a>
        {aiDiffers && <span className="ai-note"> Thin marks show the AI-adjusted forecast (risk class {round.aiClass}).</span>}
      </figcaption>
    </figure>
  );
}

function TrackRecord({ board, rounds }: { board: Scoreboard; rounds: Round[] }) {
  const resolved = rounds.filter((r) => r.status === "resolved");
  if (board.resolved === 0) {
    return (
      <p className="empty">
        No round has settled yet. Each hour the keeper settles the round that just closed, so the first score appears
        shortly after the next close.
      </p>
    );
  }
  const base = board.brierBaseSum / 1e8 / board.resolved;
  const adjusted = board.brierAdjustedSum / 1e8 / board.resolved;
  const textbook = resolved.reduce((s, r) => s + brier(TEXTBOOK, r.winningBand), 0) / Math.max(1, resolved.length);
  // The AI row only means something once the AI layer has run on a settled round.
  const aiUsed = resolved.some((r) => r.aiClass !== 0);
  const rows = [
    { name: "Probity forecast", value: base, note: "stored on-chain" },
    ...(aiUsed ? [{ name: "With the AI adjustment", value: adjusted, note: "stored on-chain" }] : []),
    { name: "Fixed bell curve", value: textbook, note: "baseline, computed here" },
  ];
  const worst = Math.max(...rows.map((r) => r.value), 0.01);
  return (
    <div className="record">
      <p className="lead">
        Average Brier score over {board.resolved} settled {board.resolved === 1 ? "round" : "rounds"}
        {board.disputed > 0 && ` (${board.disputed} disputed, not scored)`}. Lower is better: 0 is a perfect call, 2 is
        confidently wrong.
      </p>
      <dl>
        {rows.map((r) => (
          <div key={r.name} className="score">
            <dt>
              {r.name} <small>{r.note}</small>
            </dt>
            <dd>
              <span className="scorebar" style={{ width: `${(r.value / worst) * 100}%` }} />
              <b>{r.value.toFixed(3)}</b>
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function Rounds({ rounds }: { rounds: Round[] }) {
  return (
    <div className="table-wrap">
      <table>
        <thead>
          <tr>
            <th scope="col">Close</th>
            <th scope="col">Opened at</th>
            <th scope="col">Settled at</th>
            <th scope="col">Chance given to the outcome</th>
            <th scope="col">Brier</th>
            <th scope="col">Status</th>
          </tr>
        </thead>
        <tbody>
          {rounds.slice(0, 48).map((r) => (
            <tr key={r.address}>
              <td>
                <a href={explorer(r.address)}>{utc(r.closeTs)}</a>
              </td>
              <td>{usd(r.openPrice, 3)}</td>
              <td>{r.status === "resolved" ? usd(r.finalPrice, 3) : "—"}</td>
              <td>{r.status === "resolved" ? pct(r.probsBase[r.winningBand]) : "—"}</td>
              <td>{r.status === "resolved" ? brier(r.probsBase, r.winningBand).toFixed(3) : "—"}</td>
              <td>
                <span className={`status ${r.status}`}>{r.status}</span>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default function App() {
  const { data, error } = useProbity();
  const [now, setNow] = useState(() => Date.now() / 1000);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now() / 1000), 15_000);
    return () => clearInterval(id);
  }, []);

  const hero = data && (data.rounds.filter((r) => r.status === "open" && r.closeTs > now).at(-1) ?? data.rounds[0]);

  return (
    <main>
      <header>
        <h1>Probity</h1>
        <p>
          Hourly SOL forecasts written to Solana before the close, settled against independent price sources after it.
          Nothing here can be edited after the fact.
        </p>
      </header>

      {error && <p className="error">Could not read devnet: {error}. Retrying every 30 seconds.</p>}
      {!data && !error && <p className="loading">Reading the program accounts on devnet…</p>}

      {data && hero && (
        <>
          <section className="hero">
            <h2>
              Where SOL closes at <time>{utc(hero.closeTs)}</time>
            </h2>
            <Ladder round={hero} pyth={data.pyth} now={now} />
          </section>

          <section>
            <h2>Track record</h2>
            <TrackRecord board={data.board} rounds={data.rounds} />
          </section>

          <section>
            <h2>Every round</h2>
            <Rounds rounds={data.rounds} />
          </section>

          <section className="how">
            <h2>How a round settles</h2>
            <p>
              The forecast is written at least 15 minutes before the close and cannot be changed. Within 10 minutes after
              the close, anyone can call <code>resolve</code>: the program reads Pyth on-chain, uses Switchboard when its
              feed is fresh, and accepts an exchange price attested by the operator. It needs two sources that agree
              within 0.5%. Otherwise the round is marked disputed and left out of the score.
            </p>
            <p>
              Program <a href={explorer(PROGRAM_ID)}>{PROGRAM_ID}</a> on Solana devnet.
            </p>
          </section>
        </>
      )}
      <footer>
        Probabilities in basis points sum to exactly {BPS.toLocaleString("en-US")}. Data refreshes every 30 seconds
        from devnet.
      </footer>
    </main>
  );
}
