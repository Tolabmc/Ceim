// Compile from the repository root: typst compile --root docs docs/report/report.typ
#import "@preview/charged-ieee:0.1.4": ieee
#import "@preview/fletcher:0.5.8" as fletcher: diagram, edge, node

#show: ieee.with(
  title: [Tournament or Lexicase? Selection for Evolving Players of the Card Game 45],
  abstract: [
    Lexicase selection is widely reported to outperform tournament selection in genetic programming, yet a recent re-evaluation found that down-sampled tournament selection matches it when budgets are equal. We test that finding in a new setting: evolving players of 45, an Irish trick-taking card game whose fitness signal is noisy, compromising and dependent on the opponents. We built a controlled genetic programming system in which the two selection methods share everything else, and compared them over 30 seeds per configuration on unseen deals against three opponent tables. Every evolved player beats a hand-written card-counting expert, and no difference between the two selection methods could be detected. Lexicase keeps more distinct parents but gains no strength from them. Much of the system's strength comes from how it handles noise in training, through an elite ratchet and fresh training deals every generation.
  ],
  authors: (
    (name: "Frederick Sheppard", department: [Student ID 23361433]),
    (name: "Tóla Bowen MacCurtáin", department: [Student ID 23383372]),
  ),
  bibliography: bibliography("refs.bib"),
  figure-supplement: [Fig.],
  paper-size: "a4",
)

#let fig = "../figures/"
#let tour = rgb("#0072B2")
#let lex = rgb("#D55E00")
#let muted = rgb("#6b7280")
#let rule-table(..args) = table(
  stroke: (x, y) => if y <= 1 { (top: 0.5pt) },
  inset: (x: 4pt, y: 3pt),
  ..args,
)
#let box-node(pos, body, name: none, fill: white) = node(
  pos,
  body,
  name: name,
  fill: fill,
  stroke: 0.6pt + rgb("#9ca3af"),
  corner-radius: 3pt,
  inset: 5pt,
)
#let todo(body) = block(fill: rgb("#fff4d6"), inset: 6pt, radius: 3pt, width: 100%)[TODO: #body]

= Introduction
Genetic programming (GP) evolves programs by selecting parents from a population, varying them and keeping the offspring @koza1992 @poli2008. How parents are selected shapes everything that follows. Tournament selection, which picks the best of a few randomly drawn individuals by aggregate fitness @goldberg1991, has long been the default. Lexicase selection @spector2012 @helmuth2015 instead filters the population through the training cases one at a time in a random order, so that an individual that is excellent on some cases can be chosen even if its average is mediocre. A decade of studies has reported that lexicase solves more program synthesis problems and keeps more diversity than tournament selection @helmuth2015 @helmuth2015psb. Geiger et al. @geiger2025 recently questioned this, showing that tournament selection on a random down-sample of the cases performs as well as ε-lexicase once the comparison is fair.

These studies use deterministic problems with exact answers. We ask whether the conclusion holds in a very different domain: learning to play 45, a four-player trick-taking card game. Fitness there is a score averaged over random deals, so it is noisy; a deal cannot be "solved", only played well or badly; and the score depends on who sits at the table. These are the opposite of the "uncompromising" problems on which lexicase is said to thrive @helmuth2015.

Our contributions are:
- a GP system for 45 in which tournament and lexicase selection are interchangeable and everything else is held fixed: the initial population, the training deals, the variation operators and a budget counted in simulated hands;
- a pre-registered comparison of the two methods over 30 seeds each, scored on 20,000 unseen deals against three opponent tables, with a reference ladder from a random player to a perfect-information bound;
- an elite ratchet and fresh training deals, which make the training robust to noise, evaluated by ablation and a sensitivity study.

= Background and related work <sec:lit>

== Genetic programming
Koza's tree-based GP @koza1992 represents programs as expression trees over a function set and a terminal set, initialises them with ramped half-and-half and varies them with subtree crossover, choosing internal nodes as crossover points 90% of the time. Poli et al. @poli2008 survey the standard practice our system follows, including protected division and size limits. Tree size tends to grow without improving fitness (bloat); a hard limit on size or depth is the simplest and among the most effective controls @luke2006.

