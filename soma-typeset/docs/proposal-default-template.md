# 提案：Plex 默认模板的整体设计评估

状态：**已实现**。不改 `docs/architecture-v2.md`、K-P 内核；P0 模板项、P1
表头/列对齐、P2 的 `rule-width`、封面底部锚定、`role: title` 与中文着重号
已落地（ADR-0137）：P0、P1，以及 P2 的 `rule-width`、封面底部锚定、
`role: title`、中文着重号、列表 marker 0.5em 与代码块语言标签。Noto/Source Han
作为字体替换路径写入 `docs/template.md`，不 fork 一份 YAML。

一句话：**保留 A4 / 10pt / 14.4pt 行高 / 14pt 段距的 LaTeX article 骨架，
修掉字阶、节奏、分隔线、嵌套列表、引文、封面、行内代码七处视觉缺口；
表格的表头与列对齐需要一次小的引擎补齐，不该继续用模板值硬凑。**

---

## 1. 这个模板是什么，不是什么

Plex 是**技术提案 / 规格书**模板，不是中文书籍模板。仓库里三个模板的分工应当明确：

| 模板 | 定位 | 版式特征 |
|---|---|---|
| `latex-article.yaml` | LaTeX article 类的对照 | 10pt、1.2 行高、首行缩进 1.5em、无段距 |
| `plex.yaml`（默认） | 提案、能力表、Studio 默认 | pandoc `soma.latex` 的提案化：10pt / 1.44、零首行缩进、14pt 段距、Plex Sans SC、H1 居中 |
| `book.yaml` | 中文长文书稿 | A5、衬线、首行缩进 2em、1.7 行距、章另页 |

因此本提案**不**把 Plex 改成中文书籍：不加首行缩进、不改 1.7 行距、不换衬线。
这些属于 `book.yaml`。Plex 要解决的是“同一份技术文档，在 A4 上读起来是否
有清晰的层级、稳定的呼吸和可信的细节”。

### 1.1 版心维持现状

- 页面 A4 210 × 297 mm，四边 25.4 mm；版心 159.2 × 246.2 mm。
- 正文 10 pt / 1.44（14.4 pt），每行约 45 个汉字当量。
- 段距 14 pt，零首行缩进。

45 字当量偏长，但这是 LaTeX article 10pt + 1in 边距的直接结果；实测改成
10.5pt 或 30 mm 边距都会把 `docs/capabilities.md` 从 2 页推到 3 页，也会让
所有已有样张重排。**本轮不动版心**，把长文阅读交给 `book.yaml`。这是有意
的分工，不是遗漏。

---

## 2. 现状测量

先确认**不需要动**的部分：A4 / 10pt / 14.4pt / 14pt 的骨架、Plex Sans SC +
Noto Mono + NewCM Math 的字体分工、booktabs 三线表与水填列宽、脚注
8pt / 1.1875、索引 9pt / 1.5、目录 10pt / 1.9、H1 居中 28/28、默认无目录——
这些都已经过样张与页面数验证，本轮只在必要处动。

下表的值全部来自 `examples/templates/plex.yaml`；括号内是本轮 PDF 的实测。

