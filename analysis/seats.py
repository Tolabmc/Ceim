# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "numpy", "scipy", "matplotlib"]
# ///
"""Per-seat held-out scores as differences from the expert in the same seat on the same deals.

Usage: uv run analysis/seats.py <out_dir> <headroom.csv> results/<exp> [results/<exp> ...]

`headroom.csv` (from `ceim headroom --deals N`) must use the same held-out deals as the champions'
`rescore.csv` (`ceim rescore --deals N`). Seat 0 is left of the dealer and leads the first trick; seat 3 deals.
"""

import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from scipy import stats

GRID = "#e4e3df"
COLORS = {"A2-B2-ds-tournament-10": "#0072B2", "A2-B5-ds-lexicase-10": "#E69F00", "T-ratchet-fresh-mutation": "#56B4E9", "L-ratchet-fresh-mutation": "#D55E00"}
plt.rcParams.update(
    {
        "figure.facecolor": "#fcfcfb",
        "axes.facecolor": "#fcfcfb",
        "axes.edgecolor": GRID,
        "axes.grid": True,
        "grid.color": GRID,
        "grid.linewidth": 0.6,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "font.size": 9,
        "legend.frameon": False,
    }
)
SEATS = ["seat0", "seat1", "seat2", "seat3"]
SEAT_LABELS = ["seat 0\n(leads first trick)", "seat 1", "seat 2", "seat 3\n(dealer)"]


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    head = pd.read_csv(sys.argv[2])
    r = pd.concat([pd.read_csv(Path(d) / "rescore.csv") for d in sys.argv[3:]])
    rows = []
    for table in ["train_mix", "expert"]:
        ex = head[(head.table == table) & (head.player == "expert")][SEATS].iloc[0]
        for ref in ["pimc"]:
            pr = head[(head.table == table) & (head.player == ref)][SEATS].iloc[0]
            for k, s in enumerate(SEATS):
                rows.append(dict(table=table, arm="PIMC (reference)", seat=k, mean=pr[s] - ex[s], low=np.nan, high=np.nan, n=1))
        for arm, g in r[r.table == table].groupby("arm"):
            for k, s in enumerate(SEATS):
                d = g[s].to_numpy() - ex[s]
                ci = stats.ttest_1samp(d, d.mean()).confidence_interval(0.95)
                rows.append(dict(table=table, arm=arm, seat=k, mean=d.mean(), low=ci.low, high=ci.high, n=len(d)))
    res = pd.DataFrame(rows)
    res.to_csv(out / "seats.csv", index=False)
    with pd.option_context("display.width", 200, "display.precision", 3):
        print(res.pivot_table(index=["table", "arm"], columns="seat", values="mean").to_string())

    arms = [a for a in COLORS if a in set(res.arm)] + ["PIMC (reference)"]
    fig, axes = plt.subplots(1, 2, figsize=(11, 4), sharey=True)
    for ax, table in zip(axes, ["train_mix", "expert"]):
        for j, arm in enumerate(arms):
            g = res[(res.table == table) & (res.arm == arm)]
            x = g.seat.to_numpy() + (j - (len(arms) - 1) / 2) * 0.13
            c = COLORS.get(arm, "#52514e")
            m = "^" if arm.startswith(("L-", "A2-B5")) else ("s" if arm.startswith("PIMC") else "o")
            ax.errorbar(x, g["mean"], yerr=[g["mean"] - g.low, g.high - g["mean"]] if g.low.notna().all() else None, fmt=m, color=c, ms=5, lw=1.2, label=arm)
        ax.axhline(0, color="#8a8984", lw=0.8)
        ax.set_xticks(range(4))
        ax.set_xticklabels(SEAT_LABELS, fontsize=8)
        ax.set_title(f"vs {table}: points per hand above the expert in the same seat", loc="left", fontsize=9)
    axes[0].set_ylabel("Δ vs expert (mean over 30 seeds, 95% CI)")
    axes[0].legend(fontsize=7, loc="lower left")
    fig.tight_layout()
    fig.savefig(out / "seats.png", dpi=160)


if __name__ == "__main__":
    main()