== Lexicase selection and its variants
Lexicase selection @spector2012 @helmuth2015 selects each parent by shuffling the training cases and repeatedly discarding every individual that is not elite on the next case. It was introduced for "uncompromising" problems, where a solution must be correct on every case and no case may be traded for another @helmuth2015. ε-lexicase @lacava2016 extends it to continuous errors by treating individuals within a tolerance (the median absolute deviation of the case's errors) as tied. Random down-sampling evaluates each generation on a small random subset of the cases, which buys more generations for the same number of evaluations and improves lexicase on program synthesis @hernandez2019 @ferguson2020. Informed down-sampling chooses a subset of cases that are as distinct as possible @boldi2024.

== The re-evaluation
Geiger et al. @geiger2025 argue that much of lexicase's reported advantage comes from comparisons in which tournament selection was not given the same benefits. When tournament selection also uses down-sampling and both methods receive the same budget, they find that tournament selection performs as well as ε-lexicase, and that lexicase's greater diversity does not necessarily translate into better solutions. Our study tests this claim outside program synthesis and symbolic regression.

== Noise and evolutionary algorithms
In a noisy fitness function, the best-looking individual may simply have been lucky. Tournament selection is known to be affected by noise in a predictable way: the noise effectively lowers the selection pressure @miller1995. Jin and Branke @jin2005 survey the standard remedies, which include re-evaluation, larger samples and keeping the elite on a separate, more reliable evaluation. Our elite ratchet (@sec:enh) is one such remedy.

== Artificial intelligence for card games
Search dominates card-game play, from Ginsberg's Bridge player GIB @ginsberg2001, which samples the hidden cards and solves each sample, to information set Monte Carlo tree search @cowling2012. Evolved players are rarer; GP has produced competitive players for board games such as backgammon @azaria2005, and Sipper @sipper2011 reviews GP in games more widely. We know of no published work on 45 or its relative Twenty-Five @pagat45.

== How performance is measured
The lexicase literature reports the success rate: the share of runs, usually 100, that find a program passing every held-out test case of a benchmark such as PSB @helmuth2015psb or PSB2 @helmuth2021psb2. Regression studies report test error @lacava2016. Game-playing studies report the score or win rate against fixed reference opponents over many games @ginsberg2001 @azaria2005; in Bridge, duplicate play, where the same deal is played from every seat, cancels the luck of the cards. Arcuri and Briand @arcuri2011 recommend, for any randomised algorithm, at least 30 runs per configuration, rank-based tests and the Vargha–Delaney effect size $A_12$ @vargha2000.

== What we take from this
No published scores exist for 45, so we cannot benchmark against reported numbers. Instead, we test a published finding, Geiger et al.'s finding that the two methods perform alike @geiger2025, under matched conditions. From the game-playing literature we take the score against fixed opponents on unseen, duplicate deals as our measure of performance; from the lexicase literature, a success rate (here, beating a hand-written expert); and from Arcuri and Briand, the number of runs and the statistics. The hand-written players and a clairvoyant bound provide absolute points of reference where published scores would normally go.

= The problem: 45
45 is played by four players, each for themselves, with a standard deck. Each receives five cards and the next card is turned up to set trumps. The Ace of Hearts is always a trump. In every trump suit, the top three trumps are the Five of trumps, the Jack of trumps and the Ace of Hearts, followed by the Ace of trumps; below the court cards, the order of the plain cards is "highest in red, lowest in black". A player holding the Ace of trumps (or the dealer, if an Ace is turned up) robs: they take the turned-up card and discard their weakest card. A player who holds a card of the suit led must either follow suit or play a trump. When a trump is led, the four top trumps may be held back (reneged) if the card led is a lower trump. Each trick is worth 5 points and the trick containing the highest trump of the hand earns a further 5, so every hand shares out exactly 30 points. A fair share is therefore 7.5 points per hand.

Our engine implements these rules, with two simplifications. Robbing is automatic and always taken, so the only decision a player makes is which card to play.

The game is hard for an evolutionary algorithm in three ways. The deal dominates the score: a strong hand wins regardless of play. Information is hidden: a player sees only its own five cards and the cards played. And the value of a decision depends on the opponents, so fitness is defined only relative to a set of opponents.

= System design <sec:design>

== Architecture
@fig:modules shows the module structure and @fig:flow the flow of one run. The evolution module owns the generation loop, budget and elite, and draws on the operators, the GP module and the evaluation module, which plays duplicate deals against the opponents. Every player, evolved or hand-written, plays through one game engine. Python scripts produce the statistics and figures from the results.

#figure(
  placement: top,
  scope: "parent",
  {
    set text(size: 7.5pt)
    diagram(
      spacing: (6mm, 5mm),
      edge-stroke: 0.6pt + muted,
      box-node((1.5, 0), [Command line \ run · rescore · reference players], name: <cli>),
      box-node((1.5, 1), [Experiment \ configurations × seeds, held-out scoring, results], name: <exp>),
      box-node((0.5, 2), [Evolution \ generation loop, budget, elite ratchet], name: <run>),
      box-node((2.5, 2), [Evaluation \ duplicate deals, every seat], name: <eval>),
      box-node((0, 3), [Operators \ cases · down-sampling · selection], name: <evo>),
      box-node((1.5, 3), [GP \ trees · features · variation], name: <gp>),
      box-node((3, 3), [Players \ random · greedy · expert · clairvoyant], name: <agents>),
      box-node((1.5, 4), [Game engine \ cards · rules · hands], name: <engine>),
      box-node((3.2, 1), [Analysis (Python) \ statistics, figures], name: <py>),
      edge(<cli>, <exp>, "-|>"),
      edge(<exp>, <run>, "-|>"),
      edge(<exp>, <eval>, "-|>"),
      edge(<run>, <evo>, "-|>"),
      edge(<run>, <gp>, "-|>"),
      edge(<run>, <eval>, "-|>"),
      edge(<eval>, <agents>, "-|>"),
      edge(<eval>, <gp>, "-|>"),
      edge(<gp>, <engine>, "-|>"),
      edge(<agents>, <engine>, "-|>"),
      edge(<eval>, <engine>, "-|>"),
      edge(<exp>, <py>, "--|>", label: text(fill: muted)[results]),
    )
  },
  caption: [Module structure. Arrows point from a module to the modules it uses.],
) <fig:modules>

