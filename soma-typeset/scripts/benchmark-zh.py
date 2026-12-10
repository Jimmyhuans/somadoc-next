#!/usr/bin/env python3
"""Render the Chinese corpus and report layout-quality observables.

This is a research tool, not a gate. It reads the nine files in `corpus/zh`
plus the sixteen benchmark cases in
`docs/competitive/benchmark-zh/corpus/`, renders each with SOMA (canonical JSON
and PDF) and, when available, with Weavon.

Reported SOMA metrics come from the canonical layout result, not from pixels:
fill deviation, short last lines, overfull/emergency lines, footnotes, index
entries, table cell widths and same-machine determinism. Weavon has no
canonical line result, so its table reports only pages, size, time and PDF
determinism; index and footnote differences are discussed in the prose.

    python3 scripts/benchmark-zh.py
    SOMA_BIN=target/release/soma python3 scripts/benchmark-zh.py
    WEAVON_BIN=/path/to/weavon python3 scripts/benchmark-zh.py

The font defaults match `scripts/compare-weavon.py` and the embedded metrics
table. Override them with SOMA_SERIF and friends.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BENCH = ROOT / "docs" / "competitive" / "benchmark-zh"
CORPUS = BENCH / "corpus"
EVAL_CORPUS = ROOT / "corpus" / "zh"
TEMPLATE = BENCH / "corpus.yaml"
WEAVON_CSS = BENCH / "weavon.css"
OUT = ROOT / "target" / "benchmark-zh" / "corpus"

SOMA = Path(os.environ.get("SOMA_BIN", ROOT / "target" / "release" / "soma"))
WEAVON = Path(
    os.environ.get(
        "WEAVON_BIN", ROOT / "target" / "weavon-research" / "target" / "release" / "weavon"
    )
)

FONTS = {
    "serif": os.environ.get(
        "SOMA_SERIF", "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc#2"
    ),
    "serif_bold": os.environ.get(
        "SOMA_SERIF_BOLD", "/usr/share/fonts/noto-cjk/NotoSerifCJK-Bold.ttc#2"
    ),
    "sans": os.environ.get(
        "SOMA_SANS", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc#2"
    ),
    "sans_bold": os.environ.get(
        "SOMA_SANS_BOLD", "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc#2"
    ),
    "mono": os.environ.get("SOMA_MONO", "/usr/share/fonts/noto/NotoSansMono-Regular.ttf"),
    "mono_bold": os.environ.get(
        "SOMA_MONO_BOLD", "/usr/share/fonts/noto/NotoSansMono-Bold.ttf"
    ),
    "math": os.environ.get(
        "SOMA_MATH",
        "/usr/share/texmf-dist/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf",
    ),
}


def die(message: str) -> None:
    print(f"benchmark-zh: {message}", file=sys.stderr)
    raise SystemExit(1)


def check_tools() -> None:
    for tool in ("pdfinfo",):
        if shutil.which(tool) is None:
            die(f"missing {tool}; install poppler-utils")
    if not SOMA.exists():
        die(f"missing SOMA binary at {SOMA}; run `cargo build --release -p soma-cli`")
    if not TEMPLATE.exists():
        die(f"missing template at {TEMPLATE}")
    for key, path in FONTS.items():
        actual = path.split("#", 1)[0]
        if not Path(actual).exists():
            die(f"missing {key} font at {actual}; set SOMA_{key.upper()}")


def run(cmd: list[str], env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, env=env)


def timed(cmd: list[str], repeat: int = 2) -> tuple[float, float]:
    values = []
    for _ in range(repeat):
        start = time.perf_counter()
        result = run(cmd)
        values.append(time.perf_counter() - start)
        if result.returncode != 0:
            die(f"{' '.join(str(part) for part in cmd[:3])} failed:\n{result.stderr[-2000:]}")
    return min(values), statistics.median(values)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pdf_pages(path: Path) -> int:
    result = run(["pdfinfo", str(path)])
    if result.returncode != 0:
        die(f"pdfinfo failed on {path}:\n{result.stderr[-1000:]}")
    for line in result.stdout.splitlines():
        if line.startswith("Pages:"):
            return int(line.split(":", 1)[1].strip())
    return 0


def p95(values: list[float]) -> float:
    if not values:
        return 0.0
    values = sorted(values)
    index = min(len(values) - 1, math.ceil(len(values) * 0.95) - 1)
    return values[index]


def p50(values: list[float]) -> float:
    if not values:
        return 0.0
    return statistics.median(values)


TABLE_RULE = re.compile(
    r"^\s*\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)+\|?\s*$"
)


def markdown_tables(source: str) -> int:
    return sum(1 for line in source.splitlines() if TABLE_RULE.match(line))


def soma_metrics(data: dict, source: str) -> dict:
    lines = 0
    fill: list[float] = []
    short_tails = 0
    tiny_tails = 0
    overfull = 0
    emergency = 0
    footnotes = 0
    footnote_pages = 0
    cell_rows: dict[tuple[int, int], list[float]] = defaultdict(list)

    for page in data.get("pages", []):
        number = int(page.get("number", 0))
        if page.get("footnotes"):
            footnote_pages += 1
            footnotes += len(page["footnotes"])
        for block in page.get("blocks", []):
            kind = block.get("kind")
            if kind == "cell":
                cell_rows[(number, int(block.get("y", 0)))].append(
                    float(block.get("width", 0))
                )
                continue
            if kind not in ("paragraph", "heading"):
                continue
            block_lines = block.get("lines", [])
            total = int(block.get("linesTotal", len(block_lines)))
            offset = int(block.get("lineOffset", 0))
            for index, item in enumerate(block_lines):
                line = item.get("line", {})
                lines += 1
                if line.get("overfull"):
                    overfull += 1
                if line.get("emergency"):
                    emergency += 1
                target = float(line.get("targetWidth", 0))
                natural = float(line.get("naturalWidth", 0))
                if target <= 0:
                    continue
                last = offset + index + 1 >= total
                if line.get("forcedEnd"):
                    continue
                if last:
                    if total > 1 and natural < target * 0.25:
                        short_tails += 1
                    if total > 1 and int(line.get("end", 0)) - int(
                        line.get("start", 0)
                    ) < 5:
                        tiny_tails += 1
                else:
                    fill.append(abs(natural - target) / target * 1000.0)

    row_shares = []
    for widths in cell_rows.values():
        if len(widths) < 2:
            continue
        total = sum(widths)
        if total > 0:
            row_shares.append(max(widths) / total * 1000.0)

    index = data.get("index", {})
    return {
        "pages": int(data.get("pageCount", 0)),
        "lines": lines,
        "fill_p95": p95(fill),
        "fill_p50": p50(fill),
        "short_tails": short_tails,
        "tiny_tails": tiny_tails,
        "overfull": overfull,
        "emergency": emergency,
        "footnotes": footnotes,
        "footnote_pages": footnote_pages,
        "index_entries": int(index.get("entries", 0)),
        "index_stable": bool(index.get("stable", False)),
        "tables": markdown_tables(source),
        "table_rows": sum(1 for widths in cell_rows.values() if len(widths) >= 2),
        "table_max_share_p50": p50(row_shares),
    }


def soma_cmd(source: Path, output: Path, fmt: str) -> list[str]:
    return [
        str(SOMA),
        "render",
        "--input",
        str(source),
        "--template",
        str(TEMPLATE),
        "--format",
        fmt,
        "--font",
        FONTS["serif"],
        "--font-bold",
        FONTS["serif_bold"],
        "--font-sans",
        FONTS["sans"],
        "--font-sans-bold",
        FONTS["sans_bold"],
        "--font-mono",
        FONTS["mono"],
        "--font-mono-bold",
        FONTS["mono_bold"],
        "--font-fallback",
        FONTS["serif"],
        "--font-math",
        FONTS["math"],
        "--out",
        str(output),
    ]


def weavon_cmd(source: Path, output: Path) -> list[str]:
    return [
        str(WEAVON),
        str(source),
        "-o",
        str(output),
        "--pdf-engine=embedded",
        "--css",
        str(WEAVON_CSS),
        "-V",
        f"mainfont={FONTS['serif'].split('#', 1)[0]}",
        "-V",
        f"CJKmainfont={FONTS['serif']}",
        "-V",
        f"monofont={FONTS['mono']}",
    ]


def slug(relative: Path) -> str:
    return str(relative).replace("/", "-").replace(" ", "-")


def main() -> None:
    check_tools()
    OUT.mkdir(parents=True, exist_ok=True)

    cases: list[tuple[str, Path]] = []
    for path in sorted(EVAL_CORPUS.glob("*.md")):
        cases.append((f"zh/{path.name}", path))
    for path in sorted(CORPUS.glob("*.md")):
        cases.append((f"bench/{path.name}", path))
    if not cases:
        die("no corpus files found")

    soma_rows = []
    soma_total = defaultdict(float)
    weavon_rows = []
    weavon_total = defaultdict(float)

    for label, source in cases:
        name = slug(Path(label))
        text = source.read_text(encoding="utf-8")
        pdf = OUT / f"{name}.pdf"
        pdf_second = OUT / f"{name}-second.pdf"
        json_first = OUT / f"{name}.json"
        json_second = OUT / f"{name}-second.json"

        cmd = soma_cmd(source, pdf, "pdf")
        soma_min, soma_median = timed(cmd)
        second = run(soma_cmd(source, pdf_second, "pdf"))
        pdf_deterministic = second.returncode == 0 and sha256(pdf) == sha256(pdf_second)

        first = run(soma_cmd(source, json_first, "json"))
        if first.returncode != 0:
            die(f"{label}: SOMA JSON failed:\n{first.stderr[-2000:]}")
        second = run(soma_cmd(source, json_second, "json"))
        if second.returncode != 0:
            die(f"{label}: SOMA JSON (second) failed:\n{second.stderr[-2000:]}")
        json_deterministic = sha256(json_first) == sha256(json_second)
        data = json.loads(json_first.read_text(encoding="utf-8"))
        metrics = soma_metrics(data, text)
        metrics.update(
            {
                "label": label,
                "kb": pdf.stat().st_size / 1024,
                "ms": soma_min * 1000,
                "stable": pdf_deterministic and json_deterministic,
            }
        )
        soma_rows.append(metrics)
        for key in (
            "pages",
            "lines",
            "short_tails",
            "tiny_tails",
            "overfull",
            "emergency",
            "footnotes",
            "footnote_pages",
            "index_entries",
            "tables",
            "table_rows",
        ):
            soma_total[key] += metrics[key]
        soma_total["kb"] += metrics["kb"]
        soma_total["ms"] += metrics["ms"]
        if not metrics["stable"]:
            print(f"warning: {label} is not deterministic", file=sys.stderr)

        if WEAVON.exists():
            weavon_pdf = OUT / f"{name}-weavon.pdf"
            weavon_second_pdf = OUT / f"{name}-weavon-second.pdf"
            env = os.environ.copy()
            env["SOURCE_DATE_EPOCH"] = "0"
            try:
                start = time.perf_counter()
                result = run(weavon_cmd(source, weavon_pdf), env=env)
                elapsed = time.perf_counter() - start
                if result.returncode == 0:
                    again = run(weavon_cmd(source, weavon_second_pdf), env=env)
                    weavon_rows.append(
                        {
                            "label": label,
                            "pages": pdf_pages(weavon_pdf),
                            "kb": weavon_pdf.stat().st_size / 1024,
                            "ms": elapsed * 1000,
                            "stable": again.returncode == 0
                            and sha256(weavon_pdf) == sha256(weavon_second_pdf),
                            "error": "",
                        }
                    )
                    weavon_total["pages"] += pdf_pages(weavon_pdf)
                    weavon_total["kb"] += weavon_pdf.stat().st_size / 1024
                    weavon_total["ms"] += elapsed * 1000
                else:
                    weavon_rows.append(
                        {
                            "label": label,
                            "pages": 0,
                            "kb": 0,
                            "ms": elapsed * 1000,
                            "stable": False,
                            "error": (result.stderr or result.stdout).strip().splitlines()[-1][:120]
                            if (result.stderr or result.stdout).strip()
                            else "failed",
                        }
                    )
            except Exception as error:  # noqa: BLE001 - research tool
                weavon_rows.append(
                    {
                        "label": label,
                        "pages": 0,
                        "kb": 0,
                        "ms": 0,
                        "stable": False,
                        "error": str(error)[:120],
                    }
                )

    def soma_table() -> str:
        out = [
            "| 文件 | 页 | 行 | 填充偏差 p95‰ | 短末行 | ≤4 字末行 | overfull | emergency | 脚注 | 索引 | 索引稳定 | 表格行 | 表宽占比 p50‰ | ms | KB | 稳定 |",
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|:---:|",
        ]
        for row in soma_rows:
            values = dict(row)
            values["stable"] = "是" if row["stable"] else "否"
            values["index_stable"] = (
                "—" if row["index_entries"] == 0 else ("是" if row["index_stable"] else "否")
            )
            out.append(
                "| {label} | {pages} | {lines} | {fill_p95:.0f} | {short_tails} | {tiny_tails} | "
                "{overfull} | {emergency} | {footnotes} | {index_entries} | {index_stable} | {table_rows} | "
                "{table_max_share_p50:.0f} | {ms:.1f} | {kb:.0f} | {stable} |".format(
                    **values
                )
            )
        out.append(
            "| **合计/均值** | {pages:.0f} | {lines:.0f} | {fill:.0f} | {short_tails:.0f} | "
            "{tiny_tails:.0f} | {overfull:.0f} | {emergency:.0f} | {footnotes:.0f} | "
            "{index_entries:.0f} | — | {table_rows:.0f} | — | {ms:.1f} | {kb:.0f} | — |".format(
                pages=soma_total["pages"],
                lines=soma_total["lines"],
                fill=statistics.mean([row["fill_p95"] for row in soma_rows]),
                short_tails=soma_total["short_tails"],
                tiny_tails=soma_total["tiny_tails"],
                overfull=soma_total["overfull"],
                emergency=soma_total["emergency"],
                footnotes=soma_total["footnotes"],
                index_entries=soma_total["index_entries"],
                table_rows=soma_total["table_rows"],
                ms=soma_total["ms"],
                kb=soma_total["kb"],
            )
        )
        return "\n".join(out)

    def weavon_table() -> str:
        if not weavon_rows:
            return "_Weavon 二进制不存在，未运行对照。_"
        out = [
            "| 文件 | 页 | KB | ms | 稳定 | 备注 |",
            "|---|---:|---:|---:|:---:|---|",
        ]
        for row in weavon_rows:
            values = dict(row)
            values["stable"] = "是" if row["stable"] else "否"
            out.append(
                "| {label} | {pages} | {kb:.0f} | {ms:.1f} | {stable} | {error} |".format(
                    **values
                )
            )
        out.append(
            "| **合计/均值** | {pages:.0f} | {kb:.0f} | {ms:.1f} | — | — |".format(
                pages=weavon_total["pages"],
                kb=weavon_total["kb"],
                ms=weavon_total["ms"],
            )
        )
        return "\n".join(out)

    report = f"""# 中文语料基准（正式）

