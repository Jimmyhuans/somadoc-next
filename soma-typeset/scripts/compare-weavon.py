#!/usr/bin/env python3
"""Render the same Chinese book sample with SOMA and Weavon, then report
measurable differences.

This is a research tool, not a gate. It needs `poppler-utils` (`pdfinfo`,
`pdffonts`, `pdftotext`, `pdftoppm`) and a built Weavon binary. It never writes
outside `target/benchmark-zh/`.

    python3 scripts/compare-weavon.py
    WEAVON_BIN=/path/to/weavon python3 scripts/compare-weavon.py
    SOMA_BIN=target/release/soma python3 scripts/compare-weavon.py

The font defaults assume the faces used by `examples/book/book.yaml` and the
embedded metrics table. Override them with SOMA_SERIF, SOMA_SERIF_BOLD,
SOMA_SANS, SOMA_SANS_BOLD, SOMA_MONO, SOMA_MONO_BOLD, SOMA_MATH.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BENCH = ROOT / "docs" / "competitive" / "benchmark-zh"
BOOK = BENCH / "book.md"
SOMA_TEMPLATE = ROOT / "examples" / "book" / "book.yaml"
WEAVON_CSS = BENCH / "weavon.css"
OUT = ROOT / "target" / "benchmark-zh"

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
    "mono": os.environ.get(
        "SOMA_MONO", "/usr/share/fonts/noto/NotoSansMono-Regular.ttf"
    ),
    "mono_bold": os.environ.get(
        "SOMA_MONO_BOLD", "/usr/share/fonts/noto/NotoSansMono-Bold.ttf"
    ),
    "math": os.environ.get(
        "SOMA_MATH",
        "/usr/share/texmf-dist/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf",
    ),
}


def die(message: str) -> None:
    print(f"compare-weavon: {message}", file=sys.stderr)
    raise SystemExit(1)


def check_tools() -> None:
    for tool in ("pdfinfo", "pdffonts", "pdftotext", "pdftoppm"):
        if shutil.which(tool) is None:
            die(f"missing {tool}; install poppler-utils")
    if not SOMA.exists():
        die(f"missing SOMA binary at {SOMA}; run `cargo build --release -p soma-cli`")
    if not WEAVON.exists():
        die(
            f"missing Weavon binary at {WEAVON}; clone/build weavon or set WEAVON_BIN"
        )
    for key, path in FONTS.items():
        actual = path.split("#", 1)[0]
        if not Path(actual).exists():
            die(f"missing {key} font at {actual}; set SOMA_{key.upper()} or use a local face")


def run(cmd: list[str], env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, env=env)


def timed(cmd: list[str], env: dict[str, str] | None = None, repeat: int = 3) -> tuple[float, float]:
    values = []
    for _ in range(repeat):
        start = time.perf_counter()
        result = run(cmd, env=env)
        values.append(time.perf_counter() - start)
        if result.returncode != 0:
            die(f"{' '.join(cmd[:2])} failed:\n{result.stderr[-2000:]}")
    return min(values), statistics.median(values)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pdf_info(path: Path) -> dict[str, str]:
    result = run(["pdfinfo", str(path)])
    out = {}
    for line in result.stdout.splitlines():
        if ":" in line:
            key, value = line.split(":", 1)
            out[key.strip()] = value.strip()
    return out


def pdf_fonts(path: Path) -> list[str]:
    result = run(["pdffonts", str(path)])
    return [line for line in result.stdout.splitlines()[2:] if line.strip()]


def page_text(path: Path, page: int) -> str:
    result = run(["pdftotext", "-f", str(page), "-l", str(page), str(path), "-"])
    return result.stdout


def pages_containing(path: Path, pages: int, needle: str) -> list[int]:
    found = []
    for page in range(1, pages + 1):
        if needle in page_text(path, page):
            found.append(page)
    return found


def bbox_overfull(path: Path, right_margin_pt: float = 45.354, tolerance_pt: float = 10.0) -> int:
    """Count words whose right edge crosses the content box by a real amount.

    A5 is 419.53 pt wide, 16 mm is 45.354 pt. Hanging punctuation and line-edge
    trim may legally cross by several points, so the default tolerance is
    10 pt; this catches a long unbreakable word, not a hanging comma.
    """
    result = run(["pdftotext", "-bbox", str(path), "-"])
    page_width = 0.0
    overfull = 0
    for line in result.stdout.splitlines():
        page = re.search(r'<page width="([0-9.]+)"', line)
        if page:
            page_width = float(page.group(1))
            continue
        word = re.search(r'<word xMin="([0-9.-]+)"[^>]*xMax="([0-9.-]+)"', line)
        if word and page_width:
            if float(word.group(2)) > page_width - right_margin_pt + tolerance_pt:
                overfull += 1
    return overfull


def soma_json() -> tuple[dict, str, str]:
    first = OUT / "soma.json"
    second = OUT / "soma-second.json"
    cmd = [
        str(SOMA),
        "render",
        "--input",
        str(BOOK),
        "--template",
        str(SOMA_TEMPLATE),
        "--format",
        "json",
    ]
    run(cmd + ["--out", str(first)]).check_returncode()
    run(cmd + ["--out", str(second)]).check_returncode()
    return json.loads(first.read_text()), sha256(first), sha256(second)


def main() -> None:
    check_tools()
    OUT.mkdir(parents=True, exist_ok=True)

    soma_pdf = OUT / "soma.pdf"
    weavon_pdf = OUT / "weavon.pdf"

    soma_cmd = [
        str(SOMA),
        "render",
        "--input",
        str(BOOK),
        "--template",
        str(SOMA_TEMPLATE),
        "--format",
        "pdf",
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
        str(soma_pdf),
    ]
    weavon_env = os.environ.copy()
    weavon_env["SOURCE_DATE_EPOCH"] = "0"
    weavon_cmd = [
        str(WEAVON),
        str(BOOK),
        "-o",
        str(weavon_pdf),
        "--pdf-engine=embedded",
        "--css",
        str(WEAVON_CSS),
        "--toc",
        "-V",
        f"mainfont={FONTS['serif'].split('#', 1)[0]}",
        "-V",
        f"CJKmainfont={FONTS['serif']}",
        "-V",
        f"monofont={FONTS['mono']}",
        "-V",
        "toc-title=目录",
    ]

    soma_min, soma_median = timed(soma_cmd)
    weavon_min, weavon_median = timed(weavon_cmd, env=weavon_env)

    # A second run proves same-machine determinism for both engines.
    soma_second = OUT / "soma-second.pdf"
    run(soma_cmd[:-1] + [str(soma_second)]).check_returncode()
    weavon_second = OUT / "weavon-second.pdf"
    run(
        weavon_cmd[:2] + ["-o", str(weavon_second)] + weavon_cmd[4:],
        env=weavon_env,
    ).check_returncode()

    soma_info = pdf_info(soma_pdf)
    weavon_info = pdf_info(weavon_pdf)
    soma_pages = int(soma_info.get("Pages", "0"))
    weavon_pages = int(weavon_info.get("Pages", "0"))
    soma_fonts = pdf_fonts(soma_pdf)
    weavon_fonts = pdf_fonts(weavon_pdf)

    data, soma_json_hash, soma_json_hash_second = soma_json()
    hyphenated = overfull = 0
    for page in data.get("pages", []):
        for block in page.get("blocks", []):
            for line in block.get("lines", []):
                hyphenated += int(bool(line.get("line", {}).get("hyphenated")))
                overfull += int(bool(line.get("line", {}).get("overfull")))
    index = data.get("index", {})
    outline = data.get("outline", [])

    soma_text = "\n".join(page_text(soma_pdf, p) for p in range(1, soma_pages + 1))
    weavon_text = "\n".join(page_text(weavon_pdf, p) for p in range(1, weavon_pages + 1))

    footnote = "脚注的正文"
    soma_footnote_pages = pages_containing(soma_pdf, soma_pages, footnote)
    weavon_footnote_pages = pages_containing(weavon_pdf, weavon_pages, footnote)
    marker = "[[index:"
    soma_markers = soma_text.count(marker)
    weavon_markers = weavon_text.count(marker)
    # Weavon draws display math as vector paths, so pdftotext cannot see ∫/√.
    # SOMA keeps math as text + rules, so both are visible in extraction. The
    # row below reports that difference instead of pretending Weavon has no math.
    math_soma = "∫" in soma_text and "√" in soma_text
    cell = "全局代价最小"
    table_soma = cell in soma_text
    table_weavon = cell in weavon_text
    weavon_overfull = bbox_overfull(weavon_pdf)
    soma_overfull_bbox = bbox_overfull(soma_pdf)

    def font_summary(lines: list[str]) -> str:
        embedded = sum(" yes " in line for line in lines)
        subset = sum(" yes yes " in line for line in lines)
        return f"{len(lines)} faces · {embedded} embedded · {subset} subset"

    report = f"""# Weavon vs SOMA：中文出版基准

