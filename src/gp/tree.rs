use super::features::{self, Ctx};
use crate::engine::card::*;
use crate::engine::{Obs, Policy};
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Node {
    Add,
    Sub,
    Mul,
    Div,
    Max,
    Min,
    Neg,
    /// `if a > b then c else d`
    IfGt,
    Feat(u8),
    Const(f32),
}

impl Node {
    pub const FUNCTIONS: [Node; 8] = [Node::Add, Node::Sub, Node::Mul, Node::Div, Node::Max, Node::Min, Node::Neg, Node::IfGt];

    pub fn arity(self) -> usize {
        match self {
            Node::Neg => 1,
            Node::IfGt => 4,
            Node::Feat(_) | Node::Const(_) => 0,
            _ => 2,
        }
    }

    fn label(self) -> String {
        match self {
            Node::Add => "+".into(),
            Node::Sub => "-".into(),
            Node::Mul => "*".into(),
            Node::Div => "/".into(),
            Node::Max => "max".into(),
            Node::Min => "min".into(),
            Node::Neg => "neg".into(),
            Node::IfGt => "if>".into(),
            Node::Feat(f) => features::NAMES[f as usize].into(),
            Node::Const(v) => format!("{v:.3}"),
        }
    }
}

const LIMIT: f32 = 1e6;

/// A card-scoring expression in prefix order.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

impl Tree {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Exclusive end index of the subtree rooted at `i`.
    pub fn subtree_end(&self, i: usize) -> usize {
        let mut need = 1usize;
        let mut j = i;
        while need > 0 {
            need = need + self.nodes[j].arity() - 1;
            j += 1;
        }
        j
    }

    pub fn depth(&self) -> usize {
        fn go(t: &Tree, i: usize) -> (usize, usize) {
            let mut j = i + 1;
            let mut d = 0;
            for _ in 0..t.nodes[i].arity() {
                let (cd, next) = go(t, j);
                d = d.max(cd);
                j = next;
            }
            (d + 1, j)
        }
        go(self, 0).0
    }

    pub fn eval(&self, f: &[f32; features::N]) -> f32 {
        fn go(nodes: &[Node], i: usize, f: &[f32; features::N]) -> (f32, usize) {
            let v = |i| go(nodes, i, f);
            let (out, next) = match nodes[i] {
                Node::Feat(k) => (f[k as usize], i + 1),
                Node::Const(c) => (c, i + 1),
                Node::Neg => {
                    let (a, n) = v(i + 1);
                    (-a, n)
                }
                Node::IfGt => {
                    let (a, n) = v(i + 1);
                    let (b, n) = v(n);
                    let (c, n) = v(n);
                    let (d, n) = v(n);
                    (if a > b { c } else { d }, n)
                }
                op => {
                    let (a, n) = v(i + 1);
                    let (b, n) = v(n);
                    let r = match op {
                        Node::Add => a + b,
                        Node::Sub => a - b,
                        Node::Mul => a * b,
                        Node::Div => {
                            if b.abs() < 1e-6 { 1.0 } else { a / b }
                        }
                        Node::Max => a.max(b),
                        Node::Min => a.min(b),
                        _ => unreachable!(),
                    };
                    (r, n)
                }
            };
            (if out.is_nan() { 0.0 } else { out.clamp(-LIMIT, LIMIT) }, next)
        }
        go(&self.nodes, 0, f).0
    }

    pub fn hash64(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for n in &self.nodes {
            match *n {
                Node::Feat(k) => (100u16 + k as u16).hash(&mut h),
                Node::Const(c) => c.to_bits().hash(&mut h),
                op => (Node::FUNCTIONS.iter().position(|&f| f == op).unwrap() as u16).hash(&mut h),
            }
        }
        h.finish()
    }

    pub fn to_sexp(&self) -> String {
        self.sexp(false)
    }

    /// Like [`Tree::to_sexp`] but with constants printed exactly, so parsing gives the same tree.
    pub fn to_sexp_exact(&self) -> String {
        self.sexp(true)
    }

