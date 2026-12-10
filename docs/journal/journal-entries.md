# Céim: Research Journal Entries

| Name | Student ID |
| --- | --- |
| Frederick Sheppard | 23361433 |
| Tóla Bowen MacCurtáin | 23383372 |

---

## Entry 1: Scoping the project and choosing a domain
**16–20 November 2026**

We set up the repository, the IEEE report template and this journal. Most of the week went on
generating and filtering project ideas, with a focus on problems that can be represented as trees
or grammars. We were drawn to evolving source code, but much of what Grammatical Evolution can do
there now overlaps with what coding LLMs already do well, and we did not want the project to turn
into a comparison with LLMs. We also considered evolving LLM prompts, an air-traffic take-off and
landing scheduler, and a probability-tree balancer for a video game.

We settled on evolving a player for the Irish card game 25 / 45. The rules are easy to encode, the
scoring system gives us a fitness function for free, and the game has real strategic depth: a
player often has to give up a trick now to win later. We had two goals: a computer player we can
play against, and a decision tree a person can read and learn strategy from.

**Papers read**
- *Selected:* Koza (1992), *Genetic Programming: On the Programming of Computers by Means of
  Natural Selection*, MIT Press. Our starting point for tree-based GP.
- *Ruled out:* O'Neill & Ryan (2001), "Grammatical Evolution", *IEEE Transactions on
  Evolutionary Computation* 5(4). Considered for the code-evolution idea. Our final problem has a
  small, fixed set of functions and features, so plain tree GP is simpler and gives the same
  expressiveness.
- *Ruled out:* Guo et al. (2024), "Connecting Large Language Models with Evolutionary Algorithms
  Yields Powerful Prompt Optimizers" (EvoPrompt), *ICLR 2024*. Read for the prompt-evolution
  idea, where an LLM performs the crossover and mutation. Interesting, but expensive to run and
  hard to evaluate rigorously within the module's timeframe.
- *Ruled out:* Lehman et al. (2022), "Evolution through Large Models", arXiv:2206.08896. Same
  reasoning as EvoPrompt.

**Decisions:** Project domain fixed as 25 / 45. Rust for the engine, since we expect to need
hundreds of millions of simulated hands.

---

## Entry 2: Literature review on imperfect-information card games
**19–22 November 2026**

Before writing any code we surveyed how others have built players for trick-taking and
imperfect-information games, so we could place our approach among them. 45 has four players,
hidden hands, no partnerships, and is not zero-sum between two sides. Many of the strongest
methods are built for two-player zero-sum games and do not transfer cleanly.

We chose a **card-scoring GP tree**: at each decision the tree is evaluated once per legal card,
using features of that card and the game state, and the player plays the highest-scoring card.
This keeps the evolved strategy small and readable, which serves our second goal directly.

**Papers read**
- *Selected (as a reference player, not as our method):* Ginsberg (2001), "GIB: Imperfect
  Information in a Computationally Challenging Game", *JAIR* 14. Perfect-information Monte Carlo
  (PIMC) sampling for Bridge.
- *Selected (as a reference player):* Long, Sturtevant, Buro & Furtak (2010), "Understanding the
  Success of Perfect Information Monte Carlo Sampling in Game Tree Search", *AAAI 2010*. Explains
  when PIMC works well, which supported using it as a strong benchmark for trick-taking games.
- *Ruled out:* Cowling, Powley & Whitehouse (2012), "Information Set Monte Carlo Tree Search",
  *IEEE TCIAIG* 4(2). Strong, but the result is a search procedure rather than an evolved,
  readable policy.
- *Ruled out:* Zinkevich, Johanson, Bowling & Piccione (2007), "Regret Minimization in Games with
  Incomplete Information", *NeurIPS 2007* (CFR). Its guarantees are for two-player zero-sum games,
  and it is not evolutionary.
- *Ruled out:* Brown & Sandholm (2019), "Superhuman AI for Multiplayer Poker", *Science* 365.
  Shows multiplayer imperfect-information play is possible, but needs compute far beyond ours.
- *Ruled out:* Stanley & Miikkulainen (2002), "Evolving Neural Networks through Augmenting
  Topologies", *Evolutionary Computation* 10(2) (NEAT). An evolved network would not give a
  human-readable strategy.

**Decisions:** Tree GP over a fixed feature set. Search-based players are kept only as
benchmarks.

---

## Entry 3: Ruleset, game engine and baseline players
**21–23 November 2026**

