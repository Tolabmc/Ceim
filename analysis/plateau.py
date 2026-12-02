# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "numpy", "scipy", "matplotlib"]
# ///
"""Plateau analysis across one or more experiment directories.

Usage: uv run analysis/plateau.py <out_dir> [--ref <arm substring>] results/<exp> [results/<exp> ...]

For every arm (seeds pooled) it reports:
  * held-out points per hand on each test table: mean, bootstrap 95% CI over seeds, median;
  * generalisation gap: champion's score on its own training hands minus held-out vs the training mix;
  * plateau point: hands used until the seed-mean validation curve first reaches 95% of its
    total gain, and the late gain (mean of the last quarter of validation points minus the
    mean of the second quarter), with a bootstrap CI over seeds;
  * diversity: distinct parents per generation and mean tree size in the last quarter.
Plots validation curves (mean and 95% CI band over seeds) and held-out strip plots.
"""

import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from scipy import stats

SERIES = ["#2a78d6", "#eb6834", "#1baf7a", "#eda100", "#e87ba4", "#008300", "#4a3aa7", "#e34948", "#52514e", "#00a3a3"]
GRID = "#e4e3df"
TEXT_2 = "#52514e"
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
        "xtick.color": TEXT_2,
        "ytick.color": TEXT_2,
        "axes.labelcolor": TEXT_2,
        "font.size": 9,
        "legend.frameon": False,
    }
)
RNG = np.random.default_rng(0)


def boot_ci(x, stat=np.mean, n=5000):
    x = np.asarray(x, dtype=float)
    if len(x) < 2:
        return (np.nan, np.nan)
    b = stat(RNG.choice(x, size=(n, len(x)), replace=True), axis=1)
    return tuple(np.percentile(b, [2.5, 97.5]))


def load(dirs):
    summ, gens = [], []
    for d in dirs:
        d = Path(d)
        s = pd.read_csv(d / "summary.csv")
        s["exp"] = d.name
        # Per-seat scores and paired differences to the expert come from `ceim rescore` when present.
        if (d / "rescore.csv").exists():
            r = pd.read_csv(d / "rescore.csv")
            s = s.drop(columns=[c for c in ["seat0", "seat1", "seat2", "seat3"] if c in s])
            s = s.merge(r[["arm", "seed", "table", "diff_vs_expert", "diff_se", "seat0", "seat1", "seat2", "seat3"]], on=["arm", "seed", "table"], how="left")
        summ.append(s)
        for f in d.glob("*/seed*/gens.csv"):
            g = pd.read_csv(f)
            g["arm"] = f.parent.parent.name
            g["seed"] = int(f.parent.name.removeprefix("seed"))
            g["exp"] = d.name
            gens.append(g)
    summ = pd.concat(summ)
    summ["arm"] = summ["exp"] + "/" + summ["arm"]
    gens = pd.concat(gens)
    gens["arm"] = gens["exp"] + "/" + gens["arm"]
    return summ, gens


