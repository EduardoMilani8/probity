# Status do projeto — onde paramos

Atualizado em 27/11/2026, 21:30 UTC (sexta, dia 1 do hackathon). Entrega: domingo, 29/11, horário no contador do painel do Dev3pack.

Especificação completa: [Probity — Especificação Técnica](https://claude.ai/artifact/EyTVXURE5CpBSwwb7jdQhG)

## O que já está pronto

| Parte | Situação | Onde |
|---|---|---|
| Matemática das faixas (log-normal, pontos-base, Brier) | Pronto, testado | `engine/probity_engine/bands.py` |
| Volatilidade EWMA (semente = média dos 20 primeiros retornos²) | Pronto, testado | `engine/probity_engine/volatility.py` |
| Programa Anchor: `initialize`, `add_asset`, `publish_forecast` | Pronto, testado | `programs/probity/src/instructions/` |
| Programa Anchor: `resolve` (Pyth + Switchboard se atualizado + preço atestado, mínimo 2 fontes, mediana, disputa, placar) | Pronto, no ar (upgrade 27/11) | `programs/probity/src/instructions/resolve.rs` |
| Leitura dos oráculos sem SDK (layout conferido em contas reais da devnet) | Pronto, testado | `programs/probity/src/oracles.rs` |
| Deploy na devnet + config inicializada + SOL cadastrado | Feito | ver endereços abaixo |
| Cliente Python on-chain (monta instruções à mão) | Pronto, testado | `engine/probity_engine/chain.py` |
| Montagem da previsão (bordas pela vol. longa, probabilidades pela EWMA) | Pronto, testado | `engine/probity_engine/forecast.py` |
| Publicador horário (`--dry-run`, único, `--loop`) | Pronto | `engine/probity_engine/publisher.py` |
| Resolvedor (preço atestado = mediana Binance/Coinbase/Kraken; disputa rodadas perdidas) | Pronto | `engine/probity_engine/resolver.py` |
| Keeper: a cada hora resolve a rodada que fechou e publica a próxima | **Rodando** em segundo plano | `engine/probity_engine/keeper.py`, log em `engine/keeper.log` |
| Ensemble: EWMA + GARCH(1,1) + bootstrap filtrado (semente = horário de fechamento) | Pronto, no ar | `engine/probity_engine/ensemble.py` |
| Camada de IA: manchetes (Cointelegraph, Decrypt) → Gemini (camada grátis; Claude também suportado) → classe de risco 1–3; sem chave = classe 0 | Pronta, **falta a chave** | `engine/probity_engine/ai.py` |
| Site: escada de preço com preço ao vivo, placar vs. curva de sino fixa, todas as rodadas | **No ar:** https://eduardomilani8.github.io/probity/ (deploy automático a cada push em `app/`) | `app/` |
| Roteiro do vídeo (2:30) | Pronto | `docs/DEMO.md` |

Testes: 26 em Rust (`cargo test`) e 29 em Python (`cd engine && uv run pytest`), todos passando.

## Endereços na devnet

| O quê | Endereço |
|---|---|
| Programa | `GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob` |
| Config | `3fKFB4hhw6niM56WJGvVhC1JbS3tLjtcxyKxPvfsyuR1` |
| Ativo SOL | `Ch4usE9pNKXXvxiJv9jzh2RvkY7p5PjM4aKBaXizmhpa` |
| Placar SOL | `HXE5UVw3t9PXKsXB8ENYEdu2xTRCEmu5fJtcc1nh6QgD` |
| Pyth SOL/USD | `7UVimffxr9ow1uXYxsr4LHAcV58mLzhmwaeKvJ1pjLiE` |
| Switchboard SOL/USD | `HXSrzJb8yiumcFpXTU2bBYptd1ZimUnwpqzzCQB2am19` |
| 1ª rodada (27/11 13:00 UTC) — disputada, perdeu a janela | `5z1vTqpWe9R7Tjm4i46m9jsqwhjSHSnEseuPZSMA7okv` |
| Rodada 27/11 19:00 UTC — disputada (máquina suspensa) | `7yVtgcVKFvtPj8rKYFkQUu83WVB4F3KzhxBwmLUMFny7` |
| Rodada 27/11 22:00 UTC — **1ª resolvida** a $71,8738, faixa do meio (53,6%); Pyth e corretoras a 0,3 bps | `3TBp83ab51fZhQALpf4pKNPXF6795WeYYJWhs3sAjNQJ` |
| Rodada 27/11 23:00 UTC — 1ª com o ensemble | `FE5w14CJcSVf8vwxTL7kNpFXnJ2DD8xnrPn4J6uk7EDd` |

Carteira de devnet (autoridade e upgrade authority): `6x41CHpcqZ8yPH6BfnwH1jyqC4YKiKZEmGGsTkr1qUeP`, chave em `~/.config/solana/id.json`. Saldo após o deploy: cerca de 3,7 SOL.

Configuração gravada no `initialize` (não há instrução para mudar): disputa acima de 50 bps entre fontes; previsão no mínimo 15 min antes do fechamento.

## Onde paramos

O ciclo fecha: o keeper roda em segundo plano (processo solto, sobrevive ao fechamento da sessão, mas não a um reboot).

**Atenção à suspensão do notebook:** com a máquina suspensa nada roda, e a rodada que fechar nesse período vira disputada. Foi o que aconteceu com a das 19:00 de 27/11. O keeper agora dorme pelo relógio real, tenta de novo em 1 min se algo falhar e roda sob `systemd-inhibit` (bloqueia a suspensão automática). **Fechar a tampa ainda suspende**, então deixe o notebook aberto e na tomada. A cada hora, 20 s depois do fechamento, ele resolve a rodada que fechou e publica a próxima.

**Mudança de fontes (27/11):** o Switchboard morreu na devnet. Os 5.092 feeds clássicos estão parados há mais de 80 dias e o host público do Crossbar não tem mais DNS. O `resolve` agora lê o Switchboard só quando o feed está atualizado (caso da mainnet) e pula quando não está. A segunda fonte na devnet é a mediana de Binance, Coinbase e Kraken, assinada pela autoridade. O programa exige pelo menos 2 fontes e disputa a rodada se a diferença para o Pyth passar de 0,5%. Isso está explicado no README.

Conferir se o keeper está vivo:

```bash
pgrep -af probity_engine.keeper
tail -30 engine/keeper.log
```

Religar (por exemplo depois de um reboot) ou parar:

```bash
engine/run_keeper.sh   # segura um bloqueio de suspensão enquanto roda
engine/stop_keeper.sh
```

## Próximos passos, em ordem

1. **Chave do Gemini** (grátis, aistudio.google.com) para a IA: criar `engine/.env` com `GEMINI_API_KEY=...` (arquivo fora do git). O keeper lê a cada hora, sem reiniciar.
2. Deixar o keeper rodando até domingo (notebook aberto, na tomada) para ter rodadas no placar.
3. Gravar o vídeo seguindo `docs/DEMO.md` e submeter no painel do Dev3pack (conferir valores das trilhas na aba Prizes).

## Para retomar

```bash
source ~/.zshrc                                       # Solana e Anchor no PATH
cd engine && uv run python -m probity_engine.chain status
uv run python -m probity_engine.publisher --dry-run
anchor build && cargo test                            # na raiz do repositório
```

Observações:
- Anchor 1.2.2 tem um bug no `#[derive(InitSpace)]` com aritmética em tamanho de array; use a constante `EDGES`.
- `solana-py` 0.42 só tem cliente assíncrono (`AsyncClient`).
- A API de histórico do Pyth (benchmarks) deu 404; o histórico vem da Binance.
- Pyright no editor reclama dos imports porque não usa o venv do `uv`; os testes rodam normalmente.
- Pendências do hackathon: conferir na aba Prizes do painel o valor de cada trilha extra.
