# 代码块

代码块要像代码，而不是像被等宽字体排过的正文。行号、缩进、语法着色和跨页行为都应当稳定；长行可以溢出，但不应该被悄悄重排成另一段代码。

```rust
#[derive(Clone, Debug)]
pub struct LineBox {
    pub width: i32,
    pub natural: i32,
    pub ratio: i32,
}

pub fn fits(line: &LineBox, target: i32) -> bool {
    line.natural <= target && line.width > 0
}
```

C 与 C++ 的模板符号、指针和预处理指令同样不能被换行规则改写：

```cpp
template <typename T>
constexpr auto clamp(T value, T low, T high) -> T {
    return value < low ? low : (value > high ? high : value);
}
```

Shell 命令常常比正文行还长。读者会整段复制，因此换行必须发生在命令之外，而不是命令中间：

```sh
cargo run -p soma-cli -- render \
  --input report.md \
  --template examples/book/book.yaml \
  --format pdf \
  --out report.pdf
```

Markdown 源码本身也可以作为一个代码块展示，这时围栏的嵌套关系必须保持清楚：

````markdown
# 标题

- 第一项
- 第二项

```rust
fn main() {}
```
````

代码块的高度参与分页。一个代码块如果放不下，应当整体移到下一页；如果它比一页还高，才允许在行间断开，并在下一页重复表头或提示“续”。这条规则和表格相同，因为它们都是不可分割的视觉单元。