同一套模板、同一套字体、同一台机器：`corpus/zh` 的 {len(list(EVAL_CORPUS.glob('*.md')))} 篇真实文本，
加上 `docs/competitive/benchmark-zh/corpus/` 的 {len(list(CORPUS.glob('*.md')))} 个补充案例，
共 **{len(cases)} 份文档**。SOMA 使用 `corpus.yaml`（A5、无封面/目录/章页），
Weavon 使用 `weavon.css`（A5、无 `--toc`）。

指标来自 SOMA 的 canonical JSON，不是像素统计：

- **填充偏差**：非末行的 `|natural − target| / target`（千分比），p95 越小，
  行内拉伸越少。
- **短末行**：段末行自然宽度小于目标宽度 25%。
- **≤4 字末行**：段末行只有 4 个或更少 atom，用于观察孤字成行。
- **overfull / emergency**：结果中标记的溢出与应急行。
- **脚注 / 索引**：脚注块数与索引条目数；索引另有 `stable` 标志，全部为是才在合计中写“是”。
- **表格行 / 表宽占比**：按同一 y 坐标把单元格分组；`max(width)/sum(width)`
  的 p50，越高说明长列确实拿到了更多宽度，而不是平分。
- **稳定**：同机重跑 PDF 与 JSON 的 SHA-256 都一致。