#figure(
  placement: top,
  scope: "parent",
  {
    set text(size: 7.5pt)
    diagram(
      spacing: (7mm, 6mm),
      edge-stroke: 0.6pt + muted,
      box-node((0, 0), [Initialise \ 200 trees, ramped half-and-half], name: <init>),
      box-node((1, 0), [Fresh training pool \ 200 new deals], name: <deals>),
      box-node((2, 0), [Down-sample \ random 10% → 20 deals], name: <ds>),
      box-node(
        (3, 0),
        [Evaluate \ each tree plays each deal from \ all 4 seats vs greedy · expert · random],
        name: <evalb>,
      ),
      box-node((3, 1), [Score matrix \ points per hand, tree × deal], name: <m>),
      box-node((2, 1), [Elite ratchet \ top 3 + elite re-scored on \ 1,000 fixed deals; best kept], name: <rat>),
      box-node((1, 1), [Budget left? \ 60M hands], name: <bud>, fill: rgb("#f3f4f6")),
      box-node(
        (1, 2),
        [Select parents \ #text(fill: tour)[tournament (size 7) on the mean] \ or #text(fill: lex)[lexicase on the 20 deals]],
        name: <sel>,
      ),
      box-node((2, 2), [Vary \ crossover p = 0.5 \ mutation p = 0.5], name: <var>),
      box-node((3, 2), [Replace \ elite + 199 offspring], name: <rep>),
      box-node((0, 1), [Champion \ the ratchet's elite], name: <champ>),
      box-node((0, 2), [Held-out test \ 20,000 unseen deals, 3 tables], name: <test>),
      edge(<init>, <deals>, "-|>"),
      edge(<deals>, <ds>, "-|>"),
      edge(<ds>, <evalb>, "-|>"),
      edge(<evalb>, <m>, "-|>"),
      edge(<m>, <rat>, "-|>"),
      edge(<rat>, <bud>, "-|>"),
      edge(<bud>, <sel>, "-|>", label: [yes], label-side: left),
      edge(<bud>, <champ>, "-|>", label: [no], label-side: right),
      edge(<sel>, <var>, "-|>"),
      edge(<var>, <rep>, "-|>"),
      edge(<rep>, (3.8, 2), (3.8, -0.7), (1, -0.7), <deals>, "-|>", label: [next generation], label-pos: 0.6),
      edge(<champ>, <test>, "-|>"),
    )
  },
  caption: [Flow of one run. Only the selection step differs between the two methods.],
) <fig:flow>

== Representation
Each individual is a card-scoring expression tree. At every decision it is evaluated once per legal card and the highest-scoring card is played, so one tree is a complete strategy for every trick and seat. The function set is $+$, $-$, $times$, protected $div$ (division by near-zero returns 1), $max$, $min$, negation and a four-argument conditional `if>` (`(if> a b c d)` returns `c` if $a > b$, otherwise `d`). Values are clamped to $plus.minus 10^6$, so every tree is safe to evaluate. The terminals are the 16 features of @tab:features and constants in $[-1, 1]$.

=== What an individual knows
We give each individual a large amount of information so that evolution does not have to discover how the game works. The engine passes the tree only legal cards, so it never has to learn to follow suit or when a trump may be reneged. The features, each scaled to lie between 0 and 1, then describe each card and the situation in the terms a player thinks in; what remains for evolution is a strategy, deciding how much weight to give each fact and when.

#figure(
  placement: top,
  rule-table(
    columns: (auto, 1fr),
    align: (left, left),
    table.header[Feature][Meaning],
    table.cell(colspan: 2)[_The candidate card_],
    [`value`],
    [Strength in the combined order (plain cards below trumps), out of 34],
    [`is_trump`],
    [The card is a trump (including the Ace of Hearts)],
    [`is_renege`],
    [The card is the Five or Jack of trumps, the Ace of Hearts or the Ace of trumps],
    [`follows_led`],
    [The card is of the suit led],
    [`would_win`],
    [The card would currently win the trick (always 1 when leading)],
    [`is_master`],
    [No unseen card of its suit can beat it],
    [`beats_best_trump`],
    [It is higher than every trump played so far this hand],
    table.cell(colspan: 2)[_The trick_],
    [`position`],
    [Cards already played to the trick: 0, ⅓, ⅔ or 1],
    [`is_last`],
    [The player is last to play to the trick],
    [`winning_power`],
    [Strength of the card currently winning the trick],
    table.cell(colspan: 2)[_The hand so far_],
    [`trick_no`],
    [Trick number, 0 to 1],
    [`my_tricks`],
    [Tricks the player has won, out of 5],
    [`max_opp_tricks`],
    [Most tricks won by any one opponent, out of 5],
    [`trumps_in_hand`],
    [Trumps held, out of 5],
    [`num_legal`],
    [Number of legal cards, out of 5],
    table.cell(colspan: 2)[_Card counting_],
    [`unseen_trumps`],
    [Trumps neither held nor played, out of 14],
  ),
  caption: [The 16 features available to every tree.],
) <tab:features>

The card features carry most of the game's mechanics. `value` already encodes the unusual ranking of 45, with the Five of trumps, the Jack of trumps and the Ace of Hearts at the top and plain suits ranked highest in red and lowest in black. `would_win` performs the whole calculation of who takes the trick, `is_renege` marks the trumps that may be held back, and `beats_best_trump` marks a trump in line for the 5-point bonus. Card counting is done for the individual too: `unseen_trumps` and `is_master` are derived from every card played so far, so the features act as the tree's memory, even though the tree itself is a pure function of the current situation.

With this information a very small tree already plays sensibly: `(if> would_win 0.5 (- 1 value) (neg value))` wins as cheaply as it can and otherwise throws its weakest card, the greedy player's rule when following. The search therefore starts near reasonable strategies and spends its budget refining them.

== Fitness function
Fitness is points per hand, the game's own score (0 to 30). A training case is one duplicate deal: the tree plays the same deal from all four seats against greedy, the expert and the random player, and the case score is the mean over the seats, which cancels most of the luck of the cards and the seat. Each generation, every tree is evaluated on a random 10% of a pool of 200 deals (20 cases, 80 hands). Tournament selection uses the mean of the case scores; lexicase uses them one by one. Outcomes are cached, so an unchanged tree is never replayed.

== Initialisation
The population of 200 is built by ramped half-and-half @koza1992 over depths 2 to 5. It depends only on the seed, as do the training deals, so both methods start from identical populations with identical deals.

== Selection
Tournament selection returns the individual with the highest mean score out of seven drawn at random. Lexicase selection shuffles the 20 cases and keeps only the individuals that are best on each case in turn, until one remains or the cases run out. ε-lexicase @lacava2016 and informed down-sampling @boldi2024 are also implemented.

== Variation
Each offspring comes from one operator: subtree crossover (probability 0.5, choosing function nodes 90% of the time @koza1992) or mutation, which either replaces a random subtree with a new one or changes a single node. Offspring must stay within 100 nodes and depth 12 @luke2006.

== Replacement and termination
Replacement is generational with one elite, chosen by the elite ratchet below. A run stops at a budget of 60 million simulated hands, counting every hand played, including the elite's re-scoring. We count hands rather than generations so that every method receives the same amount of game play. The champion is the final elite.

== Enhancements <sec:enh>
Elite ratchet. Twenty deals is a small sample, so the best tree in a generation is often just the luckiest. Each generation, the top three trees and the current elite are re-scored on a fixed set of 1,000 duplicate deals, and the best becomes the elite. The elite can only be replaced by a tree that is better on the same deals, so its quality cannot fall because of a lucky draw @jin2005.

Fresh deals. With a fixed pool, the population gradually fits those particular hands. Drawing a new pool every generation stops this.

Together with a crossover rate of 0.5 instead of 0.9, these form the setting used in the main results; their effect is measured in @sec:sens.

== Parameter settings
@tab:params lists the parameters and the reason for each value. Where a value was chosen by experiment, the evidence is in @sec:sens.

#figure(
  placement: top,
  scope: "parent",
  rule-table(
    columns: (auto, auto, 1fr),
    align: (left, left, left),
    table.header[Parameter][Value][Rationale],
    [Population],
    [200],
    [Population 500 gave no gain at the same budget; a smaller population gets more generations.],
    [Training pool],
    [200 deals, new each generation],
    [A fixed pool was overfitted; fresh deals stop the population fitting one set of hands.],
    [Down-sampling],
    [random 10% (20 deals)],
    [About ten times as many generations per hand @hernandez2019 @geiger2025; 5% left too little signal to rank individuals.],
    [Budget],
    [60M hands],
    [Most of the gain comes in the first 10M hands; three times the budget added little.],
    [Tournament size],
    [7],
    [A common GP default giving moderate selection pressure @poli2008.],
    [Crossover / mutation],
    [0.5 / 0.5],
    [0.5 beat 0.9 by about 0.08 points per hand; 0.1 gave no further gain.],
    [Elitism],
    [1, with ratchet (top 3, 1,000 deals)],
    [Without the ratchet the elite was often the luckiest tree on 20 deals.],
    [Size / depth limit],
    [100 nodes / 12],
    [Bloat control @luke2006; a limit of 200 doubled tree size with no gain.],
    [Initial depth],
    [2–5],
    [Ramped half-and-half covers small and medium trees @koza1992.],
    [Opponents],
    [greedy, expert, random],
    [A mix of styles; a hall of fame of past champions did not help.],
    [Features],
    [16],
    [Eight extra features gave no gain.],
    [Seeds],
    [30 per method],
    [Recommended minimum @arcuri2011; detects a difference of about 0.04 points per hand with 80% power.],
  ),
  caption: [Parameter settings.],
) <tab:params>

