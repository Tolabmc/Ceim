# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "numpy", "matplotlib", "pillow"]
# ///
"""Report figures and tables for both 30-seed settings (docs/report.typ).

Usage: uv run analysis/report.py
Reads docs/figures/plateau/confirm and docs/figures/plateau/convergence.png; writes docs/figures/report/.
"""

from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from PIL import Image

CONFIRM, OUT = Path("docs/figures/plateau/confirm"), Path("docs/figures/report")
INK, MUTED, GRID = "#1f2328", "#6b7280", "#e4e3df"
ARMS = {
    "T-ratchet-fresh-mutation": ("Tournament", "#0072B2", "o"),
    "L-ratchet-fresh-mutation": ("Lexicase", "#D55E00", "^"),
}
TABLES = {"train_mix": "vs training mix", "expert": "vs 3× expert", "greedy": "vs 3× greedy"}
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
        "savefig.dpi": 200,
        "savefig.bbox": "tight",
    }
)


def load():
    frames = [pd.read_csv(f) for f in sorted(CONFIRM.glob("rescore_confirm-*.csv"))]
    return pd.concat(frames).drop_duplicates(["arm", "seed", "table"])


def refs():
    h = pd.read_csv(CONFIRM / "headroom_20k.csv")
    return h.set_index(["table", "player"]).mean_points


def summary(df, r):
    rows = []
    for arm, (label, _, _) in ARMS.items():
        for table in TABLES:
            v = df[(df.arm == arm) & (df.table == table)].mean_points
            rows.append({"arm": label, "table": table, "n": len(v), "mean": v.mean(), "median": v.median(),
                         "sd": v.std(ddof=1), "min": v.min(), "max": v.max(),
                         "beat_expert": int((v > r[(table, "expert")]).sum())})
    pd.DataFrame(rows).round(3).to_csv(OUT / "summary.csv", index=False)


def strips(df, r):
    fig, axes = plt.subplots(1, 3, figsize=(12, 2.4), sharey=True)
    for ax, (table, title) in zip(axes, TABLES.items()):
        for i, (arm, (label, colour, marker)) in enumerate(ARMS.items()):
            v = df[(df.arm == arm) & (df.table == table)].mean_points.to_numpy()
            jitter = np.random.default_rng(i).uniform(-0.15, 0.15, len(v))
            ax.scatter(v, i + jitter, s=16, color=colour, marker=marker, alpha=0.85, edgecolor="white", lw=0.4, zorder=3)
            ax.plot([v.mean()] * 2, [i - 0.32, i + 0.32], color=INK, lw=2, zorder=4)
        ax.set_ylim(len(ARMS) - 0.5, -0.5)
        for player, style in (("greedy", "--"), ("expert", ":")):
            x = r[(table, player)]
            ax.axvline(x, color=MUTED, ls=style, lw=1)
            ax.annotate(player, (x, 1), xycoords=("data", "axes fraction"), xytext=(2, 2), textcoords="offset points",
                        color=MUTED, fontsize=8)
        ax.set_title(title, fontsize=11, loc="left", pad=14)
        ax.set_xlabel("held-out points per hand")
        ax.grid(axis="y", visible=False)
    axes[0].set_yticks(range(len(ARMS)), [a[0] for a in ARMS.values()])
    fig.tight_layout()
    fig.savefig(OUT / "strips.png")
    plt.close(fig)


