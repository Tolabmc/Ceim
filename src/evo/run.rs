use super::cases::{HandId, Outcome, Pool, deals_from};
use super::config::{Arm, CaseKind, DsKind, Params, SelKind};
use super::downsample::{Informed, random_subset};
use super::selection::{lexicase, mad_epsilon, tournament};
use crate::engine::{Deal, Policy, mix};
use crate::eval::{Score, duplicate_eval, make_opponents, play_seated};
use crate::gp::variation::{crossover, init_population, mutate};
use crate::gp::{GpAgent, Tree};
use rand::seq::index::sample;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

const TRAIN_TAG: u64 = 0x7124;
const INIT_TAG: u64 = 0x1417;
const EVO_TAG: u64 = 0xE70;
const ELITE_TAG: u64 = 0xE117E;

pub struct GenRow {
    pub generation: usize,
    pub hands_used: u64,
    pub n_active: usize,
    pub best_mean: f32,
    pub pop_mean: f32,
    pub distinct_vectors: usize,
    pub specialists: usize,
    pub unique_parents: usize,
    pub mean_size: f32,
    pub sigma_f: f32,
    pub sigma_n: f32,
    /// Best elite's mean points on the elite set (elite ratchet only).
    pub elite_score: Option<f32>,
    /// Share of offspring identical to their (first) parent: failed or neutral-by-construction variation.
    pub clone_frac: f32,
    pub validation: Option<Score>,
}

pub struct RunResult {
    pub rows: Vec<GenRow>,
    pub champion: Tree,
    pub hands_used: u64,
    pub generations: usize,
    /// Champion's mean points over every training hand (compare with held-out to measure overfitting).
    pub champion_train: f32,
}

struct Evaluator<'a> {
    params: &'a Params,
    pool: Pool,
    stochastic: bool,
    /// Outcomes per tree hash, indexed by hand id. Only valid while cases are deterministic.
    cache: HashMap<u64, Vec<Option<Outcome>>>,
    hof: Vec<Tree>,
}

impl Evaluator<'_> {
    /// Scores every individual on `cases`; returns the matrix and the number of hands simulated.
    fn evaluate(&mut self, pop: &[Tree], cases: &[usize], rng: &mut impl Rng) -> (Vec<Vec<f32>>, u64) {
        let hands = self.pool.hands_for(cases);
        let n_hands = self.pool.n_hands();
        let hashes: Vec<u64> = pop.iter().map(Tree::hash64).collect();
        let mut uniques: Vec<(u64, &Tree, Vec<Option<Outcome>>, u64)> = Vec::new();
        let mut seen = HashSet::new();
        for (t, &h) in pop.iter().zip(&hashes) {
            if seen.insert(h) {
                let cached = if self.stochastic { None } else { self.cache.remove(&h) };
                uniques.push((h, t, cached.unwrap_or_else(|| vec![None; n_hands]), rng.r#gen()));
            }
        }
        let (params, pool, hof) = (self.params, &self.pool, &self.hof[..]);
        let played: u64 = uniques
            .par_iter_mut()
            .map(|(_, tree, outcomes, salt)| {
                let mut n = 0;
                for &h in &hands {
                    if outcomes[h as usize].is_none() {
                        outcomes[h as usize] = Some(play_outcome(params, pool, hof, tree, h, *salt));
                        n += 1;
                    }
                }
                n
            })
            .sum();
        let index: HashMap<u64, usize> = uniques.iter().enumerate().map(|(i, u)| (u.0, i)).collect();
        let matrix = hashes
            .iter()
            .map(|h| {
                let outcomes = &uniques[index[h]].2;
                cases.iter().map(|&c| self.pool.cases[c].value(|id| outcomes[id as usize].unwrap())).collect()
            })
            .collect();
        if !self.stochastic {
            self.cache = uniques.into_iter().map(|(h, _, o, _)| (h, o)).collect();
        }
        (matrix, played)
    }
}

fn play_outcome(params: &Params, pool: &Pool, hof: &[Tree], tree: &Tree, hand: HandId, salt: u64) -> Outcome {
    let deal = &pool.deals[(hand / 4) as usize];
    let seat = (hand % 4) as usize;
    let mut agent = GpAgent { tree };
    let d = (hand / 4) as usize;
    let table = if params.extra_tables.is_empty() || d % (params.extra_tables.len() + 1) == 0 {
        &params.opponents
    } else {
        &params.extra_tables[d % (params.extra_tables.len() + 1) - 1]
    };
    let mut opps: crate::eval::Opponents<'_> = make_opponents(table, salt);
    if !hof.is_empty() {
        if let Some(j) = table.iter().position(|&k| k == crate::agents::OppKind::Random) {
            opps[j] = Box::new(GpAgent { tree: &hof[d % hof.len()] });
        }
    }
    let r = play_seated(deal, &params.rules, seat, &mut agent as &mut dyn Policy, &mut opps);
    let mut tricks = [0u8; 5];
    for (k, t) in tricks.iter_mut().enumerate() {
        *t = r.trick_points(seat as u8, k);
    }
    Outcome { points: r.points[seat], tricks }
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len() as f32
}

fn std(v: &[f32]) -> f32 {
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
}

/// Individuals uniquely best on at least one case while below the median mean.
fn count_specialists(m: &[Vec<f32>], means: &[f32]) -> usize {
    let mut sorted = means.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2];
    let mut special = vec![false; m.len()];
    for c in 0..m[0].len() {
        let best = m.iter().map(|r| r[c]).fold(f32::NEG_INFINITY, f32::max);
        let holders: Vec<usize> = (0..m.len()).filter(|&i| m[i][c] == best).collect();
        if holders.len() == 1 && means[holders[0]] < median {
            special[holders[0]] = true;
        }
    }
    special.iter().filter(|&&s| s).count()
}