We wrote down the exact ruleset our engine implements (`docs/ruleset.md`), using pagat.com as the
reference and noting each place where we differ: the A♥ is always a trump, robbing the turn-up,
reneging rules for top trumps, and 5 points per trick plus a 5-point bonus for the trick holding
the best trump, so each hand distributes 30 points. The engine always treats seat 3 as dealer.
Experiments rotate agents through all seats to remove positional bias.

We then built the engine in Rust with bitboard card sets, and four hand-written baseline players:

- **random**: plays any legal card.
- **greedy**: wins as cheaply as possible, otherwise dumps its lowest card.
- **expert**: a simple card-counting heuristic (plays a trump no unseen trump can beat, otherwise
  keeps trumps).
- **highest**: always plays its strongest card. Used only as a held-out test opponent.

Evaluation uses **duplicate deals**: the evolved player plays each deal from every seat against
the same opponents, which removes a large share of the luck of the deal from comparisons. The
training table is a mix of greedy, expert and random opponents. Baseline levels on the training
mix were random 6.49, greedy 7.55 and expert 7.86 points per hand.

**Decisions:** Duplicate evaluation everywhere. Held-out test tables (three copies of each
baseline plus the training mix) never used during evolution.

---

## Entry 4: Designing the structure of the experiments
**22–24 November 2026**

Our research question is how the **selection method** affects evolved card players: in
particular, whether lexicase-family selection beats tournament selection when each training case
is a noisy card game rather than a clean input/output pair. We designed a structured set of arms:

- **Case definitions (A):** A1 atomic (one hand per case), A2 duplicate (one deal from all four
  seats), A3 cluster (hands bucketed by seat, trump count and whether a top-three trump is held),
  A4 split (each trick of a hand is its own case).
- **Selection methods (B):** B1 tournament (size 7), B2 down-sampled tournament (10%), B3
  lexicase, B4 ε-lexicase (automatic ε by median absolute deviation), B5 down-sampled lexicase (5%
  and 10%), B6 informed down-sampled lexicase (10%).
- **Noise group:** deterministic versus stochastic opponents for B1, B3 and B5.

Every arm runs on a **fixed budget of simulated hands**, not generations. Down-sampled methods
evaluate fewer cases per generation and therefore get more generations, which matches how they are
compared in the literature. We generated three configs from one script: *smoke* (1 seed), *light*
(5 seeds, population 200, 30M hands) and *full* (30 seeds, population 500, 300M hands). The
statistics plan was Kruskal-Wallis across arms, pairwise Mann-Whitney U with Holm correction, and
the Vargha-Delaney A12 effect size.

**Papers read**
- *Selected:* Spector (2012), "Assessment of Problem Modality by Differential Performance of
  Lexicase Selection in Genetic Programming: A Preliminary Report", *GECCO Companion*.
- *Selected:* Helmuth, Spector & Matheson (2015), "Solving Uncompromising Problems with Lexicase
  Selection", *IEEE Transactions on Evolutionary Computation* 19(5).
- *Selected:* La Cava, Spector & Danai (2016), "Epsilon-Lexicase Selection for Regression",
  *GECCO 2016*. Basis for B4 and its automatic ε.
- *Selected:* Hernandez, Lalejini, Dolson & Ofria (2019), "Random Subsampling Improves
  Performance in Lexicase Selection", *GECCO Companion*. Basis for B5.
- *Selected:* Helmuth & Spector (2021), "Problem-Solving Benefits of Down-Sampled Lexicase
  Selection", *Artificial Life* 27(3–4). Motivated the fixed-evaluation-budget comparison.
- *Selected:* Boldi et al. (2024), "Informed Down-Sampled Lexicase Selection: Identifying
  Productive Training Cases for Efficient Problem Solving", *Evolutionary Computation* 32(4).
  Basis for B6 (farthest-first case selection).
- *Selected:* Vargha & Delaney (2000), "A Critique and Improvement of the CL Common Language
  Effect Size Statistics of McGraw and Wong", *JEBS* 25(2). A12 effect size.
- *Selected:* Arcuri & Briand (2011), "A Practical Guide for Using Statistical Tests to Assess
  Randomized Algorithms in Software Engineering", *ICSE 2011*. Number of seeds, nonparametric
  tests, effect sizes.
- *Ruled out:* Lehman & Stanley (2011), "Abandoning Objectives: Evolution Through the Search for
  Novelty Alone", *Evolutionary Computation* 19(2). We have a clear objective, and adding
  novelty search would muddy the selection comparison.

---

## Entry 5: Evolving the first agents: the 5-seed run and our presentation
**24–27 November 2026**