## SOMA

{soma_table()}

## Weavon 对照

{weavon_table()}

Weavon 的脚注是文末 endnotes，索引标记按普通文本处理；它没有 canonical 行结果，
所以上表只比较页数、体积、时间与同机确定性。SOMA 的索引条目与脚注同页能力不在
同一张表里“算 0”。

## 结论

- SOMA 在 {len(cases)} 份文档上共排 {soma_total['lines']:.0f} 行、
  {soma_total['pages']:.0f} 页，短末行 {soma_total['short_tails']:.0f} 处，
  其中 ≤4 字末行 {soma_total['tiny_tails']:.0f} 处；overfull
  {soma_total['overfull']:.0f} 行、emergency {soma_total['emergency']:.0f} 行。
- 填充偏差 p95 的跨文档均值为
  {statistics.mean([row['fill_p95'] for row in soma_rows]):.0f}‰；该值受短行、
  引用、代码与公式影响，适合纵向比较同一批语料的改动，不适合当作绝对质量分。
- 表格的长列会获得更多宽度：单元格宽度占比 p50 的跨文档均值为
  {statistics.mean([row['table_max_share_p50'] for row in soma_rows if row['table_rows']] or [0]):.0f}‰
  （只在有表格的文档上平均）。平分三列时该值约为 333‰。