| 项 | 当前值 | 实测/备注 |
|---|---|---|
| 正文 | 10 pt / 1.44 | 14.4 pt 基线 |
| 段距 | 14 pt | 段间实测 28.4 pt（14.4 + 14） |
| H1 | 14.4 pt，28 / 28 pt | 段后到正文实测 28 pt；中段 H1 上方总计 42 pt |
| H2 | 12 pt，10 / 12 pt | 上方总计 24 pt，下方 12 pt |
| H3 | 11 pt，6 / 8 pt | 上方总计 20 pt，下方 8 pt |
| H4 | 10.5 pt 斜体，2 / 6 pt | 上方总计 16 pt，下方 6 pt |
| 列表 | 块 2em，项 1.5em，项距 0.2em | 文字列 3.5em；标记与文字间隙 **0.5em** |
| 嵌套列表 | 每层再 +3.2em | 第三层文字列 9.6em（约版心 21%） |
| 引文 | 左右 1.5em，10 pt 斜体 | Plex SC 无 italic 面，CJK 实际不倾斜 |
| 代码块 | 8.75 pt / 1.4，底 `#f6f7f6` | 0.5em / 0.8em 内边距 |
| 行内代码 | 8.75 pt，`#6e6b5e` | 对白底对比度约 5.3:1 |
| 表格 | 自然宽，0 / 0.6 / 0.8 pt 三线 | 单元格 0.15em，行高 1.5；表头与表体同字号同字重 |
| 表头 | 无独立样式 | 仅靠 0.6 pt 横线区分 |
| 列对齐 | 全部左对齐 | DocIR 的 `Column.align` 未被布局消费 |
| 分隔线 | 7.2 pt 高的实心条 | 布局取 `line-height / 2`，PDF 填充整块 |
| 封面 | 标题距顶 34 mm，副标题后 20 mm，colophon 线前 12 mm | 标题在 20% 页高，colophon 在 44%，下半页全空 |
| 页眉 / 页脚 | 无页眉；页码居中，8 mm | 提案默认，保留 |

### 2.1 本轮页面数基线

用当前模板与候选模板各渲染一次，页面数如下：

| 文档 | 当前 | 候选 | 约束 |
|---|---:|---:|---|
| `docs/capabilities.md` | 2 | 2 | 必须保持 2 |
| `examples/book/welcome.md` | 2 | 2 | 必须保持 2 |
| `examples/book/full.tex` | 9 | 9 | 必须保持 9 |
| `docs/proposal-effect-max.md` | 10 | 10 | 不得变差 |
| `docs/proposal-web-kp.md` | 10 | 10 | 不得变差 |

候选模板 = §3 的 P0 全部改动。任何一条建议若把 capabilities 推到 3 页，
都不进入默认值。

---

## 3. P0：只改模板，页面数不变

### 3.1 字阶：把 H1–H4 拉开

当前 14.4 / 12 / 11 / 10.5 的阶梯在 A4 上偏平：H3 只比正文大 10%，
H4 只大 5%，中文又没有西文那样明显的斜体差异，结果是“靠粗体和空隙猜层级”。

建议：

| 级别 | 当前 | 建议 | 倍数（相对正文） |
|---|---:|---:|---:|
| H1 | 14.4 | **16** | 1.60 |
| H2 | 12 | **13** | 1.30 |
| H3 | 11 | **11.5** | 1.15 |
| H4 | 10.5 斜体 | **10.5 粗体** | 1.05 |

H4 的斜体在 Plex SC 上无效（无 italic 面），改粗体至少能被看见；H4 靠
上方 4 pt + 下方 6 pt 与正文分开。H1 16 pt 仍小于封面 26 pt 和目录标题
18 pt，不会和封面抢层级。索引标题也从 15 pt 提到 16 pt：H1 变大后，
背题的“索引”不应比章标题小；目录标题 18 pt 不动。这一项不影响页面数。

实测：`capabilities` 2 页、`welcome` 2 页、`full` 9 页、`pem` 10 页、
`web-kp` 10 页，均不变。

### 3.2 节奏：把“总空隙”写成表

引擎的垂直 margin 相加、不折叠。因此标题的设计值应看“总空隙”，而不是
单看 `space-before`。当前 H1 改成 28/28 后，模板注释仍写着
“30/24/20/16 above and 20/12/8/6 below”，ADR-0128 的表也还停留在 H1
16/20；这是代码事实与文档不一致，必须一起修。

建议值：

| 级别 | 字号 | `space-before` | 上方总计 | `space-after` |
|---|---:|---:|---:|---:|
| H1 | 16 | 28 | **42** | 28 |
| H2 | 13 | 14 | **28** | 12 |
| H3 | 11.5 | 8 | **22** | 8 |
| H4 | 10.5 粗 | 4 | **18** | 6 |
| 正文 | 10 | 0 | — | 14 |
| 列表 / 引文 / 代码 / 表 / 公式 | — | 0 | — | 14 |

