---
title: Math and Chemistry notation
author: Zettui team
description: Render math and chemisty notations
tags: [math, chemistry]
---

Zettui supports writing math and chemical formulae using the LaTeX and mchem library.

## Quick reference

| Syntax or command | Purpose |
| --- | --- |
| `$...$` | Inline mathematical expression |
| `$$...$$` | Displayed mathematical equation |
| `\ce{...}` | Chemical notation inside math delimiters |
| `:chem H2O` | Insert an inline chemical formula |
| `:chemblock CO2 + C -> 2 CO` | Insert a displayed chemical reaction |

For chemistry commands, open a Markdown note, press `Esc`, type the command, then press `Enter`. Supply only the chemical expression: do not include `$` or `\ce{}` yourself when using `:chem` or `:chemblock`. You may also type the full Markdown source manually.

# Chemistry (mhchem)

## Inline formulas

| Compound | Markdown source | Formula |
| --- | --- | --- |
| Water | `$\ce{H2O}$` | $\ce{H2O}$ |
| Carbon dioxide | `$\ce{CO2}$` | $\ce{CO2}$ |
| Glucose | `$\ce{C6H12O6}$` | $\ce{C6H12O6}$ |
| Sodium chloride | `$\ce{NaCl}$` | $\ce{NaCl}$ |
| Sulfuric acid | `$\ce{H2SO4}$` | $\ce{H2SO4}$ |
| Ammonium sulfate | `$\ce{(NH4)2SO4}$` | $\ce{(NH4)2SO4}$ |

Example command: `:chem C6H12O6`.

Zettui does not validate chemical structures, oxidation states, charge conservation or reaction balance.

# Math (TeX-style)

## Inline math

Inline mathematics appears within a sentence. For example, the dissociation constant is `$K_D$`, and a concentration may be written as `$10^{-9}\,\mathrm{M}$`.

Source:

```markdown
The dissociation constant is $K_D$.
```

## Common math symbols

| Purpose | Markdown source | Expression |
| --- | --- | --- |
| Subscript | `$K_D$` | $K_D$ |
| Multi-character subscript | `$A_{280}$` | $A_{280}$ |
| Superscript | `$x^2$` | $x^2$ |
| Scientific notation | `$10^{-9}$` | $10^{-9}$ |
| Fraction | `$\frac{a}{b}$` | $\frac{a}{b}$ |
| Square root | `$\sqrt{x}$` | $\sqrt{x}$ |
| Greek letters | `$\alpha,\beta,\gamma,\mu,\sigma$` | $\alpha,\beta,\gamma,\mu,\sigma$ |
| Plus/minus | `$\bar{x}\pm s$` | $\bar{x}\pm s$ |
| Multiplication | `$a\times b$` | $a\times b$ |
| Approximation | `$x\approx y$` | $x\approx y$ |
| Inequalities | `$x\leq y,\ x\geq z$` | $x\leq y,\ x\geq z$ |
| Infinity | `$\infty$` | $\infty$ |
| Natural logarithm | `$\ln(x)$` | $\ln(x)$ |
| Units | `$5\,\mathrm{mg/mL}$` | $5\,\mathrm{mg/mL}$ |

Use braces to group multiple characters in a subscript or superscript. For example, `10^{-9}` rather than `10^-9`.

## Further reading

- [mhchem documentation](https://mhchem.github.io/MathJax-mhchem/)
- [Typst Whalogen package](https://typst.app/universe/package/whalogen/)
- [Pandoc manual](https://pandoc.org/MANUAL.html)
- [Typst math reference](https://typst.app/docs/reference/math/)
