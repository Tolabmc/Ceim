use super::card::*;
use super::rules::{Rules, trick_winner, weakest};
use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;

pub const DEALER: usize = 3;

/// SplitMix64 finaliser, used to derive independent seeds.
pub fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x632B_E59B_D9B4_E019);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Clone, Debug)]
pub struct Deal {
    pub seed: u64,
    pub hands: [CardSet; 4],
    pub turn_up: Card,
}

impl Deal {
    pub fn from_seed(seed: u64) -> Deal {
        let mut deck: Vec<Card> = (0..52).collect();
        deck.shuffle(&mut ChaCha8Rng::seed_from_u64(seed));
        let mut hands = [0; 4];
        for (i, &c) in deck[..20].iter().enumerate() {
            hands[i / 5] |= bit(c);
        }
        Deal { seed, hands, turn_up: deck[20] }
    }

    pub fn trump(&self) -> u8 {
        suit(self.turn_up)
    }

    /// Hands after the hardcoded rob, and the seat that robbed.
    pub fn robbed(&self, rules: &Rules) -> ([CardSet; 4], Option<u8>) {
        let mut hands = self.hands;
        if !rules.robbing {
            return (hands, None);
        }
        let trump = self.trump();
        let robber = if rank(self.turn_up) == ACE {
            Some(DEALER)
        } else {
            let ace = if trump == HEARTS { ACE_HEARTS } else { card(trump, ACE) };
            hands.iter().position(|h| h & bit(ace) != 0)
        };
        if let Some(r) = robber {
            hands[r] |= bit(self.turn_up);
            hands[r] &= !bit(weakest(hands[r], trump));
        }
        (hands, robber.map(|r| r as u8))
    }
}

/// What a player can see when choosing a card.
pub struct Obs<'a> {
    pub seat: u8,
    pub trump: u8,
    pub turn_up: Card,
    pub hand: CardSet,
    /// Cards played to the current trick so far, in play order, with their seats.
    pub trick: &'a [(u8, Card)],
    /// Every card played this hand so far (public information), in order, with its seat.
    pub history: &'a [(u8, Card)],
    pub trick_no: u8,
    /// Every card played this hand, including the current trick.
    pub played: CardSet,
    pub tricks_won: [u8; 4],
    /// Highest trump order played so far this hand (0 if none).
    pub best_trump_played: u8,
    pub rules: &'a Rules,
}

impl Obs<'_> {
    pub fn led(&self) -> Option<Card> {
        self.trick.first().map(|&(_, c)| c)
    }

    pub fn led_suit(&self) -> Option<u8> {
        self.led().map(|c| effective_suit(c, self.trump))
    }

    /// Power of the card currently winning the trick (0 when leading).
    pub fn winning_power(&self) -> u8 {
        let Some(led) = self.led_suit() else { return 0 };
        self.trick.iter().map(|&(_, c)| power(c, self.trump, led)).max().unwrap_or(0)
    }

    pub fn power_of(&self, c: Card) -> u8 {
        let led = self.led_suit().unwrap_or_else(|| effective_suit(c, self.trump));
        power(c, self.trump, led)
    }

    pub fn would_win(&self, c: Card) -> bool {
        self.trick.is_empty() || self.power_of(c) > self.winning_power()
    }

    /// Cards whose location is unknown to this player.
    pub fn unseen(&self) -> CardSet {
        let mut u = ALL_CARDS & !self.hand & !self.played;
        if !self.rules.robbing {
            u &= !bit(self.turn_up);
        }
        u
    }
}

pub trait Policy {
    /// Called before each hand, so seeded policies can be deterministic per (deal, seat).
    fn new_hand(&mut self, _deal_seed: u64, _seat: u8) {}
    fn choose(&mut self, obs: &Obs, legal: CardSet) -> Card;
}

#[derive(Clone, Copy, Debug)]
pub struct HandResult {
    pub points: [u8; 4],
    pub trick_winners: [u8; 5],
    pub bonus_trick: Option<u8>,
}

impl HandResult {
    /// Points `seat` took from trick `k`, including the bonus if it was attached to that trick.
    pub fn trick_points(&self, seat: u8, k: usize) -> u8 {
        if self.trick_winners[k] != seat {
            return 0;
        }
        5 + if self.bonus_trick == Some(k as u8) { 5 } else { 0 }
    }
}

pub struct TraceEvent {
    pub seat: u8,
    pub card: Card,
}

