use super::features;
use super::tree::{Node, Tree};
use rand::Rng;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Limits {
    pub max_size: usize,
    pub max_depth: usize,
    /// Number of features available as terminals (16 = original set, up to `features::N`).
    #[serde(default = "base_features")]
    pub n_features: usize,
}

fn base_features() -> usize {
    features::BASE
}

fn terminal(rng: &mut impl Rng, n_features: usize) -> Node {
    if rng.gen_bool(0.75) {
        Node::Feat(rng.gen_range(0..n_features as u8))
    } else {
        Node::Const(rng.gen_range(-1.0..1.0))
    }
}

fn function(rng: &mut impl Rng) -> Node {
    Node::FUNCTIONS[rng.gen_range(0..Node::FUNCTIONS.len())]
}

fn build(rng: &mut impl Rng, depth: usize, full: bool, nf: usize, out: &mut Vec<Node>) {
    let pick_terminal = depth <= 1 || (!full && rng.gen_bool(0.3));
    let n = if pick_terminal { terminal(rng, nf) } else { function(rng) };
    out.push(n);
    for _ in 0..n.arity() {
        build(rng, depth - 1, full, nf, out);
    }
}

pub fn random_tree(rng: &mut impl Rng, depth: usize, full: bool, n_features: usize) -> Tree {
    let mut nodes = Vec::new();
    build(rng, depth, full, n_features, &mut nodes);
    Tree { nodes }
}

/// Ramped half-and-half initialisation, rejecting trees over the limits.
pub fn init_population(rng: &mut impl Rng, n: usize, min_depth: usize, max_depth: usize, limits: Limits) -> Vec<Tree> {
    let mut pop = Vec::with_capacity(n);
    while pop.len() < n {
        let mut depth = min_depth + pop.len() % (max_depth - min_depth + 1);
        loop {
            let t = random_tree(rng, depth, pop.len() % 2 == 0, limits.n_features);
            if within(&t, limits) {
                pop.push(t);
                break;
            }
            // Full trees with 4-ary nodes can exceed the size cap at large depths.
            depth = (depth - 1).max(min_depth);
        }
    }
    pop
}

/// Picks a node, preferring function nodes 90% of the time (Koza).
fn pick_point(rng: &mut impl Rng, t: &Tree) -> usize {
    let internal: Vec<usize> = (0..t.len()).filter(|&i| t.nodes[i].arity() > 0).collect();
    if !internal.is_empty() && rng.gen_bool(0.9) {
        internal[rng.gen_range(0..internal.len())]
    } else {
        rng.gen_range(0..t.len())
    }
}

fn splice(a: &Tree, start: usize, end: usize, insert: &[Node]) -> Tree {
    let mut nodes = Vec::with_capacity(a.len() - (end - start) + insert.len());
    nodes.extend_from_slice(&a.nodes[..start]);
    nodes.extend_from_slice(insert);
    nodes.extend_from_slice(&a.nodes[end..]);
    Tree { nodes }
}

fn within(t: &Tree, limits: Limits) -> bool {
    t.len() <= limits.max_size && t.depth() <= limits.max_depth
}

/// Subtree crossover; falls back to a copy of `a` when no valid child is found.
pub fn crossover(rng: &mut impl Rng, a: &Tree, b: &Tree, limits: Limits) -> Tree {
    for _ in 0..5 {
        let pa = pick_point(rng, a);
        let pb = pick_point(rng, b);
        let child = splice(a, pa, a.subtree_end(pa), &b.nodes[pb..b.subtree_end(pb)]);
        if within(&child, limits) {
            return child;
        }
    }
    a.clone()
}

/// Subtree mutation half the time; otherwise point mutation (same-arity node, or a perturbed constant).
pub fn mutate(rng: &mut impl Rng, a: &Tree, limits: Limits) -> Tree {
    for _ in 0..5 {
        let p = rng.gen_range(0..a.len());
        let child = if rng.gen_bool(0.5) {
            let depth = rng.gen_range(1..=4);
            let sub = random_tree(rng, depth, false, limits.n_features);
            splice(a, p, a.subtree_end(p), &sub.nodes)
        } else {
            let mut t = a.clone();
            t.nodes[p] = match t.nodes[p] {
                Node::Const(c) => Node::Const(c + rng.gen_range(-0.2..0.2)),
                Node::Feat(_) => terminal(rng, limits.n_features),
                Node::Neg => Node::Neg,
                Node::IfGt => Node::IfGt,
                _ => loop {
                    let f = function(rng);
                    if f.arity() == 2 {
                        break f;
                    }
                },
            };
            t
        };
        if within(&child, limits) {
            return child;
        }
    }
    a.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn well_formed(t: &Tree) -> bool {
        t.subtree_end(0) == t.len()
    }

    #[test]
    fn variation_keeps_trees_valid_and_within_limits() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let limits = Limits { max_size: 60, max_depth: 10, n_features: features::N };
        let mut pop = init_population(&mut rng, 50, 2, 6, limits);
        for _ in 0..2000 {
            let a = &pop[rng.gen_range(0..pop.len())];
            let b = &pop[rng.gen_range(0..pop.len())];
            let child = if rng.gen_bool(0.5) { crossover(&mut rng, a, b, limits) } else { mutate(&mut rng, a, limits) };
            assert!(well_formed(&child));
            assert!(child.len() <= limits.max_size && child.depth() <= limits.max_depth);
            let i = rng.gen_range(0..pop.len());
            pop[i] = child;
        }
    }
}
