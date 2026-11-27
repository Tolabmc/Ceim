# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "scipy", "matplotlib"]
# ///
"""Plots for a Céim experiment directory, plus a scipy cross-check of `ceim analyze`.

Usage: uv run analysis/plots.py results/<experiment>
"""

import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import pandas as pd
from scipy import stats

# Reference categorical palette (light mode), assigned in fixed order.
SERIES = ["#2a78d6", "#eb6834", "#1baf7a", "#eda100", "#e87ba4", "#008300", "#4a3aa7", "#e34948"]
TEXT = "#0b0b0b"
TEXT_2 = "#52514e"
GRID = "#e4e3df"
REFERENCE = "#8a8984"

plt.rcParams.update(
    {
        "figure.facecolor": "#fcfcfb",
        "axes.facecolor": "#fcfcfb",
        "axes.edgecolor": GRID,
        "axes.labelcolor": TEXT_2,
        "axes.titlecolor": TEXT,
        "axes.grid": True,
        "grid.color": GRID,
        "grid.linewidth": 0.6,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "xtick.color": TEXT_2,
        "ytick.color": TEXT_2,
        "font.size": 9,
        "lines.linewidth": 2,
        "legend.frameon": False,
    }
)


def load(dir: Path):
    summary = pd.read_csv(dir / "summary.csv")
    summary["groups"] = summary["groups"].str.split(";")
    gens = []
    for f in dir.glob("*/seed*/gens.csv"):
        g = pd.read_csv(f)
        g["arm"] = f.parent.parent.name
        g["seed"] = int(f.parent.name.removeprefix("seed"))
        gens.append(g)
    baselines = pd.read_csv(dir / "baselines.csv")
    return summary, pd.concat(gens), baselines


def arms_in(summary, group):
    return sorted(set(summary[summary["groups"].apply(lambda g: group in g)]["arm"]))


def style_for(group, arms):
    """Colour per arm; in the noise group colour is the selection method and dashes mark noisy opponents."""
    if group == "noise":
        bases = list(dict.fromkeys(a.removesuffix("-noisy") for a in arms))
        return {a: (SERIES[bases.index(a.removesuffix("-noisy"))], "--" if a.endswith("-noisy") else "-") for a in arms}
    return {a: (SERIES[i % len(SERIES)], "-") for i, a in enumerate(arms)}


def binned_median(gens, arm, column, budget, bins=20):
    """Median and IQR across seeds of the last value of `column` in each hands-used bin."""
    d = gens[(gens["arm"] == arm) & gens[column].notna()].copy()
    d["bin"] = (d["hands_used"] / budget * bins).clip(upper=bins - 1).astype(int)
    per_seed = d.groupby(["seed", "bin"])[column].last().reset_index()
    agg = per_seed.groupby("bin")[column].quantile([0.25, 0.5, 0.75]).unstack()
    x = (agg.index + 1) / bins * budget
    return x, agg


def curves(dir, summary, gens, baselines, group):
    arms = arms_in(summary, group)
    styles = style_for(group, arms)
    budget = gens["hands_used"].max()
    fig, ax = plt.subplots(figsize=(9.5, 4.2))
    for a in arms:
        colour, dash = styles[a]
        x, agg = binned_median(gens, a, "val_points", budget)
        ax.plot(x / 1e6, agg[0.5], color=colour, linestyle=dash, label=a)
        ax.fill_between(x / 1e6, agg[0.25], agg[0.75], color=colour, alpha=0.12, linewidth=0)
    mix = baselines[baselines["table"] == "train_mix"].set_index("subject")["mean_points"]
    for subject in ["expert", "greedy"]:
        ax.axhline(mix[subject], color=REFERENCE, linewidth=1, linestyle=":")
        ax.text(0.995, mix[subject], f"{subject} baseline", transform=ax.get_yaxis_transform(), ha="right", va="bottom", color=TEXT_2, fontsize=8)
    ax.set_xlabel("hands simulated (millions)")
    ax.set_ylabel("validation points / hand vs training mix")
    ax.set_title(f"Validation score of best-of-generation — {group}", loc="left")
    ax.legend(fontsize=8, loc="upper left", bbox_to_anchor=(1.01, 1))
    fig.tight_layout()
    fig.savefig(dir / f"curves_{group}.png", dpi=150)
    plt.close(fig)


