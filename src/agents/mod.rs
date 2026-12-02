//! Hand-written baseline players. All are deterministic given (deal, seat, salt).

pub mod search;

use crate::engine::card::*;
use crate::engine::{Obs, Policy, mix};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OppKind {
    Random,
    Greedy,
    Expert,
    Highest,
}

impl OppKind {
    pub const ALL: [OppKind; 4] = [OppKind::Random, OppKind::Greedy, OppKind::Expert, OppKind::Highest];

    /// `salt` only affects the random player; a fixed salt makes it a deterministic function of the deal.
    pub fn make(self, salt: u64) -> Box<dyn Policy + Send> {
        match self {
            OppKind::Random => Box::new(RandomAgent::new(salt)),
            OppKind::Greedy => Box::new(Greedy),
            OppKind::Expert => Box::new(Expert),
            OppKind::Highest => Box::new(Highest),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            OppKind::Random => "random",
            OppKind::Greedy => "greedy",
            OppKind::Expert => "expert",
            OppKind::Highest => "highest",
        }
    }
}

fn lowest(legal: CardSet, trump: u8) -> Card {
    iter(legal).min_by_key(|&c| value(c, trump)).unwrap()
}

fn highest(legal: CardSet, trump: u8) -> Card {
    iter(legal).max_by_key(|&c| value(c, trump)).unwrap()
}

fn cheapest_winner(obs: &Obs, legal: CardSet) -> Option<Card> {
    iter(legal).filter(|&c| obs.would_win(c)).min_by_key(|&c| value(c, obs.trump))
}

#[derive(Clone)]
pub struct RandomAgent {
    salt: u64,
    rng: ChaCha8Rng,
}

impl RandomAgent {
    pub fn new(salt: u64) -> Self {
        RandomAgent { salt, rng: ChaCha8Rng::seed_from_u64(salt) }
    }
}

impl Policy for RandomAgent {
    fn new_hand(&mut self, deal_seed: u64, seat: u8) {
        self.rng = ChaCha8Rng::seed_from_u64(mix(mix(deal_seed, seat as u64), self.salt));
    }

    fn choose(&mut self, _obs: &Obs, legal: CardSet) -> Card {
        let k = self.rng.gen_range(0..count(legal) as usize);
        iter(legal).nth(k).unwrap()
    }
}

/// Wins as cheaply as possible, otherwise dumps its lowest card; leads its highest card.
pub struct Greedy;

impl Policy for Greedy {
    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card {
        if obs.trick.is_empty() {
            return highest(legal, obs.trump);
        }
        cheapest_winner(obs, legal).unwrap_or_else(|| lowest(legal, obs.trump))
    }
}

/// Always plays its strongest legal card. Used only as a held-out test opponent.
pub struct Highest;

impl Policy for Highest {
    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card {
        highest(legal, obs.trump)
    }
}

/// A simple card-counting heuristic player.
pub struct Expert;

impl Expert {
    /// A trump no unseen trump can beat.
    fn is_master_trump(obs: &Obs, c: Card) -> bool {
        let t = trump_order(c, obs.trump);
        t > 0 && iter(obs.unseen() & trump_mask(obs.trump)).all(|u| trump_order(u, obs.trump) < t)
    }

    /// Lowest card, keeping trumps when a plain card is available.
    fn discard(obs: &Obs, legal: CardSet) -> Card {
        let plain = legal & !trump_mask(obs.trump);
        lowest(if plain != 0 { plain } else { legal }, obs.trump)
    }
}

impl Policy for Expert {
    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card {
        let trump = obs.trump;
        let trumps = legal & trump_mask(trump);

        if obs.trick.is_empty() {
            // Draw trumps with a master; otherwise lead a strong plain card to keep trumps for ruffing.
            if let Some(m) = iter(trumps).filter(|&c| Self::is_master_trump(obs, c)).max_by_key(|&c| value(c, trump)) {
                return m;
            }
            let plain = legal & !trump_mask(trump);
            if plain != 0 {
                let best = highest(plain, trump);
                if PLAIN_ORDER[best as usize] >= 11 || count(trumps) == 0 {
                    return best;
                }
            }
            if count(trumps) >= 3 {
                return lowest(trumps, trump);
            }
            return if plain != 0 { lowest(plain, trump) } else { lowest(legal, trump) };
        }

        let last = obs.trick.len() == 3;
        let winners: Vec<Card> = iter(legal).filter(|&c| obs.would_win(c)).collect();
        if winners.is_empty() {
            return Self::discard(obs, legal);
        }
        let cheapest = *winners.iter().min_by_key(|&&c| value(c, trump)).unwrap();
        if last {
            return cheapest;
        }
        // Not last: only commit a winner that later players cannot beat, unless the hand is ending.
        if let Some(&m) = winners.iter().filter(|&&c| Self::is_master_trump(obs, c)).min_by_key(|&&c| value(c, trump)) {
            return m;
        }
        let trick_has_bonus_chance = is_trump(cheapest, trump) && trump_order(cheapest, trump) > obs.best_trump_played;
        if obs.trick_no >= 3 || !is_trump(cheapest, trump) || trick_has_bonus_chance && trump_order(cheapest, trump) >= 10 {
            return cheapest;
        }
        // A low trump on an early trick is likely to be overtrumped: hold it back if allowed.
        let non_winners = legal & !winners.iter().fold(0, |a, &c| a | bit(c));
        if non_winners != 0 { Self::discard(obs, non_winners) } else { cheapest }
    }
}