def plateau_stats(val):
    """val: DataFrame for one arm with columns seed, hands_used, val_points (validation rows only)."""
    pivot = val.pivot_table(index="hands_used_bin", columns="seed", values="val_points")
    curve = pivot.mean(axis=1)
    gain = curve.iloc[-5:].mean() - curve.iloc[0]
    reach = curve.index[np.argmax(curve.values >= curve.iloc[0] + 0.95 * gain)]
    n = len(pivot)
    q2 = pivot.iloc[n // 4 : n // 2].mean()
    q4 = pivot.iloc[3 * n // 4 :].mean()
    late = (q4 - q2).dropna()
    return reach, late.mean(), boot_ci(late.values)


def main():
    args = sys.argv[1:]
    out = Path(args.pop(0))
    ref_sub = None
    if args and args[0] == "--ref":
        args.pop(0)
        ref_sub = args.pop(0)
    out.mkdir(parents=True, exist_ok=True)
    summ, gens = load(args)
    arms = list(dict.fromkeys(summ["arm"]))
    if ref_sub:
        ref_arm = next(a for a in arms if ref_sub in a)
        arms.remove(ref_arm)
        arms.insert(0, ref_arm)

    rows = []
    for arm in arms:
        s = summ[summ.arm == arm]
        r = {"arm": arm, "seeds": s.seed.nunique()}
        for table in ["train_mix", "expert", "greedy", "random", "highest"]:
            v = s[s.table == table].mean_points.values
            lo, hi = boot_ci(v)
            r[f"{table}_mean"] = v.mean()
            r[f"{table}_ci"] = f"[{lo:.3f}, {hi:.3f}]"
            r[f"{table}_median"] = np.median(v)
        tm = s[s.table == "train_mix"]
        if "champion_train" in tm:
            gap = tm.champion_train.values - tm.mean_points.values
            r["gen_gap"] = gap.mean()
            lo, hi = boot_ci(gap)
            r["gen_gap_ci"] = f"[{lo:.3f}, {hi:.3f}]"
        for col in ["diff_vs_expert", "seat0", "seat1", "seat2", "seat3"]:
            if col in tm:
                r[f"mix_{col}"] = tm[col].mean()
        r["generations"] = s.generations.median()
        r["champion_size"] = s.champion_size.median()
        g = gens[gens.arm == arm].copy()
        val = g[g.val_points.notna()].copy()
        # Validation points land at slightly different hand counts per seed: bin them.
        budget = g.hands_used.max()
        n_points = val.groupby("seed").size().median()
        step = budget / n_points
        val["hands_used_bin"] = (np.floor(val.hands_used / step) * step).astype(int)
        reach, late, (llo, lhi) = plateau_stats(val)
        r["hands_to_95pct_gain_M"] = reach / 1e6
        r["late_gain"] = late
        r["late_gain_ci"] = f"[{llo:.3f}, {lhi:.3f}]"
        last_q = g[g.hands_used >= 0.75 * budget]
        r["unique_parents_lastq"] = last_q.unique_parents.mean()
        r["mean_size_lastq"] = last_q.mean_size.mean()
        r["auc_val"] = val.groupby("seed").val_points.mean().mean()
        rows.append(r)
    table = pd.DataFrame(rows)
    table.to_csv(out / "plateau_summary.csv", index=False)
    with pd.option_context("display.width", 250, "display.max_columns", 50, "display.precision", 3):
        print(table[["arm", "seeds", "train_mix_mean", "train_mix_ci", "expert_mean", "expert_ci", "greedy_mean", "gen_gap", "hands_to_95pct_gain_M", "late_gain", "late_gain_ci", "unique_parents_lastq", "mean_size_lastq", "generations"]].to_string(index=False))
        seat_cols = [c for c in ["mix_diff_vs_expert", "mix_seat0", "mix_seat1", "mix_seat2", "mix_seat3"] if c in table]
        if seat_cols:
            print("\nvs training mix: paired difference to the expert and per-seat means (seat0 leads first, seat3 deals)")
            print(table[["arm"] + seat_cols].to_string(index=False))

    # Pairwise vs the first arm (Mann-Whitney U, Vargha-Delaney A12) on each test table.
    ref = arms[0]
    lines = []
    for table_name in ["train_mix", "expert", "greedy"]:
        a = summ[(summ.arm == ref) & (summ.table == table_name)].mean_points.values
        ps, out_rows = [], []
        for arm in arms[1:]:
            b = summ[(summ.arm == arm) & (summ.table == table_name)].mean_points.values
            u, p = stats.mannwhitneyu(b, a, alternative="two-sided")
            a12 = u / (len(a) * len(b))
            ps.append(p)
            out_rows.append((arm, b.mean() - a.mean(), a12, p))
        order = np.argsort(ps)
        holm = np.empty(len(ps))
        running = 0
        for rank, i in enumerate(order):
            running = max(running, min(1, (len(ps) - rank) * ps[i]))
            holm[i] = running
        for (arm, diff, a12, p), ph in zip(out_rows, holm):
            lines.append(f"{table_name:<10} {arm:<55} diff {diff:+.3f}  A12 {a12:.2f}  p {p:.4f}  p_holm {ph:.4f}")
    (out / "vs_reference.txt").write_text(f"Reference arm: {ref}\n" + "\n".join(lines) + "\n")
    print(f"\nvs {ref}:\n" + "\n".join(lines))

    # Validation curves.
    fig, ax = plt.subplots(figsize=(8, 4.5))
    for i, arm in enumerate(arms):
        g = gens[(gens.arm == arm) & gens.val_points.notna()].copy()
        budget = gens[gens.arm == arm].hands_used.max()
        n_points = g.groupby("seed").size().median()
        step = budget / n_points
        g["bin"] = (np.floor(g.hands_used / step) * step) / 1e6
        agg = g.groupby("bin").val_points.agg(["mean", "std", "count"])
        ci = 1.96 * agg["std"] / np.sqrt(agg["count"])
        c = SERIES[i % len(SERIES)]
        ax.plot(agg.index, agg["mean"], color=c, lw=1.8, label=arm)
        ax.fill_between(agg.index, agg["mean"] - ci, agg["mean"] + ci, color=c, alpha=0.15, lw=0)
    ax.set_xlabel("Hands simulated (millions)")
    ax.set_ylabel("Validation points per hand (vs training mix)")
    ax.set_title("Validation curves: mean over seeds with 95% CI", loc="left")
    ax.legend(fontsize=7, loc="lower right")
    fig.tight_layout()
    fig.savefig(out / "curves.png", dpi=160)

    # Held-out strip plot per table.
    fig, axes = plt.subplots(1, 3, figsize=(11, 0.45 * len(arms) + 1.5), sharey=True)
    for ax, table_name in zip(axes, ["train_mix", "expert", "greedy"]):
        for i, arm in enumerate(arms):
            v = summ[(summ.arm == arm) & (summ.table == table_name)].mean_points.values
            ax.scatter(v, np.full(len(v), i) + RNG.uniform(-0.15, 0.15, len(v)), s=10, color=SERIES[i % len(SERIES)], alpha=0.7)
            lo, hi = boot_ci(v)
            ax.plot([lo, hi], [i, i], color="#0b0b0b", lw=1.5)
            ax.plot([v.mean()], [i], "|", color="#0b0b0b", ms=10)
        ax.set_title(f"held-out vs {table_name}", loc="left")
        ax.set_yticks(range(len(arms)))
        ax.set_yticklabels(arms, fontsize=7)
        ax.invert_yaxis()
    fig.tight_layout()
    fig.savefig(out / "heldout.png", dpi=160)


if __name__ == "__main__":
    main()
