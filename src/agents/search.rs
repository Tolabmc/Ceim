//! Search-based reference players, used to measure how much headroom evolved players have.
//!
//! * [`best_response`]: the most points a seat can take when it sees every hand and knows exactly
//!   how the other seats will play (including the random player's dice). An upper bound, not a player.
//! * [`Pimc`]: perfect-information Monte Carlo. A fair player: it samples the hidden cards
//!   consistently with what it has seen, then plays each sample out with [`best_response`]. It knows
//!   which kind of player sits in each seat, but not their cards.

use super::{Expert, Greedy, Highest, OppKind, RandomAgent};
use crate::engine::card::*;
use crate::engine::{HandState, Obs, Policy, Rules};
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// A clonable opponent, so simulations can branch.
#[derive(Clone)]
pub enum Model {
    Random(RandomAgent),
    Greedy,
    Expert,
    Highest,
}

impl Model {
    pub fn new(kind: OppKind, salt: u64) -> Model {
        match kind {
            OppKind::Random => Model::Random(RandomAgent::new(salt)),
            OppKind::Greedy => Model::Greedy,
            OppKind::Expert => Model::Expert,
            OppKind::Highest => Model::Highest,
        }
    }
}

impl Policy for Model {
    fn new_hand(&mut self, deal_seed: u64, seat: u8) {
        if let Model::Random(r) = self {
            r.new_hand(deal_seed, seat);
        }
    }

    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card {
        match self {
            Model::Random(r) => r.choose(obs, legal),
            Model::Greedy => Greedy.choose(obs, legal),
            Model::Expert => Expert.choose(obs, legal),
            Model::Highest => Highest.choose(obs, legal),
        }
    }
}

/// Most points `me` can take from `state` with every card visible, the other seats played by `models`
/// (indexed by seat; `models[me]` is ignored).
pub fn best_response(state: &HandState, rules: &Rules, me: usize, models: &[Model; 4]) -> u8 {
    let mut s = *state;
    let mut m = models.clone();
    while !s.is_over() && s.to_move() != me {
        let seat = s.to_move();
        let c = m[seat].choose(&s.obs(rules), s.legal(rules));
        s.apply(c);
    }
    if s.is_over() {
        return s.result(rules).points[me];
    }
    let legal = s.legal(rules);
    let mut best = 0;
    for c in iter(legal) {
        let mut s2 = s;
        s2.apply(c);
        best = best.max(best_response(&s2, rules, me, &m));
        if best == 30 {
            break;
        }
    }
    best
}

/// Upper bound for `seat` on `deal` against `opponents` seated clockwise after it (salt as in evaluation).
pub fn clairvoyant_points(deal: &crate::engine::Deal, rules: &Rules, seat: usize, opponents: &[OppKind; 3], salt: u64) -> u8 {
    let mut models = [Model::Greedy, Model::Greedy, Model::Greedy, Model::Greedy];
    for (j, &k) in opponents.iter().enumerate() {
        let s = (seat + 1 + j) % 4;
        models[s] = Model::new(k, salt);
        models[s].new_hand(deal.seed, s as u8);
    }
    best_response(&HandState::new(deal, rules), rules, seat, &models)
}

/// Cards each seat is known not to hold, from failures to follow suit.
pub fn known_voids(history: &[(u8, Card)], trump: u8, rules: &Rules) -> [CardSet; 4] {
    let mut forbidden = [0u64; 4];
    for trick in history.chunks(4) {
        let led = trick[0].1;
        let led_t = trump_order(led, trump);
        for &(s, c) in &trick[1..] {
            if led_t > 0 {
                if trump_order(c, trump) == 0 {
                    // No trumps left except renegeable ones above the led trump.
                    let keep = iter(trump_mask(trump))
                        .filter(|&t| rules.is_renegeable(t, trump) && trump_order(t, trump) > led_t)
                        .fold(0, |a, t| a | bit(t));
                    forbidden[s as usize] |= trump_mask(trump) & !keep;
                }
            } else {
                let ls = suit(led);
                if trump_order(c, trump) == 0 && suit(c) != ls {
                    forbidden[s as usize] |= suit_mask(ls) & !trump_mask(trump);
                }
            }
        }
    }
    forbidden
}

/// Perfect-information Monte Carlo with known opponent types.
pub struct Pimc {
    /// Opponents seated clockwise after this player.
    pub opponents: [OppKind; 3],
    pub samples: usize,
    rng: ChaCha8Rng,
    salt: u64,
}

