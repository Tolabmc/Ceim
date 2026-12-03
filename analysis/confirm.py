# /// script
# requires-python = ">=3.10"
# dependencies = ["pandas", "numpy", "scipy>=1.15", "statsmodels", "matplotlib"]
# ///
"""Tournament-versus-lexicase contrasts, following
"Evaluating and presenting GP seed results" (project research report, 2026-12-02).

Usage:
  uv run analysis/confirm.py <out_dir> --pair NAME=T_ARM,L_ARM [--pair ...] [--table train_mix]
                             [--margin 0.05] results/<exp> [results/<exp> ...]

Rows are pooled across the result directories by arm name, so a later batch of seeds (run with
`--first-seed`) extends an earlier one. Scores come from `rescore.csv` (written by `ceim rescore
<dir> --deals 20000`) when present, otherwise from `summary.csv`.

For each named pair it reports Δ = tournament − lexicase on the primary table, with a Welch 95% CI
and 90% CI, a studentised permutation p-value, Holm across the pairs, TOST at ±margin, A12 with a
BCa CI, Brunner-Munzel and exact Mann-Whitney p-values, the seed correlation and the four-way label.
Secondary tables are reported as intervals only. Figures: every-seed strip plot and forest plot.
"""

import argparse
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import pandas as pd
from scipy import stats
from statsmodels.stats.multitest import multipletests
from statsmodels.stats.weightstats import ttost_ind

# Reference levels on the same 20,000 held-out deals (`ceim headroom --deals 20000 --samples 50`).
REFS = {"train_mix": {"expert": 7.864, "PIMC": 8.404}, "expert": {"expert": 7.500, "PIMC": 8.046}, "greedy": {"expert": 7.773, "PIMC": 8.441}}
TOUR = ["#0072B2", "#56B4E9", "#1f4e79"]
LEX = ["#E69F00", "#D55E00", "#CC79A7"]
GRID = "#e4e3df"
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


def a12(x, y, axis=-1):
    """P(x > y) + 0.5 P(x == y)."""
    x = np.moveaxis(np.asarray(x), axis, -1)
    y = np.moveaxis(np.asarray(y), axis, -1)
    return ((x[..., :, None] > y[..., None, :]) + 0.5 * (x[..., :, None] == y[..., None, :])).mean(axis=(-1, -2))


def load(dirs):
    frames = []
    for d in dirs:
        d = Path(d)
        if (d / "rescore.csv").exists():
            r = pd.read_csv(d / "rescore.csv")
            r["source"] = "rescore"
        else:
            r = pd.read_csv(d / "summary.csv")
            r["source"] = "summary"
        r["dir"] = d.name
        frames.append(r)
    df = pd.concat(frames, ignore_index=True)
    dup = df.duplicated(["arm", "seed", "table"], keep=False)
    if dup.any():
        raise SystemExit(f"duplicate (arm, seed, table) rows across directories:\n{df[dup].head()}")
    return df


def contrast(tour, lex, margin):
    welch = stats.ttest_ind(tour, lex, equal_var=False)
    perm = stats.ttest_ind(tour, lex, equal_var=False, method=stats.PermutationMethod(n_resamples=99999, random_state=0))
    p_tost = ttost_ind(tour, lex, -margin, margin, usevar="unequal")[0]
    try:
        a_ci = stats.bootstrap((tour, lex), a12, method="BCa", n_resamples=9999, vectorized=True, random_state=0).confidence_interval
        a_ci = (a_ci.low, a_ci.high)
    except Exception:
        a_ci = (np.nan, np.nan)
    ci95 = welch.confidence_interval(0.95)
    ci90 = welch.confidence_interval(0.90)
    return dict(
        n_t=len(tour),
        n_l=len(lex),
        mean_t=tour.mean(),
        mean_l=lex.mean(),
        delta=tour.mean() - lex.mean(),
        ci95_low=ci95.low,
        ci95_high=ci95.high,
        ci90_low=ci90.low,
        ci90_high=ci90.high,
        p_perm=perm.pvalue,
        p_tost=p_tost,
        A12=a12(tour, lex),
        A12_low=a_ci[0],
        A12_high=a_ci[1],
        p_brunner_munzel=stats.brunnermunzel(tour, lex).pvalue,
        p_mwu_exact=stats.mannwhitneyu(tour, lex, method="exact").pvalue,
        r_seed=np.corrcoef(tour, lex)[0, 1] if len(tour) == len(lex) else np.nan,
        mdd80=2.8 * np.sqrt(tour.var(ddof=1) / len(tour) + lex.var(ddof=1) / len(lex)),
    )