== Implementation language
The system is written in Rust, because evaluation dominates the cost: a run plays 60 million hands, and Rust plays about 800,000 hands per second per core, against days per experiment for a Python prototype. Seeded random number generators make runs bit-for-bit reproducible. The analysis is in Python. No EA library is used.

== Changes from Assignment 01
Very little has changed in our approach from Assignment 01. The main changes were the statistical tests. Originally, we had included a large list of tests that we had taken from literature but did not understand. More importantly, we did not understand why one would use each test, or if they were even relevant to our project. For this report, we reduced the tests down to a manageable subset that we actually understand. Each test is justified, researched, and understood.

Our conclusions match our initial estimates, except for our guess that lexicase would result in more diverse trees. In the final run, neither selection method produced more diverse trees than the other.

= Methodology <sec:method>

== Experimental design
The main study runs tournament and lexicase selection with 30 seeds each (seeds 0 to 29). On a given seed, both methods start from the same population, see the same training deals and receive the same budget, so only the selection step differs. Further runs, used to design the setting, are reported separately in @sec:sens.

Every champion is re-scored on the same 20,000 unseen deals, from all four seats, at three tables: the training mix (greedy, expert, random), which measures generalisation to new deals and is the primary table; three experts, a harder table; and three greedy players, a different style. Neither of the last two was trained against alone. The hand-written opponents are greedy, which wins as cheaply as possible or throws its lowest card, and the expert, a card-counting heuristic. For context, we also score a random player (the equivalent of random search), a player that always plays its highest card, and a clairvoyant bound that sees every hand. A run succeeds if its champion beats the expert.