- H2 从 10 → 14，使 H2 上方总计 28 pt，正好等于 H1 的下方 28 pt；
  H2 不再“贴”在上一段后面。
- H3 从 6 → 8，H4 从 2 → 4，让 42 / 28 / 22 / 18 的阶梯连续下降。
- H1 28/28 保留（ADR-0136）；中段 H1 上方总计 42 pt 是当前用户明确要的
  “总标题感”，本轮不动。
- 模板注释改为 42/28/22/18 above、28/12/8/6 below；ADR-0128 增加一行
  “H1 由 ADR-0136 改为 28/28”，避免下一位维护者再被旧表误导。

### 3.3 分隔线：7.2 pt 黑条改成 0.5 pt 细线

这是本轮最明显的视觉缺陷，也是纯模板可修的：

- 布局把 `thematicBreak` 的高度定为 `line-height / 2`；正文样式下是
  7.2 pt，PDF 用 `#333` 填满整块，看起来像一条黑色横幅。
- 模板给 `thematicBreak` 设 `rule-width: 0.5pt` 与 `color: "#333333"`；
  `rule-width` 直接决定规则盒高度，不再从 `line-height / 2` 推导。

```yaml
- selector:
    element: thematicBreak
  declarations:
    rule-width: 0.5pt
    color: "#333333"
    space-before: 0pt
    space-after: 14pt
```

这是对现有 `font-size` / `line-height` / `color` 的正当使用，不是新能力；
真正的 `rule-width` 属性仍缺，列在 P2。

### 3.4 嵌套列表：每层 3.2em → 2.2em

顶层列表 2em + 项 1.5em 的几何由 §5.2 的固定 0.5em 标记间隙决定，
只把嵌套列表的增量从 2em 降到 1em：

```yaml
- selector:
    element: list
    within: listItem
  declarations:
    indent-left: 1em
    space-before: 0pt
    space-after: 6pt
```

实测第三层文字列从 9.6em（约 96 pt）降到 8.5em（约 85 pt），
《全能力排样》第 2 页的三层列表不再被挤成窄条；`capabilities` 仍 2 页、
`full` 仍 9 页。

### 3.5 引文：缩进 + 字号，而不是假装斜体

Plex Sans SC 没有 italic 面，`slant: italic` 对 CJK 不产生倾斜；当前引文
实际只靠 1.5em 缩进，和普通缩进段落几乎一样。建议：

```yaml
- selector:
    element: blockQuote
  declarations:
    indent-left: 2em
    indent-right: 2em
    font-size: 9.5pt
    line-height: 1.55
    first-indent: 0
    color: "#333333"
    slant: italic        # 仍保留：拉丁文引用会用到
    space-before: 0pt
    space-after: 14pt
```

9.5 pt / 1.55 的正文当量约 14.7 pt，和正文 14.4 pt 接近；缩进 2em 让引文
的文本列明显窄于正文，字号略降是第二重信号。没有加边框或底色：模板模型
没有 border，强行用 `background` 会变成面板，比引文重。真正的“左侧竖线”
需要新能力，列在 P2。

### 3.6 行内代码：只调颜色，不动字号

当前 8.75 pt + `#6e6b5e`，在白底上对比度约 5.3:1，刚过小字阈值；打印
时偏灰。建议只改颜色：

```yaml
- selector:
    element: code
  declarations:
    family: mono
    font-size: 8.75pt
    color: "#555555"
```

`#555` 对白底约 7.5:1，视觉上仍是“弱于正文”的代码色，但可读性更好。
不把字号提到 9 pt：行内代码参与断行，2.8% 的宽度变化会让长段落重排；
如果要提，另开一次带页面数验收的改动。

### 3.7 封面：从“上重下空”改成三段式

当前封面：标题在 20% 页高，作者 34.5%，colophon 44%，下半页 53% 全空。
模板没有垂直弹簧，也没有 `colophon: bottom`，但用固定 `mm` 可以做出稳定的
三段式：