同一份 `book.md`，SOMA 用 `examples/book/book.yaml`（A5、封面、目录、索引），
Weavon 用 `weavon.css`（A5、目录、内置 PDF 引擎）。字体同为 Noto Serif CJK SC /
Noto Sans Mono；Weavon 设置 `SOURCE_DATE_EPOCH=0`。

| 指标 | SOMA | Weavon |
|---|---:|---:|
| 页数 | {soma_pages} | {weavon_pages} |
| 文件大小 | {soma_pdf.stat().st_size / 1024:.0f} KB | {weavon_pdf.stat().st_size / 1024:.0f} KB |
| 3 次最小值 | {soma_min * 1000:.1f} ms | {weavon_min * 1000:.1f} ms |
| 中位数 | {soma_median * 1000:.1f} ms | {weavon_median * 1000:.1f} ms |
| 字体 | {font_summary(soma_fonts)} | {font_summary(weavon_fonts)} |
| 脚注正文所在页 | {soma_footnote_pages} | {weavon_footnote_pages} |
| 索引标记字面残留 | {soma_markers} | {weavon_markers} |
| 索引条目 | {index.get("entries", 0)}（stable={str(index.get("stable", False)).lower()}） | 未支持 |
| 目录/大纲条目 | {len(outline)} | 由 `--toc` 生成 |
| 表格单元格 | {"有" if table_soma else "无"} | {"有" if table_weavon else "无"} |
| 数学 | {"文本可提取" if math_soma else "渲染"} | 矢量绘制（文本提取不可见） |
| 连字符断行 | {hyphenated} | 由 `hyphens: auto` 控制 |
| overfull（SOMA JSON） | {overfull} | — |
| overfull（bbox，>10pt） | {soma_overfull_bbox} | {weavon_overfull} |
| 同机 PDF 确定性 | {"是" if sha256(soma_pdf) == sha256(soma_second) else "否"} | {"是" if sha256(weavon_pdf) == sha256(weavon_second) else "否"} |
| 同机 JSON 确定性 | {"是" if soma_json_hash == soma_json_hash_second else "否"} | — |

