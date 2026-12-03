# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "numpy", "scipy>=1.15", "matplotlib"]
# ///
"""Pilot overview of the plateau investigation: every arm's held-out score against the baseline arm of
the same selection method (Welch 95% CI on the difference), and convergence curves on hands simulated.

Usage: uv run analysis/rounds.py <out_dir> results/baseline results/round2 results/round3 results/round4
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
TOUR, LEX = "#0072B2", "#D55E00"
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
BASE = {"tournament": "baseline/A2-B2-ds-tournament-10", "lexicase": "baseline/A2-B5-ds-lexicase-10"}


def selection_of(arm):
    name = arm.split("/", 1)[1]
    if name.startswith("L-") or "lexicase" in name:
        return "lexicase"
    return "tournament"


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    summ, gens = [], []
    for d in map(Path, sys.argv[2:]):
        s = pd.read_csv(d / "summary.csv")
        s["arm"] = d.name + "/" + s["arm"]
        summ.append(s)
        for f in d.glob("*/seed*/gens.csv"):
            g = pd.read_csv(f, usecols=lambda c: c in {"hands_used", "val_points", "elite_score"})
            g["arm"] = d.name + "/" + f.parent.parent.name
            g["seed"] = int(f.parent.name.removeprefix("seed"))
            gens.append(g)
    summ = pd.concat(summ)
    gens = pd.concat(gens)
    arms = list(dict.fromkeys(summ.arm))[::-1]

    rows = []
    for table in ["train_mix", "expert"]:
        for arm in arms:
            sel = selection_of(arm)
            x = summ[(summ.arm == arm) & (summ.table == table)].mean_points.to_numpy()
            b = summ[(summ.arm == BASE[sel]) & (summ.table == table)].mean_points.to_numpy()
            r = dict(arm=arm, selection=sel, table=table, n=len(x), mean=x.mean(), delta=x.mean() - b.mean())
            if arm != BASE[sel]:
                ci = stats.ttest_ind(x, b, equal_var=False).confidence_interval(0.95)
                r.update(low=ci.low, high=ci.high)
            else:
                r.update(low=np.nan, high=np.nan)
            rows.append(r)
    res = pd.DataFrame(rows)
    res.to_csv(out / "pilot_effects.csv", index=False)
    with pd.option_context("display.width", 200, "display.precision", 3):
        print(res[res.table == "train_mix"].to_string(index=False))

    fig, axes = plt.subplots(1, 2, figsize=(11, 0.32 * len(arms) + 1.4), sharey=True)
    for ax, table in zip(axes, ["train_mix", "expert"]):
        r = res[res.table == table].reset_index(drop=True)
        for i, row in r.iterrows():
            c = TOUR if row.selection == "tournament" else LEX
            m = "o" if row.selection == "tournament" else "^"
            if not np.isnan(row.low):
                ax.plot([row.low, row.high], [i, i], color=c, lw=1.4)
            ax.plot([row.delta], [i], m, color=c, ms=5)
        ax.axvline(0, color="#8a8984", lw=0.8)
        ax.set_yticks(range(len(r)))
        ax.set_yticklabels(r.arm, fontsize=7)
        ax.set_title(f"held-out vs {table}: change vs baseline of the same selection method", loc="left", fontsize=9)
        ax.set_xlabel("Δ points per hand (Welch 95% CI, 10 seeds; pilot, unadjusted)")
    fig.tight_layout()
    fig.savefig(out / "pilot_effects.png", dpi=160)

    # Convergence: median and IQR over seeds of the tracked individual's validation score, on hands.
    show = [BASE["tournament"], BASE["lexicase"], "round3/T-ratchet-fresh-mutation", "round3/L-ratchet-fresh-mutation", "round4/T-R-long", "round4/L-R-long"]
    fig, ax = plt.subplots(figsize=(8, 4.5))
    for arm in [a for a in show if a in set(gens.arm)]:
        g = gens[(gens.arm == arm) & gens.val_points.notna()].copy()
        grid = np.linspace(g.hands_used.min(), g.hands_used.max(), 90)
        curves = []
        for _, gs in g.groupby("seed"):
            gs = gs.sort_values("hands_used")
            idx = np.searchsorted(gs.hands_used.to_numpy(), grid, side="right") - 1
            curves.append(np.where(idx >= 0, gs.val_points.to_numpy()[np.clip(idx, 0, None)], np.nan))
        c = np.array(curves)
        med = np.nanmedian(c, axis=0)
        q1, q3 = np.nanpercentile(c, [25, 75], axis=0)
        color = TOUR if selection_of(arm) == "tournament" else LEX
        ls = "-" if "baseline" in arm else ("--" if "long" in arm else ":")
        ax.step(grid / 1e6, med, where="post", color=color, ls=ls, lw=1.6, label=arm)
        ax.fill_between(grid / 1e6, q1, q3, color=color, alpha=0.08, lw=0)
    for y, lab in [(7.86, "expert"), (8.48, "PIMC")]:
        ax.axhline(y, color="#8a8984", lw=0.8, ls="--")
        ax.text(181, y, f" {lab}", va="center", fontsize=7, color="#52514e")
    ax.set_xlabel("hands simulated (millions); validation checkpoints every 2M hands (6M for the 3x runs)")
    ax.set_ylabel("validation points per hand vs training mix")
    ax.set_title("Convergence: median over 10 seeds, band = IQR across seeds.\nBaseline curves track the best individual on that generation's 20 deals; ratchet arms track the elite.", loc="left", fontsize=8)
    ax.set_ylim(6.9, 8.55)
    ax.legend(fontsize=7, loc="lower right")
    fig.tight_layout()
    fig.savefig(out / "convergence.png", dpi=160)


if __name__ == "__main__":
    main()