pub fn play_hand(deal: &Deal, rules: &Rules, policies: &mut [&mut dyn Policy; 4]) -> HandResult {
    play_hand_traced(deal, rules, policies, None)
}

pub fn play_hand_traced(
    deal: &Deal,
    rules: &Rules,
    policies: &mut [&mut dyn Policy; 4],
    trace: Option<&mut Vec<TraceEvent>>,
) -> HandResult {
    for (seat, p) in policies.iter_mut().enumerate() {
        p.new_hand(deal.seed, seat as u8);
    }
    let mut state = HandState::new(deal, rules);
    state.play_out(rules, policies, trace)
}

/// A hand in progress. Cloning it lets search players simulate continuations.
#[derive(Clone, Copy, Debug)]
pub struct HandState {
    pub trump: u8,
    pub turn_up: Card,
    pub hands: [CardSet; 4],
    pub played: CardSet,
    pub tricks_won: [u8; 4],
    pub trick_winners: [u8; 5],
    pub tricks: [[Card; 4]; 5],
    pub best_trump_played: u8,
    pub leader: usize,
    pub trick_no: usize,
    trick: [(u8, Card); 4],
    trick_len: usize,
    /// Every card played this hand, in order, with its seat.
    history: [(u8, Card); 20],
    n_played: usize,
}

impl HandState {
    pub fn new(deal: &Deal, rules: &Rules) -> HandState {
        let (hands, _) = deal.robbed(rules);
        HandState {
            trump: deal.trump(),
            turn_up: deal.turn_up,
            hands,
            played: 0,
            tricks_won: [0; 4],
            trick_winners: [0; 5],
            tricks: [[0; 4]; 5],
            best_trump_played: 0,
            leader: (DEALER + 1) % 4,
            trick_no: 0,
            trick: [(0, 0); 4],
            trick_len: 0,
            history: [(0, 0); 20],
            n_played: 0,
        }
    }

    /// A hand starting from the given (already robbed) hands, before any card is played.
    pub fn from_hands(trump: u8, turn_up: Card, hands: [CardSet; 4]) -> HandState {
        HandState {
            trump,
            turn_up,
            hands,
            played: 0,
            tricks_won: [0; 4],
            trick_winners: [0; 5],
            tricks: [[0; 4]; 5],
            best_trump_played: 0,
            leader: (DEALER + 1) % 4,
            trick_no: 0,
            trick: [(0, 0); 4],
            trick_len: 0,
            history: [(0, 0); 20],
            n_played: 0,
        }
    }

    pub fn is_over(&self) -> bool {
        self.trick_no >= 5
    }

    /// Seat to play next.
    pub fn to_move(&self) -> usize {
        (self.leader + self.trick_len) % 4
    }

    pub fn current_trick(&self) -> &[(u8, Card)] {
        &self.trick[..self.trick_len]
    }

    pub fn history(&self) -> &[(u8, Card)] {
        &self.history[..self.n_played]
    }

    pub fn legal(&self, rules: &Rules) -> CardSet {
        rules.legal_moves(self.hands[self.to_move()], self.current_trick().first().map(|&(_, c)| c), self.trump)
    }

    pub fn obs<'a>(&'a self, rules: &'a Rules) -> Obs<'a> {
        let seat = self.to_move();
        Obs {
            seat: seat as u8,
            trump: self.trump,
            turn_up: self.turn_up,
            hand: self.hands[seat],
            trick: self.current_trick(),
            history: self.history(),
            trick_no: self.trick_no as u8,
            played: self.played,
            tricks_won: self.tricks_won,
            best_trump_played: self.best_trump_played,
            rules,
        }
    }

    /// Plays `c` for the seat to move, completing the trick if it is the fourth card.
    pub fn apply(&mut self, c: Card) {
        let seat = self.to_move();
        self.hands[seat] &= !bit(c);
        self.played |= bit(c);
        self.best_trump_played = self.best_trump_played.max(trump_order(c, self.trump));
        self.trick[self.trick_len] = (seat as u8, c);
        self.trick_len += 1;
        self.history[self.n_played] = (seat as u8, c);
        self.n_played += 1;
        if self.trick_len == 4 {
            let cards = self.trick.map(|(_, c)| c);
            let winner = self.trick[trick_winner(&cards, self.trump)].0;
            self.tricks[self.trick_no] = cards;
            self.trick_winners[self.trick_no] = winner;
            self.tricks_won[winner as usize] += 1;
            self.leader = winner as usize;
            self.trick_len = 0;
            self.trick_no += 1;
        }
    }

