use rand::Rng;
use rand::seq::index::sample;

pub fn sample_size(n_cases: usize, rate: f64) -> usize {
    ((n_cases as f64 * rate).round() as usize).clamp(1, n_cases)
}

pub fn random_subset(n_cases: usize, rate: f64, rng: &mut impl Rng) -> Vec<usize> {
    let mut v = sample(rng, n_cases, sample_size(n_cases, rate)).into_vec();
    v.sort_unstable();
    v
}

/// Informed down-sampling (Boldi et al. 2024): cases that sampled parents score alike are close
/// together, and farthest-first traversal picks a spread of distinct cases.
pub struct Informed {
    n_cases: usize,
    dist: Vec<f32>,
}

impl Informed {
    pub fn new(n_cases: usize) -> Self {
        Informed { n_cases, dist: Vec::new() }
    }

    pub fn is_ready(&self) -> bool {
        !self.dist.is_empty()
    }

    /// `scores[i][c]` for each sampled parent `i` on every case `c`.
    pub fn update(&mut self, scores: &[Vec<f32>]) {
        let t = self.n_cases;
        let mut dist = vec![0.0f32; t * t];
        for a in 0..t {
            for b in (a + 1)..t {
                let d = scores.iter().map(|r| (r[a] - r[b]).abs()).sum::<f32>() / scores.len() as f32;
                dist[a * t + b] = d;
                dist[b * t + a] = d;
            }
        }
        self.dist = dist;
    }

    pub fn sample(&self, rate: f64, rng: &mut impl Rng) -> Vec<usize> {
        let t = self.n_cases;
        let k = sample_size(t, rate);
        let mut chosen = vec![rng.gen_range(0..t)];
        let mut taken = vec![false; t];
        taken[chosen[0]] = true;
        let mut min_d: Vec<f32> = (0..t).map(|c| self.dist[chosen[0] * t + c]).collect();
        while chosen.len() < k {
            let best = (0..t).filter(|&c| !taken[c]).map(|c| min_d[c]).fold(f32::NEG_INFINITY, f32::max);
            let ties: Vec<usize> = (0..t).filter(|&c| !taken[c] && min_d[c] == best).collect();
            let next = ties[rng.gen_range(0..ties.len())];
            taken[next] = true;
            chosen.push(next);
            for c in 0..t {
                min_d[c] = min_d[c].min(self.dist[next * t + c]);
            }
        }
        chosen.sort_unstable();
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn farthest_first_covers_distinct_case_groups() {
        // Cases 0-4 are identical (e.g. forced deals), 5 and 6 are each distinct.
        let scores = vec![vec![0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0], vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 10.0]];
        let mut inf = Informed::new(7);
        inf.update(&scores);
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        for _ in 0..50 {
            let s = inf.sample(3.0 / 7.0, &mut rng);
            assert_eq!(s.len(), 3);
            assert!(s.contains(&5) && s.contains(&6));
            assert_eq!(s.iter().filter(|&&c| c < 5).count(), 1);
        }
    }

    #[test]
    fn random_subset_size() {
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        assert_eq!(random_subset(200, 0.05, &mut rng).len(), 10);
        assert_eq!(random_subset(3, 0.01, &mut rng).len(), 1);
    }
}
