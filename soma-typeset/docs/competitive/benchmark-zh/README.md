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

## 边界

- 不是正式基准：同机、单样张、暖缓存；不要外推为生产性能。
- SOMA 有封面/目录/索引，Weavon 默认没有封面/索引，所以页数和耗时不是同口径。
- Weavon 的数学是矢量路径，`pdftotext` 提取不到 ∫/√；这不是“没有数学”。
- SOMA 的 PDF 目前更大，主要来自 CFF 字体的 private/subr 区域；TrueType
  子集化已紧凑化，CFF 仍是后续优化项。
