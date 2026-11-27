# Preliminary results: light run

The light experiment (`experiments/light.toml`) ran all 13 arms with 5 seeds each:
population 200, 200 training deals, a budget of 30 million simulated hands per run, and champions
scored on 2,000 held-out duplicate deals (8,000 hands per table). It took about 20 minutes on
8 cores. Figures and CSVs are in `docs/figures/preliminary/`. Reproduce them with:

```sh
cargo run --release -- run experiments/light.toml
cargo run --release -- analyze results/light
uv run analysis/plots.py results/light
```

**Five seeds cannot resolve differences of a few tenths of a point.** Read these results as a preview
of what the full study will measure, not as findings.

## Reference points

A hand distributes 30 points among four players, so an average player takes 7.5 points per hand.
Hand-written baselines on the same held-out deals:

| Player | vs training mix | vs 3× expert | vs 3× greedy |
| --- | --- | --- | --- |
| Expert | 7.86 | 7.50 | 7.80 |
| Greedy | 7.55 | 7.25 | 7.50 |
| Random | 6.49 | 6.25 | 6.52 |

## Held-out champion strength (median of 5 seeds, points per hand)

| Arm | Generations | Training mix | Expert | Greedy | Random | Highest |
| --- | --- | --- | --- | --- | --- | --- |
| A1-B5-ds-lexicase-10 | 7809 | 8.11 | 7.62 | 8.12 | 8.93 | 10.38 |
| A2-B1-tournament | 205 | 8.08 | 7.56 | 8.15 | 8.87 | 10.47 |
| A2-B2-ds-tournament-10 | 1903 | **8.20** | 7.65 | 8.20 | 8.96 | 10.65 |
| A2-B3-lexicase | 198 | 8.05 | 7.55 | 8.20 | 8.79 | 10.48 |
| A2-B4-eps-lexicase | 198 | 8.10 | **7.68** | 8.27 | 8.96 | 10.70 |
| A2-B5-ds-lexicase-05 | 3971 | 7.96 | 7.36 | 8.11 | 8.72 | 10.71 |
| A2-B5-ds-lexicase-10 | 1910 | 8.16 | 7.64 | **8.30** | 8.86 | 10.62 |
| A2-B6-ids-lexicase-10 | 1791 | 8.08 | 7.56 | 8.24 | 8.76 | 10.49 |
| A3-B5-ds-lexicase-10 | 9557 | 7.61 | 7.13 | 7.90 | 8.75 | 9.99 |
| A4-B5-ds-lexicase-10 | 1873 | 7.74 | 7.30 | 7.95 | 8.65 | 10.33 |
| A2-B1-tournament-noisy | 189 | 8.07 | 7.57 | 8.20 | 8.94 | 10.81 |
| A2-B3-lexicase-noisy | 188 | 8.09 | 7.57 | 8.29 | 8.93 | 10.70 |
| A2-B5-ds-lexicase-10-noisy | 1907 | 8.15 | 7.57 | 8.28 | 8.90 | 10.62 |

## What the light run suggests

1. **Evolution beats the hand-written expert in every A2 arm.** Champions take about 8.1–8.2 points
   per hand against the training mix (expert: 7.86) and about 7.55–7.68 against three experts
   (expert itself: 7.50). They also beat the "highest" player, which was never seen in training,
   so the gains are not only exploitation of the training opponents.
2. **The case definition matters more than the selection method.** Kruskal-Wallis across A1–A4 is
   significant on every test table (p = 0.003 against the training mix). Cluster cases (A3) and
   split-by-trick cases (A4) are clearly worse. With only around 30 clusters, a 10% down-sample leaves
   3 cases per generation, so lexicase picks from about 4 distinct parents, and diversity collapses
   (`diversity_cases.png`). Trick-level cases reward winning individual tricks, which is not the same
   as scoring well over the hand.
3. **Selection methods are close, and down-sampled tournament leads.** Within A2 the Kruskal-Wallis
   test against the training mix is significant (p = 0.028), but no pair survives Holm correction.
   Down-sampled tournament (B2) has the best median, consistent with Geiger et al. (2025), and
   down-sampled lexicase at 10% (B5) is a close second. Down-sampling at 5% is worst: the subsample
   is too small to tell parents apart.
4. **Lexicase keeps more diversity, as expected.** Full lexicase selects about 130 distinct parents per
   generation, against about 80 for tournament (`diversity_selection.png`). The light run does not
   show this turning into stronger champions.
5. **Stochastic opponents made no detectable difference** (noise group Kruskal-Wallis p = 0.23). With
   one random seat out of three, the noise added by the random opponent is small next to the
   variation between deals (σ_n ≈ 1.6 points across duplicate cases).
6. **Runs plateau early.** Validation curves flatten after about 5 million hands (`curves_*.png`) and
   trees grow towards the 100-node cap (median champion 73 nodes). Most of the 30 million hand
   budget therefore goes to arms that have already converged, which narrows the differences between
   them.

## Implications for the full run

- Use 30 seeds per arm: the observed spreads (IQR about 0.1 point) need that many to separate
  medians 0.1–0.15 apart.
- The plateau suggests that either the feature set and representation limit strength, or the
  training opponents are too easy to exploit. A stronger opponent (ISMCTS) and larger training
  pools should spread the arms out more than a larger budget would.
- Scale cluster cases (A3) with the pool, or give them a higher down-sampling rate, so they are
  not starved of cases.
- Bloat control (a lower size cap or parsimony pressure) would help interpretability, one of the
  project's goals.
