---
title: Code snippets
author: Zettui team
description: Add fenced code blocks
tags: [code, snippets]
---

Fenced code blocks with syntax highlighting can be easily inserted in Zettui.

## Inserting a code block

There are two ways to insert code blocks. They are:

1. In an open Markdown note, press `Esc` to enter Normal mode, then type `:code` and press `Enter` to insert a code block. Additionally, `:code python` will insert a python code block.
2. Alternatively, press `Alt+C` in Normal or Insert mode, type a language after the prefilled `:code`, and press `Enter`.

Zettui comes with several language support:

| Command | Purpose |
| --- | --- |
| `:code` | Plain, unlabelled code block |
| `:code r` | R |
| `:code python` | Python |
| `:code rust` | Rust |
| `:code bash` | Bash / shell |
| `:code sql` | SQL |
| `:code yaml` | YAML |
| `:code json` | JSON |
| `:code toml` | TOML |
| `:code typst` | Typst |
| `:code latex` | LaTeX |
| `:code markdown` | Markdown |

The `F8` command palette also includes code block insertion. After insertion, the cursor moves inside the block and the editor enters Insert mode. Press `Esc` to return to Normal mode, `u` to undo, or `:w` to save. Press `Esc` in the command popup to cancel without inserting anything.

## Markdown syntax

A fenced block begins with three backticks, optionally followed by a language identifier. It ends with another line of three backticks.

````markdown
```python
print("Hello, Zettui!")
```
````

For inline code, use single backticks: `print()`, `cargo test`, or `KD`.

To show a code block literally inside another Markdown code block, use a longer outer fence (four backticks in the example above).

## Some examples

### R code

Command: `:code r`

```r
plot(mtcars)
```

### Python

Command: `:code python`

```python
print("Hello, Zettui")
```

### Bash

Command: `:code bash`

```bash
git status
```

## Zettui does not execute code

- Language identifiers label code for Markdown renderers and syntax highlighters. The available highlighting depends on the language and renderer; unsupported identifiers can still be stored.
- Code blocks are ordinary Markdown, not executable Jupyter or Quarto notebook. Zettui inserts and edits code but does not execute it.