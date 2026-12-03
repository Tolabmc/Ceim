mod agents;
mod analyze;
mod engine;
mod eval;
mod evo;
mod experiment;
mod gp;
mod stats;

use agents::OppKind;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use engine::card::{name, set_name};
use engine::game::{TraceEvent, play_hand_traced};
use engine::{Deal, Policy, Rules};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser)]
#[command(about = "Evolving 45 players with genetic programming")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Measure engine throughput.
    Bench {
        #[arg(long, default_value_t = 200_000)]
        hands: u64,
    },
    /// Print a trace of one hand.
    Play {
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Players for seats 0-3.
        #[arg(long, value_delimiter = ',', default_value = "expert,greedy,random,highest")]
        players: Vec<String>,
    },
    /// Duplicate-deal tournament between the hand-written players.
    Gauntlet {
        #[arg(long, default_value_t = 5_000)]
        deals: usize,
    },
    /// Run an experiment from a TOML file.
    Run {
        config: PathBuf,
        #[arg(long, default_value = "results")]
        out: PathBuf,
        /// Only run arms whose name contains this string.
        #[arg(long)]
        only: Option<String>,
        /// Override the number of seeds.
        #[arg(long)]
        seeds: Option<u64>,
        /// First seed to run (default 0, or the config's `first_seed`).
        #[arg(long)]
        first_seed: Option<u64>,
        /// Skip runs already recorded in the experiment's summary.csv and append to it.
        #[arg(long)]
        resume: bool,
    },
    /// Headroom above the hand-written players: perfect-information bound and a PIMC search player.
    Headroom {
        #[arg(long, default_value_t = 500)]
        deals: usize,
        #[arg(long, default_value_t = 20)]
        samples: usize,
        #[arg(long, default_value = "results/headroom")]
        out: PathBuf,
    },
    /// Re-score every champion in a results directory (paired with the expert, per seat).
    Rescore {
        dir: PathBuf,
        #[arg(long, default_value_t = 2000)]
        deals: usize,
    },
    /// Statistical comparison of arms in an experiment's results directory.
    Analyze { dir: PathBuf },
}

fn parse_opp(s: &str) -> Result<OppKind> {
    OppKind::ALL.into_iter().find(|k| k.name() == s).with_context(|| format!("unknown player {s}"))
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Bench { hands } => {
            let rules = Rules::default();
            for kind in [OppKind::Greedy, OppKind::Expert] {
                let t = Instant::now();
                let mut ps: Vec<Box<dyn Policy + Send>> = (0..4).map(|_| kind.make(0)).collect();
                let mut total = 0u64;
                for i in 0..hands {
                    let deal = Deal::from_seed(i);
                    let [a, b, c, d] = &mut ps[..] else { unreachable!() };
                    let r = engine::play_hand(&deal, &rules, &mut [a.as_mut(), b.as_mut(), c.as_mut(), d.as_mut()]);
                    total += r.points[0] as u64;
                }
                let secs = t.elapsed().as_secs_f64();
                println!("{:<8} {:>10.0} hands/s on one core (checksum {total})", kind.name(), hands as f64 / secs);
            }
        }
        Command::Play { seed, players } => {
            anyhow::ensure!(players.len() == 4, "need four players");
            let kinds: Vec<OppKind> = players.iter().map(|p| parse_opp(p)).collect::<Result<_>>()?;
            let deal = Deal::from_seed(seed);
            let rules = Rules::default();
            println!("Turn-up {} (trumps), dealer seat {}", name(deal.turn_up), engine::game::DEALER);
            let (hands, robber) = deal.robbed(&rules);
            for s in 0..4 {
                println!("seat {s} {:<8} {}", kinds[s].name(), set_name(hands[s]));
            }
            if let Some(r) = robber {
                println!("seat {r} robbed");
            }
            let mut ps: Vec<Box<dyn Policy + Send>> = kinds.iter().map(|k| k.make(0)).collect();
            let [a, b, c, d] = &mut ps[..] else { unreachable!() };
            let mut trace: Vec<TraceEvent> = Vec::new();
            let r = play_hand_traced(&deal, &rules, &mut [a.as_mut(), b.as_mut(), c.as_mut(), d.as_mut()], Some(&mut trace));
            for (k, chunk) in trace.chunks(4).enumerate() {
                let plays: Vec<String> = chunk.iter().map(|e| format!("s{}:{}", e.seat, name(e.card))).collect();
                let bonus = if r.bonus_trick == Some(k as u8) { "  (+5 bonus)" } else { "" };
                println!("trick {}: {:<36} won by seat {}{bonus}", k + 1, plays.join(" "), r.trick_winners[k]);
            }
            println!("points {:?}", r.points);
        }
        Command::Gauntlet { deals } => {
            let results = experiment::gauntlet(deals, &Rules::default());
            println!("{deals} duplicate deals per row (subject plays all four seats)\n");
            println!("{:<10} {:<10} {:>12} {:>9}", "subject", "vs table", "points/hand", "win rate");
            for (subject, table, s) in results {
                println!("{:<10} {:<10} {:>12.3} {:>9.3}", subject.name(), table, s.mean_points, s.win_rate);
            }
        }
        Command::Run { config, out, only, seeds, first_seed, resume } => {
            let text = std::fs::read_to_string(&config).with_context(|| format!("reading {}", config.display()))?;
            let (mut exp, arm_params) = evo::config::Experiment::parse(&text)?;
            if let Some(s) = seeds {
                exp.seeds = s;
            }
            if let Some(f) = first_seed {
                exp.first_seed = f;
            }
            experiment::run_experiment(&exp, &arm_params, &out, only.as_deref(), resume)?;
        }
        Command::Headroom { deals, samples, out } => experiment::headroom(deals, samples, &Rules::default(), &out)?,
        Command::Rescore { dir, deals } => experiment::rescore(&dir, deals, &Rules::default())?,
        Command::Analyze { dir } => analyze::analyze(&dir)?,
    }
    Ok(())
}