| selector | 属性 | 原值 | 新值 | 效果 |
|---|---|---:|---:|---|
| `coverTitle` | `space-before` | 34 mm | 40 mm | 标题约在 22% 页高 |
| `coverSubtitle` | `space-after` | 20 mm | 28 mm | 作者约在 39% |
| `cover` | `colophon` | flow | **bottom** | colophon 贴版心底（约 89–91%） |
| `coverColophonRule` | `space-before` | 12 mm | 0 mm | 流式回退时不再叠加 100 mm |

实测（`full.tex` 封面）：标题 22.0%、作者 39.2%、colophon 约 89–91%，
贴着版心底但仍在页边距之上。这是常见的“标题—作者—出版信息”三段式，
不再像一封只写了开头的信。

**实现**：`cover.colophon: bottom` 让封面仍是**一个原子块**，布局在算完
标题/作者/日期后，把 colophon 块的高算出来，从版心底反推起点；如果标题块
已经占满，回退到流式，两个块不会重叠。它不依赖固定 mm，标题两行时也不会
把 colophon 顶出页面。

另外，`full.tex` 的 colophon 当前是

```
soma-typeset 0.1.0
全能力排样
2026 · Apache-2.0
```

第二行重复了封面标题。建议内容约定改成两行（产品/版本；年份·许可），
或一行 `soma-typeset 0.1.0 · 2026 · Apache-2.0`；这是源文件约定，不是
模板值。

### 3.8 P0 汇总（可执行的 diff）

| selector / 键 | 属性 | 当前 | 新值 |
|---|---|---:|---:|
| `heading level 1` | font-size | 14.4pt | **16pt** |
| `heading level 1` | space-before / after | 28 / 28 | 28 / 28（不变） |
| `heading level 2` | font-size | 12pt | **13pt** |
| `heading level 2` | space-before / after | 10 / 12 | **14 / 12** |
| `heading level 3` | font-size | 11pt | **11.5pt** |
| `heading level 3` | space-before / after | 6 / 8 | **8 / 8** |
| `heading level 4` | font-size / weight | 10.5pt italic | **10.5pt bold** |
| `heading level 4` | space-before / after | 2 / 6 | **4 / 6** |
| `heading role: title` | font-size / space | — | **20pt / 28 / 24** |
| `thematicBreak` | rule-width / color | 从行高推导 / 默认 `#333` | **0.5pt / `#333333`** |
| `listItem` | indent-left | 1.2em | **1.5em** |
| `paragraph within listItem` | first-indent | -1.2em | **-1.5em** |
| list marker | gap | `space_width`（2.5pt） | **0.5em（MarkerSpace）** |
| `list within listItem` | indent-left | 继承 2em | **1em** |
| `blockQuote` | indent-left / right | 1.5em | **2em** |
| `blockQuote` | font-size / line-height / color | 10pt / 1.44 / 继承 | **9.5pt / 1.55 / `#333333`** |
| `code` | color | `#6e6b5e` | **`#555555`** |
| `codeBlock` | code-label | false | **true** |
| `codeLabel` | font-size / tracking / color | — | **7.5pt / 0.08em / `#666666`** |
| `indexTitle` | font-size | 15pt | **16pt** |
| `coverTitle` | space-before | 34mm | **40mm** |
| `coverSubtitle` | space-after | 20mm | **28mm** |
| `cover` | colophon | flow | **bottom** |
| `coverColophonRule` | space-before | 12mm | **0mm**（流式回退） |
| `version` | — | 2 | **3** |

P1 的表格能力不在这个 diff 里：表头 `weight: bold` 与列对齐是布局/前端
改动，见 §4；它们不改变本表的模板值。

### 3.9 版本、哈希与注释

- `version: 2 → 3`。
- 落地后的 Plex 参考哈希是 `5_876_077_896_111_716_750`，canonical 长度
  `16_991`；`a2_reference_hashes.rs` 已同步更新。