def contrasts():
    c = pd.read_csv(CONFIRM / "contrasts.csv")
    c = c[c.pair == "improved"].set_index("table")
    fig, (a1, a2) = plt.subplots(1, 2, figsize=(9, 2.2), sharey=True, gridspec_kw={"width_ratios": (1.4, 1)})
    for i, table in enumerate(TABLES):
        row = c.loc[table]
        kw = dict(color=INK, marker="o", ms=5)
        a1.plot([row.ci95_low, row.ci95_high], [i, i], color=INK, lw=1.6)
        a1.plot([row.delta], [i], ls="none", **kw)
        a2.plot([row.A12_low, row.A12_high], [i, i], color=INK, lw=1.6)
        a2.plot([row.A12], [i], ls="none", **kw)
    a1.axvline(0, color=MUTED, lw=1)
    a2.axvline(0.5, color=MUTED, lw=1)
    a1.set_yticks(range(len(TABLES)), TABLES.values())
    a1.set_ylim(len(TABLES) - 0.5, -0.5)
    a1.set_xlabel("tournament − lexicase, points per hand\n(Welch 95% CI)")
    a2.set_xlabel("Vargha–Delaney A12\n(BCa 95% CI)")
    a2.set_xlim(0.2, 0.8)
    for ax in (a1, a2):
        ax.grid(axis="y", visible=False)
    fig.tight_layout()
    fig.savefig(OUT / "contrasts.png")
    plt.close(fig)


def convergence():
    # Drop the title of the round 3 validation-curve figure and replace its legend of config ids.
    im = np.asarray(Image.open("docs/figures/plateau/round3_curves.png").convert("RGB"))[55:]
    h, w = im.shape[:2]
    fig = plt.figure(figsize=(w / 200, h / 200), dpi=200)
    ax = fig.add_axes((0, 0, 1, 1))
    ax.imshow(im, extent=(0, w, h, 0))
    ax.axis("off")
    ax.add_patch(plt.Rectangle((878, 290), 380, 272, color="#fcfcfb", zorder=2))
    lines = [("Tournament, original", (42, 120, 214)), ("Lexicase, original", (235, 104, 52)),
             ("Lexicase, ratchet", (27, 175, 122)), ("Tournament, ratchet", (237, 161, 0)),
             ("Tournament, ratchet + growing down-sample", (232, 123, 164)), ("Tournament, improved", (0, 131, 0)),
             ("Lexicase, ratchet + growing down-sample", (74, 58, 167)), ("Tournament, improved + 8 features", (227, 73, 72)),
             ("Lexicase, improved", (82, 81, 78)), ("Lexicase, improved + 8 features", (0, 163, 163))]
    handles = [plt.Line2D([], [], color=np.array(c) / 255, lw=1.6, label=l) for l, c in lines]
    ax.legend(handles=handles, loc="lower right", bbox_to_anchor=(0.985, 0.17), fontsize=4.2, frameon=False)
    fig.savefig(OUT / "convergence.png", dpi=200, bbox_inches=None)
    plt.close(fig)


def seats():
    s = pd.read_csv(CONFIRM / "seats.csv")
    arms = ARMS
    fig, axes = plt.subplots(1, 2, figsize=(11, 3.6), sharey=True)
    for ax, table in zip(axes, ("train_mix", "expert")):
        for i, (arm, (label, colour, marker)) in enumerate(arms.items()):
            d = s[(s.table == table) & (s.arm == arm)].sort_values("seat")
            x = d.seat + (i - 0.5) * 0.2
            if d.low.notna().all():
                ax.errorbar(x, d["mean"], yerr=(d["mean"] - d.low, d.high - d["mean"]), fmt="none", ecolor=colour, lw=1.4)
            ax.plot(x, d["mean"], ls="none", marker=marker, color=colour, ms=6, label=label)
        ax.axhline(0, color=MUTED, lw=1)
        ax.set_xticks(range(4), ["seat 0\n(leads first trick)", "seat 1", "seat 2", "seat 3\n(dealer)"])
        ax.set_title(TABLES[table] + ": points per hand above the expert in the same seat", fontsize=10, loc="left")
        ax.grid(axis="x", visible=False)
    axes[0].set_ylabel("Δ vs expert (95% CI)")
    axes[0].legend(fontsize=8, frameon=False, loc="center right")
    fig.tight_layout()
    fig.savefig(OUT / "seats.png")
    plt.close(fig)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    df, r = load(), refs()
    summary(df, r)
    strips(df, r)
    contrasts()
    convergence()
    seats()


if __name__ == "__main__":
    main()