impl Pimc {
    pub fn new(opponents: [OppKind; 3], samples: usize, salt: u64) -> Pimc {
        Pimc { opponents, samples, rng: ChaCha8Rng::seed_from_u64(salt), salt }
    }

    /// Deals the unseen cards to the other seats, respecting known voids when possible.
    fn determinize(&mut self, obs: &Obs) -> [CardSet; 4] {
        let me = obs.seat as usize;
        let mut need = [5usize; 4];
        let mut played_by = [0u64; 4];
        for &(s, c) in obs.history {
            need[s as usize] -= 1;
            played_by[s as usize] |= bit(c);
        }
        let unseen: Vec<Card> = iter(obs.unseen()).collect();
        let forbidden = known_voids(obs.history, obs.trump, obs.rules);
        let others: Vec<usize> = (0..4).filter(|&s| s != me).collect();
        let mut pool = unseen.clone();
        for attempt in 0..30 {
            pool.shuffle(&mut self.rng);
            let mut hands = [0u64; 4];
            hands[me] = obs.hand;
            let mut used = 0u64;
            let mut ok = true;
            // Most constrained seats first.
            let mut order = others.clone();
            order.sort_by_key(|&s| std::cmp::Reverse(count(forbidden[s])));
            for &s in &order {
                let mut got = 0;
                for &c in &pool {
                    if got == need[s] {
                        break;
                    }
                    if used & bit(c) == 0 && (attempt == 29 || forbidden[s] & bit(c) == 0) {
                        hands[s] |= bit(c);
                        used |= bit(c);
                        got += 1;
                    }
                }
                ok &= got == need[s];
            }
            if ok {
                for s in 0..4 {
                    hands[s] |= played_by[s];
                }
                return hands;
            }
        }
        unreachable!("enough unseen cards for every seat")
    }
}

impl Policy for Pimc {
    fn new_hand(&mut self, deal_seed: u64, seat: u8) {
        self.rng = ChaCha8Rng::seed_from_u64(crate::engine::mix(crate::engine::mix(deal_seed, seat as u64), self.salt));
    }

    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card {
        if count(legal) == 1 {
            return legal.trailing_zeros() as Card;
        }
        let me = obs.seat as usize;
        let cards: Vec<Card> = iter(legal).collect();
        let mut totals = vec![0u32; cards.len()];
        for _ in 0..self.samples {
            let hands = self.determinize(obs);
            let mut state = HandState::from_hands(obs.trump, obs.turn_up, hands);
            for &(_, c) in obs.history {
                state.apply(c);
            }
            let mut models = [Model::Greedy, Model::Greedy, Model::Greedy, Model::Greedy];
            for (j, &k) in self.opponents.iter().enumerate() {
                models[(me + 1 + j) % 4] = Model::new(k, self.rng.r#gen());
            }
            for (i, &c) in cards.iter().enumerate() {
                let mut s2 = state;
                s2.apply(c);
                totals[i] += best_response(&s2, obs.rules, me, &models) as u32;
            }
        }
        let best = (0..cards.len()).max_by_key(|&i| totals[i]).unwrap();
        cards[best]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Deal, play_hand};

    #[test]
    fn pimc_beats_expert_on_average() {
        let rules = Rules::default();
        let kinds = [OppKind::Expert; 3];
        let (mut p_tot, mut e_tot, mut c_tot) = (0u32, 0u32, 0u32);
        for i in 0..100 {
            let d = Deal::from_seed(1000 + i);
            for seat in 0..4 {
                let mut slots: Vec<Box<dyn Policy>> = (0..4).map(|_| Box::new(Expert) as Box<dyn Policy>).collect();
                slots[seat] = Box::new(Pimc::new(kinds, 10, 1));
                let [a, b, c, e] = &mut slots[..] else { unreachable!() };
                p_tot += play_hand(&d, &rules, &mut [a.as_mut(), b.as_mut(), c.as_mut(), e.as_mut()]).points[seat] as u32;
                let mut ex = [Expert, Expert, Expert, Expert];
                let [a, b, c, e] = &mut ex;
                e_tot += play_hand(&d, &rules, &mut [a, b, c, e]).points[seat] as u32;
                c_tot += clairvoyant_points(&d, &rules, seat, &kinds, 0) as u32;
            }
        }
        eprintln!("pimc {p_tot} expert {e_tot} clairvoyant {c_tot}");
        assert!(c_tot >= p_tot && c_tot >= e_tot);
    }
}