fn distinct_vectors(m: &[Vec<f32>]) -> usize {
    m.iter().map(|r| r.iter().map(|x| x.to_bits()).collect::<Vec<_>>()).collect::<HashSet<_>>().len()
}

pub fn run(params: &Params, arm: &Arm, seed: u64, validation: &[Deal]) -> RunResult {
    // Initial population and training pool depend only on the seed, so arms share them.
    let mut init_rng = ChaCha8Rng::seed_from_u64(mix(seed, INIT_TAG));
    let mut rng = ChaCha8Rng::seed_from_u64(mix(mix(seed, EVO_TAG), arm.name.bytes().fold(0, |a, b| mix(a, b as u64))));
    let mut pop = init_population(&mut init_rng, params.pop_size, params.init_min_depth, params.init_max_depth, params.limits);
    let mut ev = Evaluator {
        params,
        pool: Pool::new(arm.case, deals_from(mix(seed, TRAIN_TAG), params.pool_size)),
        stochastic: arm.stochastic,
        cache: HashMap::new(),
        hof: Vec::new(),
    };
    // Elite ratchet: a separate evaluator over a fixed set of duplicate deals.
    let mut elite_ev = (params.elite_candidates > 0).then(|| Evaluator {
        params,
        pool: if params.elite_deals > 0 {
            Pool::new(CaseKind::Duplicate, deals_from(mix(seed, ELITE_TAG), params.elite_deals))
        } else {
            Pool::new(CaseKind::Duplicate, ev.pool.deals.clone())
        },
        stochastic: arm.stochastic,
        cache: HashMap::new(),
        hof: Vec::new(),
    });
    let mut elites: Vec<(Tree, f32)> = Vec::new();
    let mut informed = Informed::new(ev.pool.cases.len());
    let validation_step = params.budget_hands / params.validation_points.max(1) as u64;
    let mut next_validation = 0u64;
    let mut hands_used = 0u64;
    let mut rows = Vec::new();
    let mut generation = 0;

    loop {
        if params.pool_refresh > 0 && generation > 0 && generation % params.pool_refresh == 0 {
            ev.pool = Pool::new(arm.case, deals_from(mix(mix(seed, TRAIN_TAG), generation as u64), params.pool_size));
            ev.cache.clear();
            informed = Informed::new(ev.pool.cases.len());
        }
        let n_cases = ev.pool.cases.len();

        if arm.downsample == DsKind::Informed && (generation % params.informed_interval == 0 || !informed.is_ready()) {
            let k = ((params.pop_size as f64 * params.informed_rho).ceil() as usize).clamp(2, pop.len());
            let sampled: Vec<Tree> = sample(&mut rng, pop.len(), k).iter().map(|i| pop[i].clone()).collect();
            let all: Vec<usize> = (0..n_cases).collect();
            let (scores, used) = ev.evaluate(&sampled, &all, &mut rng);
            hands_used += used;
            informed.update(&scores);
        }

        let rate = match params.rate_end {
            Some(end) => arm.rate + (end - arm.rate) * (hands_used as f64 / params.budget_hands as f64).min(1.0),
            None => arm.rate,
        };
        let active = match arm.downsample {
            DsKind::None => (0..n_cases).collect(),
            DsKind::Random => random_subset(n_cases, rate, &mut rng),
            DsKind::Informed => informed.sample(rate, &mut rng),
        };
        let elite_cost = elite_ev.as_ref().map_or(0, |e| ((params.elite_candidates + params.elitism) * e.pool.n_hands()) as u64);
        let worst_cost = (pop.len() * ev.pool.hands_for(&active).len()) as u64 + elite_cost;
        if generation > 0 && hands_used + worst_cost > params.budget_hands {
            break;
        }

        let (m, used) = ev.evaluate(&pop, &active, &mut rng);
        hands_used += used;
        let means: Vec<f32> = m.iter().map(|r| mean(r)).collect();
        let best = (0..pop.len()).max_by(|&a, &b| means[a].total_cmp(&means[b])).unwrap();
        if params.hof_interval > 0 && generation % params.hof_interval == params.hof_interval - 1 {
            if ev.hof.len() == params.hof_size {
                ev.hof.remove(0);
            }
            ev.hof.push(pop[best].clone());
            ev.cache.clear();
            if let Some(e) = elite_ev.as_mut() {
                e.hof = ev.hof.clone();
                e.cache.clear();
            }
        }

        let mut order: Vec<usize> = (0..pop.len()).collect();
        order.sort_by(|&a, &b| means[b].total_cmp(&means[a]));
        if let Some(e) = elite_ev.as_mut() {
            if params.elite_deals == 0 && params.pool_refresh > 0 {
                // The elite set follows the training pool.
                if e.pool.deals.first().map(|d| d.seed) != ev.pool.deals.first().map(|d| d.seed) {
                    e.pool = Pool::new(CaseKind::Duplicate, ev.pool.deals.clone());
                    e.cache.clear();
                }
            }
            let mut cands: Vec<Tree> = elites.iter().map(|(t, _)| t.clone()).collect();
            let mut seen: HashSet<u64> = cands.iter().map(Tree::hash64).collect();
            for &i in order.iter().take(params.elite_candidates) {
                if seen.insert(pop[i].hash64()) {
                    cands.push(pop[i].clone());
                }
            }
            let all: Vec<usize> = (0..e.pool.cases.len()).collect();
            let (em, used) = e.evaluate(&cands, &all, &mut rng);
            hands_used += used;
            let mut scored: Vec<(Tree, f32)> = cands.into_iter().zip(em.iter().map(|r| mean(r))).collect();
            scored.sort_by(|a, b| b.1.total_cmp(&a.1));
            scored.truncate(params.elitism.max(1));
            elites = scored;
        }

        let validation_score = (hands_used >= next_validation).then(|| {
            while next_validation <= hands_used {
                next_validation += validation_step.max(1);
            }
            let tracked = elites.first().map_or(&pop[best], |(t, _)| t);
            validation_eval(params, tracked, validation)
        });

        // Breed the next generation.
        let mut next: Vec<Tree> = if elite_ev.is_some() {
            elites.iter().take(params.elitism).map(|(t, _)| t.clone()).collect()
        } else {
            order[..params.elitism].iter().map(|&i| pop[i].clone()).collect()
        };
        let eps = (arm.selection == SelKind::EpsLexicase).then(|| mad_epsilon(&m));
        let mut parents = HashSet::new();
        let mut select = |rng: &mut ChaCha8Rng| {
            let p = match arm.selection {
                SelKind::Tournament => tournament(&means, params.tournament_size, rng),
                SelKind::Lexicase | SelKind::EpsLexicase => lexicase(&m, eps.as_deref(), rng),
            };
            parents.insert(p);
            p
        };
        let n_elites = next.len();
        let mut clones = 0usize;
        while next.len() < params.pop_size {
            let (child, a) = if rng.gen_bool(params.p_crossover) {
                let a = select(&mut rng);
                let b = select(&mut rng);
                (crossover(&mut rng, &pop[a], &pop[b], params.limits), a)
            } else {
                let a = select(&mut rng);
                (mutate(&mut rng, &pop[a], params.limits), a)
            };
            clones += (child == pop[a]) as usize;
            next.push(child);
        }

        rows.push(GenRow {
            generation,
            hands_used,
            n_active: active.len(),
            best_mean: means[best],
            pop_mean: mean(&means),
            distinct_vectors: distinct_vectors(&m),
            specialists: count_specialists(&m, &means),
            unique_parents: parents.len(),
            mean_size: mean(&pop.iter().map(|t| t.len() as f32).collect::<Vec<_>>()),
            sigma_f: std(&means),
            sigma_n: mean(&m.iter().map(|r| std(r)).collect::<Vec<_>>()),
            elite_score: elites.first().map(|e| e.1),
            clone_frac: clones as f32 / (params.pop_size - n_elites).max(1) as f32,
            validation: validation_score,
        });
        pop = next;
        generation += 1;
    }

    // Champion: best mean points over every training deal from every seat, the same criterion for all arms.
    let all_hands: Vec<HandId> = (0..ev.pool.n_hands() as u32).collect();
    let champion_scores: Vec<f32> = pop
        .par_iter()
        .map(|t| mean(&all_hands.iter().map(|&h| play_outcome(params, &ev.pool, &ev.hof, t, h, 0).points as f32).collect::<Vec<_>>()))
        .collect();
    let champ = (0..pop.len()).max_by(|&a, &b| champion_scores[a].total_cmp(&champion_scores[b])).unwrap();
    if let Some((tree, _)) = elites.first() {
        // With the ratchet, the champion is the best elite (scored on the elite set, not the final pool).
        let train = mean(&all_hands.iter().map(|&h| play_outcome(params, &ev.pool, &ev.hof, tree, h, 0).points as f32).collect::<Vec<_>>());
        return RunResult { rows, champion: tree.clone(), hands_used, generations: generation, champion_train: train };
    }
    RunResult { rows, champion: pop[champ].clone(), hands_used, generations: generation, champion_train: champion_scores[champ] }
}

pub fn validation_eval(params: &Params, tree: &Tree, deals: &[Deal]) -> Score {
    duplicate_eval(|| Box::new(GpAgent { tree }), &params.opponents, deals, &params.rules)
}
