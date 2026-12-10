# Weavon 竞争分析：与 SOMA/soma-typeset 的区别和竞争性

> 研究对象：[`github.com/weavon/weavon`](https://github.com/weavon/weavon)，v0.3.0，`main@e474fdb`（2026-12-10 拉取并本地构建）。
> 我方基线：`soma-typeset`，`main@3a42e0d`（中文优先排版引擎 / SOMA）。
> 方法：只读源码与文档 + 本地 `cargo build --release` + 同一份中文样张分别渲染 PDF + 逐页目视与程序化对比。不是正式基准测试，结论用于产品定位，不用于对外性能承诺。
> 结论日期：2026-12-10。
> 版本说明：第 1–11 节保留初次调研快照；第 5.4 节记录随后完成的 SOMA TrueType 子集化与默认 en-us 断词。

---

## 0. 一句话结论

**Weavon 是目前最值得认真对待的通用文档转换竞争者，而不是一个“只会转换格式”的 Pandoc 替代品。** 它已经把 Knuth-Plass、CJK 禁则、标点挤压、行边裁剪、ruby、CSS Paged Media、内嵌 PDF、WASM、服务端、Lua/WASM 过滤器、C/Python/Node 绑定做进了一个 8.98 MB 的单二进制，并以 99.96% 的 Pandoc 3.14 兼容性建立了很强的迁移优势。

**SOMA 不应该做成“更差的 Weavon”。** SOMA 的机会不在 56 种输入 / 83 种输出，而在：

1. **中文书籍级排版**：页底脚注、索引（拼音/see/see also/页码区间）、封面/版权页、页 masters、目录、内容感知表格、代码块整体性、中文词级断行价格、标点墨距与行边裁剪、字体审计与指纹。
2. **确定性**：整数定点、canonical 布局字节、native/wasm 同哈希；同一输入、同一模板、同一版本可跨端复核。
3. **可嵌入的极小内核**：65 KB gzip 的 K-P 切片，适合放进网页/编辑器/服务端，而不是把整个转换器塞进浏览器。
4. **模板即产品**：YAML 模板、DocIR、同一管线出 HTML/SVG/PDF，模板可校验、可版本化、可由 AI 生成。

一句话定位：**Weavon 负责“什么格式都能进、什么格式都能出”；SOMA 负责“中文印出来必须对”。** 两者既可以竞争，也可以组合。

---

## 1. Weavon 是什么

### 1.1 产品形态

- Rust 单二进制，`weavon`，v0.3.0，2026-12-07 发布。
- 自称 Pandoc 3.14 的 drop-in replacement：兼容模式 52 readers / 77 writers；原生模式 56 readers / 83 writers。
- 99.96% Pandoc 测试单元通过（66,847 / 66,872），0 regressions。
- 内嵌 PDF 引擎，不需要 TeX；`weavon notes.md -o notes.pdf` 直接出 PDF。
- 8.98 MB 的 macOS ARM64 release 二进制（官方数据）；我们本地构建的未 strip Linux 二进制约 40 MB，说明其功能面很大。
- MIT OR Apache-2.0。
- 官方基准：相对 Pandoc 3.14 几何平均 53×，范围 27×–115×（macOS ARM64，2026-12-08）。
- WASM：带 PDF 的 `weavon_wasm.wasm` 约 5.99 MB raw / 2.59 MB gzip。
- 附带 server、MCP、LSP、C ABI、Python、Node.js、Lua 5.4、WASM filter、PDF reader/redaction、diff、chunk、audit 等。

### 1.2 架构

Weavon 的主线仍然是 Pandoc 的三段式：

```text
reader -> Pandoc AST -> filters/transformations -> writer
```

但它在这条主线上加了很多“原生能力”：

- `weavon-ast`：Pandoc 兼容的文档树。
- `weavon-scene` / `weavon-align`：把过滤后的树与源文档布局模型对齐，支持 source span、preview scroll sync。
- `weavon-layout` / `weavon-layout-core`：文本布局、缩进、换行。
- `weavon-font`：纯 Rust TrueType/OpenType 解析、子集化、双向布局、断行、shaping。
- `weavon-pdf`：外部引擎 + 自研 AST-direct PDF 1.7 引擎（CSS Paged Media、K-P、hyphenation、microtype、tagged PDF、PDF/A/UA 检查、PDF merge、watermark、Bates）。
- `weavon-templates`：Pandoc 风格模板（pipes/partials）。
- `weavon-server`：HTTP/1.1 转换服务，含 `/healthz`、`/metrics`、`/v1/convert` 等。
- `weavon-wasm`：浏览器内转换，带线性内存 ABI 和 sandboxed JSON API。
- 10 个 hot/cold 拆分 crate，用于不同优化级别。

值得注意：**它不是在 PDF 里调用 Typst，也不是把排版交给浏览器。** `weavon-pdf` 是自研的 AST-direct 引擎；`weavon-typst` 是 Typst 格式的 reader/writer，不是 PDF 后端。

### 1.3 PDF 引擎能力

公开文档列出：

- CSS Paged Media：`@page`、`:first`/`:left`/`:right`、命名页、页计数器、`group-pages`、六个 margin box、running strings、`target-counter`、leaders、`break-*`、flexbox 子集。
- 排版：Knuth-Plass、hyphenation、microtype、±2% 横向字形伸缩、悬挂标点、首行缩进、两栏。
- CJK：CLReq/JLReq/KLReq 禁则、`——`/`……` 不可分、全角标点相邻压缩、行边 trim 且释放宽度参与对齐、CJK-Latin 自动 1/4 em 间距、ruby、表格单元格内 CJK、竖排/横向表格带。
- 字体：Croscore 内置、系统字体发现、`.ttc`/`.otc`、CID-keyed CFF、CFF2 默认实例、按脚本 fallback。
- PDF：tagged PDF、PDF/UA-1、PDF/A-2u 检查、outline/bookmarks、链接、图片、SVG、MathML/SVG 数学、PDF 合并、水印、Bates 编号。
- 可靠性：`SOURCE_DATE_EPOCH`、sandbox、deadline/cancel、页数/输出大小限制、`#![forbid(unsafe_code)]`（PDF crate）。

### 1.4 关键缺口（相对 SOMA 的书籍级能力）

以下不是“Weavon 很弱”，而是它在“通用转换器”定位下没有优先做：

1. **页底脚注**：Weavon 的 notes 是文末 endnotes（我们在样张中确认），不是随页面空间动态调整的页底脚注。对中文书籍/技术文档，这是明显差异。
2. **书后索引**：未在 PDF 引擎/文档中发现 back-of-book index 生成；没有 `\index` 语义、拼音排序、see/see also、页码区间合并。
3. **封面/版权页/扉页**：可以用命名页 + CSS/HTML 做，但没有 SOMA 那种模板级 cover/colophon 语义。
4. **表格默认样式更通用**：本样张三列接近等宽；SOMA 的三线表/自然宽度/续页表头更贴中文出版。Weavon 本身有 natural/minimum 列宽与 CSS 列宽，差异需在更多中文表格上验证。
5. **中文词级断行价格**：Weavon 有 UAX #14 + CJK 禁则 + K-P，但未看到类似 SOMA 的“常见中文词内部断点加价”的词表/代价项；它更接近标准 K-P + 禁则。
6. **确定性布局哈希**：Weavon 用 f64 布局、系统字体发现、CSS 排版；`SOURCE_DATE_EPOCH` 能固定日期，但不是“跨机器 canonical 布局字节”的公开契约。SOMA 的整数定点 + canonical 哈希是更强的可复核性。
7. **极小可嵌入内核**：Weavon 的 WASM 是完整转换器（2.59 MB gzip），不是 65 KB 级别的纯断行切片。

---

## 2. SOMA 是什么

### 2.1 产品形态

- 中文优先的排版引擎：Markdown/HTML/LaTeX/DOCX → DocIR → 模板/盒子树 → K-P/分页 → HTML/SVG/PDF。
- 纯 YAML 模板；模板负责版式，引擎配置负责算法行为。
- 三层 IR：语义 `DocIR` / 可断行 `ParaIR` / 结果 `LayoutResult`；breaker 不认识中文规则。
- 整数定点（1/4096 em）、无浮点、canonical JSON、native/wasm 同哈希。
- 页底脚注、目录、索引（拼音、see/see also、页码区间）、封面、colophon、页 masters、running header、表格（colspan/rowspan/续页表头/三线表）、数学（TeX 子集）、TikZ、Mermaid/DOT/xmind 图。
- 字体：`soma.metrics` 表、字体审计/评分、CFF/CID CFF、粗体/等宽/数学/fallback 多面。
- 浏览器 Studio：静态站 + wasm，本地 PDF/校验；65 KB gzip 的 K-P 切片可独立嵌入。
- 1,000+ 测试、131 个 ADR、门禁脚本、WASM hash、静态站/Studio 门禁。

### 2.2 SOMA 的强项

- **中文书籍生产**：页底脚注、索引、目录、封面、页 masters、内容感知表格、代码块整体性、标点墨距、行边裁剪、中文词级价格。
- **确定性**：整数、canonical、同哈希；适合“同一份稿件，任何机器、任何时间，输出可复核”。
- **模板/IR 分层**：语义与版式分离；模板可校验、可版本化；AI 生成模板有明确 schema。
- **字体工程**：不是“能加载字体”，而是“测量字体、评估字体、按中文正文需求选字体”。
- **小内核**：65 KB gzip K-P 切片，适合编辑器/网页/服务端嵌入。

### 2.3 SOMA 的弱项

- 输入/输出格式远少于 Weavon：MD/HTML/LaTeX/DOCX 输入，HTML/SVG/PDF 输出；没有 DOCX/EPUB/PPTX/ODT 输出，没有 56/83 格式矩阵。
- 没有 Pandoc 兼容层；无法直接替代 Pandoc 工作流。
- 没有 Lua/WASM filter、MCP/LSP、C/Python/Node 绑定、HTTP 转换服务（Studio 是另一个形态）。
- 生态、安装器、发布矩阵、基准体系不如 Weavon 成熟。
- 社区/文档的“产品化”程度较低；更偏工程项目。

---

## 3. 架构差异：AST-direct vs DocIR + Box Tree

| 维度 | Weavon | SOMA |
|---|---|---|
| 输入模型 | Pandoc AST（兼容 3.14） | 自有 DocIR（语义） |
| 布局模型 | AST-direct PDF + CSS Paged Media + 自有 layout | DocIR → 模板 → 盒子树 → K-P/分页 |
| 断行 | K-P + TeX demerits + UAX #14 + CJK 禁则 + hyphenation | K-P + 加法加权代价 + 中文规则/词价 + 整数 |
| 模板 | Pandoc 模板 + CSS Paged Media | 纯 YAML 样式 DSL |
| 确定性 | f64、系统字体发现、`SOURCE_DATE_EPOCH` | 整数定点、canonical 字节、native/wasm 同哈希 |
| 输出 | 56/83 格式，PDF 内嵌 | HTML/SVG/PDF |
| 扩展 | Lua/WASM filter、C/Python/Node、server/MCP/LSP | 模板、规则、前端 crate |
| 定位 | 通用文档转换/发布 | 中文书籍级排版 |

**判断：**

- Weavon 的 AST-direct 路线换来了格式广度和转换速度，但 PDF 布局和 Pandoc AST 耦合较紧；它没有 SOMA 那种“语义 IR 与布局盒子树”的清晰 seam。
- SOMA 的分层更适合“版式是产品”的场景：模板、规则、断行、渲染可以独立演进；但格式广度需要靠前端补齐或外部转换器。
- 两者不是同一种“PDF 引擎”：Weavon 是“转换器的 PDF 后端”，SOMA 是“排版引擎的 PDF 后端”。

---

## 4. 功能矩阵

| 能力 | Weavon v0.3.0 | SOMA | 竞争判断 |
|---|---|---|---|
| Markdown | 强（Pandoc 兼容） | 强（中文扩展） | 平 |
| HTML | 强（reader/writer） | 强（语义白名单） | Weavon 更广 |
| LaTeX | 强（reader/writer/Beamer） | 子集（文档 + 数学 + TikZ） | Weavon 更广 |
| DOCX | 强（reader；writer 通过 Pandoc 兼容） | reader | Weavon 更强 |
| EPUB/ODT/PPTX/RST/Org 等 | 强 | 无 | Weavon 决定性领先 |
| Pandoc 兼容 | 99.96% | 无 | Weavon 决定性领先 |
| Pandoc filters（Lua/WASM） | 强 | 无 | Weavon 领先 |
| PDF 引擎 | 自研，CSS Paged Media | 自研，YAML 模板 + 盒子树 | 各有优势 |
| 中文禁则 | CLReq/JLReq/KLReq | 中文规则 + 词价 | SOMA 更细；Weavon 也强 |
| 标点挤压/行边裁剪 | 有 | 有（墨距/trim） | 平 |
| 中文词级断行价格 | 未见于公开文档 | 有 | SOMA 差异化 |
| 页底脚注 | 文末 endnotes | 页底脚注 | SOMA 明显领先 |
| 书后索引 | 未见 | 拼音/see/页码区间 | SOMA 明显领先 |
| 目录 | 有（可设 `toc-title`） | 有（book 模板） | 平；SOMA 更中文化 |
| 封面/版权页 | CSS 命名页可做 | 模板级 cover/colophon | SOMA 更产品化 |
| 页 masters/命名页 | CSS Paged Media | YAML masters | 平；Weavon 更 CSS 灵活 |
| 表格 | CSS 表格 + natural/minimum 列宽 | 内容感知、三线表、续页表头 | SOMA 更中文出版 |
| 数学 | TeX → MathML/SVG；PDF 绘制 | 原生 TeX 子集布局 | SOMA 更 LaTeX-like（样张观察） |
| 图 | Mermaid/DOT/d2 → SVG | Mermaid/DOT/xmind → 矢量 | Weavon 类型更多；SOMA xmind/TikZ |
| TikZ | 无原生（Typst reader/writer 不是 TikZ） | 有 TikZ 子集 | SOMA 领先 |
| Tagged PDF/PDF-A/UA | 有 | tagged PDF；PDF/A/UA 未见 | Weavon 领先 |
| PDF 读取/redaction/diff | 有 | 无 | Weavon 领先 |
| WASM | 完整转换器 2.59 MB gzip | 完整 Studio 4.2 MB raw；K-P 切片 65 KB gzip | 各有优势 |
| Server/MCP/LSP | 有 | Studio dev server | Weavon 领先 |
| 绑定 | C/Python/Node | 无 | Weavon 领先 |
| 确定性输出 | 未公开跨机 canonical 布局 | 整数 + canonical + 同哈希 | SOMA 领先 |
| 安装/发布 | 安装器、crates.io、多平台 | 源码/静态站 | Weavon 领先 |
| 性能基准 | 53× Pandoc，完整矩阵 | K-P/PDF 局部基准 | Weavon 更完整；SOMA 不与其比吞吐 |

---

## 4.5 技术拆解：实现层面的真实差异

这一节不看宣传语，只看代码路径与可观察结果。

### 4.5.1 断行：两种 K-P 哲学

| 维度 | Weavon | SOMA |
|---|---|---|
| 数值 | `f64` 点值、`f64` demerits | 1/4096 em 整数、整数代价 |
| 代价 | TeX 式 `(line_penalty + badness)^2` + flagged/fitness demerits | 加法加权代价，逐项可解释 |
| 可行性 | 多 pass：tight → hyphenated → emergency → greedy fallback | Normal → Emergency → ForbiddenRescue → Greedy |
| 剪枝 | active-node + 工作量预算（16,384 items / 250k 评估） | 先 O(n²) 全量，保留正确性；剪枝另立阶段 |
| 断词 | Liang/Knuth hyphenation，hyphen penalty 50 | 初次调研时不做；2026-12-10 已补默认 en-us（5.4） |
| 中文词价 | UAX #14 + CJK 禁则；未见词级价格 | 常见中文词内部断点加价 |
| 行间 fitness | 有；相邻行 fitness 差 >1 有 demerits | MVP 不进 DP 状态 |
| 兼容性 | 与 Pandoc/TeX 习惯接近 | 为中文控制力与整数复现性设计 |

**技术判断：** Weavon 的 K-P 更接近 TeX 原教旨，fitness/flagged 处理成熟；SOMA 的 K-P 更“中文可调”，代价项独立、整数可复现。两者不是谁更先进，而是优化目标不同：Weavon 追求通用排版与 Pandoc 生态，SOMA 追求中文可控与跨端一致。

**SOMA 的原始短板：** 初次调研时没有 hyphenation，长英文词在窄行只能靠词内断点或溢出；Weavon 的 Liang 模式是实打实的优势。该短板已在 5.4 关闭：默认捆绑 en-us，`--hyphenation off` 可关。

### 4.5.2 中文：Weavon 不是“没有 CJK”

Weavon 的 `crates/weavon-pdf/src/embedded/cjk.rs` 实现了：

- `text-autospace`：CJK 与拉丁/数字之间的 1/4 em 间距（排除 Hangul 助词与显式空格）；
- `text-spacing-trim`：相邻全角标点压缩、行首开标点/行尾闭标点 trim，释放宽度参与对齐；
- CLReq/JLReq/KLReq 禁则与 `——`/`……` 不可分；
- ruby、CJK 表格单元格、两栏；
- K-P 内部把 CJK 标点/间距作为 glue/penalty 处理。

SOMA 的实现重点不同：

- 标点对（`。”（`、`），`、`“（`）按**实际墨迹**测量目标间隙；
- 行边 trim 与压缩是分开的代价项；
- 中文词内部断点有词表价格；
- 中英边界偏差进入代价模型。

**技术判断：** 在“禁则 + 标点压缩 + 中英间距”这一层，两者都认真做了，Weavon 甚至覆盖 JLReq/KLReq；SOMA 的差异在“词级价格 + 墨距 + 可解释代价”，不是“有没有中文规则”。对外不能说“Weavon 不懂中文”，那是错的。

### 4.5.3 表格：Weavon 也有 natural/minimum 列宽

Weavon 的 `column_widths()` 使用 `natural` 与 `minimum` 两组宽度，并在 `available` 内分配；它支持 `col_specs` 相对宽度、最小列宽、跨列。SOMA 也有内容感知表格与三线表。

**技术判断：** 表格算法不是决定性差距；差距在**默认样式与中文出版习惯**（三线表、短列+长列、续页表头、跨页行带）。本样张 Weavon 三列接近等宽，是因为 natural/minimum 在该内容下接近；不能据此说它“只会等宽”。

### 4.5.4 脚注：这是架构级差异

Weavon 的 `layout.rs` 只有 `endnotes()`：把 note 收集到文末，输出 “Notes/注” 区。SOMA 的脚注是页面流的一部分：脚注高度影响页面可用空间，分页点随之移动。

**技术判断：** 这不是“样式差异”，是分页模型差异。页底脚注要求布局器在每页同时求解正文与脚注，难度高于文末 endnotes。Weavon 补这个能力需要改分页器，不是加一个 CSS 属性。

### 4.5.5 索引：Weavon 没有书后索引模型

Pandoc AST 没有索引条目语义；Weavon 的 PDF 引擎也没有 back-of-book index 生成。SOMA 有 `Inline::Index`、拼音排序、see/see also、子条目、页码区间合并。

**技术判断：** 索引是“内容语义 + 多页聚合 + 排序规则”的组合，不是排版样式；SOMA 的领先是结构性的。

### 4.5.6 字体与 PDF：Weavon 的子集更彻底

`pdffonts` 观察：

- Weavon 样张嵌入 8 个字体，全部 `sub=yes`，PDF 82 KB；
- SOMA 初次样张嵌入 5 个字体，`pdffonts` 标记全部 `sub=no`，PDF 276 KB。

初次调研时 SOMA 的 PDF 没有标记为字形子集；Weavon 做了，同题 PDF 小 3 倍多。该短板已分两步关闭：TrueType 紧凑子集（Plex 样张从 276 KB 降到 184 KB），以及 CFF 字符串扁平化（ADR-0133，中文书样张从 1.27 MB 降到 143 KB）。CFF 子集现在不再携带未使用的 local/global subr，`pdffonts` 仍为 `sub=yes`：

- 按实际使用的 glyph 集合生成子集；
- 保留 CID/CFF 映射与 ToUnicode；
- 门禁增加“同内容 PDF 体积上限”。

**技术判断：** 这不是排版质量差异，是分发成本差异；对网页预览、邮件附件、批量导出都很重要。

### 4.5.7 确定性：SOMA 的结构性优势

Weavon 的 PDF 引擎用 `f64` 坐标、`f64` demerits、系统字体发现、CSS 级联；`SOURCE_DATE_EPOCH` 能固定时间戳，但不是“跨机器布局字节一致”的公开契约。SOMA 用整数、canonical JSON、native/wasm 同哈希，布局结果本身可复核。

**技术判断：** 对普通文档，Weavon 的复现性够用；对出版/审计/回归，SOMA 的整数 + canonical 是更强的工程保证。代价是 SOMA 的表达力和格式广度受限。

### 4.5.8 性能与 WASM：不是同一场比赛

- Weavon 的强项是“转换吞吐”：reader → AST → writer，1 MB Markdown 到 HTML 33 ms、53× Pandoc。
- SOMA 的强项是“排版质量与小内核”：65 KB gzip 的 K-P 切片、整数 DP、行盒/标点/中文规则。
- 同题短中文样张：Weavon 62 ms、SOMA 49 ms；样本太小，不能外推。

**技术判断：** 不要用 Weavon 的 53× 基准去否定 SOMA，也不要用 SOMA 的小内核去否定 Weavon 的完整转换器。两者优化的是不同路径。

### 4.5.9 技术结论

| 问题 | 答案 |
|---|---|
| Weavon 的 PDF 是“套壳”吗？ | 不是。AST-direct 自研引擎，K-P/CJK/字体/PDF 都是自己的代码。 |
| Weavon 懂中文吗？ | 懂，而且覆盖 CLReq/JLReq/KLReq；不能低估。 |
| SOMA 的中文优势还在吗？ | 在，但集中在词级价格、墨距、页底脚注、索引、书籍级默认与确定性。 |
| SOMA 最大的技术债是什么？ | 格式广度与引用/文献语义（CFF 子集、TrueType 子集、hyphenation 均已关闭）。 |
| Weavon 最大的技术债是什么？ | 页底脚注、书后索引、跨机确定性布局。 |
| 谁更难被替代？ | 通用转换看 Weavon；中文书籍级排版看 SOMA。 |

---

## 5. 同题实测：一份中文样张

### 5.1 样张

`docs/competitive/samples/sample-zh.md`，包含：

- 标题/作者/日期、目录；
- 中文长段落、引号、括号、逗号、句号、分号；
- 英文术语、长标识符、行内公式；
- 页底脚注标记；
- 二级标题、引文、两级列表；
- 三列表格；
- Rust 代码块；
- 行间公式、矩阵；
- 同一份 CSS/模板分别渲染。

Weavon 使用 `--pdf-engine=embedded --css docs/competitive/samples/sample-zh.css --toc`，字体 IBM Plex Sans SC + Noto Serif CJK SC；SOMA 使用 `examples/templates/plex.yaml` + Plex metrics，字体 IBM Plex Sans SC + Noto Sans Mono + New Computer Modern Math。

### 5.2 结果对比（同一份内容）

| 观察点 | Weavon v0.3.0 | SOMA |
|---|---|---|
| 页数 | 2 页 | 3 页（含自动封面） |
| 封面 | 标题/作者/日期在首页顶部 | 独立封面页 |
| 目录 | 有；本样张默认 “Contents”（可设 `toc-title`） | Plex 默认无目录；book 模板有中文目录 |
| 脚注 | 文末 “注” 区，endnotes | 页底脚注 + 分隔线 + 编号 |
| 表格列宽 | 本样张三列接近等宽（算法有 natural/minimum） | 内容感知/中文出版表型（紧凑） |
| 代码块 | 默认允许跨页（可 `break-inside: avoid`） | 本样张保持完整一页 |
| 数学 | 积分/矩阵可读，字号略小 | 积分/矩阵更接近 LaTeX 视觉 |
| 中文断行 | K-P + 禁则，整体可读；英文长词自动 hyphenation | K-P + 中文规则；英文长词默认 en-us 断词（5.4） |
| 标点 | 全角标点压缩/行边处理生效 | 墨距/trim/禁则生效 |
| 首行缩进 | CSS 2em | Plex 模板无首行缩进（模板决定） |
| 页脚页码 | 有 | 有 |
| 文件大小 | 82 KB | 初次 276 KB；TrueType 紧凑子集后 184 KB；CFF 扁平化后书样张 143 KB（5.4 / ADR-0133） |
| 本地耗时（3 次最小值） | 0.062 s | 0.049 s |

> 注意：这是单一短样张，字体/模板/页数不同，耗时不构成基准结论。Weavon 的强项是 1 MB 级转换吞吐与 56/83 格式；SOMA 的强项是中文书籍细节。

### 5.3 观察结论

1. **Weavon 的 PDF 已经“能用且不丑”**：CJK 禁则、标点压缩、hyphenation、目录、命名页、页码都在；它不是“Pandoc + LaTeX”那种拼装货。
2. **SOMA 的书籍级细节仍然明显**：页底脚注、封面、表格默认样式、代码块整体性、数学观感。这些是“出版级”与“转换级”的差异；但 Weavon 的表格算法本身也有 natural/minimum 列宽，不能简单说它“只会等宽”。
3. **Weavon 的默认值更偏通用/英文**：目录标题、表格列宽、代码跨页、endnotes 都是“通用转换器”的合理默认，但不是中文书籍的最佳默认。
4. **字体子集已同一量级**：同题 82 KB vs SOMA 书样张 143 KB；剩余差异主要来自目录/索引/脚注结构与两套字体角色，而不是未裁剪的 CFF subr。
5. **不能把单样张当胜负**：Weavon 的 CJK 代码和测试很扎实（CLReq/JLReq/KLReq、ruby、标点压缩、表格 CJK），它补上页底脚注/索引并非不可能。

### 5.4 可复现基准（2026-12-10 后续更新）

上面的观察已经固化成 `scripts/compare-weavon.py`：同一份
`docs/competitive/benchmark-zh/book.md`，SOMA 用 book 模板，Weavon 用 A5 CSS。
本次更新同时关闭了 SOMA 的两个技术缺口：

- **TrueType 子集化**：Compact glyph ids + `CIDToGIDMap`；同题 Plex 样张从
  276 KB 降到 184 KB，`pdffonts` 显示 `sub=yes`。
- **CFF 子集扁平化**：保留的 charstring 用 Type 2 解释器内联所有 subr 调用，
  重建不带 `Subrs` 的 private dict，替换 global subr INDEX 为空；中文书样张
  从 1.27 MB 降到 143 KB，七页逐像素一致（ADR-0133）。
- **hyphenation**：捆绑 hyph-utf8 en-us 模式集，默认对长小写拉丁词断词；
  `--hyphenation off` 可关，URL/路径/全大写/短词不参与。中文段落里的长英文词
  从 overfull 变为可断。

基准当前结果（同机、暖缓存、单样张，**不是正式性能基准**）：

| 指标 | SOMA | Weavon |
|---|---:|---:|
| 页数 | 7（含封面/目录/索引） | 5 |
| PDF | 约 143 KB | 约 119 KB |
| 3 次最小值 | 约 40–50 ms | 约 70–76 ms |
| 脚注正文页 | 与引用同页 | 文末 endnotes |
| 索引 | 7 条，stable | 未支持，`[[index:` 字面残留 |
| 同机 PDF 确定性 | 是 | 是（`SOURCE_DATE_EPOCH=0`） |

结论没有变：**Weavon 仍是通用转换/格式广度的强者；SOMA 的差异化集中在页底脚注、
索引、书籍级默认、canonical 确定性与小内核。** CFF/TrueType 子集化让 SOMA 的
“成书 PDF”不再有明显的体积短板，但没有改变格式广度的差距。

## 5.5 互操作：把 Weavon 接到 SOMA 后面

Weavon 说 Pandoc 3.14，可以输出 Pandoc JSON；SOMA 新增 `soma-pandoc` 前端，
可以直接读同一份 AST（ADR-0134）：

```sh
weavon notes.md -t json -o notes.json
soma render --input notes.json --template examples/book/book.yaml --format pdf \
  --font /path/to/serif.ttc#0 --out notes.pdf
```

这让两者从“二选一”变成“可以串联”：Weavon 负责读入与格式转换，SOMA 负责
中文断行、页底脚注、索引与成书。Pandoc JSON 也可由 `pandoc -t json` 直接产生。
映射与边界见 [`docs/pandoc.md`](../pandoc.md)。

> 运行：`python3 scripts/compare-weavon.py`；说明见
> [`benchmark-zh/README.md`](benchmark-zh/README.md)。

---

## 6. Weavon 比 SOMA 强的地方

### 6.1 格式广度与 Pandoc 兼容

这是最硬的护城河。56 readers / 83 writers、99.96% Pandoc 兼容、Lua/WASM filter、C/Python/Node 绑定、server/MCP/LSP——SOMA 短期不可能追平，也不应该追。

**影响：** 任何“我们已经有 Pandoc 工作流”“我们要 Word/EPUB/PPTX/ODT”“我们要在 CI 里替换 Pandoc”的客户，Weavon 默认赢。

### 6.2 生态与产品化

安装器、crates.io、Homebrew/Scoop、Docker、多平台 release、基准网站、兼容性 dashboard、LSP/MCP、PDF 读取/redaction/diff/chunk/audit。SOMA 目前更像“引擎 + Studio”，不是“全链路文档平台”。

### 6.3 CSS Paged Media 的灵活性

Weavon 的模板能力更接近 Web：CSS 选择器、命名页、margin box、running strings、flexbox、leaders。对会 CSS 的设计师/前端，学习成本低；对复杂版式，表达力强。SOMA 的 YAML DSL 更受控，但表达力不如 CSS。

### 6.4 PDF 标准与文档处理

Tagged PDF、PDF/UA-1、PDF/A-2u 检查、PDF merge、watermark、Bates、PDF reader/redaction。SOMA 目前只有 tagged PDF/outline，标准合规与 PDF 后处理弱于 Weavon。

### 6.5 多语言/多脚本

Weavon 明确支持 CJK、RTL、Thai、Devanagari、emoji ZWJ、双向布局、CFF2、`.ttc`。SOMA 主要面向中文 + 拉丁；多脚本不是当前重点。

### 6.6 性能叙事

Weavon 有完整的“53× Pandoc”基准与可复现的 benchmark 结果页；SOMA 的基准更偏 K-P/PDF 局部，缺少“相对竞品”的叙事。对采购/技术选型，Weavon 的数字更有冲击力。

---

## 7. SOMA 比 Weavon 强的地方

### 7.1 中文书籍级排版

| 能力 | 为什么重要 | SOMA | Weavon |
|---|---|---|---|
| 页底脚注 | 学术/技术书常见；脚注占页面空间，影响分页 | 有，参与页面求解 | 文末 endnotes |
| 书后索引 | 中文出版/专业书必备 | 拼音排序、see/see also、页码区间 | 未见 |
| 封面/版权页/colophon | 成书感/品牌 | 模板级 | CSS 可做，非语义 |
| 表格默认样式 | 中文短列+长列常见 | 内容感知、三线表、续页表头 | Weavon 有 natural/minimum，但默认更通用 |
| 中文词级断行 | 避免“一句话”被拆成“一句/话” | 词表加价 | UAX14+禁则，未见词价 |
| 字体审计 | 中文字体质量差异大 | 2,982 面评分、硬门槛 | 系统 fallback/字体包，无正文评分 |
| 数学观感 | 技术书/论文 | 原生 TeX 子集、LaTeX-like | MathML/SVG，样张略小 |
| 代码块整体性 | 技术书代码跨页难读 | 本样张保持完整 | 默认允许跨页，可用 CSS 控制 |
| 确定性 | 出版/审计/回归 | 整数 + canonical + 同哈希 | f64 + 系统字体发现 |

### 7.2 确定性是可复现出版的基础

SOMA 的“整数定点 + canonical 字节 + native/wasm 同哈希”不是学术洁癖；它意味着：

- 同一份稿件，在不同机器/不同时间，布局结果可复核。
- 回归测试可以锁定字节，而不是“看起来差不多”。
- 浏览器预览与 PDF 下载可以用同一条管线，减少“预览对、导出错”。
- 字体/模板/规则/参数的版本可以进入哈希，出问题能定位。

Weavon 的 `SOURCE_DATE_EPOCH` 解决了 PDF 日期可复现，但布局本身用 f64、系统字体发现、CSS 级联；跨机器“布局字节一致”不是它的公开契约。对普通文档够用，对“出版级复核”不够。

### 7.3 极小可嵌入内核

- SOMA `web/soma-kp.wasm`：约 115 KB raw / 65 KB gzip，0 imports，纯断行切片。
- Weavon `weavon_wasm.wasm`：约 5.99 MB raw / 2.59 MB gzip，完整转换器。

这不是“谁更先进”，而是“不同产品”：

- 如果你要在网页编辑器里做**实时中文断行/行盒预览**，65 KB 的切片可以随页面加载；2.59 MB 的完整转换器不适合首屏。
- 如果你要在浏览器里**转换 DOCX/EPUB/PDF**，Weavon 的完整 wasm 更强。

### 7.4 模板/IR 的“可验证性”

SOMA 的 YAML 模板有 schema、校验、哈希；DocIR 有 canonical schema；breaker 有 public seam。对 AI 生成模板/文档，这种“受控 DSL”比自由 CSS 更容易验证和回滚。Weavon 的 CSS 更灵活，但“任意 CSS”也意味着更大的不可预测面。

### 7.5 中文默认值

SOMA 的默认模板是为中文正文设计的：字号/行距/段距、标题层级、页边距、三线表、脚注、封面、目录、索引。Weavon 的默认 preset（article/report/book）是英文排版的合理默认；中文需要额外 CSS/变量。对“开箱即用的中文书”，SOMA 更接近目标。

---

## 8. 竞争场景与定位

### 场景 A：企业文档转换/CI/Pandoc 替代

- 需求：Markdown/Word/HTML/LaTeX 互转，批量，CI，插件。
- 赢家：**Weavon**。
- SOMA 策略：不要正面竞争；提供 Pandoc/Weavon 的“中文 PDF 后端”或“模板/排版服务”。

### 场景 B：中文技术书/提案/白皮书

- 需求：封面、目录、页底脚注、索引、三线表、公式、代码块、页 masters、稳定输出。
- 赢家：**SOMA**（当前）。
- 风险：Weavon 补上页底脚注/索引后，差距缩小；SOMA 必须把“书籍级”做深、做可验证。

### 场景 C：网页/编辑器内实时排版

- 需求：小体积、低延迟、中文断行/行盒、预览与导出一致。
- 赢家：**SOMA 的 65 KB 切片**。
- 风险：Weavon 的完整 wasm 可以做“浏览器内转换”，但首屏体积不适合纯断行场景。

### 场景 D：AI 生成文档 → 精美 PDF

- 需求：Markdown/HTML 输入、模板、封面、目录、脚注、索引、图表、数学、可回滚。
- 当前：SOMA 的模板/书籍能力更强；Weavon 的格式/生态更强。
- 趋势：AI 生成内容会越来越多；谁能把“模板 + 校验 + 确定性 + 书籍级排版”做好，谁更有价值。SOMA 的机会大于“再做一个 Pandoc”。

### 场景 E：出版/排版服务商

- 需求：中文书籍、索引、脚注、版式复用、可审计输出。
- 赢家：**SOMA**。
- 关键：把“排版质量”变成可比较的证据（盲测、行灰度、标点、脚注、索引、跨页表格），而不是只讲架构。

---

## 9. 战略建议

### 9.1 不与 Weavon 比“格式数量”

把 56/83 格式留给 Weavon/Pandoc。SOMA 应该：

- 增加 **Pandoc JSON / Weavon AST 输入**，让用户用 Weavon 做前端转换，SOMA 做中文 PDF/排版后端。
- 或提供 **SOMA PDF engine 适配器**：`weavon --pdf-engine=soma` 之类，把 Weavon 的 AST 交给 SOMA 的模板/布局。这需要 SOMA 能读 Pandoc AST，是一个高价值集成点。
- 明确“SOMA 不替代 Pandoc；SOMA 是 Pandoc/Weavon 之后的那一层”。

### 9.2 把“书籍级”做成可验证的护城河

建议建立一套 **中文出版基准**：

- 页底脚注：脚注高度影响分页、脚注跨页、脚注编号、脚注内索引。
- 索引：拼音排序、同音字、see/see also、子条目、页码区间、表格/脚注内标记。
- 表格：短列+长列、跨页表头、rowspan/colspan、三线表、自然宽度。
- 断行：词级断点、标点墨距、行边 trim、中英间距、孤行/寡行。
- 数学：积分/根号/矩阵/上下标/公式编号。
- 输出：PDF/UA、书签、元数据、字体子集。
- 确定性：同输入同版本跨机器字节一致。

每个基准都要有 **Weavon vs SOMA** 的对照结果；不要只和自己比。

### 9.3 把“确定性”讲成产品价值

对出版/金融/法律/审计客户，“同一份稿件，任何机器输出一致”是刚需。建议：

- 在文档/销售材料中明确 `layoutHash`、`paramHash`、`templateHash`、`metricsHash`。
- 提供 `soma verify`：输入 + 模板 + 版本 → 期望哈希；CI 可校验。
- 提供“预览/PDF 同管线”的证据：同一 LayoutResult，不同后端。

### 9.4 把“小内核”做成嵌入产品

65 KB 的 K-P 切片是差异化资产：

- 网页编辑器实时断行/行盒。
- 浏览器内“预览排版”而不是“预览 HTML”。
- 服务端轻量排版 API。
- 与 Weavon 的完整 wasm 形成互补，而不是竞争。

### 9.5 模板生态

Weavon 的 CSS Paged Media 对设计师友好；SOMA 的 YAML 对 AI/校验友好。建议：

- 提供 **模板市场/示例库**：中文论文、技术书、提案、白皮书、简历、合同。
- 提供 **模板迁移工具**：从 CSS Paged Media/LaTeX 模板迁移到 SOMA YAML。
- 提供 **模板校验/预览**：模板 hash、渲染 diff、跨版本兼容。

### 9.6 生态与集成

短期补齐：

- Pandoc JSON reader / writer。
- CLI 与 Pandoc 的常用参数兼容（`--toc`、`--number-sections`、`-V` 变量）。
- HTTP 转换服务（可选）。
- Python/Node 绑定（可选）。
- 但这些都要服务于“中文排版后端”定位，不要变成“再造 Pandoc”。

---

## 10. 风险与观察清单

| 风险 | 影响 | 观察信号 | 对策 |
|---|---|---|---|
| Weavon 补页底脚注 | SOMA 书籍优势缩小 | changelog/PDF engine 出现 footnote area | 把脚注+索引+表格+确定性打包成“出版级” |
| Weavon 补书后索引 | 同上 | `index`/`makeindex` 相关提交 | 强化拼音/see/页码区间/跨媒体索引 |
| Weavon CJK 质量继续提升 | “中文优先”叙事被稀释 | CJK 测试/CLReq 更新 | 用盲测/基准证明差异，而不是口头 |
| Weavon 生态/插件扩张 | 用户默认选 Weavon | MCP/LSP/插件增长 | 做集成，不做正面替代 |
| SOMA 格式太少 | 获客困难 | 用户要求 DOCX/EPUB/PPTX | Pandoc/Weavon 前端集成 |
| SOMA 模板学习成本 | 设计师/AI 采用慢 | 模板数量/迁移反馈 | 示例库、迁移工具、AI 模板生成 |
| 确定性被当作“过度设计” | 销售难讲 | 客户只问“能不能出 PDF” | 用出版/审计/CI 场景讲价值 |
| 性能叙事落后 | 选型时被 53× 吸引 | 客户拿 Pandoc 基准对比 | 不比通用吞吐；比中文排版质量/首屏/小内核 |

---

## 11. 结论

**Weavon 是 SOMA 的真实竞争对手，但它不是同一种产品。**

- Weavon 的护城河：格式广度、Pandoc 兼容、生态、CSS Paged Media、PDF 标准、服务端/绑定、性能叙事。
- SOMA 的护城河：中文书籍级排版、页底脚注、索引、封面/页 masters、内容感知表格、中文词价、字体审计、确定性、65 KB 小内核、YAML 模板。
- 最危险的情况：SOMA 把自己定位成“另一个 Pandoc/Weavon”，在对方最强的维度上竞争。
- 最有利的情况：SOMA 成为“中文出版/排版层”，与 Weavon/Pandoc 组合；用 Weavon 吃格式，用 SOMA 吃中文版面。

**一句话战略：不要做更差的 Weavon，要做 Weavon 做不了的那一层。**

---

## 附录 A：复现命令

```sh
# 克隆与构建（通过镜像，因本机直连 GitHub 受限）
git clone --depth 1 https://ghproxy.net/https://github.com/weavon/weavon.git target/weavon-research
cd target/weavon-research
cargo build --release -p weavon-cli

# 同一份中文样张
target/release/weavon docs/competitive/samples/sample-zh.md -o sample-zh.pdf \
  --pdf-engine=embedded --css docs/competitive/samples/sample-zh.css --toc \
  -V mainfont=/home/badleric/.fonts/IBMPlexSansSC_Regular.ttf \
  -V CJKmainfont=/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc#0

# SOMA 同题
target/release/soma render --input docs/competitive/samples/sample-zh.md \
  --template examples/templates/plex.yaml \
  --metrics examples/templates/out/plex.smt --format pdf \
  --font /home/badleric/.fonts/IBMPlexSansSC_Regular.ttf \
  --font-bold /home/badleric/.fonts/IBMPlexSansSC_Bold.ttf \
  --font-sans /home/badleric/.fonts/IBMPlexSansSC_Regular.ttf \
  --font-sans-bold /home/badleric/.fonts/IBMPlexSansSC_Bold.ttf \
  --font-mono /usr/share/fonts/noto/NotoSansMono-Regular.ttf \
  --font-mono-bold /usr/share/fonts/noto/NotoSansMono-Bold.ttf \
  --font-fallback /home/badleric/.fonts/IBMPlexSansSC_Regular.ttf \
  --font-math /usr/share/texmf-dist/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf \
  --out soma-sample-zh.pdf
```

## 附录 B：Weavon 关键事实来源

- `README.md`：版本、格式数、Pandoc 兼容、PDF 能力、基准、WASM 大小。
- `docs/ARCHITECTURE.md`：63 crates、reader→AST→writer、PDF 引擎四部分、hot/cold crate。
- `docs/NATIVE_FEATURES.md`：CSS Paged Media 子集、CJK 排版、字体、presets、weavon.yaml。
- `crates/weavon-pdf/src/embedded/knuth_plass.rs`：K-P、f64 demerits、hyphenation、microtype、CJK glue/trim。
- `crates/weavon-pdf/src/embedded/cjk.rs`：`text-autospace`、`text-spacing-trim`、CLReq/JLReq/KLReq 注释。
- `crates/weavon-pdf/src/embedded/layout.rs`：`endnotes()`、命名页/页码、TOC/outline。
- `crates/weavon-pdf/tests/cjk_layout.rs`：CJK 布局、禁则、标点、ruby、表格测试。
- `crates/weavon/src/diagrams.rs`：Mermaid/DOT/d2/pikchr 的 SVG 渲染。
- `docs/ISSUES.md`：兼容性缺口与已知问题。

## 附录 C：SOMA 关键事实来源

- `docs/architecture-v2.md`：两层 IR、模板、盒子树、冻结内核。
- `docs/capabilities.md`：前端能力矩阵。
- `docs/kp-model.md`：K-P 代价模型、整数、边界。
- `docs/testing.md`：seam、测试层次、门禁。
- `docs/precision.md`：1/4096 em 实测与误差来源。
- `docs/diagrams.md`：Mermaid/DOT/xmind、子图排名、状态图。
- `docs/fonts.md`：字体审计/评分。
| `docs/adr/`：131 个决策记录（编号至 ADR-0132，含跳号）。
- `crates/soma-layout/src/lib.rs`：DocIR → 盒子树 → 分页/脚注/表格/索引。
- `crates/soma-core/src/breaker.rs`：整数 K-P。
- `web/soma-kp.wasm`：65 KB gzip 的 K-P 切片。
