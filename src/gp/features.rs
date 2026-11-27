use crate::engine::card::*;
use crate::engine::Obs;

pub const NAMES: [&str; 16] = [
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
];
pub const N: usize = NAMES.len();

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
}

impl Ctx {
    pub fn new(obs: &Obs, legal: CardSet) -> Ctx {
        let unseen = obs.unseen();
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
        ];
    }
}
