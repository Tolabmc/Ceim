//! Parent selection over a score matrix `m[individual][case]`; higher scores are better.

use rand::Rng;
use rand::seq::SliceRandom;

pub fn tournament(means: &[f32], k: usize, rng: &mut impl Rng) -> usize {
    (0..k)
        .map(|_| rng.gen_range(0..means.len()))
        .max_by(|&a, &b| means[a].total_cmp(&means[b]))
        .unwrap()
}

/// Lexicase selection; `eps` gives a per-case tolerance (epsilon-lexicase).
pub fn lexicase(m: &[Vec<f32>], eps: Option<&[f32]>, rng: &mut impl Rng) -> usize {
    let n_cases = m[0].len();
    let mut order: Vec<usize> = (0..n_cases).collect();
    order.shuffle(rng);
    let mut pool: Vec<usize> = (0..m.len()).collect();
    for c in order {
        let best = pool.iter().map(|&i| m[i][c]).fold(f32::NEG_INFINITY, f32::max);
        let threshold = best - eps.map_or(0.0, |e| e[c]);
        pool.retain(|&i| m[i][c] >= threshold);
        if pool.len() == 1 {
            break;
        }
    }
    pool[rng.gen_range(0..pool.len())]
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// Automatic epsilon: median absolute deviation of each case's scores across the population.
pub fn mad_epsilon(m: &[Vec<f32>]) -> Vec<f32> {
    (0..m[0].len())
        .map(|c| {
            let mut col: Vec<f32> = m.iter().map(|r| r[c]).collect();
            let med = median(&mut col);
            let mut dev: Vec<f32> = col.iter().map(|x| (x - med).abs()).collect();
            median(&mut dev)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn lexicase_selects_specialists_not_generalist_average() {
        // Individual 0 is best on average, but 1 and 2 are each uniquely best on one case;
        // 3 is dominated and must never be chosen.
        let m = vec![vec![8.0, 8.0], vec![10.0, 0.0], vec![0.0, 10.0], vec![7.0, 7.0]];
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        let mut counts = [0; 4];
        for _ in 0..1000 {
            counts[lexicase(&m, None, &mut rng)] += 1;
        }
        assert_eq!(counts[0], 0);
        assert_eq!(counts[3], 0);
        assert!(counts[1] > 400 && counts[2] > 400);
    }

    #[test]
    fn epsilon_keeps_near_ties() {
        let m = vec![vec![10.0, 0.0], vec![9.5, 5.0]];
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        let eps = [1.0, 0.0];
        for _ in 0..100 {
            assert_eq!(lexicase(&m, Some(&eps), &mut rng), 1);
        }
    }

    #[test]
    fn mad_of_columns() {
        let m = vec![vec![0.0, 5.0], vec![5.0, 5.0], vec![10.0, 5.0]];
        assert_eq!(mad_epsilon(&m), vec![5.0, 0.0]);
    }

    #[test]
    fn tournament_prefers_higher_means() {
        let means = [0.0, 1.0, 2.0, 3.0];
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        let wins = (0..1000).filter(|_| tournament(&means, 4, &mut rng) == 3).count();
        assert!(wins > 600);
    }
}