def label(row, margin, alpha=0.05):
    different = row["p_holm"] < alpha
    equivalent = row["p_tost"] < alpha
    if different and equivalent:
        return "different but too small to matter"
    if different:
        return "different"
    if equivalent:
        return "equivalent"
    return "inconclusive"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("dirs", nargs="+")
    ap.add_argument("--pair", action="append", required=True, help="NAME=TOURNAMENT_ARM,LEXICASE_ARM")
    ap.add_argument("--table", default="train_mix")
    ap.add_argument("--secondary", default="expert,greedy")
    ap.add_argument("--margin", type=float, default=0.05)
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    df = load(a.dirs)
    pairs = []
    for p in a.pair:
        name, arms = p.split("=")
        t, l = arms.split(",")
        pairs.append((name, t, l))

    def scores(arm, table):
        s = df[(df.arm == arm) & (df.table == table)].sort_values("seed")
        return s.mean_points.to_numpy(), s

    rows = []
    for table in [a.table] + [t for t in a.secondary.split(",") if t]:
        for name, t, l in pairs:
            x, sx = scores(t, table)
            y, sy = scores(l, table)
            r = dict(pair=name, table=table, primary=table == a.table, tournament_arm=t, lexicase_arm=l)
            r.update(contrast(x, y, a.margin))
            r["source"] = ",".join(sorted(set(sx.source) | set(sy.source)))
            r["seeds"] = f"{sx.seed.min()}-{sx.seed.max()}"
            rows.append(r)
    res = pd.DataFrame(rows)
    prim = res.primary
    res.loc[prim, "p_holm"] = multipletests(res.loc[prim, "p_perm"], alpha=0.05, method="holm")[1]
    res.loc[prim, "outcome"] = res[prim].apply(lambda r: label(r, a.margin), axis=1)
    res.to_csv(out / "contrasts.csv", index=False)
    with pd.option_context("display.width", 250, "display.max_columns", 40, "display.precision", 4):
        cols = ["pair", "table", "n_t", "n_l", "mean_t", "mean_l", "delta", "ci95_low", "ci95_high", "ci90_low", "ci90_high", "p_perm", "p_holm", "p_tost", "A12", "A12_low", "A12_high", "r_seed", "mdd80", "outcome", "source"]
        print(res[cols].to_string(index=False))

    # Every-seed strip plot, one panel per table.
    tables = [a.table] + [t for t in a.secondary.split(",") if t]
    arms = [arm for _, t, l in pairs for arm in (t, l)]
    fig, axes = plt.subplots(1, len(tables), figsize=(4.2 * len(tables), 0.5 * len(arms) + 1.6), sharey=True)
    axes = np.atleast_1d(axes)
    rng = np.random.default_rng(0)
    for ax, table in zip(axes, tables):
        for i, arm in enumerate(arms):
            pair_i = i // 2
            color = (TOUR if i % 2 == 0 else LEX)[pair_i % 3]
            marker = "o" if i % 2 == 0 else "^"
            v, s = scores(arm, table)
            if "diff_se" in s and s.diff_se.notna().all():
                ax.errorbar(v, i + rng.uniform(-0.18, 0.18, len(v)), xerr=1.96 * s.diff_se.to_numpy(), fmt=marker, ms=3.5, color=color, alpha=0.75, elinewidth=0.6)
            else:
                ax.scatter(v, i + rng.uniform(-0.18, 0.18, len(v)), s=12, marker=marker, color=color, alpha=0.75)
            ci = stats.ttest_1samp(v, v.mean()).confidence_interval(0.95)
            ax.plot([ci.low, ci.high], [i - 0.32, i - 0.32], color="#0b0b0b", lw=1.6)
            ax.plot([v.mean()], [i - 0.32], "|", color="#0b0b0b", ms=9)
        for ref, x in REFS.get(table, {}).items():
            ax.axvline(x, color="#8a8984", lw=0.8, ls="--" if ref == "expert" else ":")
            ax.text(x, -0.9, ref, color="#52514e", fontsize=7, ha="center")
        ax.set_title(f"held-out vs {table}" + ("  (primary)" if table == a.table else ""), loc="left")
        ax.set_xlabel("points per hand (one dot per seed; bar = mean, 95% CI)")
        ax.set_yticks(range(len(arms)))
        ax.set_yticklabels(arms, fontsize=7)
        ax.set_ylim(len(arms) - 0.4, -1.2)
    fig.tight_layout()
    fig.savefig(out / "strip.png", dpi=160)

    # Forest plot of Δ = tournament − lexicase against the margin.
    fig, (ax, ax2) = plt.subplots(1, 2, figsize=(10, 0.45 * len(res) + 1.4), gridspec_kw={"width_ratios": [2, 1]}, sharey=True)
    for i, r in res.reset_index(drop=True).iterrows():
        w = 2.6 if r.primary else 1.2
        ax.plot([r.ci95_low, r.ci95_high], [i, i], color="#0b0b0b", lw=0.9)
        ax.plot([r.ci90_low, r.ci90_high], [i, i], color="#0b0b0b", lw=w + 1.5)
        ax.plot([r.delta], [i], "o", color="#0072B2" if r.primary else "#8a8984", ms=5)
        ax2.plot([r.A12_low, r.A12_high], [i, i], color="#0b0b0b", lw=1)
        ax2.plot([r.A12], [i], "o", color="#0072B2" if r.primary else "#8a8984", ms=5)
    ax.axvspan(-a.margin, a.margin, color="#1baf7a", alpha=0.12, lw=0)
    ax.axvline(0, color="#8a8984", lw=0.8)
    ax.set_yticks(range(len(res)))
    ax.set_yticklabels([f"{r.pair} / {r.table}" + (" *" if r.primary else "") for r in res.itertuples()], fontsize=7)
    ax.invert_yaxis()
    ax.set_xlabel("Δ = tournament − lexicase (points per hand)")
    ax.set_title(f"Thick: 90% CI (TOST), thin: 95% CI; shaded: equivalence margin ±{a.margin}; * primary", loc="left", fontsize=8)
    ax2.axvline(0.5, color="#8a8984", lw=0.8)
    ax2.set_xlim(0, 1)
    ax2.set_xlabel("A12 (BCa 95% CI)")
    ax2.set_title("P(tournament champion beats lexicase champion)", loc="left", fontsize=8)
    fig.tight_layout()
    fig.savefig(out / "forest.png", dpi=160)


if __name__ == "__main__":
    main()