def heldout(dir, summary, baselines, group):
    arms = arms_in(summary, group)
    styles = style_for(group, arms)
    tables = list(dict.fromkeys(summary["table"]))
    fig, axes = plt.subplots(1, len(tables), figsize=(2.3 * len(tables), 0.32 * len(arms) + 1.6), sharey=True)
    for ax, table in zip(axes, tables):
        d = summary[summary["table"] == table]
        for i, a in enumerate(arms):
            v = d[d["arm"] == a]["mean_points"]
            colour, _ = styles[a]
            ax.scatter(v, [i] * len(v), s=22, color=colour, edgecolor="#fcfcfb", linewidth=1, zorder=3)
            ax.plot([v.median()] * 2, [i - 0.3, i + 0.3], color=TEXT, linewidth=1.5, zorder=4)
        for subject, dash in [("expert", ":"), ("greedy", "--")]:
            ref = baselines[(baselines["table"] == table) & (baselines["subject"] == subject)]["mean_points"].iloc[0]
            ax.axvline(ref, color=REFERENCE, linewidth=1, linestyle=dash)
        ax.set_title(f"vs {table}", loc="left", fontsize=9)
        ax.set_yticks(range(len(arms)), arms)
        ax.invert_yaxis()
        ax.grid(axis="y", visible=False)
    axes[0].set_ylabel("")
    fig.supxlabel("held-out points / hand (dots = seeds, bar = median; dotted = expert, dashed = greedy)", fontsize=8, color=TEXT_2)
    fig.suptitle(f"Champion strength on held-out deals — {group}", x=0.01, ha="left", color=TEXT)
    fig.tight_layout()
    fig.savefig(dir / f"heldout_{group}.png", dpi=150)
    plt.close(fig)


def diversity(dir, summary, gens, group):
    arms = arms_in(summary, group)
    styles = style_for(group, arms)
    budget = gens["hands_used"].max()
    panels = [
        ("distinct_vectors", "distinct case-score vectors"),
        ("specialists", "specialists"),
        ("unique_parents", "unique parents selected"),
        ("mean_size", "mean tree size"),
    ]
    fig, axes = plt.subplots(2, 2, figsize=(9, 6))
    for ax, (col, label) in zip(axes.flat, panels):
        for a in arms:
            colour, dash = styles[a]
            x, agg = binned_median(gens, a, col, budget)
            ax.plot(x / 1e6, agg[0.5], color=colour, linestyle=dash, label=a)
        ax.set_title(label, loc="left", fontsize=9)
        ax.set_xlabel("hands simulated (millions)")
    axes[0, 0].legend(fontsize=7)
    fig.suptitle(f"Population diversity — {group}", x=0.01, ha="left", color=TEXT)
    fig.tight_layout()
    fig.savefig(dir / f"diversity_{group}.png", dpi=150)
    plt.close(fig)


def noise_ratio(dir, summary, gens):
    """sigma_f / sigma_n: spread of true skill relative to spread across cases (Miller & Goldberg)."""
    arms = arms_in(summary, "selection")
    styles = style_for("selection", arms)
    budget = gens["hands_used"].max()
    gens = gens.assign(ratio=gens["sigma_f"] / gens["sigma_n"].where(gens["sigma_n"] > 0))
    fig, ax = plt.subplots(figsize=(9.5, 3.8))
    for a in arms:
        colour, dash = styles[a]
        x, agg = binned_median(gens, a, "ratio", budget)
        ax.plot(x / 1e6, agg[0.5], color=colour, linestyle=dash, label=a)
    ax.set_xlabel("hands simulated (millions)")
    ax.set_ylabel("σ_f / σ_n")
    ax.set_title("Spread of individuals' means relative to spread across cases", loc="left")
    ax.legend(fontsize=7, loc="upper left", bbox_to_anchor=(1.01, 1))
    fig.tight_layout()
    fig.savefig(dir / "noise_ratio.png", dpi=150)
    plt.close(fig)


def cross_check(dir, summary):
    """Recompute the Kruskal-Wallis and Mann-Whitney tests with scipy and compare with stats.csv."""
    ours = pd.read_csv(dir / "stats.csv") if (dir / "stats.csv").exists() else None
    worst = 0.0
    for group in sorted({g for gs in summary["groups"] for g in gs}):
        arms = arms_in(summary, group)
        d = summary[(summary["table"] == "train_mix") & summary["arm"].isin(arms)]
        samples = [d[d["arm"] == a]["mean_points"].values for a in arms]
        if min(len(s) for s in samples) < 2:
            continue
        h, p = stats.kruskal(*samples)
        print(f"{group:<10} scipy Kruskal-Wallis vs train_mix: H = {h:.2f}, p = {p:.4f}")
        if ours is None:
            continue
        rows = ours[(ours["group"] == group) & (ours["table"] == "train_mix")]
        for _, r in rows.iterrows():
            a = d[d["arm"] == r["arm_a"]]["mean_points"].values
            b = d[d["arm"] == r["arm_b"]]["mean_points"].values
            sp = stats.mannwhitneyu(a, b, method="asymptotic").pvalue
            worst = max(worst, abs(sp - r["p"]))
    if ours is not None:
        print(f"max |p_rust - p_scipy| over Mann-Whitney pairs: {worst:.2e}")


def main():
    dir = Path(sys.argv[1])
    summary, gens, baselines = load(dir)
    groups = sorted({g for gs in summary["groups"] for g in gs})
    for group in groups:
        curves(dir, summary, gens, baselines, group)
        heldout(dir, summary, baselines, group)
        diversity(dir, summary, gens, group)
    noise_ratio(dir, summary, gens)
    cross_check(dir, summary)
    print(f"Figures written to {dir}")


if __name__ == "__main__":
    main()