    fn sexp(&self, exact: bool) -> String {
        fn go(t: &Tree, i: usize, out: &mut String, exact: bool) -> usize {
            let n = t.nodes[i];
            if n.arity() == 0 {
                match n {
                    Node::Const(v) if exact => out.push_str(&format!("{v:?}")),
                    _ => out.push_str(&n.label()),
                }
                return i + 1;
            }
            out.push('(');
            out.push_str(&n.label());
            let mut j = i + 1;
            for _ in 0..n.arity() {
                out.push(' ');
                j = go(t, j, out, exact);
            }
            out.push(')');
            j
        }
        let mut s = String::new();
        go(self, 0, &mut s, exact);
        s
    }
}

/// Parses the output of [`Tree::to_sexp`] (or [`Tree::to_sexp_exact`]).
pub fn parse_sexp(text: &str) -> Option<Tree> {
    let tokens: Vec<String> = text.replace('(', " ( ").replace(')', " ) ").split_whitespace().map(String::from).collect();
    let mut nodes = Vec::new();
    let mut i = 0;
    fn go(t: &[String], i: &mut usize, out: &mut Vec<Node>) -> Option<()> {
        let tok = t.get(*i)?;
        *i += 1;
        if tok == "(" {
            let op = t.get(*i)?;
            *i += 1;
            let node = match op.as_str() {
                "+" => Node::Add,
                "-" => Node::Sub,
                "*" => Node::Mul,
                "/" => Node::Div,
                "max" => Node::Max,
                "min" => Node::Min,
                "neg" => Node::Neg,
                "if>" => Node::IfGt,
                _ => return None,
            };
            out.push(node);
            for _ in 0..node.arity() {
                go(t, i, out)?;
            }
            (t.get(*i)? == ")").then_some(())?;
            *i += 1;
            Some(())
        } else if let Some(k) = features::NAMES.iter().position(|n| n == tok) {
            out.push(Node::Feat(k as u8));
            Some(())
        } else {
            out.push(Node::Const(tok.parse().ok()?));
            Some(())
        }
    }
    go(&tokens, &mut i, &mut nodes)?;
    (i == tokens.len()).then_some(Tree { nodes })
}

/// Plays the legal card with the highest tree score (ties go to the lowest card index).
pub struct GpAgent<'a> {
    pub tree: &'a Tree,
}

impl Policy for GpAgent<'_> {
    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card {
        if count(legal) == 1 {
            return legal.trailing_zeros() as Card;
        }
        let ctx = Ctx::new(obs, legal);
        let mut f = [0.0; features::N];
        let mut best = (f32::NEG_INFINITY, 0);
        for c in iter(legal) {
            ctx.fill(obs, c, &mut f);
            let s = self.tree.eval(&f);
            if s > best.0 {
                best = (s, c);
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_and_structure() {
        // (if> value 0.5 (+ is_trump 1) (neg value))
        let t = Tree {
            nodes: vec![Node::IfGt, Node::Feat(0), Node::Const(0.5), Node::Add, Node::Feat(1), Node::Const(1.0), Node::Neg, Node::Feat(0)],
        };
        assert_eq!(t.subtree_end(0), 8);
        assert_eq!(t.subtree_end(3), 6);
        assert_eq!(t.depth(), 3);
        let mut f = [0.0; features::N];
        f[0] = 0.9;
        f[1] = 1.0;
        assert_eq!(t.eval(&f), 2.0);
        f[0] = 0.2;
        assert_eq!(t.eval(&f), -0.2);
        assert_eq!(t.to_sexp(), "(if> value 0.500 (+ is_trump 1.000) (neg value))");
    }

    #[test]
    fn sexp_round_trip() {
        use crate::gp::variation::{Limits, init_population};
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(5);
        for t in init_population(&mut rng, 100, 2, 6, Limits { max_size: 200, max_depth: 12, n_features: features::N }) {
            assert_eq!(parse_sexp(&t.to_sexp_exact()), Some(t.clone()));
            assert_eq!(parse_sexp(&t.to_sexp()).map(|p| p.len()), Some(t.len()));
        }
    }

    #[test]
    fn protected_division() {
        let t = Tree { nodes: vec![Node::Div, Node::Const(3.0), Node::Const(0.0)] };
        assert_eq!(t.eval(&[0.0; features::N]), 1.0);
    }
}