- 模板头注释与 ADR-0128 的 H1 行一起修；注释不影响 canonical 字节，
  但影响下一位维护者对“实际节奏”的判断。
- 新增 ADR-0137，记录字阶、节奏、分隔线、嵌套列表、引文、封面六项，
  以及“为什么不动版心”。

---

## 4. P1：表格需要一次小引擎补齐

表格是本轮审核里唯一“模板怎么调都不够”的区域。两个问题都是代码事实：

### 4.1 表头没有样式

修复前，`Row.header` 只驱动跨页重复；布局只用它算 header band，
没有给表头行任何样式。模板里也没有 `tableHeader` 元素。结果是
`capabilities`、`pem` 的表头“syntax / status / 说明”和表体同字号同字重，
只能靠 0.6 pt 横线区分；而表体第一列又常被源文加粗，视觉上反而像
“第一列是表头”。

建议（二选一，需 ADR）：

1. **角色路线**：在 MD/HTML 前端给 `Row.header` 写入 `role: "header"`，
   模板用现有 `row` selector 匹配：
   ```yaml
   - selector:
       element: row
       role: header
     declarations:
       weight: bold
   ```
   cell 的段落继承 row 的字重；不改 DocIR schema。需要确认 MD/HTML/LaTeX
   三个前端都写这个 role。
2. **元素路线**：新增 `tableHeader` 元素，由布局在 `row.header` 时套用；
   selector 更直观，但要动 `ELEMENTS` 与布局样式查找。

推荐角色路线（改动小），但要接受一个确定性代价：`role: header` 会写进
DocIR，表的 canonical DocIR 字节会变，相关 golden/哈希要同步；元素路线
不改 DocIR，却要在布局里为“没有节点 id 的表头”新增样式查找，改动反而
更深。两条都要有 golden：表头加粗后列宽是否变化、跨页重复的表头是否
仍然加粗。若本轮不想动 DocIR 哈希，就把表头样式放到 P2，先做列对齐。

### 4.2 列对齐被 DocIR 带了，但布局没读

修复前，GFM 的 `:---` / `:---:` / `---:` 已经把 `Column.align` 写进 DocIR；
`crates/soma-layout` 的表格循环只读 `column.share`，没有读 `column.align`。
模板又把 `paragraph within cell` 设成 `align: left`，所以数字列永远左对齐。

建议：**来源里的列对齐是语义，优先级高于模板的 cell 默认对齐**。

- `Column.align != Default` 时，cell 段落按列对齐；`Default` 时用模板的
  `align`（Plex 是 left）。
- 这样 `| 项目 | 数值 |` + `| :--- | ---: |` 的数值列自动右对齐，不需要
  模板为每一列写规则（模板也没有列选择器）。
- 测试：一个 3 列表格（left / center / right），断言三列首字的 x 坐标；
  再跑 `capabilities` / `pem` 页面数，确认列宽不变（对齐不改断行）。
- 列对齐会改变带 `:---:` 的表的 `LayoutResult` 坐标与 canonical 字节，
  但不应改变页面数；相关 golden 要一起更新。
- 这是语义修正，不是视觉偏好；`docs/debt.md` 里应有一条对应项，避免下次
  又被当成“模板没调好”。

### 4.3 表格行距：0.15em 是上限，不是随手值

用户问“表格行与行之间调到多少好”。实测：

| 单元格上下 pad | 行高 | capabilities 页数 | 结论 |
|---:|---:|---:|---|
| 0.15em | 1.5 | 2 | 当前值，推荐保留 |
| 0.2em | 1.5 | 3 | 不可接受 |
| 0.2em | 1.4 | 2 | 行高相同，但多行单元格更紧 |

列表项距同理：0.2em 时 capabilities 2 页，0.25em / 0.3em 都会到 3 页，
所以 0.2em 也是列表项距的上限。

所以默认值保持 **0.15em / 1.5**：相邻行之间 0.3em（10 pt 时约 3 pt），
多行单元格内部仍有 1.5 的行高。若一定要更大的行间隙，唯一不增页的做法是
`0.2em / 1.4`，代价是两行以上的说明文字变紧；本提案不把它设为默认。