We implemented the GP system: ramped half-and-half initialisation (depth 2–5), subtree crossover
(p = 0.9) and mutation, elitism of 1, and a size cap of 100 nodes and depth 12. We ran the smoke
config to check the pipeline end to end, then the light run: all 13 arms over 5 seeds,
on 24–25 November.

**Results (mean held-out points per hand vs the training mix, 2,000 deals):**
- Every A2 selection arm beat the expert baseline (7.86): down-sampled lexicase 10% was highest
  at 8.17, then down-sampled tournament at 8.13, ε-lexicase 8.12, informed down-sampled lexicase
  8.10, tournament 8.10 and full lexicase 8.08.
- Case definition mattered more than selection method: cluster (A3, 7.57) and split (A4, 7.76)
  cases fell below the expert, and atomic cases (A1, 8.02) were weaker than duplicate (A2).
- Stochastic opponents made no consistent difference across methods.

We analysed the results with Kruskal-Wallis, pairwise Mann-Whitney tests with Holm correction
and A12, and plotted learning curves, population diversity and held-out scores for each group of
arms. We built our presentation around these preliminary results: the research question, the
experiment design, the light-run results and our predictions for the full run.

The evolved agents play sensibly, but the gaps between selection methods were small, and the
learning curves flattened well before the budget ran out. Before scaling up to 30 seeds we needed
to know *why* the runs plateau, so that the full run would not just repeat the light run's limits
at greater cost.

---

## Entry 6: Planning the scale-up: plateau investigation and headroom
**30 November – 2 December 2026**

Our first step in planning the full run was to check whether the plateau is a ceiling of the
game or a limit of our setup. We built two reference players: a **clairvoyant best response** (sees every card; an upper bound, not a fair
player) and a **PIMC** player (samples hidden hands consistent with what it has seen). On the
training mix over 20,000 deals: greedy 7.55, expert 7.86, PIMC 8.39, clairvoyant 10.49. Our
agents at around 8.15 had closed about half the gap between expert and PIMC, so there was room to
improve.

We then ran pilot rounds of 10 seeds each, comparing every change against the same-seed baseline:

- **Round 1 (baseline):** light settings at twice the budget, for down-sampled tournament and
  down-sampled lexicase.
- **Round 2:** one change at a time on down-sampled tournament: fresh deals every generation,
  8 extra card features, more mutation (p_crossover 0.5), multiple training tables, and a hall
  of fame of recent champions as opponents. Fresh deals and more mutation helped.
- **Round 3:** a tournament × lexicase factorial with an **elite ratchet** (a new elite must beat
  the current one on a fixed set of 1,000 duplicate deals). Ratchet + fresh deals + mutation was
  best for both methods (tournament 8.24, lexicase 8.25).
- **Round 4:** variations on that setting. Removing the ratchet hurt lexicase (8.09). Mostly
  mutation, a larger population and a larger size cap made no clear difference. Three times the
  budget gave the best single result (tournament 8.29).

Together the pilot rounds told us which two settings to scale up: the original selection arms,
and the improved setting from round 3. We also added exact champion files, an s-expression parser and a `rescore` command, so every
champion can be re-evaluated on the same 20,000 held-out deals.

**Papers read**
- *Selected:* Rosin & Belew (1997), "New Methods for Competitive Coevolution", *Evolutionary
  Computation* 5(1). Hall-of-fame opponents (round 2).
- *Selected:* Poli, Langdon & McPhee (2008), *A Field Guide to Genetic Programming*. Guidance on
  crossover versus mutation balance, size limits and bloat (rounds 2 and 4).
- *Revisited:* Ginsberg (2001) and Long et al. (2010) when implementing the PIMC reference player.

---

## Entry 7: Pre-registration and the full 30-seed experimental run
**2–3 December 2026**

The pilot rounds tested many changes, so any one of them could look good by chance. Before the
final experiment we **pre-registered** the analysis: the primary comparison, the test, the
equivalence margin and the decision labels were fixed before any confirmatory data existed.

- **Design:** 30 seeds per arm in two settings. *Original*: down-sampled tournament vs
  down-sampled lexicase (10%). *Improved*: both with ratchet + fresh deals + p_crossover 0.5.
  Seeds 0–9 reuse the identical pilot runs, and seeds 10–29 are new.
- **Primary outcome:** Δ = tournament − lexicase in mean points per hand on the training mix,
  rescored on 20,000 held-out deals.
- **Analysis:** Welch 95% and 90% CIs, a studentised permutation test, Holm correction across the
  two settings, TOST equivalence at ±0.05 points per hand, A12 with a BCa bootstrap CI, and
  Brunner-Munzel and exact Mann-Whitney as robustness checks. Labels: better / worse /
  equivalent / inconclusive.