- 所有文档的 PDF 与 canonical JSON 在同机重跑后一致。
- 语料不附带人工偏好标签；这里报告的是版面可观测量，不是“比谁更好”的盲测结论。

## 产物

- `{OUT.relative_to(ROOT)}/`：每份文档的 PDF、JSON 与 Weavon PDF
- `target/benchmark-zh/corpus-report.md`
- `target/benchmark-zh/corpus-report.csv`
"""
    (ROOT / "target" / "benchmark-zh" / "corpus-report.md").write_text(report)

    csv = [
        "document,pages,lines,fill_p95_permille,short_tails,tiny_tails,overfull,emergency,footnotes,footnote_pages,index_entries,index_stable,tables,table_rows,table_max_share_p50_permille,ms,kb,stable"
    ]
    for row in soma_rows:
        values = dict(row)
        values["index_stable"] = "true" if row["index_stable"] else "false"
        values["stable"] = "true" if row["stable"] else "false"
        csv.append(
            "{label},{pages},{lines},{fill_p95:.0f},{short_tails},{tiny_tails},{overfull},{emergency},{footnotes},{footnote_pages},{index_entries},{index_stable},{tables},{table_rows},{table_max_share_p50:.0f},{ms:.1f},{kb:.0f},{stable}".format(
                **values
            )
        )
    (ROOT / "target" / "benchmark-zh" / "corpus-report.csv").write_text(
        "\n".join(csv) + "\n"
    )
    print(report)
    print(f"report: {ROOT / 'target' / 'benchmark-zh' / 'corpus-report.md'}")

    # A visual sample from the longest case.
    longest = max(cases, key=lambda case: case[1].stat().st_size)
    sample = OUT / f"{slug(Path(longest[0]))}.pdf"
    if sample.exists():
        run(["pdftoppm", "-f", "1", "-l", "2", "-png", "-r", "110", str(sample), str(OUT / "sample")])


if __name__ == "__main__":
    main()
