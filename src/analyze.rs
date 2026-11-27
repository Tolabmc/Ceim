use crate::stats::{a12, holm, kruskal_wallis, mann_whitney, median};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
struct Row {
    arm: String,
    groups: String,
    table: String,
    mean_points: f64,
    generations: usize,
}

/// Compares arms within each group on held-out mean points, per test table.
pub fn analyze(dir: &Path) -> Result<()> {
    let mut reader = csv::Reader::from_path(dir.join("summary.csv")).context("reading summary.csv")?;
    let rows: Vec<Row> = reader.deserialize().collect::<Result<_, _>>()?;
    let mut out = csv::Writer::from_path(dir.join("stats.csv"))?;
    out.write_record(["group", "table", "arm_a", "arm_b", "median_a", "median_b", "a12", "p", "p_holm", "kw_h", "kw_p"])?;

    let mut groups: Vec<String> = rows.iter().flat_map(|r| r.groups.split(';').map(String::from)).collect();
    groups.sort();
    groups.dedup();
    let mut tables: Vec<String> = rows.iter().map(|r| r.table.clone()).collect();
    tables.sort();
    tables.dedup();

    for group in &groups {
        println!("\n=== group: {group} ===");
        for table in &tables {
            // Arm order follows first appearance in the summary to keep config order.
            let mut arms: Vec<String> = Vec::new();
            let mut values: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            let mut gens: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for r in rows.iter().filter(|r| &r.table == table && r.groups.split(';').any(|g| g == group)) {
                if !arms.contains(&r.arm) {
                    arms.push(r.arm.clone());
                }
                values.entry(r.arm.clone()).or_default().push(r.mean_points);
                gens.entry(r.arm.clone()).or_default().push(r.generations as f64);
            }
            arms.sort_by(|a, b| median(&values[b]).total_cmp(&median(&values[a])));
            if arms.len() < 2 {
                continue;
            }
            let samples: Vec<Vec<f64>> = arms.iter().map(|a| values[a].clone()).collect();
            let (h, kw_p) = kruskal_wallis(&samples);
            println!("\n-- vs {table}: Kruskal-Wallis H = {h:.2}, p = {kw_p:.4}");
            println!("{:<26} {:>8} {:>8} {:>6} {:>7}", "arm", "median", "IQR", "n", "gens");
            for a in &arms {
                let v = &values[a];
                let (q1, q3) = quartiles(v);
                println!("{:<26} {:>8.3} {:>8.3} {:>6} {:>7.0}", a, median(v), q3 - q1, v.len(), median(&gens[a]));
            }
            let mut pairs = Vec::new();
            for i in 0..arms.len() {
                for j in (i + 1)..arms.len() {
                    let (_, p) = mann_whitney(&values[&arms[i]], &values[&arms[j]]);
                    pairs.push((i, j, p));
                }
            }
            let adj = holm(&pairs.iter().map(|x| x.2).collect::<Vec<_>>());
            println!("{:<26} {:<26} {:>6} {:>8} {:>8}", "arm A", "arm B", "A12", "p", "p_holm");
            for (k, &(i, j, p)) in pairs.iter().enumerate() {
                let (a, b) = (&values[&arms[i]], &values[&arms[j]]);
                let effect = a12(a, b);
                println!("{:<26} {:<26} {:>6.2} {:>8.4} {:>8.4}", arms[i], arms[j], effect, p, adj[k]);
                out.write_record([
                    group.clone(),
                    table.clone(),
                    arms[i].clone(),
                    arms[j].clone(),
                    format!("{:.4}", median(a)),
                    format!("{:.4}", median(b)),
                    format!("{effect:.4}"),
                    format!("{p:.6}"),
                    format!("{:.6}", adj[k]),
                    format!("{h:.4}"),
                    format!("{kw_p:.6}"),
                ])?;
            }
        }
    }
    out.flush()?;
    println!("\nWrote {}", dir.join("stats.csv").display());
    Ok(())
}

fn quartiles(v: &[f64]) -> (f64, f64) {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let q = |f: f64| {
        let pos = f * (s.len() - 1) as f64;
        let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
        s[lo] + (s[hi] - s[lo]) * (pos - lo as f64)
    };
    (q(0.25), q(0.75))
}
