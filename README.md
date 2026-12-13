# Céim

Céim uses genetic programming (GP) to evolve players for **25 / 45**, an Irish trick-taking card game.
The engine, the GP system and the experiments are written in Rust. The analysis scripts are in Python.

The research question is about **parent selection when fitness is noisy**. A player's fitness is its
average score over a sample of card deals, so two players can swap places just because of which deals
were sampled. We compare tournament selection with lexicase selection and its variants. We also compare
four ways of turning deals into fitness cases, and deterministic with stochastic opponents. Every arm
gets the same budget of simulated hands.

This repository holds our code, experiment configs, results and figures, research journal and report
for the Evolutionary Algorithms module.

**Research journal:** the journal entries are on the
[`journal` branch](https://github.com/Tolabmc/Ceim/blob/journal/docs/journal/journal-entries.md), in
`docs/journal/journal-entries.md`. Read them locally with `git show journal:docs/journal/journal-entries.md`.

## Contributors

| Name | Student ID |
| --- | --- |
| Frederick Sheppard | 23361433 |
| Tóla Bowen MacCurtáin | 23383372 |

[`AI_DECLARATION.md`](AI_DECLARATION.md) describes how we used AI tools in this project.

## Contents

- [Key results](#key-results)
- [How it works](#how-it-works)
- [Repository layout](#repository-layout)
- [Getting started](#getting-started)
- [Command reference](#command-reference)
- [Reproducing the results](#reproducing-the-results)
- [Writing your own experiment](#writing-your-own-experiment)
- [Output files](#output-files)

## Key results

Scores are **points per hand on held-out deals**, which are deals never used in training. A hand gives
out 30 points among four players, so an average player takes 7.5.

| Player, against the training mix of opponents (20,000 held-out deals) | Points per hand |
| --- | --- |
| Random (2,000 deals) | 6.49 |
| Greedy (hand-written) | 7.62 |
| Expert (hand-written card counter) | 7.86 |
| **Evolved champion, final setting (median of 30 seeds)** | **≈ 8.25** |
| PIMC search player (samples the hidden cards; a strong, fair reference) | 8.40 |
| Clairvoyant best response (sees every card; an upper bound, not a real player) | 10.49 |

1. **Evolution beats the hand-written expert.** In the final setting, every one of the 60 champions
   beats the expert, even at a table of three experts. Against the training mix they close about 70% of
   the gap between the expert and the PIMC search player.
2. **The way fitness cases are defined matters more than the selection method** (5-seed light run).
   Duplicate cases, where one deal is played from all four seats, and atomic cases do about equally
   well. Cluster cases and per-trick cases are clearly worse (Kruskal-Wallis p = 0.003).
3. **Runs plateaued early, and the game's ceiling was not the cause.** Learning curves flattened after
   2–5M hands, well short of the PIMC player. Three changes together raised the plateau for both
   selection methods:
   - fresh training deals every generation;
   - an *elite ratchet*: the elite is replaced only by a challenger that does better on a fixed set of
     1,000 deals;
   - more mutation (crossover rate 0.9 → 0.5).

   The gain was +0.07 points per hand for tournament and +0.11 for lexicase (Holm p < 0.001). Other
   changes tried in the pilot rounds gave little or no gain: more features, a larger population, a
   larger size cap, harder training opponents and a longer budget.
4. **Tournament and lexicase selection perform the same once the plateau is fixed.** The final 30-seed
   comparison was pre-registered.
   - Original setting: tournament − lexicase = +0.046 [95% CI +0.001, +0.090], Holm p = 0.09. This is
     **inconclusive**.
   - Improved setting: tournament − lexicase = +0.007 [90% CI −0.017, +0.031]. The interval is inside the
     ±0.05 equivalence margin (TOST p = 0.002), so the two are **practically equivalent**.

![Final run: tournament vs lexicase](docs/figures/plateau/confirm/forest_final.png)

The figures and per-seed tables behind these numbers are in [`docs/figures/`](docs/figures):
`preliminary/` holds the light run, `plateau/` the pilot rounds and `plateau/confirm/` the final
30-seed run.

## How it works

### The game

[`docs/ruleset.md`](docs/ruleset.md) gives the full rules as implemented. In short, four players play
as individuals with five cards each. The turned-up card sets trumps. The 5 and J of trumps and the A♥
are the top three trumps. Each trick is worth 5 points, and the trick holding the best trump played is
worth 5 more. Robbing the pack and reneging are implemented. Engine flags in `src/engine/rules.rs` can
switch off rule variants. The engine plays about 600,000 hands per second on one core
(`ceim bench`).

### The evolved player

Each individual is a **card-scoring expression tree**. On every turn the tree scores each legal card,
and the player plays the card with the highest score. The parts of a tree are:

- **Functions:** `+ − × ÷` (protected division, x / 0 = 1), `max`, `min`, `neg`, and
  `if> a b c d` (if a > b then c else d).
- **Terminals:** random constants and 16 features of the candidate card and the game state: `value`,
  `is_trump`, `is_renege`, `follows_led`, `would_win`, `is_master`, `position`, `is_last`,
  `trick_no`, `my_tricks`, `max_opp_tricks`, `trumps_in_hand`, `unseen_trumps`, `winning_power`,
  `beats_best_trump` and `num_legal`. An extended set of 8 more features can be switched on per
  experiment.

The population starts from ramped half-and-half initialisation. Each child comes from subtree
crossover (with probability `p_crossover`) or from mutation (subtree or point mutation). Elitism keeps
the best individual. Trees are capped at 100 nodes and depth 12. `analysis/print_tree.py` prints an
evolved champion in a readable form. See
[`docs/figures/plateau/confirm/trees/`](docs/figures/plateau/confirm/trees) for two examples.

### Fitness and evaluation

- **Training table.** During evolution the agent plays against a *greedy* player, an *expert* player and a
  *random* player, seated clockwise after it. This is the "training mix".
- **Cases.** Fitness is measured on a pool of 200 training deals, grouped into cases in one of four
  ways. The arm names use these codes:

  | Code | Case definition |
  | --- | --- |
  | A1 | Atomic: one deal from one seat |
  | A2 | **Duplicate**: one deal played from all four seats, so the luck of the deal cancels out |
  | A3 | Cluster: deals grouped by features of the agent's hand and seat |
  | A4 | Split: the points from one trick of one deal |

- **Selection methods.**

  | Code | Selection |
  | --- | --- |
  | B1 | Tournament (size 7) |
  | B2 | Tournament on a random 10% down-sample of cases |
  | B3 | Lexicase |
  | B4 | ε-lexicase (automatic ε from the median absolute deviation) |
  | B5 | Lexicase on a random down-sample (5% or 10%) |
  | B6 | Lexicase on an *informed* down-sample (Boldi et al. 2024) |

- **Equal budgets.** Each run stops after a fixed number of simulated hands, not generations. Cheap
  methods (down-sampled ones) therefore run more generations than expensive ones.
- **Held-out evaluation.** Each run's champion is scored on held-out duplicate deals: 2,000 in the
  pilots and 20,000 in the final run. Every champion plays from all four seats against five tables: the
  training mix, and three copies each of random, greedy, expert and *highest* players. The *highest*
  player is never seen in training. All arms and seeds use the same held-out deals.
- **Reproducibility.** A run depends only on its seed, its arm name and its parameters. Rerunning a
  config gives bit-for-bit identical results, and an arm with the same name, seed and parameters gives
  the same result in any config file. Within a seed, all arms share the initial population and the training deals (common random
  numbers).

## Repository layout

```
src/
  main.rs            CLI: bench, play, gauntlet, run, headroom, rescore, analyze
  engine/            45 rules, cards, dealing, robbing, trick play and scoring
  agents/            hand-written players (random, greedy, expert, highest); PIMC and clairvoyant search
  gp/                expression trees, features, initialisation, crossover and mutation
  evo/               evolutionary loop, case definitions, selection, down-sampling, config parsing
  eval.rs            duplicate-deal evaluation against test tables
  experiment.rs      runs experiments in parallel; headroom and rescore
  analyze.rs, stats.rs   Kruskal-Wallis, Mann-Whitney with Holm correction, Vargha-Delaney A12
experiments/
  smoke.toml, light.toml, full.toml   13-arm selection study at three scales (generated by generate.sh)
  plateau/           pilot rounds (baseline, round2–4) and the confirmatory run (confirm-*.toml)
analysis/            Python plotting and statistics (each script lists its dependencies for uv)
docs/
  ruleset.md         rules of the game as implemented
  figures/           committed figures and per-seed CSVs for every result above
  journal/           research journal (Typst); the full entries are on the `journal` branch
  report/            report (Typst, IEEE template)
```

## Getting started

### Requirements

- **Rust 1.85 or newer** (the crate uses edition 2024). Tested with Rust 1.93. Install it from
  [rustup.rs](https://rustup.rs).
- **[uv](https://docs.astral.sh/uv/)** for the analysis scripts. Each script declares its own
  dependencies (pandas, numpy, scipy, statsmodels, matplotlib), and `uv run` installs them in an
  isolated environment. `analysis/print_tree.py` needs only plain `python3`.
- **[Typst](https://typst.app)** (optional), to build the journal and report.

### Build and test

```bash
cargo build --release
```

```bash
cargo test --release
```

The binary is `target/release/ceim`. You can also run it with `cargo run --release -- <command>`.
The commands below use that form.

### Try it out

Print one hand, trick by trick. Seats 0–3 can be any of `expert`, `greedy`, `random`, `highest`:

```bash
cargo run --release -- play --seed 1 --players expert,greedy,random,highest
```

Run a duplicate-deal tournament between the hand-written players:

```bash
cargo run --release -- gauntlet --deals 5000
```

Run every arm of the study for one tiny seed (13 runs; takes a few seconds), then the statistics and
plots:

```bash
cargo run --release -- run experiments/smoke.toml
```

```bash
cargo run --release -- analyze results/smoke
```

```bash
uv run analysis/plots.py results/smoke
```

```bash
python3 analysis/print_tree.py results/smoke/A2-B2-ds-tournament-10/seed0/champion_exact.txt
```

Results go to `results/` by default, which git ignores. Use `--out <dir>` to put them elsewhere.

## Command reference

| Command | What it does |
| --- | --- |
| `ceim bench [--hands N]` | Engine throughput on one core |
| `ceim play [--seed S] [--players a,b,c,d]` | Prints a trace of one hand |
| `ceim gauntlet [--deals N]` | Every hand-written player against every table, over duplicate deals |
| `ceim run <config.toml> [--out DIR] [--only TEXT] [--seeds N] [--first-seed S] [--resume]` | Runs an experiment. `--only` keeps arms whose name contains TEXT. `--seeds` and `--first-seed` override the config. `--resume` skips runs already in `summary.csv` and appends to it. |
| `ceim analyze <results/exp>` | Kruskal-Wallis per comparison group, then pairwise Mann-Whitney U tests with Holm correction and A12. Writes `stats.csv`. |
| `ceim rescore <results/exp> [--deals N]` | Re-scores every saved champion on N held-out deals (default 2,000), paired with the expert, by seat. Writes `rescore.csv`. |
| `ceim headroom [--deals N] [--samples K] [--out DIR]` | Scores the greedy and expert players, PIMC with K samples, and the clairvoyant upper bound on the held-out deals. Writes `headroom.csv`. |

Runs inside an experiment execute in parallel on all cores (rayon).

## Reproducing the results

Each stage below lists the commands that produce a set of committed results. The time column is a
rough estimate for an 8-core laptop, scaled from the light run (about 20 minutes). Cost grows with the
number of simulated hands. Runs are deterministic, so re-running a stage should reproduce the
committed numbers exactly.

| Stage | Config | Simulated hands | ≈ Time |
| --- | --- | --- | --- |
| Smoke test | `experiments/smoke.toml` | 4 M | seconds |
| 1. Light run | `experiments/light.toml` | 2.0 B | 20 min |
| 2. Pilot: baseline | `experiments/plateau/baseline.toml` | 1.2 B | 15 min |
| 2. Pilot: rounds 2, 3, 4 | `experiments/plateau/round{2,3,4}.toml` | 3.0 B, 4.8 B, 8.4 B | 0.5 h, 1 h, 2 h |
| 3. Confirmatory run | `experiments/plateau/confirm-{original,improved}.toml` | 3.6 B + 3.6 B | 1.5 h |
| Planned 30-seed study (not used for the results above) | `experiments/full.toml` | 117 B | ≈ 1 day |

### 1. Light run: the 13-arm selection study (5 seeds)

Results are in `docs/figures/preliminary/`.

```bash
cargo run --release -- run experiments/light.toml
```

```bash
cargo run --release -- analyze results/light
```

```bash
uv run analysis/plots.py results/light
```

`plots.py` writes the learning curves, held-out strip plots and diversity plots for each comparison
group (`selection`, `cases`, `noise`) into `results/light/`. It also checks the Rust statistics against
scipy.

`experiments/full.toml` is the same 13 arms at 30 seeds and a 10× budget. We planned it after the light
run, but the plateau investigation (below) replaced it as the final experiment. All three scales are
generated by `experiments/generate.sh` from the shared arms in `experiments/arms.toml.part`. Edit those
two files rather than the generated TOMLs.

### 2. Plateau investigation (pilot rounds, 10 seeds each)

Results are in `docs/figures/plateau/`.

Headroom: how far the hand-written players are from a strong search player and from the clairvoyant
upper bound.

```bash
cargo run --release -- headroom --deals 2000 --samples 50
```

The pilot rounds. Each round compares against the baseline of the same selection method on the same
seeds:

```bash
cargo run --release -- run experiments/plateau/baseline.toml
```

```bash
cargo run --release -- run experiments/plateau/round2.toml
```

```bash
cargo run --release -- run experiments/plateau/round3.toml
```

```bash
cargo run --release -- run experiments/plateau/round4.toml
```

The per-seat, paired-with-expert scores (`rescore_*.csv`). Repeat for `round2`, `round3` and `round4`:

```bash
cargo run --release -- rescore results/baseline
```

The effect of every pilot arm against its baseline (`pilot_effects.*`), and the convergence curves:

```bash
uv run analysis/rounds.py results/pilot results/baseline results/round2 results/round3 results/round4
```

Plateau point, generalisation gap and diversity for each arm:

```bash
uv run analysis/plateau.py results/plateau-analysis --ref baseline/A2-B2 results/baseline results/round3 results/round4
```

The rounds test, in order:

| Round | What it tests |
| --- | --- |
| Baseline | Light-run settings, twice the budget |
| Round 2 | One change at a time: fresh deals, extended features, more mutation, multiple training tables, hall of fame |
| Round 3 | A tournament × lexicase factorial of elite ratchet variants |
| Round 4 | Is the ratchet needed? Also mostly mutation, population 500, size cap 200, and 3× budget |

### 3. Confirmatory run: tournament vs lexicase (30 seeds, pre-registered)

Results are in `docs/figures/plateau/confirm/`.

We fixed the analysis before running seeds 10–29: the primary contrast, the test, the ±0.05 equivalence
margin and the decision labels. The run has two settings, *original* (the light run's down-sampled
tournament and lexicase arms) and *improved* (ratchet, fresh deals and crossover 0.5). Each run uses a
60M-hand budget.

Run both settings for seeds 0–29:

```bash
cargo run --release -- run experiments/plateau/confirm-original.toml
```

```bash
cargo run --release -- run experiments/plateau/confirm-improved.toml --first-seed 0 --seeds 30
```

`confirm-improved.toml` runs only seeds 10–29 by default, because seeds 0–9 of those arms already
exist in round 3. A run depends only on its seed, arm name and parameters, so the
`--first-seed 0 --seeds 30` form above gives the same 30 runs without running round 3.

Re-score every champion on the same 20,000 held-out deals, and score the reference players on those
deals:

```bash
cargo run --release -- rescore results/confirm-original --deals 20000
```

```bash
cargo run --release -- rescore results/confirm-improved --deals 20000
```

```bash
cargo run --release -- headroom --deals 20000 --samples 50 --out results/headroom-20k
```

Primary family, tournament − lexicase in each setting. This writes `contrasts.csv`, `strip.png`,
`forest.png` and `forest_final.png`. It also prints the results table, which is committed as
`primary.txt`:

```bash
uv run analysis/confirm.py results/confirm results/confirm-original results/confirm-improved --pair original=A2-B2-ds-tournament-10,A2-B5-ds-lexicase-10 --pair improved=T-ratchet-fresh-mutation,L-ratchet-fresh-mutation --forest-pairs improved --forest-name forest_final.png --forest-title "Final run: tournament vs lexicase (improved setting, 30 seeds each, 20,000 held-out deals)"
```

Second family, improved − original within each method. This writes `results/confirm-fix/contrasts.csv`,
which is committed as `fix_contrasts.csv`. The script labels the columns "tournament" and "lexicase",
but here they mean improved and original:

```bash
uv run analysis/confirm.py results/confirm-fix results/confirm-original results/confirm-improved --pair fix-tournament=T-ratchet-fresh-mutation,A2-B2-ds-tournament-10 --pair fix-lexicase=L-ratchet-fresh-mutation,A2-B5-ds-lexicase-10
```

Per-seat differences from the expert (`seats.csv`, `seats.png`):

```bash
uv run analysis/seats.py results/confirm results/headroom-20k/headroom.csv results/confirm-original results/confirm-improved
```

The reference levels drawn on the plots (expert and PIMC on the 20,000 deals) are hard-coded in
`analysis/confirm.py` as `REFS`.

## Writing your own experiment

An experiment is a TOML file with shared `[params]` and one `[[arm]]` table for each condition. Start
from `experiments/smoke.toml`, or from `experiments/plateau/round3.toml` for per-arm overrides.

```toml
name = "my-experiment"   # results go to results/my-experiment/
seeds = 10               # runs seeds first_seed .. first_seed + seeds
first_seed = 0           # optional

[params]
pop_size = 200
pool_size = 200                 # training deals
budget_hands = 60000000         # simulated hands per run
tournament_size = 7
p_crossover = 0.9               # otherwise mutation (subtree or point)
elitism = 1
limits = { max_size = 100, max_depth = 12 }   # add n_features = 24 for the extended features
init_min_depth = 2
init_max_depth = 5
opponents = ["greedy", "expert", "random"]    # the training table
pool_refresh = 0                # new training deals every N generations (0 = fixed pool)
informed_rho = 0.05             # informed down-sampling: share of the population scored on every case
informed_interval = 5           # informed down-sampling: generations between distance updates
validation_deals = 500          # for the learning curve
validation_points = 30          # validation snapshots per run
heldout_deals = 2000            # final held-out evaluation

[[arm]]
name = "T-ratchet"
groups = ["my-group"]           # arms in the same group are compared by `ceim analyze`
case = "duplicate"              # atomic | duplicate | cluster | split
selection = "tournament"        # tournament | lexicase | eps_lexicase
downsample = "random"           # none | random | informed
rate = 0.1                      # down-sampling rate
stochastic = false              # random opponents draw fresh randomness on every evaluation
params = { elite_candidates = 3, elite_deals = 1000 }   # per-arm overrides of [params]
```

The optional parameters, all off by default, are:

- `elite_candidates` and `elite_deals`: the elite ratchet.
- `rate_end`: the down-sampling rate grows to this value over the run.
- `extra_tables`: rotate training between several opponent tables.
- `hof_interval` and `hof_size`: a hall of fame of past champions in the random seat.
- `rules`: engine rule flags.

`src/evo/config.rs` documents each one. Unknown keys are rejected, so typos fail early.

## Output files

`ceim run` writes these files to `results/<name>/`:

| File | Contents |
| --- | --- |
| `summary.csv` | One row per arm × seed × test table: held-out points per hand, win rate, hands used, generations, champion size, the champion's score on its own training deals, and points by seat |
| `baselines.csv` | The hand-written players on the same held-out deals |
| `<arm>/seed<N>/gens.csv` | One row per generation: best and mean fitness, distinct parents, tree size, clone rate, noise estimates, validation score |
| `<arm>/seed<N>/final.csv` | The champion's held-out results for that run |
| `<arm>/seed<N>/champion.txt` | The champion as an s-expression; `champion_exact.txt` has exact constants, for re-scoring |
| `stats.csv` | Written by `ceim analyze` |
| `rescore.csv` | Written by `ceim rescore` |

The CSVs committed under `docs/figures/` are copies of these files (for example,
`summary_round3.csv` is `results/round3/summary.csv`).
