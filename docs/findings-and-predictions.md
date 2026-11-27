# Findings so far and predictions for the full run

Status as of 27 November 2026. Evidence comes from two runs:

- **Light run:** 13 arms × 5 seeds, population 200, 200 training deals, 30M hands per run.
  Details in [`preliminary-results.md`](preliminary-results.md).
- **Full-scale probe:** one arm (A2-B3 lexicase) × 3 seeds at full settings: population 500,
  500 training deals, 300M hands per run.

All strength figures are points per hand on held-out deals. A hand distributes 30 points among four
players, so an average player takes 7.5.

## What we have learned

### The infrastructure is sound

- The engine follows `docs/ruleset.md`. This is tested trump by trump, renege case by renege case,
  and on every possible lead against every two-card hand. Every hand distributes exactly 30
  points, and a fixed seed always replays the same hand.
- It runs at about 800k hands/s per core, and evolution sustains about 1.6M hands/s on 8 cores.
- The Rust statistics agree with scipy to within 4 × 10⁻⁷.
- The hand-written baselines rank as expected (expert > greedy > random > highest), which is a
  check on the engine as much as on the players.

### Evolved players beat the hand-written expert

| Player | vs training mix | vs 3× expert |
| --- | --- | --- |
| Expert (hand-written) | 7.86 | 7.50 |
| Light-run champions (A2 arms, medians) | 7.96–8.20 | 7.36–7.68 |
| Full-scale probe champions (3 seeds) | **8.22–8.30** | — |

Champions also beat the "highest" player, which they never met in training, so the gain is not
purely exploitation of the training opponents. Scaling from population 200 / 200 deals to
500 / 500 added about 0.2 points per hand for the same arm.

### How a case is defined matters more than how parents are selected

Under the same selection method (10% down-sampled lexicase), the four case definitions differ
significantly on every test table (Kruskal-Wallis p = 0.003 against the training mix):

| Case definition | Median vs training mix | Cases per generation | Distinct parents per generation |
| --- | --- | --- | --- |
| A2 duplicate | 8.16 | 20 | 57 |
| A1 atomic | 8.11 | 20 | 56 |
| A4 split by trick | 7.74 | 100 | 127 |
| A3 cluster | 7.61 | 3 | 5 |

- **Cluster cases starve selection.** With at most 32 clusters, a 10% sample leaves 3 cases, and
  lexicase chooses from about 5 parents per generation.
- **Split cases optimise the wrong target.** Each case rewards winning one trick, but a hand is
  scored on the total. This arm keeps plenty of diversity and still produces weak players.

### Selection methods are close

Among A2 arms the overall test is significant (p = 0.028) but no pair survives Holm correction with
5 seeds. Medians range from 7.96 to 8.20:

- Down-sampled tournament (B2) has the best median (8.20), consistent with Geiger et al. (2025).
- 10% down-sampled lexicase (B5) is second (8.16).
- Full lexicase, ε-lexicase, informed down-sampling and plain tournament cluster around 8.05–8.10.
- 5% down-sampling is worst (7.96).

Lexicase keeps far more distinct parents than tournament (about 130 vs 80 per generation), but the
light run shows no strength benefit from that diversity yet.

### Deal luck is small once deals are duplicated and averaged

On duplicate cases, the spread of individuals' mean scores (σ_f ≈ 0.6) is about four to five
times the standard error of a mean over 200 cases (σ_n/√200 ≈ 0.11). So averaging over the
training pool ranks individuals reliably. This explains two results:

- **Tournament on the mean is not handicapped by luck** at this pool size, so lexicase's main
  theoretical advantage, never averaging over deals, has little to fix.
- **Stochastic opponents made no detectable difference** (p = 0.23). One random seat out of three
  adds little to variation that is already dominated by differences between deals.

Down-sampling shrinks that margin: σ_f divided by the standard error is about 1.8 at 10% and 1.3 at
5%. This fits 5% being the weakest A2 arm. Note that σ_n here is the spread across cases, which
mixes deal difficulty with luck.

### Runs plateau, and the plateau sets the budget

- In the light run, validation scores flatten after about 5M hands.
- In the full-scale probe, most of the gain comes in the first 25M hands. Scores are flat after
  100–150M, and the last 150M hands of the 300M budget changed nothing measurable.
- Tree size settles around 65–70 nodes, below the 100-node cap.

**Recommended full budget: 150M hands.** That makes the full study (13 arms × 30 seeds) about
10 hours on this machine.

## Predictions for the full run

Configuration: 30 seeds per arm, population 500, 500 training deals, 150M hands. The
light-run spread (IQR about 0.1 point) means 30 seeds should resolve differences of about
0.05–0.1 point.

| # | Prediction | Confidence | Basis |
| --- | --- | --- | --- |
| 1 | Every A2 arm beats the expert, by about 0.35–0.45 points per hand against the training mix | High | Light run and probe; probe champions are at 8.22–8.30 vs 7.86 |
| 2 | A3 (cluster) and A4 (split) remain significantly worse than A1 and A2 | High | Large, consistent gap; the mechanisms do not change with scale |
| 3 | A1 and A2 are statistically indistinguishable in final strength | Medium | 8.11 vs 8.16 with overlapping spreads; A1's extra generations make up for its noisier cases |
| 4 | Down-sampled arms (B2, B5 at 10%) finish level with or slightly ahead of full-evaluation arms (B1, B3, B4), by at most about 0.1 point | Medium | Same pattern in the light run; ten times as many generations per hand |
| 5 | Lexicase and tournament do not differ meaningfully in strength, but lexicase keeps markedly more distinct parents. This replicates Geiger et al. outside symbolic regression | Medium | Diversity gap is large and stable; strength gap is within noise |
| 6 | 5% down-sampling stays the weakest A2 arm | Medium | Selection signal is thinnest relative to case variation (ratio about 1.3) |
| 7 | Informed down-sampling does not beat random down-sampling | Low–medium | 8.08 vs 8.16 in the light run; duplicate cases leave few forced deals for it to drop |
| 8 | Stochastic opponents remain a null result | High | Noise from one random seat is small next to deal-to-deal variation |
| 9 | Because all arms plateau, final strength will separate them less than speed of progress | Medium | Probe curves flatten after 100–150M hands; most arms converge to similar ceilings |

### What the full run will not tell us

- **Strength against search-based play.** The test table has no ISMCTS opponent yet, so "beats
  the expert" is the strongest claim available.
- **Whether the ceiling comes from the representation or the opponents.** Champions may plateau
  because the 16 features cannot express better play, or because the training opponents are easy
  to exploit.
- **Whether lexicase's diversity pays off in harder settings.** These include harder opponents,
  coevolution, or cases built from (deal, opponent) pairs.

## Changes worth making before the full run

1. Set the budget to 150M hands (`experiments/generate.sh`).
2. **Give cluster cases enough material.** Either use finer clusters as the pool grows, or use a
   higher down-sampling rate for A3. Without this, the A3 result mostly measures starvation
   rather than whether clusters work as cases.
3. **Report how fast arms progress, not only final strength.** Add hands-to-reach-a-threshold or
   area under the validation curve, since prediction 9 expects most differences to show there.
4. Optionally drop the three stochastic arms (prediction 8), saving about 25% of the compute.
