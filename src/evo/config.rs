use crate::agents::OppKind;
use crate::engine::Rules;
use crate::gp::Limits;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseKind {
    /// A1: one deal in one seat.
    Atomic,
    /// A2: one deal rotated through all four seats.
    Duplicate,
    /// A3: deals grouped by features of the agent's hand and seat.
    Cluster,
    /// A4: the points from one trick of one deal in one seat.
    Split,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelKind {
    Tournament,
    Lexicase,
    EpsLexicase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DsKind {
    #[default]
    None,
    Random,
    Informed,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub pop_size: usize,
    /// Number of training deals.
    pub pool_size: usize,
    /// Evaluation budget in hands simulated.
    pub budget_hands: u64,
    pub tournament_size: usize,
    pub p_crossover: f64,
    pub elitism: usize,
    pub limits: Limits,
    pub init_min_depth: usize,
    pub init_max_depth: usize,
    /// Training opponents, seated clockwise after the agent.
    pub opponents: [OppKind; 3],
    /// Further training tables. Deal `d` is played against table `d % n` of `[opponents] + extra_tables`.
    #[serde(default)]
    pub extra_tables: Vec<[OppKind; 3]>,
    /// Hall of fame: every `hof_interval` generations (0 = off) the generation's best individual
    /// joins a hall of fame of at most `hof_size` past champions. Once it is non-empty, the
    /// random seat of the training table is replaced by a hall-of-fame member (deal `d` meets
    /// member `d % len`), so the population keeps meeting stronger, changing opponents.
    #[serde(default)]
    pub hof_interval: usize,
    #[serde(default = "ten")]
    pub hof_size: usize,
    /// Elite ratchet (0 = off). Each generation the top `elite_candidates` individuals on the
    /// generation's cases are re-scored, together with the current elites, on a fixed elite set of
    /// duplicate deals; the best `elitism` of them by that score become the elites. Without it the
    /// elites are whoever scored best on the (down-sampled, noisy) cases of one generation.
    #[serde(default)]
    pub elite_candidates: usize,
    /// Deals in the elite set (0 = use the training pool's deals).
    #[serde(default)]
    pub elite_deals: usize,
    /// If set, the down-sampling rate grows linearly from the arm's `rate` to this value over the budget.
    #[serde(default)]
    pub rate_end: Option<f64>,
    /// Replace the training pool every N generations (0 = fixed pool).
    #[serde(default)]
    pub pool_refresh: usize,
    /// Fraction of the population evaluated on every case to build informed down-sampling distances.
    pub informed_rho: f64,
    /// Generations between informed distance updates.
    pub informed_interval: usize,
    pub validation_deals: usize,
    /// Number of evenly spaced (in hands used) validation snapshots per run.
    pub validation_points: usize,
    pub heldout_deals: usize,
    #[serde(default)]
    pub rules: Rules,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arm {
    pub name: String,
    /// Comparison groups this arm belongs to, for the statistics.
    pub groups: Vec<String>,
    pub case: CaseKind,
    pub selection: SelKind,
    #[serde(default)]
    pub downsample: DsKind,
    /// Down-sampling rate (fraction of cases used per generation).
    #[serde(default = "one")]
    pub rate: f64,
    /// Random opponents draw fresh randomness on every evaluation, making cases noisy.
    #[serde(default)]
    pub stochastic: bool,
    /// Per-arm overrides of `[params]` entries (e.g. `params = { pool_refresh = 1 }`).
    #[serde(default)]
    pub params: Option<toml::Table>,
}

fn ten() -> usize {
    10
}

fn one() -> f64 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experiment {
    pub name: String,
    pub seeds: u64,
    /// Seeds run are `first_seed..first_seed + seeds` (lets later batches extend earlier ones).
    #[serde(default)]
    pub first_seed: u64,
    pub params: Params,
    #[serde(rename = "arm")]
    pub arms: Vec<Arm>,
}

impl Experiment {
    /// Parses an experiment, resolving each arm's parameter overrides.
    pub fn parse(text: &str) -> anyhow::Result<(Experiment, Vec<Params>)> {
        let exp: Experiment = toml::from_str(text)?;
        let raw: toml::Table = toml::from_str(text)?;
        let base = raw.get("params").and_then(|v| v.as_table()).cloned().unwrap_or_default();
        let per_arm = exp
            .arms
            .iter()
            .map(|a| {
                let mut t = base.clone();
                for (k, v) in a.params.iter().flatten() {
                    t.insert(k.clone(), v.clone());
                }
                Params::deserialize(t).map_err(|e| anyhow::anyhow!("arm {}: {e}", a.name))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok((exp, per_arm))
    }
}
