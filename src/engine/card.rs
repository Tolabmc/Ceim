//! Cards are `u8` values `suit * 13 + rank`, with rank 0 = Ace, 1..=9 = 2..10, 10 = J, 11 = Q, 12 = K.
//! Sets of cards are `u64` bitmasks.

pub type Card = u8;
pub type CardSet = u64;

pub const HEARTS: u8 = 0;
pub const DIAMONDS: u8 = 1;
#[allow(dead_code)]
pub const CLUBS: u8 = 2;
#[allow(dead_code)]
pub const SPADES: u8 = 3;

pub const ACE: u8 = 0;
pub const FIVE: u8 = 4;
pub const JACK: u8 = 10;
pub const QUEEN: u8 = 11;
pub const KING: u8 = 12;

pub const ACE_HEARTS: Card = 0;
pub const ALL_CARDS: CardSet = (1 << 52) - 1;

/// Highest possible value returned by [`value`].
pub const MAX_VALUE: u8 = 20 + 14;

#[inline]
pub const fn suit(c: Card) -> u8 {
    c / 13
}

#[inline]
pub const fn rank(c: Card) -> u8 {
    c % 13
}

#[inline]
pub const fn card(suit: u8, rank: u8) -> Card {
    suit * 13 + rank
}

#[inline]
pub const fn bit(c: Card) -> CardSet {
    1 << c
}

#[inline]
pub const fn suit_mask(s: u8) -> CardSet {
    0x1FFF << (13 * s as u32)
}

/// All cards that are trumps when `trump` is the trump suit (the suit plus the A♥).
#[inline]
pub const fn trump_mask(trump: u8) -> CardSet {
    suit_mask(trump) | bit(ACE_HEARTS)
}

const fn build_trump_order() -> [[u8; 52]; 4] {
    let mut table = [[0u8; 52]; 4];
    let mut t = 0;
    while t < 4 {
        let mut order = [0u8; 14];
        let mut n = 0;
        order[n] = card(t, FIVE);
        n += 1;
        order[n] = card(t, JACK);
        n += 1;
        order[n] = ACE_HEARTS;
        n += 1;
        if t != HEARTS {
            order[n] = card(t, ACE);
            n += 1;
        }
        order[n] = card(t, KING);
        n += 1;
        order[n] = card(t, QUEEN);
        n += 1;
        // Numeral ranks 2..10 excluding the 5, in descending strength.
        let red_numerals = [9u8, 8, 7, 6, 5, 3, 2, 1];
        let black_numerals = [1u8, 2, 3, 5, 6, 7, 8, 9];
        let numerals = if t == HEARTS || t == DIAMONDS { red_numerals } else { black_numerals };
        let mut i = 0;
        while i < numerals.len() {
            order[n] = card(t, numerals[i]);
            n += 1;
            i += 1;
        }
        let mut i = 0;
        while i < n {
            table[t as usize][order[i] as usize] = (n - i) as u8;
            i += 1;
        }
        t += 1;
    }
    table
}

const fn build_plain_order() -> [u8; 52] {
    let mut table = [0u8; 52];
    let mut c = 0;
    while c < 52 {
        let s = suit(c as u8);
        let r = rank(c as u8);
        table[c] = if s == HEARTS || s == DIAMONDS {
            if r == ACE { 1 } else { r + 1 }
        } else if r == ACE {
            10
        } else if r <= 9 {
            10 - r
        } else {
            r + 1
        };
        c += 1;
    }
    table
}

/// `TRUMP_ORDER[trump][card]` is 0 for non-trumps, otherwise 1..=14 with higher being stronger.
pub static TRUMP_ORDER: [[u8; 52]; 4] = build_trump_order();
/// Strength of a card within its own suit when it is not a trump (1..=13, higher is stronger).
pub static PLAIN_ORDER: [u8; 52] = build_plain_order();

#[inline]
pub fn trump_order(c: Card, trump: u8) -> u8 {
    TRUMP_ORDER[trump as usize][c as usize]
}

#[inline]
pub fn is_trump(c: Card, trump: u8) -> bool {
    trump_order(c, trump) > 0
}

/// The suit a card belongs to for following purposes (trumps all belong to the trump suit).
#[inline]
pub fn effective_suit(c: Card, trump: u8) -> u8 {
    if is_trump(c, trump) { trump } else { suit(c) }
}

/// Card-independent-of-trick strength: every trump beats every plain card; plain cards compare by
/// their position within their own suit.
#[inline]
pub fn value(c: Card, trump: u8) -> u8 {
    let t = trump_order(c, trump);
    if t > 0 { 20 + t } else { PLAIN_ORDER[c as usize] }
}

/// Strength of a card in a trick whose led effective suit is `led`; 0 means it cannot win.
#[inline]
pub fn power(c: Card, trump: u8, led: u8) -> u8 {
    let t = trump_order(c, trump);
    if t > 0 {
        20 + t
    } else if suit(c) == led {
        PLAIN_ORDER[c as usize]
    } else {
        0
    }
}

