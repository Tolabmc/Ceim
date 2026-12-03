use crate::agents::OppKind;
use crate::eval::{Score, duplicate_eval, test_tables};
use crate::evo::cases::deals_from;
use crate::evo::config::Experiment;
use crate::evo::run::{RunResult, run};
use crate::gp::GpAgent;
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

/// Validation and held-out deals are fixed across seeds and arms (common random numbers).
const VALIDATION_SEED: u64 = 0x7A11_DA7E;
const HELDOUT_SEED: u64 = 0x4E1D_0047;

pub fn run_experiment(exp: &Experiment, arm_params: &[crate::evo::config::Params], out: &Path, only: Option<&str>, resume: bool) -> Result<()> {
    let dir = out.join(&exp.name);
    fs::create_dir_all(&dir)?;
    let p = &exp.params;
    let validation = deals_from(VALIDATION_SEED, p.validation_deals);
    let heldout = deals_from(HELDOUT_SEED, p.heldout_deals);
    let tables = test_tables(&p.opponents);

    write_baselines(&dir.join("baselines.csv"), &tables, &heldout, exp)?;

    let jobs: Vec<(usize, u64)> = exp
        .arms
        .iter()
        .enumerate()
        .filter(|(_, a)| only.is_none_or(|o| a.name.contains(o)))
        .flat_map(|(i, _)| (exp.first_seed..exp.first_seed + exp.seeds).map(move |s| (i, s)))
        .collect();
    // With --resume, runs already recorded in summary.csv (and with a final.csv) are skipped and new
    // rows are appended, so an interrupted experiment can be completed.
    let summary_path = dir.join("summary.csv");
    let mut finished = std::collections::HashSet::new();
    if resume && summary_path.exists() {
        let mut r = csv::Reader::from_path(&summary_path)?;
        for rec in r.records() {
            let rec = rec?;
            finished.insert((rec[0].to_string(), rec[2].parse::<u64>()?));
        }
    }
    let jobs: Vec<(usize, u64)> = jobs
        .into_iter()
        .filter(|&(i, s)| {
            let name = &exp.arms[i].name;
            !(finished.contains(&(name.clone(), s)) && dir.join(name).join(format!("seed{s}")).join("final.csv").exists())
        })
        .collect();
    if resume {
        println!("resuming: {} runs already finished", finished.len());
    }
    println!(
        "{} runs ({} arms x seeds {}..{}), budget {} hands each",
        jobs.len(),
        jobs.len() as u64 / exp.seeds.max(1),
        exp.first_seed,
        exp.first_seed + exp.seeds,
        p.budget_hands
    );

    let appending = resume && summary_path.exists();
    let file = fs::OpenOptions::new().create(true).append(appending).write(true).truncate(!appending).open(&summary_path)?;
    let summary = Mutex::new(csv::WriterBuilder::new().has_headers(false).from_writer(file));
    if !appending {
        summary.lock().unwrap().write_record([
            "arm", "groups", "seed", "table", "mean_points", "win_rate", "hands_used", "generations", "champion_size", "champion_train", "seat0", "seat1", "seat2", "seat3",
        ])?;
    }
    let started = Instant::now();
    let done = Mutex::new(0usize);

    jobs.par_iter().try_for_each(|&(ai, seed)| -> Result<()> {
        let arm = &exp.arms[ai];
        let p = &arm_params[ai];
        let t0 = Instant::now();
        let result = run(p, arm, seed, &validation);
        let run_dir = dir.join(&arm.name).join(format!("seed{seed}"));
        fs::create_dir_all(&run_dir)?;
        write_gens(&run_dir.join("gens.csv"), &result)?;
        fs::write(run_dir.join("champion.txt"), result.champion.to_sexp() + "\n")?;
        fs::write(run_dir.join("champion_exact.txt"), result.champion.to_sexp_exact() + "\n")?;

        let mut finals = csv::Writer::from_path(run_dir.join("final.csv"))?;
        finals.write_record(["table", "mean_points", "win_rate", "hands", "seat0", "seat1", "seat2", "seat3"])?;
        let mut rows = Vec::new();
        for (name, kinds) in &tables {
            let tree = &result.champion;
            let s = duplicate_eval(|| Box::new(GpAgent { tree }), kinds, &heldout, &p.rules);
            finals.write_record([
                name.clone(),
                fmt(s.mean_points),
                fmt(s.win_rate),
                s.hands.to_string(),
                fmt(s.per_seat[0]),
                fmt(s.per_seat[1]),
                fmt(s.per_seat[2]),
                fmt(s.per_seat[3]),
            ])?;
            rows.push((name.clone(), s));
        }
        finals.flush()?;
        {
            let mut w = summary.lock().unwrap();
            for (name, s) in &rows {
                w.write_record([
                    arm.name.clone(),
                    arm.groups.join(";"),
                    seed.to_string(),
                    name.clone(),
                    fmt(s.mean_points),
                    fmt(s.win_rate),
                    result.hands_used.to_string(),
                    result.generations.to_string(),
                    result.champion.len().to_string(),
                    format!("{:.4}", result.champion_train),
                    fmt(s.per_seat[0]),
                    fmt(s.per_seat[1]),
                    fmt(s.per_seat[2]),
                    fmt(s.per_seat[3]),
                ])?;
            }
            w.flush()?;
        }
        let mut d = done.lock().unwrap();
        *d += 1;
        let mix = rows.iter().find(|(n, _)| n == "train_mix").map(|(_, s)| s.mean_points).unwrap_or(0.0);
        println!(
            "[{:>3}/{}] {:<24} seed {seed}: {:>4} gens, held-out vs train mix {:.2} pts/hand ({:.0}s, total {:.0}s)",
            *d,
            jobs.len(),
            arm.name,
            result.generations,
            mix,
            t0.elapsed().as_secs_f64(),
            started.elapsed().as_secs_f64()
        );
        std::io::stdout().flush()?;
        Ok(())
    })?;
    println!("Results written to {}", dir.display());
    Ok(())
}