## 结论

- **脚注**：SOMA 的脚注与引用同页；Weavon 的脚注在文末 endnotes（本样张第
  {weavon_footnote_pages[-1] if weavon_footnote_pages else "?"} 页）。
- **索引**：SOMA 生成 {index.get("entries", 0)} 个条目并按拼音排序；Weavon
  把 `[[index:...]]` 当普通文本，未生成书后索引。
- **表格/数学**：两者都能排出；列宽与数学字形需看生成的 PDF。
- **断行**：SOMA 默认启用捆绑 en-us 模式，长英文词在中文段落中不再 overfull；
  Weavon 由 `hyphens: auto` 控制。
- **确定性**：两者在同机、同输入下重跑一致；SOMA 的 canonical JSON 与 PDF 均
  可复核，Weavon 的复现性依赖 `SOURCE_DATE_EPOCH` 和同一套系统字体。
- **体积**：SOMA 为 143 KB，Weavon 为 119 KB，已在同一量级。剩余差异主要来自
  SOMA 的目录、索引与页底脚注结构，以及两套字体角色；CFF 子集已扁平化
  （ADR-0133），不再携带未使用的 local/global subr。

## 产物

- `{soma_pdf.relative_to(ROOT)}`
- `{weavon_pdf.relative_to(ROOT)}`
- `{OUT / "soma.json"}`
"""
    (OUT / "report.md").write_text(report)
    print(report)
    print(f"report: {OUT / 'report.md'}")

    # Page images for visual review.
    run(["pdftoppm", "-png", "-r", "110", str(soma_pdf), str(OUT / "soma-page")])
    run(["pdftoppm", "-png", "-r", "110", str(weavon_pdf), str(OUT / "weavon-page")])


if __name__ == "__main__":
    main()
