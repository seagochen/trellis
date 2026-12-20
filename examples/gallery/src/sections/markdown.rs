//! Markdown: one document with every kind of block Trellis draws, the host adding nothing of
//! its own (links open in the browser, code uncoloured, flowcharts drawn by Trellis).

use egui::Ui;
use trellis::markdown::{Host, Markdown};

use super::group;

/// The document.
const SOURCE: &str = r#"# A heading of the first level

Text with **strong**, *emphasis*, ~~struck~~ words, `inline code`, a [link](https://example.com) and a formula $e^{i\pi} + 1 = 0$.

Accents over a letter or a word: $\hat{x}$, $\bar{x}$, $\vec{v}$, $\tilde{x}$, $\dot{x}$ and $\hat{\theta}_{ij}$, $\vec{AB}$, $\tilde{xy}$. A badge links where it points: [![build passing](https://example.com/badge.svg)](https://example.com/ci).

## The second level

- A list item
  - nested under it
- [x] a task done
- [ ] a task to do

1. First
2. Second

> A quotation, set off by its bar.

| class | images | share |
|:------|-------:|:-----:|
| car | 4210 | 38 % |
| person | 3982 | 36 % |

```rust
fn main() {
    println!("Hello from a code block");
}
```

$$\sum_{k=1}^{n} k = \frac{n(n+1)}{2}$$

```mermaid
flowchart LR
    A[Import] --> B[Label]
    B --> C{Reviewed?}
    C -->|yes| D((Export))
    C -->|no| B
```
"#;

/// A host that adds nothing: every method keeps Trellis's default.
struct Plain;

impl Host for Plain {}

/// Draw the page.
pub fn show(ui: &mut Ui) {
    group(ui, "A document", |ui| {
        ui.set_max_width(trellis::egui::look::DIALOG_WIDE_WIDTH);
        Markdown::new(SOURCE).id_salt("gallery-markdown").show(ui, &mut Plain);
    });
}