== Statistics
Our primary analysis compares a champion's score when using tournament selection versus leciase. We present:
- a Welch 95% confidence interval, which does not assume equal spread;
- a studentised permutation test, which makes no assumption about the distribution of scores;
- the Vargha–Delaney $A_12$ @vargha2000, a scale-free effect size recommended for randomised algorithms @arcuri2011;

== Correctness tests
The system has 42 unit tests, all passing, covering every component the results depend on, from the game engine to the statistics. They check components against answers worked out by hand and against invariants, such as every hand sharing out exactly 30 points; the engine's invariants are also checked by property-based tests over random games.

= Results <sec:results>

== Final scores
@tab:summary gives the held-out scores of the 60 champions and @fig:strips shows each one. Every champion beats both greedy and the expert on every table: a success rate of 30/30 for both methods. The spread between seeds is small (SD 0.05–0.06 points per hand on the training mix), and even the weakest champion of each method is well above the expert.

#figure(
  placement: top,
  scope: "parent",
  {
    let rows = csv(fig + "report/summary.csv").slice(1)
    let names = ("train_mix": "Training mix", "expert": "3× expert", "greedy": "3× greedy")
    rule-table(
      columns: 8,
      align: (left, left) + (right,) * 6,
      table.header[Method][Table][Mean][Median][SD][Worst][Best][Beat expert],
      ..rows
        .map(r => (
          r.at(0),
          names.at(r.at(1)),
          ..r.slice(3, 8).map(x => str(calc.round(float(x), digits: 3))),
          r.at(8) + " / 30",
        ))
        .flatten(),
    )
  },
  caption: [Held-out points per hand of the 30 champions of each method on 20,000 unseen deals. A fair share is 7.5. On the same deals the expert scores 7.86 (training mix), 7.50 (3× expert) and 7.77 (3× greedy).],
) <tab:summary>

