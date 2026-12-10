# 中文出版基准：SOMA vs Weavon

同一份 `book.md`，分别用 SOMA 的 `examples/book/book.yaml`（A5、封面、目录、
索引、页底脚注）和 Weavon 的 `weavon.css`（A5、目录、内置 PDF 引擎）渲染。
字体同为 Noto Serif CJK SC / Noto Sans Mono。

## 运行

```sh
# 先构建 SOMA
cargo build --release -p soma-cli

# Weavon 源码在 target/weavon-research（不进入 git）；也可以指定二进制
WEAVON_BIN=/path/to/weavon python3 scripts/compare-weavon.py
```

需要 `poppler-utils`：`pdfinfo`、`pdffonts`、`pdftotext`、`pdftoppm`。
字体默认从 `/usr/share/fonts` 读取；用 `SOMA_SERIF`、`SOMA_SERIF_BOLD`、
`SOMA_SANS`、`SOMA_SANS_BOLD`、`SOMA_MONO`、`SOMA_MONO_BOLD`、`SOMA_MATH`
覆盖。

产物在 `target/benchmark-zh/`：

- `soma.pdf` / `weavon.pdf`
- `soma.json`（canonical page result）
- `report.md`（汇总表）
- `soma-page-*.png` / `weavon-page-*.png`

## 它测什么

| 维度 | 方法 |
|---|---|
| 页数/体积/字体 | `pdfinfo`、`pdffonts`、文件大小 |
| 耗时 | 3 次渲染的最小值/中位数（同机、暖缓存） |
| 脚注 | `pdftotext` 逐页查找脚注正文；SOMA 应与引用同页，Weavon 为文末 endnotes |
| 索引 | SOMA JSON 的 `index.entries`/`stable`；Weavon 是否残留 `[[index:` 字面量 |
| 目录/大纲 | SOMA JSON `outline`；Weavon `--toc` |
| 表格/数学 | 文本提取是否存在；具体字形与列宽需看 PNG |
| 断行 | SOMA JSON 的 `hyphenated`/`overfull`；Weavon 的 `hyphens: auto` |
| overfull | SOMA JSON；Weavon 用 `pdftotext -bbox` 的近似（>10pt 才算，悬挂标点不算） |
| 确定性 | SOMA PDF/JSON 重跑哈希；Weavon `SOURCE_DATE_EPOCH=0` 重跑 PDF 哈希 |

## 正式中文语料基准

单一样张容易被单个文件的排版特点带偏。`scripts/benchmark-zh.py` 把基准扩成
**25 份文档**：`corpus/zh` 的 9 篇真实文本，加上 `docs/competitive/benchmark-zh/corpus/`
的 16 个补充案例（纯中文长段、标点密集、长标识符、数字单位、脚注密集、宽表/
短长列、代码、数学、索引、章节、嵌套列表、引文、注音、混合语法、长篇书稿）。

```sh
python3 scripts/benchmark-zh.py
```

SOMA 使用 `corpus.yaml`（A5、无封面/目录/章页），逐份输出 PDF 与 canonical JSON，
并统计：非末行的填充偏差 p95、短末行（<25% 行宽）、≤4 字末行、overfull/
emergency、脚注块、索引条目、表格单元格宽度占比，以及同机 PDF/JSON 哈希确定性。
Weavon 用 `weavon.css` 跑同一批源文件；它没有 canonical 行结果，因此只比较页数、
体积、时间与确定性。

产物：`target/benchmark-zh/corpus-report.md`、`corpus-report.csv`，每份文档的
PDF/JSON 在 `target/benchmark-zh/corpus/`。

最近一次结果（2026-12-10，25 份文档）：SOMA 667 行 / 39 页，短末行 33 处、
≤4 字末行 16 处，overfull 与 emergency 均为 0，索引 10 条稳定，表宽占比 p50
均值 544‰，所有文档同机重跑一致；Weavon 42 页、1.8 MB。数字随语料和模板变化，
不要当作固定阈值。

## 边界

- 不是正式基准：同机、暖缓存；不要外推为生产性能。
- SOMA 有封面/目录/索引，Weavon 默认没有封面/索引，所以页数和耗时不是同口径。
- Weavon 的数学是矢量路径，`pdftotext` 提取不到 ∫/√；这不是“没有数学”。
- CFF 子集已扁平化（ADR-0133）：同题 PDF 从 1.27 MB 降到约 143 KB，与 Weavon
  的 119 KB 同一量级；剩余差异主要来自 SOMA 的目录、索引与脚注页码结构。
- 语料没有人工偏好标签，这里报告的是版面可观测量，不是盲测胜负结论。
