# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "numpy", "scipy", "matplotlib"]
# ///
"""Slide-sized figures of the 30-seed tournament vs lexicase runs, improved setting (docs/slides.typ).

Usage: uv run analysis/slides.py docs/figures/plateau/confirm
Reads the rescore/summary CSVs in that directory and writes the figures to <dir>/slides/.
"""

import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from scipy import stats

ARMS = {
    "T-ratchet-fresh-mutation": ("Tournament", "#0072B2", "o"),
    "L-ratchet-fresh-mutation": ("Lexicase", "#D55E00", "^"),
}
TABLES = {"train_mix": "vs training mix", "expert": "vs 3× expert", "greedy": "vs 3× greedy"}
INK, MUTED, GRID = "#1f2328", "#6b7280", "#e4e3df"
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
        "axes.labelcolor": INK,
        "xtick.color": MUTED,
        "ytick.color": INK,
        "font.size": 11,
        "legend.frameon": False,
    }
)


def load(d):
    r = pd.concat([pd.read_csv(p) for p in sorted(d.glob("rescore_confirm-*.csv"))], ignore_index=True)
    s = pd.concat([pd.read_csv(p) for p in sorted(d.glob("summary_confirm-*.csv"))], ignore_index=True)
    s = s[s.table == "train_mix"][["arm", "seed", "champion_size", "generations"]]
    return r[r.arm.isin(ARMS)], s


def refs(d):
    h = pd.read_csv(d / "headroom_20k.csv")
    return {t: dict(zip(g.player, g.mean_points)) for t, g in h.groupby("table")}


def ci(v):
    return 1.96 * v.std(ddof=1) / np.sqrt(len(v))


def strip(ax, r, table, ref):
    rng = np.random.default_rng(0)
    for i, (arm, (name, color, marker)) in enumerate(ARMS.items()):
        v = r[(r.arm == arm) & (r.table == table)].mean_points.to_numpy()
        y = len(ARMS) - 1 - i
        ax.scatter(v, y + rng.uniform(-0.2, 0.2, len(v)), s=26, marker=marker, color=color, alpha=0.8, edgecolor="#fcfcfb", linewidth=0.8, zorder=3)
        ax.errorbar(v.mean(), y, xerr=ci(v), fmt="|", ms=22, mew=2, color=INK, elinewidth=2, capsize=0, zorder=4)
    for player, style in (("greedy", ":"), ("expert", "--")):
        x = ref[player]
        ax.axvline(x, color=MUTED, ls=style, lw=1)
        ax.annotate(player, (x, len(ARMS) - 0.45), color=MUTED, fontsize=10, ha="center")
    ax.set_yticks(range(len(ARMS)), [n for n, _, _ in reversed(ARMS.values())])
    ax.set_ylim(-0.6, len(ARMS) - 0.2)
    ax.margins(x=0.04)
    ax.grid(axis="y", visible=False)
    ax.set_xlabel("held-out points per hand (dot = one seed's champion, bar = mean ± 95% CI)")


