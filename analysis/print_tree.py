"""Prints an evolved card-scoring tree (champion_exact.txt or champion.txt) in an indented form.

Usage: python3 analysis/print_tree.py <champion file> [title]

The agent scores every legal card with the tree and plays the highest-scoring one.
`if>` reads as: if A > B then C else D. Division is protected (x / 0 = 1).
"""

import re
import sys
from collections import Counter

ARITY = {"+": 2, "-": 2, "*": 2, "/": 2, "max": 2, "min": 2, "neg": 1, "if>": 4}
IF_ROLES = ["if", ">", "then", "else"]


def parse(text):
    tokens = re.findall(r"\(|\)|[^\s()]+", text)
    pos = 0

    def go():
        nonlocal pos
        tok = tokens[pos]
        pos += 1
        if tok == "(":
            op = tokens[pos]
            pos += 1
            kids = [go() for _ in range(ARITY[op])]
            assert tokens[pos] == ")"
            pos += 1
            return (op, kids)
        return (tok, [])

    tree = go()
    assert pos == len(tokens)
    return tree


def leaf_label(tok):
    try:
        return f"{float(tok):.3f}"
    except ValueError:
        return tok


def render(node, prefix="", role=None, last=True, top=True, out=None):
    op, kids = node
    label = leaf_label(op) if not kids else op
    if role:
        label = f"[{role}] {label}"
    out.append(label if top else f"{prefix}{'└─ ' if last else '├─ '}{label}")
    child_prefix = "" if top else prefix + ("   " if last else "│  ")
    for i, k in enumerate(kids):
        r = IF_ROLES[i] if op == "if>" else None
        render(k, child_prefix, r, i == len(kids) - 1, False, out)
    return out


def stats(node):
    size, depth, feats = 0, 0, Counter()

    def go(n, d):
        nonlocal size, depth
        size += 1
        depth = max(depth, d)
        op, kids = n
        if not kids:
            try:
                float(op)
            except ValueError:
                feats[op] += 1
        for k in kids:
            go(k, d + 1)

    go(node, 1)
    return size, depth, feats


def main():
    text = open(sys.argv[1]).read().strip()
    title = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]
    tree = parse(text)
    size, depth, feats = stats(tree)
    print(title)
    print(f"{size} nodes, depth {depth}. Features used (count): " + ", ".join(f"{f} ({c})" for f, c in feats.most_common()))
    print("Plays the legal card with the highest score. [if] A [>] B [then] C [else] D.\n")
    print("\n".join(render(tree, out=[])))
    print(f"\nOne line: {text}")


if __name__ == "__main__":
    main()
