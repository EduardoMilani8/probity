# Status do projeto — onde paramos

Atualizado em 27/11/2026 (sexta, dia 1 do hackathon). Entrega: domingo, 29/11, horário no contador do painel do Dev3pack.

Especificação completa: [Probity — Especificação Técnica](https://claude.ai/artifact/EyTVXURE5CpBSwwb7jdQhG)

## O que já está pronto

| Parte | Situação | Onde |
|---|---|---|
| Matemática das faixas (log-normal, pontos-base, Brier) | Pronto, testado | `engine/probity_engine/bands.py` |
| Volatilidade EWMA (semente = média dos 20 primeiros retornos²) | Pronto, testado | `engine/probity_engine/volatility.py` |
| Programa Anchor: `initialize`, `add_asset`, `publish_forecast` | Pronto, testado | `programs/probity/src/instructions/` |
| Programa Anchor: `resolve` (Pyth + Switchboard + DEX opcional, mediana, disputa, placar) | Pronto, testado | `programs/probity/src/instructions/resolve.rs` |
| Leitura dos oráculos sem SDK (layout conferido em contas reais da devnet) | Pronto, testado | `programs/probity/src/oracles.rs` |
| Deploy na devnet + config inicializada + SOL cadastrado | Feito | ver endereços abaixo |
| Cliente Python on-chain (monta instruções à mão) | Pronto, testado | `engine/probity_engine/chain.py` |
| Montagem da previsão (bordas pela vol. longa, probabilidades pela EWMA) | Pronto, testado | `engine/probity_engine/forecast.py` |
| Publicador horário (`--dry-run`, único, `--loop`) | Pronto; 1ª previsão publicada | `engine/probity_engine/publisher.py` |

Testes: 23 em Rust (`cargo test`) e 21 em Python (`cd engine && uv run pytest`), todos passando.

## Endereços na devnet

| O quê | Endereço |
|---|---|
| Programa | `GwMJ3wXrmUSmcg3rKdkNPXJ1DCcxpn2Z1Uqp9ZAvEnob` |
| Config | `3fKFB4hhw6niM56WJGvVhC1JbS3tLjtcxyKxPvfsyuR1` |
| Ativo SOL | `Ch4usE9pNKXXvxiJv9jzh2RvkY7p5PjM4aKBaXizmhpa` |
| Placar SOL | `HXE5UVw3t9PXKsXB8ENYEdu2xTRCEmu5fJtcc1nh6QgD` |
| Pyth SOL/USD | `7UVimffxr9ow1uXYxsr4LHAcV58mLzhmwaeKvJ1pjLiE` |
| Switchboard SOL/USD | `HXSrzJb8yiumcFpXTU2bBYptd1ZimUnwpqzzCQB2am19` |
| 1ª rodada (fecha 27/11 13:00 UTC) | `5z1vTqpWe9R7Tjm4i46m9jsqwhjSHSnEseuPZSMA7okv` |

Carteira de devnet (autoridade e upgrade authority): `6x41CHpcqZ8yPH6BfnwH1jyqC4YKiKZEmGGsTkr1qUeP`, chave em `~/.config/solana/id.json`. Saldo após o deploy: cerca de 3,7 SOL.

Configuração gravada no `initialize` (não há instrução para mudar): disputa acima de 50 bps entre fontes; previsão no mínimo 15 min antes do fechamento.

## Onde paramos

O ciclo ainda não fecha: **não existe o resolvedor**. A 1ª rodada vai ficar aberta; se alguém chamar `resolve` depois de 13:10 UTC, ela vira "em disputa" (regra dos 10 min).

O publicador em `--loop` não está rodando; precisa de um terminal aberto.

## Próximos passos, em ordem

1. **Bot resolvedor** (`engine/probity_engine/resolver.py`):
   - Buscar a instrução de atualização do Switchboard pela API Crossbar (`GET /updates/solana/devnet/<feed>?payer=<carteira>`). O feed está parado há ~88 dias (modelo pull), então sem isso o `resolve` falha com preço antigo.
   - Enviar a atualização e o `resolve` na mesma transação, logo depois do fechamento (janela de 5 min para o preço do Pyth, 10 min no total).
   - Montar `ix_resolve` em `chain.py` (args: `Option<u64>` do preço DEX).
2. Ligar o publicador e o resolvedor em loop desde já, para o placar ter ~40 rodadas até domingo.
3. GARCH + bootstrap + ensemble no motor (biblioteca `arch`).
4. Camada de IA (classe do dia a partir das notícias; trilhas Agentic e talvez Firecrawl).
5. Front-end Next.js: previsão de hoje, placar, auditoria de rodada.
6. Vídeo da demo (menos de 3 min, sem exceção) e submissão.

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
- Pendências do hackathon: conferir na aba Prizes do painel o valor de cada trilha extra.