#figure(
  placement: top,
  scope: "parent",
  image(fig + "report/strips.png", width: 100%),
  caption: [Held-out score of each champion (one point per seed) with the mean of each method (bar). Dashed and dotted lines mark greedy and the expert on the same table.],
) <fig:strips>

@tab:ladder places the champions on the reference ladder. Against the training mix they score 0.38–0.39 points per hand above the expert, a larger margin than the expert's own lead over greedy (0.25). Against three experts they lead by 0.21–0.23, and against three greedy players by about 0.50. The clairvoyant bound, more than two points higher, shows how much of the score in 45 depends on information no fair player has.

#figure(
  rule-table(
    columns: 4,
    align: (left, right, right, right),
    table.header[Player][Mix][3× expert][3× greedy],
    [Highest],
    [6.23],
    [6.14],
    [5.81],
    [Random],
    [6.49],
    [6.25],
    [6.52],
    [Greedy],
    [7.62],
    [7.27],
    [7.50],
    [Expert],
    [7.86],
    [7.50],
    [7.77],
    [Lexicase],
    [8.24],
    [7.73],
    [8.27],
    [Tournament],
    [8.25],
    [7.71],
    [8.28],
    [Clairvoyant bound],
    [10.49],
    [9.76],
    [10.39],
  ),
  caption: [Reference ladder: mean held-out points per hand. Evolved rows are means over 30 champions. Highest and random were scored on 2,000 of the deals.],
) <tab:ladder>

== Tournament versus lexicase
@fig:contrasts and @tab:contrasts compare the two methods. On the training mix, the difference is +0.007 points per hand, with a 95% interval of [−0.021, 0.036] (permutation $p = 0.61$), so no difference is detected. The interval rules out a tournament advantage larger than 0.036 and a lexicase advantage larger than 0.021. $A_12 = 0.55$ [0.40, 0.69], an interval that includes 0.5.

The two methods do not differ in their distributions either. We compared the spread of the two methods, because a method could match the other on average but be less consistent: the ratio of their standard deviations is between 0.99 and 1.23 across tables, and tests of equal spread give $p >= 0.55$. We compared the whole distributions with the Kolmogorov–Smirnov test, because it detects a difference in shape even when the means agree: $p >= 0.39$. And we checked the tails, because a method that occasionally failed badly would show up there: the 10 weakest of the 60 pooled champions split 5–5 between the methods on every table. Neither method is more reliable. The gap between methods is about eight times smaller than the spread between seeds of the same method: which run one gets matters far more than which selection method one uses.

#figure(
  placement: top,
  scope: "parent",
  image(fig + "report/contrasts.png", width: 80%),
  caption: [Tournament minus lexicase on each table: the difference in mean score with a Welch 95% interval (left) and the Vargha–Delaney $A_12$ with a BCa 95% interval (right). An interval that crosses 0 (left) or 0.5 (right) shows no significant difference.],
) <fig:contrasts>

#figure(
  rule-table(
    columns: 5,
    align: (left, right, center, right, right),
    table.header[Table][Δ][95% CI][$p$][$A_12$],
    [Training mix],
    [+0.007],
    [[−0.021, 0.036]],
    [0.61],
    [0.55],
    [3× expert],
    [−0.018],
    [[−0.059, 0.023]],
    [0.39],
    [0.43],
    [3× greedy],
    [+0.011],
    [[−0.037, 0.058]],
    [0.65],
    [0.52],
  ),
  caption: [Tournament minus lexicase on each table, with the permutation test $p$-value. The training mix is the primary table.],
) <tab:contrasts>

