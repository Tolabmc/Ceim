# Ceim

Repository for our Evolutionary Algorithms project, including our code, research journal and report.
Céim is an investigation into evolving an algorithm to master the card game of 25 / 45. Inspired by our own personal passion for the game and curiosity into the intricacies of perfect strategy.

## Contributors

| Name | Student ID |
| --- | --- |
| Frederick Sheppard | 23361433 |
| Tóla Bowen MacCurtáin | 23383372 |

## Project layout

| Path | Contents |
| --- | --- |
| `docs/ruleset.md` | The exact rules the engine implements, including deviations from pagat |
| `src/engine` | Seeded, deterministic 45 engine: cards, legal moves and reneging, robbing, scoring |
| `src/agents` | Hand-written players: random, greedy, expert (card tracking), highest (test only) |
| `src/gp` | Card-scoring expression trees: features, evaluation, initialisation, crossover, mutation |
| `src/evo` | Case definitions, selection methods, down-sampling and the hand-budgeted evolutionary loop |
| `src/eval.rs` | Duplicate-deal evaluation (every deal played from every seat) |
| `src/stats.rs`, `src/analyze.rs` | Kruskal-Wallis, Mann-Whitney U with Holm correction, Vargha-Delaney A12 |
| `experiments/` | Experiment configs (`generate.sh` writes `smoke`, `light` and `full` from `arms.toml.part`) |
| `analysis/plots.py` | Figures and a scipy cross-check of the Rust statistics |

## Usage

Requires Rust (edition 2024) and, for figures, [uv](https://docs.astral.sh/uv/).

```sh
cargo test --release                              # rules, GP, selection and stats tests
cargo run --release -- bench                      # engine throughput
cargo run --release -- play --seed 7              # trace one hand
cargo run --release -- gauntlet                   # hand-written players against each other
cargo run --release -- run experiments/light.toml # writes results/light/
cargo run --release -- analyze results/light      # statistics table + results/light/stats.csv
uv run analysis/plots.py results/light            # figures in results/light/
```

`run` accepts `--only <arm substring>` and `--seeds <n>`.

## Study design

Each training case is a fixed deal played against deterministic opponents, so a case's outcome
depends only on the evolved program. Arms combine a **case definition** with a **selection
method**, and every arm gets the same budget of simulated hands (not generations).

| ID | Case definition |
| --- | --- |
| A1 | Atomic: one deal from one seat |
| A2 | Duplicate: one deal from all four seats |
| A3 | Cluster: deals grouped by seat, trump count and holding a top-three trump |
| A4 | Split: the points from one trick of one deal |

| ID | Selection |
| --- | --- |
| B1 | Tournament on mean score |
| B2 | Down-sampled tournament |
| B3 | Lexicase |
| B4 | Automatic epsilon-lexicase |
| B5 | Randomly down-sampled lexicase |
| B6 | Informed down-sampled lexicase |

Stochastic-opponent arms (`-noisy`) reseed the random opponent on every evaluation, turning the
cases back into noisy measurements. Champions are scored on held-out deals against three copies of
each hand-written player and against the training mix.

## Roadmap

Implemented now: everything above. Deferred, in rough priority order:

- ISMCTS search opponent for the test gauntlet (or rules-checked interop with an existing engine).
- Plexicase selection.
- Cases built from (deal, opponent) pairs with a pool of past champions (coevolution).
- Rule-variant ablations (the `Rules` flags exist; the experiments do not), the jink rule, and
  robbing as an evolved decision.
- A typed decision-tree representation and a playable UI.
- Full-scale runs (`experiments/full.toml`: 30 seeds, larger populations and held-out sets).