    /// Final scores; only valid once the hand is over.
    pub fn result(&self, rules: &Rules) -> HandResult {
        let bonus_trick = if rules.best_trump_bonus { Some(bonus_trick(&self.tricks, self.trump)) } else { None };
        let mut points = [0u8; 4];
        for (k, &w) in self.trick_winners.iter().enumerate() {
            points[w as usize] += 5 + if bonus_trick == Some(k as u8) { 5 } else { 0 };
        }
        HandResult { points, trick_winners: self.trick_winners, bonus_trick }
    }

    /// Plays the hand to the end with `policies` (indexed by seat).
    pub fn play_out(&mut self, rules: &Rules, policies: &mut [&mut dyn Policy; 4], mut trace: Option<&mut Vec<TraceEvent>>) -> HandResult {
        while !self.is_over() {
            let seat = self.to_move();
            let legal = self.legal(rules);
            let c = policies[seat].choose(&self.obs(rules), legal);
            assert!(legal & bit(c) != 0, "policy in seat {seat} played illegal card {}", name(c));
            if let Some(t) = trace.as_deref_mut() {
                t.push(TraceEvent { seat: seat as u8, card: c });
            }
            self.apply(c);
        }
        self.result(rules)
    }
}

/// Trick holding the highest trump played, or if none, the highest card of the suit led first.
fn bonus_trick(tricks: &[[Card; 4]; 5], trump: u8) -> u8 {
    let key = |c: Card| {
        let t = trump_order(c, trump);
        if t > 0 {
            100 + t as u32
        } else if suit(c) == suit(tricks[0][0]) {
            PLAIN_ORDER[c as usize] as u32
        } else {
            0
        }
    };
    let (k, _) = tricks
        .iter()
        .enumerate()
        .map(|(k, t)| (k, t.iter().map(|&c| key(c)).max().unwrap()))
        .max_by_key(|&(k, v)| (v, std::cmp::Reverse(k)))
        .unwrap();
    k as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{Greedy, RandomAgent};
    use proptest::prelude::*;

    /// Plays the first legal card in a fixed preference list, then the lowest-indexed legal card.
    struct Scripted(Vec<Card>);
    impl Policy for Scripted {
        fn choose(&mut self, _obs: &Obs, legal: CardSet) -> Card {
            self.0.iter().copied().find(|&c| legal & bit(c) != 0).unwrap_or_else(|| iter(legal).next().unwrap())
        }
    }

    fn deal_of(hands: [&[&str]; 4], turn_up: &str) -> Deal {
        Deal { seed: 0, hands: hands.map(set_of), turn_up: parse(turn_up).unwrap() }
    }

    #[test]
    fn deal_is_deterministic_and_disjoint() {
        let a = Deal::from_seed(42);
        let b = Deal::from_seed(42);
        assert_eq!(a.hands, b.hands);
        assert_eq!(a.turn_up, b.turn_up);
        let all = a.hands.iter().fold(bit(a.turn_up), |acc, &h| {
            assert_eq!(acc & h, 0);
            acc | h
        });
        assert_eq!(count(all), 21);
    }

    #[test]
    fn rob_by_ace_of_trumps_holder() {
        let d = deal_of(
            [&["AC", "2D", "3D", "4D", "6D"], &["KH", "QH", "JH", "10H", "9H"], &["2S", "3S", "4S", "6S", "7S"], &["8S", "9S", "10S", "JS", "QS"]],
            "7C",
        );
        let (hands, robber) = d.robbed(&Rules::default());
        assert_eq!(robber, Some(0));
        // Weakest of A♣ 7♣ 2♦ 3♦ 4♦ 6♦ is the 2♦.
        assert_eq!(set_name(hands[0]), "3♦ 4♦ 6♦ A♣ 7♣");
    }

    #[test]
    fn rob_by_dealer_on_ace_turn_up() {
        let d = deal_of(
            [&["AH", "2D", "3D", "4D", "6D"], &["KH", "QH", "JH", "10H", "9H"], &["2S", "3S", "4S", "6S", "7S"], &["8S", "9S", "10S", "JS", "QS"]],
            "AC",
        );
        let (hands, robber) = d.robbed(&Rules::default());
        assert_eq!(robber, Some(DEALER as u8));
        // 10♠ is the weakest spade (black suits run low to 10).
        assert_eq!(set_name(hands[3]), "A♣ 8♠ 9♠ J♠ Q♠");
    }

    #[test]
    fn no_rob_when_ace_out_of_play() {
        let d = deal_of(
            [&["2D", "3D", "4D", "6D", "7D"], &["KH", "QH", "JH", "10H", "9H"], &["2S", "3S", "4S", "6S", "7S"], &["8S", "9S", "10S", "JS", "QS"]],
            "7C",
        );
        assert_eq!(d.robbed(&Rules::default()).1, None);
    }

    #[test]
    fn bonus_goes_to_highest_trump_trick() {
        // Clubs trumps. Seat 0 leads each trick with its cards in order.
        let d = deal_of(
            [&["KD", "QD", "JD", "10D", "9D"], &["2C", "8D", "7D", "6D", "4D"], &["5C", "2S", "3S", "4S", "6S"], &["2H", "3H", "4H", "6H", "7H"]],
            "8C",
        );
        let mut p0 = Scripted(vec![]);
        let mut p1 = Scripted(vec![parse("2C").unwrap()]);
        let mut p2 = Scripted(["2S", "3S", "4S", "6S"].map(|c| parse(c).unwrap()).to_vec());
        let mut p3 = Scripted(vec![]);
        let r = play_hand(&d, &Rules { robbing: false, ..Rules::default() }, &mut [&mut p0, &mut p1, &mut p2, &mut p3]);
        // Seat 1 trumps the first trick; seat 2 discards spades until it plays the 5♣ last.
        assert_eq!(r.trick_winners[0], 1);
        let five_trick = r.bonus_trick.unwrap() as usize;
        assert_eq!(r.trick_winners[five_trick], 2);
        assert_eq!(r.points.iter().map(|&p| p as u32).sum::<u32>(), 30);
    }

    #[test]
    fn bonus_without_trumps_uses_first_led_suit() {
        // Spades trumps but no spades or A♥ dealt; first lead is a diamond.
        let d = Deal {
            seed: 0,
            hands: [
                set_of(&["3D", "2H", "3H", "4H", "5H"]),
                set_of(&["KD", "6H", "7H", "8H", "9H"]),
                set_of(&["2C", "3C", "4C", "5C", "6C"]),
                set_of(&["7C", "8C", "9C", "10C", "JC"]),
            ],
            turn_up: parse("10S").unwrap(),
        };
        let mut ps = [Scripted(vec![]), Scripted(vec![]), Scripted(vec![]), Scripted(vec![])];
        let [a, b, c, e] = &mut ps;
        // Seat 0 leads its lowest-index legal card: the 2♥. Force a diamond lead instead.
        a.0 = vec![parse("3D").unwrap()];
        let r = play_hand(&d, &Rules { robbing: false, ..Rules::default() }, &mut [a, b, c, e]);
        let bonus = r.bonus_trick.unwrap() as usize;
        assert_eq!(bonus, 0);
        assert_eq!(r.trick_winners[0], 1);
        assert_eq!(r.trick_points(1, 0), 10);
    }

    proptest! {
        #[test]
        fn random_play_invariants(seed in any::<u64>(), salt in any::<u64>()) {
            let d = Deal::from_seed(seed);
            let rules = Rules::default();
            let mut ps = [RandomAgent::new(salt), RandomAgent::new(salt + 1), RandomAgent::new(salt + 2), RandomAgent::new(salt + 3)];
            let [a, b, c, e] = &mut ps;
            let mut trace = Vec::new();
            let r = play_hand_traced(&d, &rules, &mut [a, b, c, e], Some(&mut trace));
            prop_assert_eq!(r.points.iter().map(|&p| p as u32).sum::<u32>(), 30);
            prop_assert_eq!(trace.len(), 20);
            let played = trace.iter().fold(0u64, |acc, e| acc | bit(e.card));
            prop_assert_eq!(count(played), 20);
            let tricks: u32 = (0..4u8).map(|s| (0..5).map(|k| r.trick_points(s, k) as u32).sum::<u32>()).sum();
            prop_assert_eq!(tricks, 30);
        }

        #[test]
        fn same_seed_same_result(seed in any::<u64>()) {
            let d = Deal::from_seed(seed);
            let rules = Rules::default();
            let run = || {
                let mut ps = [Greedy, Greedy, Greedy, Greedy];
                let [a, b, c, e] = &mut ps;
                play_hand(&d, &rules, &mut [a, b, c, e]).points
            };
            prop_assert_eq!(run(), run());
        }
    }
}
