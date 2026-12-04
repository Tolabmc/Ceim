# Investigating the early plateau

Status: 3 December 2026 (complete). Branch `claude/project-thread-ihxwfe` (built on `fred/probe`).
Figures and tables are in `docs/figures/plateau/`. The statistical plan follows the project research report
*Evaluating and presenting GP seed results*, and the confirmatory test was fixed in advance in
[`analysis-plan.md`](analysis-plan.md).

All scores are held-out points per hand: 2,000 duplicate deals during the pilot rounds, 20,000 in the
confirmatory run. A hand shares 30 points between four players, so an average player takes 7.5.

## Summary

1. **The plateau is real, early and the same on every seed.** With 10 seeds and twice the light run's
   budget (60M hands), down-sampled tournament and lexicase both flatten within about 2–5M hands and
   end at 8.14 and 8.16 against the training mix.
2. **It is not the game's ceiling.** A fair search player (PIMC, which samples the hidden cards) scores
   8.48 against the training mix and 8.06 against three experts. The baseline GP champions close
   about 45–50% of the expert-to-PIMC gap against the training mix, and about 20% against three experts.
3. **Several plausible causes were ruled out** (table below): overfitting to the 200 training deals,
   choosing the elite by luck, too few features, too little diversity, population size, the tree-size
   cap, the training opponents, and (in a separate side experiment) the agent design itself.
4. **What helps is evaluating on fresh deals every generation, together with an "elite ratchet"** that
   only replaces the elite when a challenger is better on a fixed 1,000-deal set, plus more mutation
   (crossover rate 0.9 → 0.5). This adds about +0.10 points per hand for *both* selection methods
   (pilot: tournament 8.14 → 8.24, lexicase 8.16 → 8.25) and removes most of the overfitting gap.
   Fresh deals without the ratchet hurt lexicase (8.09).
5. **The plateau moves up but does not go away.** Tripling the budget adds about +0.05 for tournament
   and nothing for lexicase; curves are flat from about 25M hands to 180M.
6. **Confirmatory result (30 seeds, 20,000 held-out deals, pre-registered):** the fix helps both methods
   significantly (tournament +0.07, lexicase +0.11 points per hand, Holm p < 0.001). Tournament vs
   lexicase is **inconclusive** under the original setting (tournament +0.046, 95% CI [+0.001, +0.090],
   Holm p = 0.09) and **practically equivalent** under the improved setting (+0.007, 90% CI
   [−0.017, +0.031], inside the ±0.05 margin, TOST p = 0.002).

## How to read the evidence

- Rounds 1–4 used 10 seeds (0–9) per arm. They are a **pilot**: intervals are unadjusted, and they were
  used to choose the setting for the confirmatory run, not to make claims.
- Every arm in a round shares, per seed, the initial population and training deals; every champion is
  scored on the same held-out deals from all four seats (common random numbers), and runs are
  bit-for-bit reproducible.
- All arms get the same budget of simulated hands. Hands used to re-score elites (ratchet) count
  towards it, so ratchet arms run fewer generations.

## 1. Where the ceiling is (`ceim headroom`)

| Player (2,000 held-out deals) | vs training mix | vs 3× expert | vs 3× greedy |
| --- | --- | --- | --- |
| Greedy | 7.55 | 7.25 | 7.50 |
| Expert (hand-written) | 7.86 | 7.50 | 7.80 |
| PIMC, 50 samples | 8.39 | 8.02 | 8.51 |
| PIMC, 256 samples (converged; metrics thread) | 8.48 | 8.06 | — |
| Perfect-information best response (upper bound) | 10.49 | 9.75 | 10.45 |

PIMC knows which kind of player sits in each seat but not their cards. The perfect-information bound
sees every card and the opponents' exact policies, so it cannot be reached; it only shows that the
game leaves plenty of room.

## 2. Baseline with more seeds and a longer budget

`experiments/plateau/baseline.toml`: the light run's two best selection arms, 10 seeds, 60M hands.

| Arm | vs training mix (95% CI) | vs 3× expert | Champion − expert, same hands | Generalisation gap |
| --- | --- | --- | --- | --- |
| A2-B2 down-sampled tournament | 8.14 [8.07, 8.20] | 7.61 | +0.28 ± 0.03 | 0.09 |
| A2-B5 down-sampled lexicase | 8.16 [8.13, 8.20] | 7.60 | +0.31 ± 0.03 | 0.08 |

The generalisation gap is the champion's mean on its own 200 training deals minus its held-out score.

## 3. What does not explain the plateau