def main():
    d = Path(sys.argv[1])
    out = d / "slides"
    out.mkdir(exist_ok=True)
    r, s = load(d)
    ref = refs(d)

    for table in TABLES:
        fig, ax = plt.subplots(figsize=(11, 4.6), layout="constrained")
        strip(ax, r, table, ref[table])
        fig.savefig(out / f"strip_{table}.png", dpi=200)
        plt.close(fig)

    # Reference players next to the arm means, same deals and table; x-axis broken before clairvoyant.
    rows = [(p, ref["train_mix"][p], MUTED, "s") for p in ("greedy", "expert", "clairvoyant")]
    rows += [(n, r[(r.arm == a) & (r.table == "train_mix")].mean_points.mean(), c, m) for a, (n, c, m) in ARMS.items()]
    rows.sort(key=lambda x: x[1])
    fig, (ax, ax2) = plt.subplots(1, 2, figsize=(11, 4.6), sharey=True, width_ratios=(5, 1), gridspec_kw={"wspace": 0.04})
    for a in (ax, ax2):
        for i, (name, v, color, marker) in enumerate(rows):
            a.hlines(i, 7.5, v, color=GRID, lw=2)
            a.scatter(v, i, s=70, marker=marker, color=color, zorder=3)
            a.annotate(f"{v:.2f}", (v, i), xytext=(8, 0), textcoords="offset points", va="center", color=INK, fontsize=10, annotation_clip=True)
        a.grid(axis="y", visible=False)
    ax.set_xlim(7.45, 8.5)
    ax2.set_xlim(10.35, 10.65)
    ax2.set_xticks([10.4, 10.6])
    ax.spines["right"].set_visible(False)
    ax2.spines["left"].set_visible(False)
    ax2.tick_params(left=False)
    for a, x, dx in ((ax, 1, 0.01), (ax2, 0, 0.05)):
        a.plot([x - dx, x + dx], [-0.025, 0.025], transform=a.transAxes, color=MUTED, lw=1, clip_on=False)
    ax.set_yticks(range(len(rows)), [n for n, *_ in rows])
    ax.axvline(7.5, color=MUTED, lw=1)
    ax.annotate("fair share 7.5", (7.5, len(rows) - 0.4), xytext=(4, 0), textcoords="offset points", color=MUTED, fontsize=10)
    ax.set_xlabel("held-out points per hand vs training mix (selection methods: mean of 30 champions)")
    fig.subplots_adjust(left=0.13, right=0.97, bottom=0.14, top=0.95)
    fig.savefig(out / "references.png", dpi=200)
    plt.close(fig)

    # Champion tree size against held-out score.
    m = r[r.table == "train_mix"].merge(s, on=["arm", "seed"])
    fig, ax = plt.subplots(figsize=(11, 4.6), layout="constrained")
    for arm, (name, color, marker) in ARMS.items():
        g = m[m.arm == arm]
        rho = stats.spearmanr(g.champion_size, g.mean_points)
        ax.scatter(g.champion_size, g.mean_points, s=40, marker=marker, color=color, edgecolor="#fcfcfb", linewidth=0.8, label=f"{name}  (ρ = {rho.statistic:+.2f}, p = {rho.pvalue:.2f})")
    rho = stats.spearmanr(m.champion_size, m.mean_points)
    ax.set_xlabel("champion size (nodes)")
    ax.set_ylabel("held-out points per hand\nvs training mix")
    ax.legend(loc="lower left", bbox_to_anchor=(0, 1.01), ncols=2, title=f"Spearman ρ, both methods: {rho.statistic:+.2f} (p = {rho.pvalue:.2f})", title_fontsize=11, alignment="left")
    fig.savefig(out / "size.png", dpi=200)
    plt.close(fig)

    # Tournament − lexicase per table: Welch 95% CI and A12 with its BCa 95% CI.
    c = pd.read_csv(d / "contrasts.csv")
    c = c[c.pair == "improved"].set_index("table").loc[list(TABLES)]
    fig, (ax, ax2) = plt.subplots(1, 2, figsize=(11, 4.6), sharey=True, width_ratios=(2.2, 1), layout="constrained")
    y = np.arange(len(TABLES))[::-1]
    ax.hlines(y, c.ci95_low, c.ci95_high, color=INK, lw=2)
    ax.scatter(c.delta, y, s=60, color=INK, zorder=3)
    for yi, (_, row) in zip(y, c.iterrows()):
        ax.annotate(f"{row.delta:+.3f}", (row.delta, yi), xytext=(0, 9), textcoords="offset points", ha="center", color=INK, fontsize=10)
    ax.axvline(0, color=MUTED, lw=1)
    ax.set_yticks(y, list(TABLES.values()))
    ax.set_xlabel("tournament − lexicase, held-out points per hand (95% CI)")
    ax2.hlines(y, c.A12_low, c.A12_high, color=INK, lw=2)
    ax2.scatter(c.A12, y, s=60, color=INK, zorder=3)
    ax2.axvline(0.5, color=MUTED, lw=1)
    ax2.set_xlim(0, 1)
    for yi, (_, row) in zip(y, c.iterrows()):
        ax2.annotate(f"{row.A12:.2f}", (row.A12, yi), xytext=(0, 9), textcoords="offset points", ha="center", color=INK, fontsize=10)
    ax2.set_xlabel("Vargha–Delaney A12\nP(tournament beats lexicase), 95% CI")
    for a in (ax, ax2):
        a.grid(axis="y", visible=False)
        a.set_ylim(-0.5, len(TABLES) - 0.5)
    fig.savefig(out / "contrast.png", dpi=200)
    plt.close(fig)

    # Points per seat for the evolved champions and the hand-written players.
    head = pd.read_csv(d / "headroom_20k.csv")
    # Worst to best by overall score vs the training mix.
    players = [("greedy", "#9ca3af", "D", None), ("expert", "#4b5563", "s", None)]
    players += [(name, color, marker, arm) for arm, (name, color, marker) in reversed(ARMS.items())]
    seat_cols = ["seat0", "seat1", "seat2", "seat3"]
    fig, axes = plt.subplots(1, 2, figsize=(11, 4.6), sharey=True, layout="constrained")
    for ax, table in zip(axes, ("train_mix", "expert")):
        for j, (name, color, marker, arm) in enumerate(players):
            x = np.arange(4) + (j - (len(players) - 1) / 2) * 0.16
            if arm is None:
                y = head[(head.table == table) & (head.player == name)][seat_cols].iloc[0].to_numpy()
                ax.scatter(x, y, s=50, marker=marker, color=color, label=name, zorder=3)
            else:
                g = r[(r.arm == arm) & (r.table == table)][seat_cols]
                ax.errorbar(x, g.mean(), yerr=[ci(g[c]) for c in seat_cols], fmt=marker, color=color, ms=7, lw=1.5, label=name)
        ax.axhline(7.5, color=MUTED, lw=1, ls="--")
        ax.set_xticks(range(4), ["seat 0\n(leads first trick)", "seat 1", "seat 2", "seat 3\n(dealer)"])
        ax.grid(axis="x", visible=False)
        ax.set_title(TABLES[table], loc="left", fontsize=11, color=INK)
    axes[1].annotate("fair share 7.5", (0.01, 7.5), xycoords=("axes fraction", "data"), xytext=(0, 4), textcoords="offset points", color=MUTED, fontsize=10)
    axes[0].set_ylabel("held-out points per hand")
    handles, labels = axes[0].get_legend_handles_labels()
    order = [labels.index(p[0]) for p in players]
    axes[0].legend([handles[i] for i in order], [labels[i] for i in order], loc="upper left", ncols=2)
    fig.savefig(out / "seats_points.png", dpi=200)
    plt.close(fig)

    # Per-arm summary table for the deck.
    rows = []
    for arm, (name, *_) in ARMS.items():
        for table in TABLES:
            v = r[(r.arm == arm) & (r.table == table)].mean_points
            rows.append({"arm": name, "table": table, "mean": v.mean(), "sd": v.std(ddof=1), "min": v.min(), "max": v.max(), "above_expert": int((v > ref[table]["expert"]).sum()), "n": len(v)})
    pd.DataFrame(rows).round(3).to_csv(out / "arms.csv", index=False)


if __name__ == "__main__":
    main()