== Convergence
@fig:convergence shows the elite's score on a validation set during the run; the curves for this setting are labelled improved. Both methods are above the expert (7.86) at the first checkpoint, after 2 million hands, so the number of evaluations needed to reach our success target is at most 2 million hands. Most of the gain arrives in the first 10 million hands, after which progress is slow. One takeaway from this is that more features could potentially improve performance, as all runs plateau early with the current feature set.

== Analysis by seat
@fig:seats shows how far the champions are above the expert in each seat. Seat 0 leads the first trick and seat 3 deals. Every player scores most as dealer, who plays last to the first trick and robs when an Ace is turned up: against the training mix, the expert scores 8.82 as dealer and 7.39 in seat 0. The champions' advantage comes almost entirely from seats 0–2, where they are 0.44–0.50 points per hand above the expert. As dealer they gain only 0.13, and against three experts nothing at all. It is where the evolved players fail most clearly. The methods do not differ in any seat.

#figure(
  placement: top,
  scope: "parent",
  image(fig + "report/seats.png", width: 100%),
  caption: [Points per hand above the expert in the same seat, mean over 30 champions with 95% interval, against the training mix (left) and three experts (right).],
) <fig:seats>

== Champion size
Champions are typically about 80 nodes (tournament 47–100, lexicase 53–96), and 13 of the 60 are at or near the limit of 100. Size does not predict score (@fig:size). We use Spearman's rank correlation rather than Pearson's, because size is capped at 100 and bunches up near the cap, and a rank correlation neither assumes a straight-line relationship nor is driven by a few extreme points. Spearman's $rho = -0.02$ ($p = 0.91$) with both methods pooled, and the per-method correlations are small, non-significant and of opposite sign. This is what the neutrality of the representation predicts: much of a large tree changes nothing about the ranking of cards.

#figure(
  image(fig + "plateau/confirm/slides/size.png", width: 100%),
  caption: [Champion size against held-out score on the training mix.],
) <fig:size>

= Sensitivity study and ablation <sec:sens>
To measure the effect of the enhancements, we also ran both methods without them, using the same 30 seeds. In this original setting the training pool is fixed, there is no elite ratchet and the crossover rate is 0.9. Compared with it, the setting used in the main study (the improved setting) raises tournament selection by +0.074 points per hand [0.031, 0.116] and lexicase by +0.112 [0.081, 0.143]. Both gains are significant ($p < 0.001$) after Holm's correction @holm1979, which we apply because two contrasts are tested. @fig:convergence shows where the gains come from. Without the ratchet, the elite is often replaced by a tree that was merely lucky, so the original curves are jagged, especially for lexicase, and stay lowest. The ratchet alone smooths the curves but leaves them lower. The improved setting gives the highest curves for both methods, with the lexicase variant using a growing down-sample close behind; eight extra features bring no further gain.

#figure(
  placement: top,
  scope: "parent",
  image(fig + "report/convergence.png", width: 85%),
  caption: [Elite's validation score against the training mix during the run, mean over 10 seeds with 95% band, checked every 2 million hands. The original and improved settings are shown with the intermediate variants: the ratchet alone, the ratchet with a down-sample that grows from 10% to 50%, and the improved setting with eight extra features.],
) <fig:convergence>

The setting was chosen by screening experiments that varied one factor at a time with 5 or 10 seeds, summarised in @tab:screen. Structural choices mattered: how a case is defined, how evaluations are sampled and how the elite is kept. Population size, size limit, budget and feature set barely did. Without down-sampling, lexicase used far more distinct parents than tournament selection (about 130 against 80 per generation) without scoring higher; at 10% down-sampling the lead disappeared (about 57).

#figure(
  rule-table(
    columns: (1fr, auto),
    align: (left, right),
    table.header[Change][Effect],
    [10% down-sampling, both methods],
    [+0.11 to +0.12],
    [5% down-sampling],
    [too little signal],
    [ε-lexicase; informed down-sampling],
    [no gain],
    [Single tricks or clusters as cases],
    [below the expert],
    [Fresh deals; crossover 0.5],
    [+0.08 each],
    [Ratchet alone],
    [no effect],
    [Ratchet + fresh deals + crossover 0.5],
    [+0.08 to +0.10],
    [Population 500; size limit 200; 24 features],
    [within ±0.04],
    [Three times the budget],
    [at most +0.05],
  ),
  caption: [Screening experiments: change in held-out points per hand (5 or 10 seeds per configuration).],
) <tab:screen>

= Discussion

== Comparison with the literature
@tab:lit sets our results against the claims of the literature.