fn fmt(x: f64) -> String {
    format!("{x:.4}")
}

fn write_gens(path: &Path, r: &RunResult) -> Result<()> {
    let mut w = csv::Writer::from_path(path)?;
    w.write_record([
        "generation",
        "hands_used",
        "n_active",
        "best_mean",
        "pop_mean",
        "distinct_vectors",
        "specialists",
        "unique_parents",
        "mean_size",
        "sigma_f",
        "sigma_n",
        "elite_score",
        "clone_frac",
        "val_points",
        "val_win_rate",
    ])?;
    for g in &r.rows {
        let (vp, vw) = g.validation.map(|s| (fmt(s.mean_points), fmt(s.win_rate))).unwrap_or_default();
        w.write_record([
            g.generation.to_string(),
            g.hands_used.to_string(),
            g.n_active.to_string(),
            g.best_mean.to_string(),
            g.pop_mean.to_string(),
            g.distinct_vectors.to_string(),
            g.specialists.to_string(),
            g.unique_parents.to_string(),
            g.mean_size.to_string(),
            g.sigma_f.to_string(),
            g.sigma_n.to_string(),
            g.elite_score.map(|x| x.to_string()).unwrap_or_default(),
            g.clone_frac.to_string(),
            vp,
            vw,
        ])?;
    }
    w.flush()?;
    Ok(())
}

/// Reference scores of each hand-written player on the held-out deals.
fn write_baselines(path: &Path, tables: &[(String, [OppKind; 3])], deals: &[crate::engine::Deal], exp: &Experiment) -> Result<()> {
    let mut w = csv::Writer::from_path(path).context("writing baselines")?;
    w.write_record(["subject", "table", "mean_points", "win_rate", "seat0", "seat1", "seat2", "seat3"])?;
    for subject in OppKind::ALL {
        for (name, kinds) in tables {
            let s = duplicate_eval(|| subject.make(0), kinds, deals, &exp.params.rules);
            w.write_record([
                subject.name().to_string(),
                name.clone(),
                fmt(s.mean_points),
                fmt(s.win_rate),
                fmt(s.per_seat[0]),
                fmt(s.per_seat[1]),
                fmt(s.per_seat[2]),
                fmt(s.per_seat[3]),
            ])?;
        }
    }
    w.flush()?;
    Ok(())
}

