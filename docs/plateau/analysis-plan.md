# Pre-registered analysis plan: tournament vs lexicase at 30 seeds

Fixed on 3 December 2026, before any of seeds 10-29 below were run. Follows the project research
report *Evaluating and presenting GP seed results* (2 December 2026).

## What was looked at before this plan

All earlier runs are a **pilot**: the 5-seed light run, and 10-seed runs (seeds 0-9) in
`experiments/plateau/{baseline,round2,round3,round4}.toml`. They were used to estimate variability and
to choose the improved setting. No confirmatory test is run on them alone. Seeds 0-9 of the arms
below were inspected; the confirmatory analysis uses seeds 0-29 once, with that disclosed.

## Arms (identical hand budget: 60M simulated hands per run, population 200, 200-deal pool)

| Setting | Tournament arm | Lexicase arm | Config |
| --- | --- | --- | --- |
| Original (light-run selection arms, 2x budget) | `A2-B2-ds-tournament-10` | `A2-B5-ds-lexicase-10` | `experiments/plateau/confirm-original.toml` |
| Improved (R: elite ratchet + fresh deals every generation + p_crossover 0.5) | `T-ratchet-fresh-mutation` | `L-ratchet-fresh-mutation` | `experiments/plateau/confirm-improved.toml` |

Both methods down-sample 10% of cases per generation. The improved setting was chosen from the pilot
(round 3 and round 4) as the best setting that applies identically to both selection methods and keeps
the agent design of the preliminary runs. The 3x-budget variant was better for tournament only and is
reported as secondary, not used here.

## Endpoint

- Unit: one champion per seed. Score: its mean points per hand over the **20,000** shared held-out
  deals, each played from all four seats (`ceim rescore <dir> --deals 20000`).
- **Primary table: the training mix** (greedy, expert, random). Secondary: 3x expert (first), 3x greedy.

## Primary family (Holm over these two contrasts)

Δ = tournament − lexicase, for the original and for the improved setting.

- Welch 95% CI for Δ; studentised permutation p-value (99,999 resamples); Holm across the two.
- Equivalence: TOST at **±0.05 points per hand** (α = 0.05 each side, i.e. the Welch 90% CI inside ±0.05).
  Each contrast is labelled: different, equivalent, different but too small to matter, or inconclusive.
- A12 = P(tournament champion beats lexicase champion) with a BCa 95% CI; Brunner-Munzel and exact
  Mann-Whitney p-values as companions; seed correlation reported (paired analysis is a sensitivity check only).
- Minimum detectable difference at 80% power reported for each contrast.

## Second pre-declared family: did the plateau fix help? (Holm over two contrasts)

Δ_fix = improved − original, within tournament and within lexicase; same test and interval machinery,
no equivalence test.

## Secondary, reported as intervals only

Other tables; per-seat scores (seat 0 leads the first trick, seat 3 deals) as differences from the
expert on the same deals; champion − expert paired difference and the share of the expert-to-PIMC gap
closed; convergence curves on hands simulated; hands to 95% of final gain; generalisation gap.

## Reproduce

```sh
cargo run --release -- run experiments/plateau/confirm-original.toml   # seeds 0-29
cargo run --release -- run experiments/plateau/confirm-improved.toml   # seeds 10-29 (0-9 are round 3)
cargo run --release -- rescore results/confirm-original --deals 20000
cargo run --release -- rescore results/confirm-improved --deals 20000
cargo run --release -- rescore results/round3 --deals 20000
uv run analysis/confirm.py results/confirm results/confirm-original results/confirm-improved results/round3 \
  --pair original=A2-B2-ds-tournament-10,A2-B5-ds-lexicase-10 \
  --pair improved=T-ratchet-fresh-mutation,L-ratchet-fresh-mutation
```