pub fn iter(set: CardSet) -> impl Iterator<Item = Card> {
    let mut s = set;
    std::iter::from_fn(move || {
        if s == 0 {
            None
        } else {
            let c = s.trailing_zeros() as Card;
            s &= s - 1;
            Some(c)
        }
    })
}

#[inline]
pub fn count(set: CardSet) -> u32 {
    set.count_ones()
}

pub fn name(c: Card) -> String {
    const RANKS: [&str; 13] = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
    const SUITS: [&str; 4] = ["♥", "♦", "♣", "♠"];
    format!("{}{}", RANKS[rank(c) as usize], SUITS[suit(c) as usize])
}

#[cfg(test)]
/// Parses names like `5H`, `10C`, `AH`, `JD`.
pub fn parse(s: &str) -> Option<Card> {
    let (r, su) = s.split_at(s.len().checked_sub(1)?);
    let rank = match r {
        "A" => ACE,
        "J" => JACK,
        "Q" => QUEEN,
        "K" => KING,
        n => n.parse::<u8>().ok().filter(|v| (2..=10).contains(v))? - 1,
    };
    let suit = match su {
        "H" => HEARTS,
        "D" => DIAMONDS,
        "C" => CLUBS,
        "S" => SPADES,
        _ => return None,
    };
    Some(card(suit, rank))
}

#[cfg(test)]
pub fn set_of(names: &[&str]) -> CardSet {
    names.iter().map(|n| bit(parse(n).expect("bad card name"))).fold(0, |a, b| a | b)
}

pub fn set_name(set: CardSet) -> String {
    iter(set).map(name).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trump_sequence(trump: u8) -> Vec<String> {
        let mut cards: Vec<Card> = (0..52).filter(|&c| is_trump(c, trump)).collect();
        cards.sort_by_key(|&c| std::cmp::Reverse(trump_order(c, trump)));
        cards.into_iter().map(name).collect()
    }

    fn plain_sequence(s: u8, trump: u8) -> Vec<String> {
        let mut cards: Vec<Card> = (0..52).filter(|&c| suit(c) == s && !is_trump(c, trump)).collect();
        cards.sort_by_key(|&c| std::cmp::Reverse(PLAIN_ORDER[c as usize]));
        cards.into_iter().map(name).collect()
    }

    #[test]
    fn trump_orders_match_ruleset() {
        assert_eq!(trump_sequence(HEARTS).join(" "), "5♥ J♥ A♥ K♥ Q♥ 10♥ 9♥ 8♥ 7♥ 6♥ 4♥ 3♥ 2♥");
        assert_eq!(trump_sequence(DIAMONDS).join(" "), "5♦ J♦ A♥ A♦ K♦ Q♦ 10♦ 9♦ 8♦ 7♦ 6♦ 4♦ 3♦ 2♦");
        assert_eq!(trump_sequence(CLUBS).join(" "), "5♣ J♣ A♥ A♣ K♣ Q♣ 2♣ 3♣ 4♣ 6♣ 7♣ 8♣ 9♣ 10♣");
        assert_eq!(trump_sequence(SPADES).join(" "), "5♠ J♠ A♥ A♠ K♠ Q♠ 2♠ 3♠ 4♠ 6♠ 7♠ 8♠ 9♠ 10♠");
    }

    #[test]
    fn plain_orders_match_ruleset() {
        assert_eq!(plain_sequence(HEARTS, CLUBS).join(" "), "K♥ Q♥ J♥ 10♥ 9♥ 8♥ 7♥ 6♥ 5♥ 4♥ 3♥ 2♥");
        assert_eq!(plain_sequence(DIAMONDS, CLUBS).join(" "), "K♦ Q♦ J♦ 10♦ 9♦ 8♦ 7♦ 6♦ 5♦ 4♦ 3♦ 2♦ A♦");
        assert_eq!(plain_sequence(SPADES, HEARTS).join(" "), "K♠ Q♠ J♠ A♠ 2♠ 3♠ 4♠ 5♠ 6♠ 7♠ 8♠ 9♠ 10♠");
        assert_eq!(plain_sequence(CLUBS, DIAMONDS).join(" "), "K♣ Q♣ J♣ A♣ 2♣ 3♣ 4♣ 5♣ 6♣ 7♣ 8♣ 9♣ 10♣");
    }

    #[test]
    fn ace_of_hearts_is_always_trump() {
        for t in 0..4 {
            assert!(is_trump(ACE_HEARTS, t));
            assert_eq!(effective_suit(ACE_HEARTS, t), t);
        }
    }

    #[test]
    fn parse_round_trips() {
        for c in 0..52 {
            let n = name(c)
                .replace('♥', "H")
                .replace('♦', "D")
                .replace('♣', "C")
                .replace('♠', "S");
            assert_eq!(parse(&n), Some(c));
        }
    }
}