pub fn gauntlet(deals: usize, rules: &crate::engine::Rules) -> Vec<(OppKind, String, Score)> {
    let deals = deals_from(HELDOUT_SEED, deals);
    let tables = test_tables(&[OppKind::Greedy, OppKind::Expert, OppKind::Random]);
    let mut out = Vec::new();
    for subject in OppKind::ALL {
        for (name, kinds) in &tables {
            out.push((subject, name.clone(), duplicate_eval(|| subject.make(0), kinds, &deals, rules)));
        }
    }
    out
}

/// Headroom probe: how many points per hand are available above the hand-written players.
/// Scores greedy, expert, PIMC (a fair search player) and the perfect-information best response (an
/// upper bound) on the same held-out deals, overall and by seat, and writes `headroom.csv` to `out`.
pub fn headroom(n_deals: usize, samples: usize, rules: &crate::engine::Rules, out: &Path) -> Result<()> {
    use crate::agents::search::{Pimc, clairvoyant_points};
    use crate::eval::{make_opponents, play_seated};
    let deals = deals_from(HELDOUT_SEED, n_deals);
    let tables = [
        ("train_mix", [OppKind::Greedy, OppKind::Expert, OppKind::Random]),
        ("expert", [OppKind::Expert; 3]),
        ("greedy", [OppKind::Greedy; 3]),
    ];
    fs::create_dir_all(out)?;
    let mut w = csv::Writer::from_path(out.join("headroom.csv"))?;
    w.write_record(["table", "player", "mean_points", "se", "diff_vs_expert", "diff_se", "seat0", "seat1", "seat2", "seat3"])?;
    println!("{n_deals} held-out duplicate deals ({} hands per cell), PIMC with {samples} samples", n_deals * 4);
    for (name, kinds) in tables {
        // points[player][deal * 4 + seat]
        let per_hand: Vec<[f64; 4]> = deals
            .par_iter()
            .flat_map_iter(|d| {
                (0..4)
                    .map(|seat| {
                        let mut row = [0.0; 4];
                        for (i, kind) in [OppKind::Greedy, OppKind::Expert].iter().enumerate() {
                            let mut p = kind.make(0);
                            let mut opps = make_opponents(&kinds, 0);
                            row[i] = play_seated(d, rules, seat, p.as_mut(), &mut opps).points[seat] as f64;
                        }
                        let mut p = Pimc::new(kinds, samples, 0x5EA7);
                        let mut opps = make_opponents(&kinds, 0);
                        row[2] = play_seated(d, rules, seat, &mut p, &mut opps).points[seat] as f64;
                        row[3] = clairvoyant_points(d, rules, seat, &kinds, 0) as f64;
                        row
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        println!("\nvs {name}: {:<12} {:>7} {:>6} {:>9} {:>6} {:>7} {:>7} {:>7} {:>7}", "player", "mean", "se", "-expert", "se", "seat0", "seat1", "seat2", "seat3");
        for (i, player) in ["greedy", "expert", "pimc", "clairvoyant"].iter().enumerate() {
            let x: Vec<f64> = per_hand.iter().map(|r| r[i]).collect();
            let d: Vec<f64> = per_hand.iter().map(|r| r[i] - r[1]).collect();
            let (m, se) = mean_se(&x);
            let (dm, dse) = mean_se(&d);
            let seats: Vec<f64> = (0..4).map(|s| x.iter().skip(s).step_by(4).sum::<f64>() / n_deals as f64).collect();
            println!(
                "{:<20} {:>7.3} {:>6.3} {:>+9.3} {:>6.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3}",
                player, m, se, dm, dse, seats[0], seats[1], seats[2], seats[3]
            );
            w.write_record([name.to_string(), player.to_string(), fmt(m), fmt(se), fmt(dm), fmt(dse), fmt(seats[0]), fmt(seats[1]), fmt(seats[2]), fmt(seats[3])])?;
        }
    }
    w.flush()?;
    Ok(())
}

fn mean_se(x: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let m = x.iter().sum::<f64>() / n;
    let var = x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0);
    (m, (var / n).sqrt())
}

/// Points per (deal, seat) for a subject on `deals`, index `deal * 4 + seat`.
fn per_hand_points<'a, F>(make_subject: F, opponents: &[OppKind; 3], deals: &[crate::engine::Deal], rules: &crate::engine::Rules) -> Vec<f64>
where
    F: Fn() -> Box<dyn crate::engine::Policy + Send + 'a> + Sync,
{
    use crate::eval::{make_opponents, play_seated};
    deals
        .par_iter()
        .flat_map_iter(|d| {
            let mut subject = make_subject();
            let mut opps = make_opponents(opponents, 0);
            (0..4).map(move |seat| play_seated(d, rules, seat, subject.as_mut(), &mut opps).points[seat] as f64).collect::<Vec<_>>()
        })
        .collect()
}

/// Re-scores every champion in an experiment directory on `n_deals` held-out deals: mean points,
/// the paired difference to the expert on the same hands (with its standard error) and per-seat means.
pub fn rescore(dir: &Path, n_deals: usize, rules: &crate::engine::Rules) -> Result<()> {
    let deals = deals_from(HELDOUT_SEED, n_deals);
    let tables = test_tables(&[OppKind::Greedy, OppKind::Expert, OppKind::Random]);
    let expert: Vec<Vec<f64>> = tables.iter().map(|(_, k)| per_hand_points(|| OppKind::Expert.make(0), k, &deals, rules)).collect();
    let mut w = csv::Writer::from_path(dir.join("rescore.csv"))?;
    w.write_record(["arm", "seed", "table", "exact", "mean_points", "diff_vs_expert", "diff_se", "seat0", "seat1", "seat2", "seat3"])?;
    let mut runs: Vec<(String, String, std::path::PathBuf)> = Vec::new();
    for arm in fs::read_dir(dir)? {
        let arm = arm?.path();
        if !arm.is_dir() {
            continue;
        }
        for seed in fs::read_dir(&arm)? {
            let seed = seed?.path();
            if seed.join("champion.txt").exists() {
                runs.push((arm.file_name().unwrap().to_string_lossy().into(), seed.file_name().unwrap().to_string_lossy().into(), seed));
            }
        }
    }
    runs.sort();
    for (arm, seed, path) in runs {
        let exact = path.join("champion_exact.txt").exists();
        let text = fs::read_to_string(path.join(if exact { "champion_exact.txt" } else { "champion.txt" }))?;
        let tree = crate::gp::parse_sexp(text.trim()).with_context(|| format!("parsing champion of {arm}/{seed}"))?;
        for ((name, kinds), ex) in tables.iter().zip(&expert) {
            let x = per_hand_points(|| Box::new(GpAgent { tree: &tree }), kinds, &deals, rules);
            let diff: Vec<f64> = x.iter().zip(ex).map(|(a, b)| a - b).collect();
            let (m, _) = mean_se(&x);
            let (dm, dse) = mean_se(&diff);
            let seats: Vec<String> = (0..4).map(|s| fmt(x.iter().skip(s).step_by(4).sum::<f64>() / n_deals as f64)).collect();
            let mut rec = vec![arm.clone(), seed.trim_start_matches("seed").to_string(), name.clone(), exact.to_string(), fmt(m), fmt(dm), fmt(dse)];
            rec.extend(seats);
            w.write_record(rec)?;
        }
        w.flush()?;
    }
    println!("Wrote {}", dir.join("rescore.csv").display());
    Ok(())
}
