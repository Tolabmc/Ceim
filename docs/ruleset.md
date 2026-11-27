# Céim ruleset

The rules of 45 / Twenty-Five as implemented by the engine (`src/engine`). Where they differ from
[pagat.com](https://www.pagat.com/spoil5/25.html), the difference is called out explicitly.

## Players and deal

- Four players play as individuals (no partnerships). Seats are numbered 0–3 clockwise.
- A standard 52-card deck is shuffled and each player receives five cards.
- The next card is turned face up (the **turn-up**). Its suit is trumps for the hand.
- The engine always treats seat 3 as dealer, so seat 0 leads the first trick. Experiments rotate
  agents through all seats to remove positional bias.

## Card ranking

The Ace of Hearts (A♥) is **always a trump**, whatever suit is trumps.

### Trumps (highest first)

| Trumps | Order |
| --- | --- |
| ♥ | 5, J, A♥, K, Q, 10, 9, 8, 7, 6, 4, 3, 2 |
| ♦ | 5, J, A♥, A♦, K, Q, 10, 9, 8, 7, 6, 4, 3, 2 |
| ♣ | 5, J, A♥, A♣, K, Q, 2, 3, 4, 6, 7, 8, 9, 10 |
| ♠ | 5, J, A♥, A♠, K, Q, 2, 3, 4, 6, 7, 8, 9, 10 |

The 5, J and A♥ are the top three trumps. The Ace of the trump suit ranks fourth (with hearts as
trumps the A♥ is itself the Ace of trumps).

### Plain suits (highest first): "highest in red, lowest in black"

| Suit | Order |
| --- | --- |
| ♥ (not trumps) | K, Q, J, 10, 9, 8, 7, 6, 5, 4, 3, 2 (A♥ is a trump) |
| ♦ (not trumps) | K, Q, J, 10, 9, 8, 7, 6, 5, 4, 3, 2, A |
| ♣ / ♠ (not trumps) | K, Q, J, A, 2, 3, 4, 5, 6, 7, 8, 9, 10 |

## Robbing

Robbing is **hardcoded** and always taken (not an agent decision):

- If the turn-up is an Ace, the dealer robs.
- Otherwise the player holding the Ace of trumps (the A♥ when hearts are trumps) robs.
- The robber takes the turn-up into their hand and discards their **weakest** card: any plain card
  is weaker than any trump; plain cards are compared by their position in their own suit order;
  trumps by trump order.
- The turn-up and the identity of the robber are public knowledge.

## Play

The player left of the dealer leads the first trick; the winner of each trick leads the next.

### Plain suit led

A player holding a card of the led suit must **either follow suit or play a trump**. A player
void in the led suit may play any card. The A♥ never counts as a heart for following purposes.

### Trump led — reneging

The **renegeable** trumps are the 5, the J, the A♥ and the Ace of trumps.

> **Deviation from pagat:** pagat gives the Ace of trumps no renege privilege. Here it has one.
> The engine flag `ace_trumps_renege` switches this off.

A renegeable trump is **protected** when the card led is a *lower* trump than it, and may then be
withheld. It is not protected when a higher trump is led (for example, the J must be played to a
led 5 if it is the player's only trump).

- If the player holds at least one unprotected trump, they must play a trump (any trump,
  including a protected one).
- If every trump they hold is protected, or they hold no trumps, they may play any card.

Protection is judged against the card **led**, not the highest trump played so far in the trick.

### Winning a trick

The highest trump played wins. If no trump is played, the highest card of the led suit wins.

## Scoring

- Each trick is worth **5 points**.
- **Best-trump bonus** (45 style, not used by pagat's Twenty-Five): the trick containing the
  highest trump played during the hand scores an extra **5 points** for its winner.
- If no trump is played in the whole hand, the bonus goes to the winner of the trick containing
  the highest card of the suit led to the first trick (among all cards of that suit played).
- There is no jink (taking all five tricks has no special effect).
- A hand therefore distributes exactly 30 points. The score of a hand for a player is the points
  they took (0–30).

## Engine flags

`Rules` in `src/engine/rules.rs` holds switches so rule variants can be ablated later:

| Flag | Default | Effect when off |
| --- | --- | --- |
| `ace_trumps_renege` | on | Only the 5, J and A♥ may renege (pagat) |
| `best_trump_bonus` | on | Hands distribute 25 points (Twenty-Five scoring) |
| `robbing` | on | The turn-up only sets trumps |