#figure(
  placement: top,
  scope: "parent",
  rule-table(
    columns: (1.1fr, 1.4fr, 0.9fr),
    align: (left, left, left),
    table.header[Claim][Our evidence][Verdict],
    [Down-sampled tournament selection matches ε-lexicase @geiger2025],
    [Δ = +0.007 [−0.021, 0.036] on the training mix, no difference detected; the same on the other two tables],
    [Consistent, in a noisy multi-agent domain],
    [Lexicase keeps more diversity @helmuth2015 @geiger2025],
    [About 130 against 80 distinct parents without down-sampling; the lead disappears at 10% down-sampling],
    [Consistent without down-sampling; diversity did not bring strength],
    [Down-sampling helps under a fixed budget @hernandez2019 @ferguson2020 @geiger2025],
    [10% down-sampling ahead of full evaluation for both methods; 5% too thin],
    [Consistent],
    [Informed down-sampling beats random down-sampling @boldi2024],
    [Informed 8.08 against random 8.16],
    [Not reproduced],
    [Lexicase thrives on uncompromising problems @helmuth2015],
    [45 is compromising: a case score is an average over seats and opponents, and no deal can be solved],
    [Explains the absence of a lexicase advantage],
  ),
  caption: [Our results against claims in the literature.],
) <tab:lit>

Our main result agrees with Geiger et al. @geiger2025: once tournament selection is down-sampled and both methods have the same budget, lexicase gives no advantage. We find this in a domain that differs from theirs in representation, fitness and noise, which strengthens the conclusion. We can also say why. Lexicase rewards individuals that are best on some cases, which is valuable when each case is a requirement the final program must meet. In 45 a case is a deal, and being best on a few deals is mostly a matter of luck rather than a skill to preserve. Every deal is played against the same three opponents, so a good player is good on average; there are no niches of deals that demand a different strategy. The ε-lexicase tolerance did not help either, presumably because the case scores take few distinct values and a strategy that is better on average is better on most deals.

Lexicase's diversity advantage is real without down-sampling, but it did not bring strength, again as Geiger et al. report. With down-sampling, lexicase actually uses fewer distinct parents than tournament selection, which is the opposite of the usual finding @ferguson2020 and probably reflects the small number of cases (20) and the noise in each.

== The role of noise
The main obstacle in this problem is noise rather than selection. A fixed training pool is overfitted, and with 20 noisy cases per generation the best-looking tree is often a lucky one. Fresh deals address the first problem and the elite ratchet the second (@sec:sens). With both in place, the choice of selection method makes no measurable difference.

== Where the system fails
The system has three clear limits. First, runs reach a plateau early: most of the gain arrives in the first 10 million hands, and neither more budget nor a larger population or size limit lifts the final score much. The remaining spread between seeds (SD about 0.05) suggests that runs settle into different local optima and cannot leave them. Second, the evolved players gain almost nothing as dealer, and against three experts nothing at all. The dealer plays last to the first trick and often robs, a situation that is rare in a single decision but important to the score, and the features may describe it poorly. Third, the clairvoyant bound lies more than two points above the champions. Much of that gap is information no fair player has, but a memoryless scoring rule over 16 features also cannot infer opponents' hands from their play, which a stronger player could.

== Limitations
The comparison with the literature is not exact. Our representation (card-scoring trees), fitness (game points) and domain differ from the program synthesis and regression benchmarks of earlier studies, and we count the budget in simulated hands, while Geiger et al. compare methods at equal numbers of generations. There is no external benchmark or published score for 45, and no external opponent: all opponents are our own. The opponents in training are fixed, so the champions are tuned to a particular table, although the transfer results show that they generalise to others.

= Conclusion and future work
We compared tournament and lexicase selection for evolving players of the card game 45 under identical conditions. No difference between the two methods could be detected, every champion beats a hand-written card-counting expert on every table, and the champions lead that expert by about 0.38 points per hand against the training opponents. This supports the recent finding that down-sampled tournament selection matches lexicase @geiger2025, in a domain that is noisy, compromising and multi-agent. What mattered was how the training loop handled noise, through an elite ratchet and fresh training deals every generation.

Future work could give individuals more of the game: memory of what each opponent has played, or features for the dealer's seat, where the champions fall shortest. Coevolution against a changing population of opponents, rather than fixed ones, could remove the tuning to one table. Probabilistic features, such as the chance that a card wins the trick or that an opponent still holds a higher trump given the cards seen so far, could let the trees reason about the hidden cards rather than only count them. Finally, the comparison could be repeated with a task whose cases are genuinely different, for example a set of rule variants, to see whether lexicase regains an advantage when the cases are no longer interchangeable.
