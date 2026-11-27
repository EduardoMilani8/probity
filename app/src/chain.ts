// Reads Probity straight from Solana devnet over JSON-RPC. No backend, no
// indexer: the page shows exactly what the program stored. Byte layouts mirror
// programs/probity/src/state.rs.
import bs58 from "bs58";

export const RPC = "https://api.devnet.solana.com";
export const PROGRAM_ID = "GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob";
export const SCOREBOARD = "HXE5UVw3t9PXKsXB8ENYEdu2xTRCEmu5fJtcc1nh6QgD";
export const PYTH_SOL_USD = "7UVimffxr9ow1uXYxsr4LHAcV58mLzhmwaeKvJ1pjLiE";

const ROUND_DISC = [87, 127, 165, 51, 73, 78, 116, 174];
const SCORE_DISC = [169, 90, 242, 177, 38, 55, 110, 101];
const PYTH_DISC = [34, 241, 35, 99, 157, 126, 244, 205];
const ROUND_SIZE = 132;
const PRICE = 1e8; // on-chain prices use expo -8
export const BPS = 10_000;

export type Status = "open" | "resolved" | "disputed";

export interface Round {
  address: string;
  closeTs: number;
  publishedAt: number;
  openPrice: number;
  edges: number[]; // 4 prices, ascending
  probsBase: number[]; // 5 basis-point values summing to 10,000
  probsAdjusted: number[];
  aiClass: number;
  status: Status;
  finalPrice: number;
  winningBand: number;
}

export interface Scoreboard {
  resolved: number;
  disputed: number;
  brierBaseSum: number; // in bps^2, i.e. Brier * 1e8
  brierAdjustedSum: number;
}

export interface PythPrice {
  price: number;
  publishTime: number;
}

async function rpc<T>(method: string, params: unknown[]): Promise<T> {
  const res = await fetch(RPC, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  if (!res.ok) throw new Error(`devnet RPC answered ${res.status}`);
  const body = await res.json();
  if (body.error) throw new Error(body.error.message);
  return body.result as T;
}

function decode(b64: string): DataView {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new DataView(bytes.buffer);
}

function hasDisc(v: DataView, disc: number[]): boolean {
  return disc.every((b, i) => v.getUint8(i) === b);
}

const u64 = (v: DataView, o: number) => Number(v.getBigUint64(o, true));
const i64 = (v: DataView, o: number) => Number(v.getBigInt64(o, true));

export function parseRound(address: string, v: DataView): Round {
  const edges = [0, 1, 2, 3].map((i) => u64(v, 68 + 8 * i) / PRICE);
  const probs = (o: number) => [0, 1, 2, 3, 4].map((i) => v.getUint16(o + 2 * i, true));
  return {
    address,
    closeTs: i64(v, 40),
    publishedAt: i64(v, 48),
    openPrice: u64(v, 56) / PRICE,
    edges,
    probsBase: probs(100),
    probsAdjusted: probs(110),
    aiClass: v.getUint8(120),
    status: (["open", "resolved", "disputed"] as const)[v.getUint8(121)],
    finalPrice: u64(v, 122) / PRICE,
    winningBand: v.getUint8(130),
  };
}

type AccountInfo = { data: [string, string] } | null;

export async function fetchRounds(): Promise<Round[]> {
  const accounts = await rpc<{ pubkey: string; account: { data: [string, string] } }[]>(
    "getProgramAccounts",
    [
      PROGRAM_ID,
      {
        encoding: "base64",
        filters: [{ dataSize: ROUND_SIZE }, { memcmp: { offset: 0, bytes: bs58.encode(Uint8Array.from(ROUND_DISC)) } }],
      },
    ],
  );
  return accounts
    .map((a) => parseRound(a.pubkey, decode(a.account.data[0])))
    .sort((a, b) => b.closeTs - a.closeTs);
}

export async function fetchScoreboard(): Promise<Scoreboard> {
  const info = await rpc<{ value: AccountInfo }>("getAccountInfo", [SCOREBOARD, { encoding: "base64" }]);
  if (!info.value) throw new Error("scoreboard account not found");
  const v = decode(info.value.data[0]);
  if (!hasDisc(v, SCORE_DISC)) throw new Error("not a Probity scoreboard");
  return {
    resolved: v.getUint32(40, true),
    disputed: v.getUint32(44, true),
    brierBaseSum: u64(v, 48),
    brierAdjustedSum: u64(v, 56),
  };
}

export async function fetchPyth(): Promise<PythPrice> {
  const info = await rpc<{ value: AccountInfo }>("getAccountInfo", [PYTH_SOL_USD, { encoding: "base64" }]);
  if (!info.value) throw new Error("Pyth account not found");
  const v = decode(info.value.data[0]);
  if (!hasDisc(v, PYTH_DISC)) throw new Error("not a Pyth price account");
  const msg = v.getUint8(40) === 1 ? 41 : 42;
  const price = i64(v, msg + 32);
  const expo = v.getInt32(msg + 48, true);
  return { price: price * 10 ** expo, publishTime: i64(v, msg + 52) };
}

/** Multi-class Brier score, 0 (perfect) to 2 (confidently wrong). */
export function brier(probsBps: number[], winner: number): number {
  return probsBps.reduce((s, p, i) => s + (p / BPS - (i === winner ? 1 : 0)) ** 2, 0);
}

/** A fixed bell curve with the same edges: what you'd say with no model at all. */
export const TEXTBOOK = [228, 1359, 6826, 1359, 228];

export const explorer = (address: string) => `https://explorer.solana.com/address/${address}?cluster=devnet`;
