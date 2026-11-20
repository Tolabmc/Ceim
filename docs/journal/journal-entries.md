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
