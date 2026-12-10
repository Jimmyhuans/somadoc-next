---
title: "Pandoc 桥接样张"
subtitle: 从 Pandoc AST 到 DocIR
author:
  - name: 测试作者
    affiliation: SOMA
date: 2026-12-10
lang: zh-CN
keywords: [排版, Pandoc, 中文]
---

# 第一章 混合输入

这一段有 **粗体**、*斜体*、`行内代码`、[链接](https://example.com) 与脚注[^note]，还有行内公式 $E = mc^2$。

[^note]: 脚注正文，含 **强调**。

## 列表

- 第一层
  - 第二层
- 另一个第一层

3. 从三开始
4. 下一项

## 定义列表

断行
: 在段落内寻找全局代价最小的断点序列。

分页
: 在页面高度上做同样的优化。

## 表格

| 项目 | 说明 | 数值 |
| :--- | :--- | ---: |
| 断行 | 全局最优 | 1 |
| 注音 | 基字单原子 | 2 |

## 代码

```rust
fn main() {
    println!("你好");
}
```

## 数学

$$
\int_{-\infty}^{\infty} e^{-x^2} \, dx = \sqrt{\pi}
$$

## 原始片段

<div class="note">HTML 块里的 <strong>加粗</strong>。</div>

行内原始 LaTeX：\textbf{加粗}。
