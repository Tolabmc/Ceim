use crate::engine::card::*;
use crate::engine::Obs;

/// The first [`BASE`] features are the original set; the rest are the extended set
/// (enabled per experiment with `limits.n_features`).
pub const NAMES: [&str; 24] = [
    "value",
    "is_trump",
    "is_renege",
    "follows_led",
    "would_win",
    "is_master",
    "position",
    "is_last",
    "trick_no",
    "my_tricks",
    "max_opp_tricks",
    "trumps_in_hand",
    "unseen_trumps",
    "winning_power",
    "beats_best_trump",
    "num_legal",
    // Extended set.
    "unseen_beaters",
    "rank_in_legal",
    "suit_len",
    "unseen_in_suit",
    "trick_has_top_trump",
    "opps_void_after",
    "is_cheapest_winner",
    "is_lowest",
];
pub const N: usize = NAMES.len();
pub const BASE: usize = 16;

/// Per-decision context shared by every candidate card.
pub struct Ctx {
    led: Option<u8>,
    winning_power: u8,
    position: f32,
    is_last: f32,
    trick_no: f32,
    my_tricks: f32,
    max_opp_tricks: f32,
    trumps_in_hand: f32,
    unseen: CardSet,
    unseen_trumps: f32,
    num_legal: f32,
    legal_values: [u8; 8],
    n_legal: usize,
    cheapest_winner: Option<Card>,
    lowest: Card,
    trick_has_top_trump: f32,
    opps_void_after: f32,
}

impl Ctx {
    pub fn new(obs: &Obs, legal: CardSet) -> Ctx {
        let unseen = obs.unseen();
        let trump = obs.trump;
        let mut legal_values = [0u8; 8];
        let mut n_legal = 0;
        for c in iter(legal) {
            legal_values[n_legal.min(7)] = value(c, trump);
            n_legal += 1;
        }
        let cheapest_winner = iter(legal).filter(|&c| obs.would_win(c)).min_by_key(|&c| value(c, trump));
        let lowest = iter(legal).min_by_key(|&c| value(c, trump)).unwrap_or(0);
        let trick_has_top_trump =
            (obs.best_trump_played > 0 && obs.trick.iter().any(|&(_, c)| trump_order(c, trump) == obs.best_trump_played)) as u8 as f32;
        // Seats still to play this trick that are known to be out of the led suit (and so may ruff).
        let opps_void_after = match obs.led() {
            Some(led) if trump_order(led, trump) == 0 => {
                let voids = crate::agents::search::known_voids(obs.history, trump, obs.rules);
                let ls = suit(led);
                (1..(4 - obs.trick.len()))
                    .filter(|&k| {
                        let s = (obs.seat as usize + k) % 4;
                        voids[s] & suit_mask(ls) & !trump_mask(trump) == suit_mask(ls) & !trump_mask(trump)
                    })
                    .count() as f32
                    / 3.0
            }
            _ => 0.0,
        };
        let max_opp = (0..4).filter(|&s| s != obs.seat as usize).map(|s| obs.tricks_won[s]).max().unwrap_or(0);
        Ctx {
            led: obs.led_suit(),
            winning_power: obs.winning_power(),
            position: obs.trick.len() as f32 / 3.0,
            is_last: (obs.trick.len() == 3) as u8 as f32,
            trick_no: obs.trick_no as f32 / 4.0,
            my_tricks: obs.tricks_won[obs.seat as usize] as f32 / 5.0,
            max_opp_tricks: max_opp as f32 / 5.0,
            trumps_in_hand: count(obs.hand & trump_mask(obs.trump)) as f32 / 5.0,
            unseen,
            unseen_trumps: count(unseen & trump_mask(obs.trump)) as f32 / 14.0,
            num_legal: count(legal) as f32 / 5.0,
            legal_values,
            n_legal: n_legal.min(8),
            cheapest_winner,
            lowest,
            trick_has_top_trump,
            opps_void_after,
        }
    }

    pub fn fill(&self, obs: &Obs, c: Card, out: &mut [f32; N]) {
        let trump = obs.trump;
        let t = trump_order(c, trump);
        let led = self.led.unwrap_or_else(|| effective_suit(c, trump));
        let p = power(c, trump, led);
        let master = if t > 0 {
            iter(self.unseen & trump_mask(trump)).all(|u| trump_order(u, trump) < t)
        } else {
            iter(self.unseen & suit_mask(suit(c)) & !trump_mask(trump)).all(|u| PLAIN_ORDER[u as usize] < PLAIN_ORDER[c as usize])
        };
        *out = [
            value(c, trump) as f32 / MAX_VALUE as f32,
            (t > 0) as u8 as f32,
            obs.rules.is_renegeable(c, trump) as u8 as f32,
            (self.led.is_some_and(|l| effective_suit(c, trump) == l)) as u8 as f32,
            (p > self.winning_power) as u8 as f32,
            master as u8 as f32,
            self.position,
            self.is_last,
            self.trick_no,
            self.my_tricks,
            self.max_opp_tricks,
            self.trumps_in_hand,
            self.unseen_trumps,
            self.winning_power as f32 / MAX_VALUE as f32,
            (t > obs.best_trump_played) as u8 as f32,
            self.num_legal,
            // Extended set.
            count_beaters(self.unseen, trump, led, p) as f32 / 14.0,
            {
                let v = value(c, trump);
                let below = self.legal_values[..self.n_legal].iter().filter(|&&x| x < v).count();
                below as f32 / (self.n_legal.max(2) - 1) as f32
            },
            count(obs.hand & same_suit(c, trump)) as f32 / 5.0,
            count(self.unseen & same_suit(c, trump)) as f32 / 13.0,
            self.trick_has_top_trump,
            self.opps_void_after,
            (self.cheapest_winner == Some(c)) as u8 as f32,
            (self.lowest == c) as u8 as f32,
        ];
    }
}

/// Cards of the same effective suit as `c` (trumps including the A♥, or one plain suit).
fn same_suit(c: Card, trump: u8) -> CardSet {
    if trump_order(c, trump) > 0 { trump_mask(trump) } else { suit_mask(suit(c)) & !trump_mask(trump) }
}

/// Unseen cards that would beat a card of power `p` in a trick led in `led`.
fn count_beaters(unseen: CardSet, trump: u8, led: u8, p: u8) -> u32 {
    iter(unseen).filter(|&u| power(u, trump, led) > p).count() as u32
}
