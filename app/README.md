# Probity web app

A static page that reads Probity's on-chain state from Solana devnet: the next
round's forecast (drawn as a price ladder with the live Pyth price), the
scoreboard, and every round with a link to its account in the explorer.

```bash
npm install
npm run dev      # local
npm run build    # static files in dist/
```

Byte layouts in `src/chain.ts` mirror `programs/probity/src/state.rs`.