The run was interrupted partway through, so we added `run --resume` to finish only the missing
seeds without repeating any.

**Papers read**
- *Selected:* Lakens (2017), "Equivalence Tests: A Practical Primer for t Tests, Correlations,
  and Meta-Analyses", *Social Psychological and Personality Science* 8(4). TOST.
- *Selected:* Holm (1979), "A Simple Sequentially Rejective Multiple Test Procedure",
  *Scandinavian Journal of Statistics* 6(2).
- *Selected:* Brunner & Munzel (2000), "The Nonparametric Behrens-Fisher Problem: Asymptotic
  Theory and a Small-Sample Approximation", *Biometrical Journal* 42(1).
- *Selected:* Efron (1987), "Better Bootstrap Confidence Intervals", *JASA* 82(397). BCa
  intervals for A12.

---

## Entry 8: Results, per-seat analysis and evolved strategies
**3–4 December 2026**

**Confirmatory results (30 seeds each, training mix):**
- *Original setting:* tournament 8.18 vs lexicase 8.13, Δ = +0.046 (95% CI 0.001 to 0.090),
  permutation p = 0.046, Holm-adjusted p = 0.092. **Inconclusive**: a possible small edge for
  tournament that does not survive correction.
- *Improved setting:* tournament 8.25 vs lexicase 8.24, Δ = +0.007 (95% CI −0.021 to 0.036),
  TOST p = 0.002. **Equivalent** within ±0.05 points per hand.

Both improved arms beat the expert (7.86) by about 0.4 points per hand and close roughly 70% of
the gap between the expert and PIMC (8.40). Once the training setup was fixed, the choice between
tournament and lexicase stopped mattering. The setup itself (fresh deals, more mutation and the
ratchet) mattered more than the selection method. Per seat, almost all of the gain over the expert comes
from seats 0–2. From the dealer seat (3) the evolved players barely beat the expert (+0.00 to
+0.14), and even PIMC gains only +0.23 there, which suggests the dealer's play is close to
solved by simple heuristics.
We produced strip, forest and per-seat plots, plus a forest plot of the final run alone. We
documented the results, figures and per-seed tables in the repository ahead of the code
submission deadline on 4 December.

**Evolved agents:** we printed the median-scoring champion of each method. The tournament
champion (seed 8) has 47 nodes at depth 8. The lexicase champion (seed 25) has 91 nodes at depth
12. Both lean on the same features: *would_win*, *position*, *trick_no* and *value*. The smaller
tournament tree is the better candidate for a human-readable strategy.

**Next steps:** write up the report in the IEEE template, and rebuild our presentation around
the full results for demo day.

---

## Entry 9: Writing the report and preparing for demo day
**7–11 December 2026**

With the code submitted, we spent the week on the report and on preparing to present.

**Report.** We began filling in the IEEE template with the structure we agreed early in the
week:
- *Introduction:* 45 as a GP problem, and our two goals (a player, and a readable strategy).
- *Background:* tree GP, lexicase selection and its down-sampled and informed variants, and PIMC
  as a benchmark for trick-taking games.
- *Method:* the engine and ruleset, the card-scoring representation, case definitions, selection
  methods, the fixed budget of hands and duplicate evaluation.
- *Results:* the light run, the plateau investigation (reported as exploratory) and the 30-seed
  run (reported as pre-registered and confirmatory), kept clearly apart.
- *Discussion:* what equivalence between tournament and lexicase means here, why the training
  setup mattered more than the selection method, and what the champion trees show.
- *Limitations:* one training mix of opponents, a fixed feature set, and a PIMC reference that
  knows which kind of player sits in each seat.

Most of the time went into choosing the figures that carry the argument (the final-run forest
plot, the every-seed strip plot, the per-seat plot and the pilot convergence curves), writing the
method precisely enough for someone to reproduce it, and gathering our references into the
bibliography. We split the sections between us and reviewed each other's drafts.

**Demo day.** We rebuilt the presentation from our light-run version around the full results:
- The story: research question, experiment design, the plateau, the fixes, and the final answer
  (tournament and lexicase are equivalent once the training setup is fixed).
- We cut the slides down to the key figures and moved the detail to backup slides.
- We split the talk between us and rehearsed it until it fitted the time slot.
- We practised walking through one champion tree on an example hand, to show how it picks a card.
- We prepared answers to likely questions: why duplicate deals, why a budget of hands rather than
  generations, what "equivalent" means statistically, and how far the agents are from PIMC.

We presented on Friday 11 December.
