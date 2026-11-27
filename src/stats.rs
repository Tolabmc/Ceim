//! Nonparametric tests for comparing arms: Kruskal-Wallis, Mann-Whitney U with Holm correction,
//! and the Vargha-Delaney A12 effect size.

use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

/// Average ranks (1-based) of the pooled values, plus the tie-correction term sum(t^3 - t).
fn ranks(values: &[f64]) -> (Vec<f64>, f64) {
    let mut idx: Vec<usize> = (0..values.len()).collect();
    idx.sort_by(|&a, &b| values[a].total_cmp(&values[b]));
    let mut r = vec![0.0; values.len()];
    let mut ties = 0.0;
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && values[idx[j + 1]] == values[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            r[k] = avg;
        }
        let t = (j - i + 1) as f64;
        ties += t * t * t - t;
        i = j + 1;
    }
    (r, ties)
}

/// Two-sided Mann-Whitney U test (normal approximation with tie and continuity correction).
pub fn mann_whitney(a: &[f64], b: &[f64]) -> (f64, f64) {
    let (n1, n2) = (a.len() as f64, b.len() as f64);
    let pooled: Vec<f64> = a.iter().chain(b).copied().collect();
    let (r, ties) = ranks(&pooled);
    let r1: f64 = r[..a.len()].iter().sum();
    let u1 = r1 - n1 * (n1 + 1.0) / 2.0;
    let n = n1 + n2;
    let mu = n1 * n2 / 2.0;
    let var = n1 * n2 / 12.0 * ((n + 1.0) - ties / (n * (n - 1.0)));
    if var <= 0.0 {
        return (u1, 1.0);
    }
    let z = ((u1 - mu).abs() - 0.5).max(0.0) / var.sqrt();
    let p = 2.0 * (1.0 - Normal::standard().cdf(z));
    (u1, p.min(1.0))
}

/// Kruskal-Wallis H test with tie correction; returns (H, p).
pub fn kruskal_wallis(groups: &[Vec<f64>]) -> (f64, f64) {
    let pooled: Vec<f64> = groups.iter().flatten().copied().collect();
    let n = pooled.len() as f64;
    let (r, ties) = ranks(&pooled);
    let mut h = 0.0;
    let mut offset = 0;
    for g in groups {
        let sum: f64 = r[offset..offset + g.len()].iter().sum();
        h += sum * sum / g.len() as f64;
        offset += g.len();
    }
    h = 12.0 / (n * (n + 1.0)) * h - 3.0 * (n + 1.0);
    let correction = 1.0 - ties / (n * n * n - n);
    if correction <= 0.0 {
        return (0.0, 1.0);
    }
    h /= correction;
    let p = 1.0 - ChiSquared::new((groups.len() - 1) as f64).unwrap().cdf(h);
    (h, p)
}

/// Holm-Bonferroni adjusted p-values, in the input order.
pub fn holm(p: &[f64]) -> Vec<f64> {
    let m = p.len();
    let mut idx: Vec<usize> = (0..m).collect();
    idx.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
    let mut adj = vec![0.0; m];
    let mut running: f64 = 0.0;
    for (k, &i) in idx.iter().enumerate() {
        running = running.max(((m - k) as f64 * p[i]).min(1.0));
        adj[i] = running;
    }
    adj
}

/// Probability that a value from `a` exceeds one from `b` (ties count half).
pub fn a12(a: &[f64], b: &[f64]) -> f64 {
    let mut s = 0.0;
    for &x in a {
        for &y in b {
            s += if x > y { 1.0 } else if x == y { 0.5 } else { 0.0 };
        }
    }
    s / (a.len() * b.len()) as f64
}

pub fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n == 0 {
        f64::NAN
    } else if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mann_whitney_matches_scipy() {
        // scipy.stats.mannwhitneyu(a, b, method="asymptotic")
        let (u, p) = mann_whitney(&[1.0, 2.0, 3.0, 4.0, 5.0], &[3.5, 6.0, 7.0, 8.0, 9.0]);
        assert_eq!(u, 2.0);
        assert!((p - 0.036714).abs() < 1e-5, "p = {p}");
        // With ties.
        let (u, p) = mann_whitney(&[1.0, 2.0, 2.0, 4.0, 5.0], &[2.0, 6.0, 7.0, 7.0, 9.0]);
        assert_eq!(u, 3.0);
        assert!((p - 0.056238).abs() < 1e-5, "p = {p}");
    }

    #[test]
    fn kruskal_matches_scipy() {
        // scipy.stats.kruskal([1,2,3],[4,5,6],[7,8,9]) -> H=7.2, p≈0.0273
        let (h, p) = kruskal_wallis(&[vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0], vec![7.0, 8.0, 9.0]]);
        assert!((h - 7.2).abs() < 1e-9);
        assert!((p - 0.0273).abs() < 0.001);
    }

    #[test]
    fn holm_adjustment() {
        let adj = holm(&[0.01, 0.04, 0.03]);
        assert!((adj[0] - 0.03).abs() < 1e-12);
        assert!((adj[2] - 0.06).abs() < 1e-12);
        assert!((adj[1] - 0.06).abs() < 1e-12);
    }

    #[test]
    fn a12_bounds() {
        assert_eq!(a12(&[2.0, 3.0], &[0.0, 1.0]), 1.0);
        assert_eq!(a12(&[1.0], &[1.0]), 0.5);
    }
}