---

## 5. P2：值得做，但不阻塞本轮

### 5.1 中文强调（着重号）

`emphasis` 仍然映射到 `slant: italic`；Plex SC 没有 italic 面，所以
`*斜体*` 里的中文在 PDF 上不变。把 emphasis 改成 bold 会和 `strong` 合并，
不是好办法。正确方向是实现**着重号**（基字下方的圆点）：

- 复用 ruby 注解的“基字 + 上方注”管线，改成“基字 + 下方点”；
- 只对 CJK run 加点，拉丁文仍用 italic；
- 新增 ADR，模板加 `emphasis-mark: dot`（或默认对 CJK 生效）。

已实现：布局给 `Inline::Emphasis` 打 `Decorations::EMPHASIS_DOT`，PDF/SVG
在汉字下画点，HTML 用 `text-emphasis: dot`；拉丁文仍走 italic。

### 5.2 列表标记间隙 0.5 em（已实现）

规则层新增 `BoundaryKind::MarkerSpace`：marker 前缀用私有哨兵 `U+E002`，
生成一个固定 `0.5em` 的边界，不再依赖字面的 `space_width`，也不会被
en/em space 的折叠规则吃掉。模板 `listItem` 用 1.5em，与 `•`/`1.` 的
advance + 0.5em 对齐；两位编号（`10.`）由布局按实测 marker 宽度加宽文字列。
`crates/soma-rules/tests/marker_gap.rs` 锁住边界类型与宽度。

### 5.3 封面底部锚定（已实现）

`cover.colophon: bottom` 让布局从版心底反推 colophon 的起点；标题/副标题
行数变化时 colophon 仍贴底，空间不足时回退流式。Plex 的 100 mm 固定近似
已移除，`coverColophonRule space-before` 回到 0 mm。

### 5.4 其他

- **分隔线宽度属性**：`rule-width` 已落地；`rule-color` 继续用 `color`。
- **代码块语言标签**：已实现。`codeBlock { code-label: true }` 为围栏 info
  string 画 7.5pt 大写标签，样式用 `element: codeLabel`；标签是面板顶部的
  普通文本行，不参与代码断行。Plex 已开启，`code.pdf` 仍 3 页。
- **`role: title`**：已由 `Document::mark_title_heading` 落地：无封面的
  文档把首个 H1 标成 `title`，Plex 用 20pt / 28 / 24，后续 H1 保持 16pt。
- **可选页眉**：长文档的运行页眉；默认仍关闭，`page.header` + `header-text`
  已能表达。
- **Plex 以外的默认字体**：Plex 不随仓库分发；Studio 内嵌子集，CLI 由
  `scripts/plex.sh` 检查。若要“零安装”默认，应提供一个 Noto/Source Han
  的 `plex-noto.yaml`，而不是把 Plex 名字写死。

---

## 6. 明确不做

- **不改版心 / 正文字号 / 行高 / 段距**：10 pt、1.44、14 pt 是 LaTeX article
  的对照值；改任何一个都会重排全部 golden，并可能把 capabilities 推到 3 页。
- **不把 Plex 改成中文书籍**：不加首行缩进 2em，不换衬线，不改 1.7 行距；
  长文用 `book.yaml`。
- **不加默认目录**：ADR-0127 的决定；需要目录的文档在模板里写 `toc:`。
- **不默认给标题编号**：`numbering: none`；提案里的 `1.`、`2.` 是作者写的，
  模板再加一层会重复。图/表/公式编号保持 `图 {n}` / `表 {n}` / `({n})`。
- **不追求严格 4 pt 网格**：14 pt 段距、0.15em 单元格、0.2em 列表项距都是
  页面数约束下的最优点；本轮用 2 pt 量子 + 角色表，不为了“好看的数字”
  重排。
