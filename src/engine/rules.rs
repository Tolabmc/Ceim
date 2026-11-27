use super::card::*;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub ace_trumps_renege: bool,
    pub best_trump_bonus: bool,
    pub robbing: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { ace_trumps_renege: true, best_trump_bonus: true, robbing: true }
    }
}

impl Rules {
    pub fn is_renegeable(&self, c: Card, trump: u8) -> bool {
        if c == ACE_HEARTS {
            return true;
        }
        if suit(c) != trump {
            return false;
        }
        match rank(c) {
            FIVE | JACK => true,
            ACE => self.ace_trumps_renege,
            _ => false,
        }
    }

    /// Cards `hand` may legally play to a trick whose first card is `led` (`None` when leading).
    pub fn legal_moves(&self, hand: CardSet, led: Option<Card>, trump: u8) -> CardSet {
        let Some(led) = led else { return hand };
        let trumps = hand & trump_mask(trump);
        let led_trump = trump_order(led, trump);
        if led_trump > 0 {
            if trumps == 0 {
                return hand;
            }
            let has_unprotected = iter(trumps)
                .any(|c| !(self.is_renegeable(c, trump) && trump_order(c, trump) > led_trump));
            if has_unprotected { trumps } else { hand }
        } else {
            let follow = hand & suit_mask(suit(led)) & !trump_mask(trump);
            if follow != 0 { follow | trumps } else { hand }
        }
    }
}

/// Index into `cards` of the card winning the trick.
pub fn trick_winner(cards: &[Card], trump: u8) -> usize {
    let led = effective_suit(cards[0], trump);
    let mut best = 0;
    let mut best_power = power(cards[0], trump, led);
    for (i, &c) in cards.iter().enumerate().skip(1) {
        let p = power(c, trump, led);
        if p > best_power {
            best = i;
            best_power = p;
        }
    }
    best
}

/// The weakest card in a hand, the one discarded when robbing.
pub fn weakest(hand: CardSet, trump: u8) -> Card {
    iter(hand).min_by_key(|&c| value(c, trump)).expect("empty hand")
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rules = Rules { ace_trumps_renege: true, best_trump_bonus: true, robbing: true };
    const PAGAT: Rules = Rules { ace_trumps_renege: false, best_trump_bonus: true, robbing: true };

    fn legal(rules: &Rules, hand: &[&str], led: &str, trump: u8) -> String {
        set_name(rules.legal_moves(set_of(hand), parse(led), trump))
    }

    #[test]
    fn leading_allows_anything() {
        let hand = set_of(&["5H", "2C", "KD"]);
        assert_eq!(R.legal_moves(hand, None, CLUBS), hand);
    }

    #[test]
    fn plain_led_follow_or_trump() {
        // Clubs trumps, diamond led: may follow with diamonds or trump, not discard a spade.
        assert_eq!(legal(&R, &["3D", "KD", "2C", "AH", "4S"], "9D", CLUBS), "A♥ 3♦ K♦ 2♣");
    }

    #[test]
    fn plain_led_void_may_play_anything() {
        assert_eq!(legal(&R, &["2C", "4S", "AH"], "9D", CLUBS), "A♥ 2♣ 4♠");
    }

    #[test]
    fn ace_of_hearts_does_not_follow_hearts() {
        // Diamonds trumps, heart led, only heart-suited card is the A♥ (a trump): void in hearts.
        assert_eq!(legal(&R, &["AH", "4S", "7C"], "KH", DIAMONDS), "A♥ 7♣ 4♠");
    }

    #[test]
    fn trump_led_must_follow_with_ordinary_trump() {
        assert_eq!(legal(&R, &["3C", "KD", "9S"], "2C", CLUBS), "3♣");
    }

    #[test]
    fn renege_card_protected_from_lower_lead() {
        for renege in ["5C", "JC", "AH", "AC"] {
            assert_eq!(legal(&R, &[renege, "KD", "9S"], "2C", CLUBS), set_name(set_of(&[renege, "KD", "9S"])));
        }
    }

    #[test]
    fn renege_card_must_be_played_to_higher_lead() {
        // J of trumps is the only trump and the 5 is led: J must be played.
        assert_eq!(legal(&R, &["JC", "KD"], "5C", CLUBS), "J♣");
        // A♥ to a led J.
        assert_eq!(legal(&R, &["AH", "KD"], "JC", CLUBS), "A♥");
        // Ace of trumps to a led A♥.
        assert_eq!(legal(&R, &["AC", "KD"], "AH", CLUBS), "A♣");
    }

    #[test]
    fn five_always_protected() {
        for led in ["JC", "AH", "AC", "KC", "2C"] {
            assert_eq!(legal(&R, &["5C", "KD"], led, CLUBS), "K♦ 5♣");
        }
    }

    #[test]
    fn protected_card_with_unprotected_trump_forces_trump() {
        // Holding the 5 and a low trump: must play a trump, but may choose either.
        assert_eq!(legal(&R, &["5C", "3C", "KD"], "KC", CLUBS), "3♣ 5♣");
    }

    #[test]
    fn pagat_ace_of_trumps_cannot_renege() {
        assert_eq!(legal(&PAGAT, &["AC", "KD"], "2C", CLUBS), "A♣");
        assert_eq!(legal(&R, &["AC", "KD"], "2C", CLUBS), "K♦ A♣");
    }

    #[test]
    fn hearts_trumps_ace_is_ace_of_hearts() {
        // Hearts trumps: the A♥ is the Ace of trumps, renegeable against a lower lead.
        assert_eq!(legal(&PAGAT, &["AH", "KD"], "2H", HEARTS), "A♥ K♦");
    }

    #[test]
    fn exhaustive_legal_moves_nonempty_and_subset() {
        // Every single-card lead against every two-card hand, under every trump suit.
        for trump in 0..4 {
            for led in 0..52u8 {
                for a in 0..52u8 {
                    for b in (a + 1)..52 {
                        if a == led || b == led {
                            continue;
                        }
                        let hand = bit(a) | bit(b);
                        for rules in [R, PAGAT] {
                            let l = rules.legal_moves(hand, Some(led), trump);
                            assert!(l != 0 && l & !hand == 0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn trick_winner_cases() {
        let t = |cards: &[&str], trump| {
            let cs: Vec<Card> = cards.iter().map(|c| parse(c).unwrap()).collect();
            trick_winner(&cs, trump)
        };
        assert_eq!(t(&["9D", "KD", "2C", "AD"], CLUBS), 2);
        assert_eq!(t(&["9D", "KD", "3S", "AD"], CLUBS), 1);
        assert_eq!(t(&["2S", "10S", "AS", "JS"], CLUBS), 3);
        assert_eq!(t(&["2S", "10S", "AS", "4S"], CLUBS), 2);
        assert_eq!(t(&["KC", "AH", "JC", "5C"], CLUBS), 3);
        assert_eq!(t(&["KH", "AH", "QH"], DIAMONDS), 1);
    }

    #[test]
    fn weakest_discard() {
        assert_eq!(name(weakest(set_of(&["5C", "10S", "2S", "KD"]), CLUBS)), "10♠");
        assert_eq!(name(weakest(set_of(&["5C", "AD", "QH"]), CLUBS)), "A♦");
        assert_eq!(name(weakest(set_of(&["5C", "10C", "2C"]), CLUBS)), "10♣");
    }
}
