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

pub fn run_experiment(exp: &Experiment, out: &Path, only: Option<&str>) -> Result<()> {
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
        .flat_map(|(i, _)| (0..exp.seeds).map(move |s| (i, s)))
        .collect();
    println!("{} runs ({} arms x {} seeds), budget {} hands each", jobs.len(), jobs.len() as u64 / exp.seeds, exp.seeds, p.budget_hands);

    let summary = Mutex::new(csv::Writer::from_path(dir.join("summary.csv"))?);
    summary.lock().unwrap().write_record([
        "arm", "groups", "seed", "table", "mean_points", "win_rate", "hands_used", "generations", "champion_size",
    ])?;
    let started = Instant::now();
    let done = Mutex::new(0usize);

    jobs.par_iter().try_for_each(|&(ai, seed)| -> Result<()> {
        let arm = &exp.arms[ai];
        let t0 = Instant::now();
        let result = run(p, arm, seed, &validation);
        let run_dir = dir.join(&arm.name).join(format!("seed{seed}"));
        fs::create_dir_all(&run_dir)?;
        write_gens(&run_dir.join("gens.csv"), &result)?;
        fs::write(run_dir.join("champion.txt"), result.champion.to_sexp() + "\n")?;

        let mut finals = csv::Writer::from_path(run_dir.join("final.csv"))?;
        finals.write_record(["table", "mean_points", "win_rate", "hands"])?;
        let mut rows = Vec::new();
        for (name, kinds) in &tables {
            let tree = &result.champion;
            let s = duplicate_eval(|| Box::new(GpAgent { tree }), kinds, &heldout, &p.rules);
            finals.write_record([name.clone(), fmt(s.mean_points), fmt(s.win_rate), s.hands.to_string()])?;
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
    w.write_record(["subject", "table", "mean_points", "win_rate"])?;
    for subject in OppKind::ALL {
        for (name, kinds) in tables {
            let s = duplicate_eval(|| subject.make(0), kinds, deals, &exp.params.rules);
            w.write_record([subject.name().to_string(), name.clone(), fmt(s.mean_points), fmt(s.win_rate)])?;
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