- **不把 emphasis 改成 bold**：会和 strong 合并；等 着重号。
- **不给引文加边框/底色**：模板模型没有 border；底色会变成面板，比引文重。
- **不加装饰色/图标/双栏/浮动图**：提案模板保持印刷优先、单栏、黑白。
- **不动数学字号与代码语法色**：ADR-0077 / ADR-0091 的既定值。

---

## 7. 实施顺序与验收

### P0（一个模板 commit）

1. 字阶 H1 16 / H2 13 / H3 11.5 / H4 10.5 bold；索引标题 15 → 16。
2. 节奏 H2 14/12、H3 8/8、H4 4/6；H1 28/28 不动。
3. `thematicBreak` `rule-width: 0.5pt` 细线。
4. `listItem` 1.5em / `first-indent` -1.5em；嵌套列表 `indent-left: 1em`。
5. 引文 9.5 / 1.55 / 2em / `#333`。
6. 行内代码 `#555`。
7. 封面 40 mm / 28 mm + `cover.colophon: bottom`。
8. `version: 3`；更新 `a2_reference_hashes.rs` 的哈希与长度；同步
   `docs/template.md` 的字阶/节奏/封面数值与 `CHANGELOG.md`；修模板注释与
   ADR-0128 的 H1 行；写 ADR-0137。

验收：

- `cargo test --workspace`（当前 1,059 passed / 1 ignored）通过。
- `scripts/plex.sh` 生成的 `plex.pdf`、`code.pdf`、`tikz-sample.pdf` 逐页
  目检：H1/H2/H3/H4、分隔线、嵌套列表、引文、封面、表格。
- 页面数：capabilities 2、welcome 2、full 9、pem 10、web-kp 10。
- `scripts/gates.sh`、`studio.sh`、`static.sh`、`web.sh`、`book.sh` 绿。
- 模板哈希/length 更新后，canonical 字节仍然稳定；native 与 wasm 不受
  模板改动影响（模板不进 K-P 内核）。
- 新增 ADR-0137 后 atlas 的 ADR 计数 +1；若 P1 加测试，测试计数同步。

### P1（引擎 + 模板，另一个 commit）

1. 表头 role（或 `tableHeader`）+ `weight: bold`。
2. 列对齐消费 `Column.align`，来源优先于模板默认。
3. 测试：表头跨页重复仍加粗；3 列 left/center/right 的 x 坐标；页面数不变。
4. 更新 `docs/template.md`、`docs/debt.md`、ADR-0137 的“后续”段。

### P2（按需）

已落地：着重号、封面底部锚定、`rule-width`、`role: title`、marker 0.5em、
代码块语言标签。可选页眉已有 `page.header` / `header-text` 能力，默认关闭；
`scripts/noto.sh` 用 Noto/Source Han 跑同一套 `plex.yaml`，不 fork 模板。

---

## 8. 需要拍板

1. **字阶**：采用 B（16 / 13 / 11.5 / 10.5 bold），还是保留 A（14.4 / 12 /
   11 / 10.5 italic，LaTeX 对照）？本提案推荐 B；A 的 14.4 / 12 主字号
   仍由 `latex-article.yaml` 保留，Plex 的 H3/H4 11 / 10.5 本来就是为中文
   做的微调。
2. **封面**：采用 B（三段式，固定 mm），保留 A（当前极简），还是等 C
   （底部锚定能力）？本提案推荐 B 先落地，C 另立 ADR。
3. **引文**：采用 9.5 pt / 2em / `#333`，还是保持 10 pt / 1.5em？
   本提案推荐前者。
4. **表格 P1**：表头 role 与列对齐是否本轮一起做？本提案建议一起做：
   两者预计都不改页面数（表头加粗需实测列宽），且都是“代码已经带了
   语义、布局没消费”的欠账。
5. **中文强调**：是否把 着重号排进 P2？本提案建议排，但在实现前明确
   “中文用粗体、斜体只对拉丁文可见”的文档约定。

这五项拍板后，P0 可以单独合并；P1 不阻塞 P0，但应在下一次模板版本前完成，
否则表头与数字列会继续靠“源文加粗”和“人工空格”凑。