| Hypothesis | Test (10 seeds each) | Result vs the baseline of the same selection method |
| --- | --- | --- |
| Overfitting to the fixed 200-deal pool | Gap measurement; fresh deals every generation | Gap only ~0.08. Fresh deals: +0.08 and the gap falls to ~0.06 (~0.02–0.03 with the ratchet) |
| The elite is chosen by luck (best on 20 noisy deals; it scores ~8.85 there vs ~8.15 held out) | Elite ratchet on a fixed 1,000-deal set | Alone: +0.03 (T), −0.01 (L). Needed once deals are fresh (see §4) |
| Selection cannot resolve small differences late in the run | Down-sample grows 10% → 50% over the run | +0.02 (T), +0.05 (L) |
| The 16 features cannot express better play | 8 extra features (unseen beaters, rank among legal cards, suit length, etc.) | −0.01; with the round-3 setting, −0.04 (T), −0.03 (L) |
| Lost diversity / too little variation | Crossover 0.9 → 0.5; 0.9 → 0.1 | 0.5: +0.08. 0.1: no further gain |
| Population too small | Population 500 (same budget) | No gain over 200 |
| Tree size cap (median champion 70–90 of 100 nodes) | Cap 200 | No gain; trees double in size |
| Opponents too easy to exploit | Train against three tables in rotation; hall of fame of past champions in the random seat | +0.05; −0.03 |
| Budget | 3× budget (180M hands) | +0.05 (T), −0.01 (L) |
| Agent design (separate thread) | Separate lead/follow trees; one-trick lookahead feature | ≤ +0.04 vs the training mix, none significant |

Clone rate (offspring identical to a parent) stays around 5–6% (9% at crossover 0.1), so failed crossovers at the size cap
are not a hidden source of stagnation.

## 4. What helps

| Setting (10 seeds) | Tournament | Lexicase |
| --- | --- | --- |
| Baseline | 8.14 | 8.16 |
| Fresh deals + crossover 0.5, no ratchet | 8.21 | **8.09** |
| Ratchet + fresh deals + crossover 0.5 (**R**) | 8.24 | 8.25 |
| R + 3× budget | 8.29 | 8.24 |

Why the ratchet matters once deals are fresh: with a fixed pool, a lucky individual stays lucky on the
same deals and can keep its place; with fresh deals, the generation's best on 20 new deals is usually
a different, lucky individual each time, and lexicase (which picks parents by single cases) is more
exposed to this. Re-scoring the top three on a fixed 1,000-deal set each generation fixes it, at the cost of about
40% fewer generations within the same hand budget.

In the pilot (2,000 deals, PIMC at 256 samples as reference), R closes about 62% of the expert-to-PIMC gap against the training mix (champion − expert +0.38, from
+0.28), and about 35–45% against three experts.

![Pilot effects](../figures/plateau/pilot_effects.png)

![Convergence](../figures/plateau/convergence.png)

## 5. Where the champions lose points: by seat

Seat 0 sits left of the dealer and leads the first trick; seat 3 deals (and robs on an ace turn-up).
Held-out vs the training mix, 2,000 deals:

| Player | Seat 0 | Seat 1 | Seat 2 | Seat 3 (dealer) |
| --- | --- | --- | --- | --- |
| Expert | 7.05 | 7.70 | 7.71 | 8.97 |
| GP baseline (tournament) | 7.49 | 8.00 | 8.06 | 9.01 |
| GP, setting R (tournament) | 7.59 | 8.11 | 8.17 | 9.11 |
| PIMC (50 samples) | 7.85 | 8.25 | 8.23 | 9.23 |

GP's largest shortfall against PIMC is in seat 0, leading the first trick (−0.36 for the baseline,
−0.57 against three experts). The side experiment's separate lead tree did not close it.

## Confirmatory result (30 seeds)

Run exactly as fixed in [`analysis-plan.md`](analysis-plan.md) (committed before seeds 10–29 ran).
Seeds 0–29 per arm; seeds 0–9 were inspected during the pilot. The original arms' seeds 0–9 were rerun
and reproduced the pilot bit-for-bit. Every champion is scored on the same 20,000 held-out deals from all
four seats; reference players on the same deals: expert 7.86 and PIMC (50 samples) 8.40 against the
training mix, 7.50 and 8.05 against three experts. How champions are chosen: the original arms take the
final population's best on all 200 training deals; the improved arms take the ratchet's elite (best on
its fixed 1,000-deal set). Held-out deals never influence either choice.

### Primary family: tournament − lexicase, training-mix table (Holm over the two contrasts)

| Setting | Tournament | Lexicase | Δ [95% CI] | 90% CI | p (perm.) | Holm p | TOST p (±0.05) | A12 [BCa 95%] | Outcome |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Original | 8.178 | 8.132 | +0.046 [+0.001, +0.090] | [+0.009, +0.083] | 0.046 | 0.092 | 0.42 | 0.66 [0.50, 0.79] | inconclusive |
| Improved (R) | 8.251 | 8.244 | +0.007 [−0.021, +0.036] | [−0.017, +0.031] | 0.61 | 0.61 | 0.002 | 0.55 [0.40, 0.69] | **equivalent** |

Minimum detectable difference at 80% power: 0.062 (original), 0.040 (improved). Seed correlation
between the arms is weak (−0.35 and −0.18), so, as planned, the unpaired analysis is primary.

- **Original setting:** no difference can be claimed after Holm, and equivalence is not shown: the
  data allow tournament to be anywhere from level to about 0.09 points per hand better. The secondary
  3×-expert table points the same way (+0.079 [+0.020, +0.138], unadjusted).
- **Improved setting:** the 90% interval lies inside ±0.05, so the two selection methods are
  practically equivalent at the pre-registered margin. A looser ±0.10 margin would also be met.
  This matches Geiger et al. (2025), who found down-sampled tournament selection matched ε-lexicase on
  symbolic regression.

![Every seed](../figures/plateau/confirm/strip.png)

![Forest plot](../figures/plateau/confirm/forest.png)

The final run alone (improved setting), for comparing the two selection methods:

![Forest plot, final run only](../figures/plateau/confirm/forest_final.png)

### Second family: did the fix help? (improved − original, Holm over the two)

| Selection | vs training mix: Δ [95% CI] | Holm p | A12 [BCa 95%] | vs 3× expert: Δ [95% CI] |
| --- | --- | --- | --- | --- |
| Tournament | +0.074 [+0.031, +0.116] | 0.0008 | 0.73 [0.59, 0.85] | +0.076 [+0.022, +0.129] |
| Lexicase | +0.112 [+0.081, +0.143] | < 0.0001 | 0.91 [0.79, 0.96] | +0.172 [+0.124, +0.221] |

The fix also makes runs more reliable: the seed-to-seed SD falls from 0.099 to 0.061 (tournament) and
0.069 to 0.050 (lexicase), and every improved champion beats the expert at a table of three experts
(original: 83% of tournament and 63% of lexicase champions).

### Strength relative to the reference players

| Setting | Champion − expert, vs training mix | Share of expert→PIMC gap closed | Champion − expert, vs 3× expert | Share closed |
| --- | --- | --- | --- | --- |
| Original, tournament | +0.31 | 58% | +0.14 | 25% |
| Original, lexicase | +0.27 | 50% | +0.06 | 11% |
| Improved, tournament | +0.39 | 72% | +0.21 | 39% |
| Improved, lexicase | +0.38 | 70% | +0.23 | 42% |

Paired standard errors of each champion's difference from the expert are about 0.010–0.011 at 20,000 deals,
so the spread between seeds is real, not measurement noise. PIMC here uses 50 samples; at 256 samples it
is about 0.08 stronger, which would lower every "share closed" by about 8 percentage points.

### By seat (descriptive)

![Per seat](../figures/plateau/confirm/seats.png)

Against the training mix, the improved champions gain about 0.06–0.13 over the original ones in
every seat. Against three experts the biggest change is the dealer seat for lexicase (−0.27 → +0.03
relative to the expert). The largest remaining shortfall against PIMC is in seat 0, leading the first
trick (about −0.3 against the mix and −0.55 against three experts), then the dealer seat against experts.

### Example champions

One champion per selection method from the improved setting, taken from the seed whose held-out
score against the training mix (20,000 deals) is closest to that method's median:
[tournament, seed 8](../figures/plateau/confirm/trees/tournament-seed8.txt) (8.267; median 8.267) and
[lexicase, seed 25](../figures/plateau/confirm/trees/lexicase-seed25.txt) (8.253; median 8.252).
Printed with `python3 analysis/print_tree.py <seed dir>/champion_exact.txt`. The tournament example is
the smallest tournament champion (47 nodes); across the 30 seeds the two methods' champions are about
the same size (median 84.5 nodes for tournament, 83 for lexicase).

## Reproduce

```sh
cargo run --release -- headroom --deals 2000 --samples 50
cargo run --release -- run experiments/plateau/baseline.toml      # then round2, round3, round4
cargo run --release -- rescore results/round3                     # paired vs expert, per seat
# confirmatory run: see analysis-plan.md; figures from analysis/confirm.py and analysis/seats.py
uv run analysis/plateau.py results/plateau-analysis/round4 --ref baseline/A2-B2 results/baseline results/round3 results/round4
uv run analysis/rounds.py results/plateau-analysis/pilot results/baseline results/round2 results/round3 results/round4
```

New options (all default to the original behaviour): per-arm `params = { ... }` overrides,
`limits.n_features`, `extra_tables`, `hof_interval`/`hof_size`, `elite_candidates`/`elite_deals`,
`rate_end`, `run --first-seed/--resume`, and the `headroom` and `rescore` commands.
